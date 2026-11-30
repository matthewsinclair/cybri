//! The lines of a task's logs that the host gives for a view: the lines of
//! one log that a call asks for ([`Host::task_lines`]), and the lines that
//! each failure of a job shows in its result ([`Host::failure_lines`]).
//! Each view of them is a pure function in [`view`].
//!
//! A log is the task's own output, so each of its lines is untrusted text.
//! A task that has not started has no log yet, and so no lines. A task that
//! has started has its log, so the host refuses a call that finds no log for
//! it. A log that is not sealed can still hold the values of the task's
//! secrets, so the host reads it through the task's live scrubber.

use std::collections::BTreeMap;
use std::io;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use super::Host;
use super::registry::Record;
use super::view::{self, LineCount, Lines, room};
use crate::job::files::HostLenses;
use crate::job::scrub::{Scrubber, chunks};
use crate::job::seal::for_each_chunk;
use crate::job::secrets;
use crate::model::calls::{LogsOf, Window};
use crate::model::event::Stream;
use crate::model::ids::{Rev, TaskPath};
use crate::model::lens::LensName;
use crate::model::lines::Ends;
use crate::model::refusal::Refusal;
use crate::wire::budget::Budget;

impl Host {
  /// The lines of the log of the task that `asked` names, of the job of
  /// `record`: the raw lines of its window, or the lines that its lens
  /// gives. A task that the job does not plan is refused with
  /// `task_unknown`. The caller checks first that it can see the job, as
  /// [`Host::job`] does.
  pub fn task_lines(&self, record: &Record, asked: &LogsOf) -> Result<Lines, Refusal> {
    if !view::plans(record, asked.task).map_err(Refusal::internal)? {
      return Err(Refusal::TaskUnknown {
        job: record.id.clone(),
        task: asked.task,
      });
    }
    let began = view::started(record).contains(&asked.task);
    let log = self.log(&record.id, asked.task, asked.stream);
    let scrubber = live_scrubber(record, asked.task, began)?;
    let scrubber = scrubber.as_ref();
    match asked.lens {
      None => raw_lines(
        &log,
        began,
        asked.window,
        asked.lines,
        asked.budget,
        scrubber,
      ),
      Some(lens) => {
        let ends = Ends::new(asked.window, asked.lines, room(asked.budget));
        let rev = &record.spec.work.workspace.rev;
        lens_lines(lens, rev, &log, began, ends, scrubber)
      }
    }
  }

  /// The lines that each failure of the job of `record` shows, by task,
  /// each within `budget` ([`view::failures`] names the failures). A failure
  /// with no lens shows the last lines of each of its streams that is not
  /// empty. A seal task that failed shows the host's copies of the
  /// `.errors` files of its gates that are not green, or its seal lines when
  /// the host kept none. The caller checks first that it can see the job,
  /// as [`Host::job`] does.
  pub fn failure_lines(
    &self,
    record: &Record,
    budget: Budget,
  ) -> Result<BTreeMap<TaskPath, Vec<Lines>>, Refusal> {
    let started = view::started(record);
    let mut lines = BTreeMap::new();
    for (task, lens) in view::failures(record).map_err(Refusal::internal)? {
      let began = started.contains(&task);
      let scrubber = live_scrubber(record, task, began)?;
      // A failure with no lens shows the last lines of each stream, in the
      // order of Stream::ALL.
      let Some(lens) = lens else {
        let logs = Stream::ALL.map(|stream| self.log(&record.id, task, stream));
        lines.insert(task, tails(&logs, began, budget, scrubber.as_ref())?);
        continue;
      };
      let kept = view::kept_errors(record, task);
      let held = if kept.is_empty() {
        let log = self.log(&record.id, task, Stream::Stdout);
        let rev = &record.spec.work.workspace.rev;
        let ends = Ends::new(Window::Head, None, room(budget));
        lens_lines(lens, rev, &log, began, ends, scrubber.as_ref())?
      } else {
        let copies: Vec<PathBuf> = kept
          .into_iter()
          .map(|gate| self.errors_file(&record.id, task, gate))
          .collect();
        files_lines(&copies, budget)?
      };
      lines.insert(task, vec![held]);
    }
    Ok(lines)
  }
}

/// The lines of the end `window` of a log, at most `most` of them, as
/// [`LineCount`] keeps them within the budget. `began` says if the task has
/// started.
fn raw_lines(
  log: &Path,
  began: bool,
  window: Window,
  most: Option<NonZeroU64>,
  budget: Budget,
  scrubber: Option<&Scrubber>,
) -> Result<Lines, Refusal> {
  let mut count = LineCount::windowed(window, most, budget);
  match chunks(scrubber, log, |chunk| count.feed(chunk)) {
    Ok(()) => Ok(count.finish()),
    Err(error) => unread(log, began, &error),
  }
}

/// The last lines of each of a task's logs that is not empty, in their order,
/// stderr first: what a failure with no lens shows.
fn tails(
  logs: &[PathBuf],
  began: bool,
  budget: Budget,
  scrubber: Option<&Scrubber>,
) -> Result<Vec<Lines>, Refusal> {
  let mut parts = Vec::with_capacity(logs.len());
  for log in logs {
    let held = raw_lines(log, began, Window::Tail, None, budget, scrubber)?;
    if held.total > 0 {
      parts.push(held);
    }
  }
  Ok(parts)
}

/// The lines of the files one after another, as [`LineCount`] keeps them
/// within the budget. A file that does not end with a newline ends its last
/// line there.
fn files_lines(files: &[PathBuf], budget: Budget) -> Result<Lines, Refusal> {
  let mut count = LineCount::within(budget);
  for file in files {
    let mut ended = true;
    for_each_chunk(file, |chunk| {
      ended = chunk.ends_with(b"\n");
      count.feed(chunk);
    })
    .map_err(|error| {
      Refusal::internal(format_args!(
        "cannot read the errors file {}: {error}",
        file.display()
      ))
    })?;
    if !ended {
      count.feed(b"\n");
    }
  }
  Ok(count.finish())
}

/// The lines that the lens gives of a log of a job at `rev`, kept in `ends`.
/// `began` says if the task has started.
fn lens_lines(
  lens: LensName,
  rev: &Rev,
  log: &Path,
  began: bool,
  ends: Ends,
  scrubber: Option<&Scrubber>,
) -> Result<Lines, Refusal> {
  match HostLenses.lines(&lens, rev, log, ends, scrubber) {
    Ok(lines) => Ok(lines),
    Err(error) => unread(log, began, &error),
  }
}

/// The scrubber of the secrets of a task whose logs are not sealed, which
/// may still hold their values: a task that runs, or one that cymgr did not
/// keep. It takes each value as its file holds it now. cymgr scrubbed a
/// sealed log at the task's end. A value that the host cannot read refuses the
/// view, so no view shows it.
fn live_scrubber(
  record: &Record,
  task: TaskPath,
  began: bool,
) -> Result<Option<Scrubber>, Refusal> {
  let Some(secrets) = &record.spec.secrets else {
    return Ok(None);
  };
  if !began || view::sealed(record, task) {
    return Ok(None);
  }
  let verb = view::verb_of(record, task).map_err(Refusal::internal)?;
  let Some(carried) = verb.and_then(|verb| record.spec.secrets_of(&verb)) else {
    return Ok(None);
  };
  let values = secrets::values(&secrets.dir, carried).map_err(Refusal::internal)?;
  Ok(Some(secrets::scrubber(&values)))
}

/// A log that the host could not read. A task that has not started has no
/// log yet, and so no lines. cymgr makes a task's logs before it starts the
/// task, so the log of a task that started is lost, and the host says so.
fn unread(log: &Path, began: bool, error: &io::Error) -> Result<Lines, Refusal> {
  if error.kind() == io::ErrorKind::NotFound && !began {
    return Ok(Lines::default());
  }
  Err(Refusal::internal(format_args!(
    "cannot read the log {}: {error}",
    log.display()
  )))
}
