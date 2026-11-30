//! The facade: the one surface that each binary calls.
//!
//! [`Facade`] implements fatline's trait [`Answer`] over the host. Each call
//! reads what it needs, calls the host, and fits the answer to its budget.
//! What each call means, and each refusal, is the host's
//! ([`host`](crate::host)), and each view is a pure function of what the
//! host read ([`view`]). So the facade holds no rule of its own. cybrid
//! serves it on its socket, and a test can call it in process.
//!
//! A log is the task's own output, so each of its lines is untrusted text.
//! A task that has not started has no log yet, and so no lines. A task that
//! has started has its log, so the host refuses a call that finds no log for
//! it.
//!
//! A facade with the host's mirror ([`Facade::with_mirror`]) answers the
//! tree methods, as [`host::mirror`](crate::host::mirror) says. cybrid
//! serve's facade always has it.

use std::collections::BTreeMap;
use std::env;
use std::io;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use crate::fatline::serve::{Answer, Mirror};
use crate::host::mirror::HostMirror;
use crate::host::registry::Record;
use crate::host::view::{self, About, LineCount, Lines};
use crate::host::{Host, system};
use crate::job::files::HostLenses;
use crate::job::run::wall_clock;
use crate::job::scrub::{Scrubber, chunks};
use crate::job::seal::for_each_chunk;
use crate::job::secrets;
use crate::model::calls::{
  ApprovalGrant, Approvals, Caller, Cancelled, JobNow, JobRef, JobView, LogView, LogsOf, Submit,
  Submitted, Wait, Waited, Window,
};
use crate::model::config::Config;
use crate::model::event::Stream;
use crate::model::facts::Facts;
use crate::model::ids::{Rev, TaskPath};
use crate::model::lens::LensName;
use crate::model::lines::Ends;
use crate::model::refusal::Refusal;
use crate::model::result::{JobResult, JobStatus};
use crate::wire::budget::Budget;

/// The facade over one host.
pub struct Facade {
  host: Host,
  about: About,
  mirror: Option<HostMirror>,
}

impl Facade {
  /// The facade over `host`, which says `about` of itself in its facts and
  /// in each result. It has no mirror, so it answers no tree method.
  pub fn new(host: Host, about: About) -> Self {
    Self {
      host,
      about,
      mirror: None,
    }
  }

  /// The same facade, with the host's mirror, which answers the tree
  /// methods.
  pub fn with_mirror(self, mirror: HostMirror) -> Self {
    Self {
      mirror: Some(mirror),
      ..self
    }
  }

  /// Stops the host at a graceful stop of cybrid serve, as [`Host::stop`]
  /// says: each wait in progress ends with `host_stopping`, and each job
  /// goes on.
  pub fn stop(&self) {
    self.host.stop();
  }
}

impl Answer for Facade {
  fn admit(&self, caller: &Caller) -> Result<Caller, Refusal> {
    self.host.admit(caller)
  }

  fn facts(&self, _: &Caller) -> Result<Facts, Refusal> {
    let figures = system::figures().map_err(Refusal::internal)?;
    Ok(Facts {
      host: self.about.host.clone(),
      at: wall_clock(),
      os: env::consts::OS.to_owned(),
      arch: env::consts::ARCH.to_owned(),
      cores: system::cores().map_err(Refusal::internal)?,
      memory_bytes: figures.memory_bytes,
      load: figures.load,
      disks: vec![system::disk(self.host.state_dir()).map_err(Refusal::internal)?],
      lanes: self.host.lanes(),
      tools: self.about.tools.clone(),
      lenses: HostLenses::reads(),
      cybrid: self.about.cybrid.clone(),
    })
  }

  fn config(&self, caller: &Caller) -> Result<Config, Refusal> {
    self.host.config(caller, &self.about.host)
  }

  fn submit(&self, caller: &Caller, submit: Submit) -> Result<Submitted, Refusal> {
    self.host.submit(caller, submit)
  }

  fn wait(&self, caller: &Caller, wait: Wait) -> Result<Waited, Refusal> {
    self.host.wait(caller, &wait)
  }

  fn status(&self, caller: &Caller, asked: JobView) -> Result<JobStatus, Refusal> {
    let (state, record) = self.host.job(caller, &asked.job)?;
    view::status(&record, state, asked.budget).map_err(Refusal::internal)
  }

  fn result(&self, caller: &Caller, asked: JobView) -> Result<JobResult, Refusal> {
    let (state, record) = self.host.job(caller, &asked.job)?;
    let started = view::started(&record);
    let mut lines = BTreeMap::new();
    for (task, lens) in view::failures(&record).map_err(Refusal::internal)? {
      let began = started.contains(&task);
      let scrubber = live_scrubber(&record, task, began)?;
      // A failure with no lens shows the last lines of each stream, in the
      // order of Stream::ALL.
      let Some(lens) = lens else {
        let logs = Stream::ALL.map(|stream| self.host.log(&record.id, task, stream));
        lines.insert(task, tails(&logs, began, asked.budget, scrubber.as_ref())?);
        continue;
      };
      // A seal task that failed shows the .errors copies of its gates that
      // are not green, and its seal lines when the host kept none.
      let kept = view::kept_errors(&record, task);
      let held = if kept.is_empty() {
        let log = self.host.log(&record.id, task, Stream::Stdout);
        let rev = &record.spec.work.workspace.rev;
        let ends = Ends::new(Window::Head, None, room(asked.budget));
        lens_lines(lens, rev, &log, began, ends, scrubber.as_ref())?
      } else {
        let copies: Vec<PathBuf> = kept
          .into_iter()
          .map(|gate| self.host.errors_file(&record.id, task, gate))
          .collect();
        files_lines(&copies, asked.budget)?
      };
      lines.insert(task, vec![held]);
    }
    view::result(&record, state, &self.about, lines, asked.budget).map_err(Refusal::internal)
  }

  fn logs(&self, caller: &Caller, asked: LogsOf) -> Result<LogView, Refusal> {
    let (_, record) = self.host.job(caller, &asked.job)?;
    if !view::plans(&record, asked.task).map_err(Refusal::internal)? {
      return Err(Refusal::TaskUnknown {
        job: asked.job,
        task: asked.task,
      });
    }
    let began = view::started(&record).contains(&asked.task);
    let log = self.host.log(&record.id, asked.task, asked.stream);
    let scrubber = live_scrubber(&record, asked.task, began)?;
    let scrubber = scrubber.as_ref();
    let lines = match asked.lens {
      None => raw_lines(
        &log,
        began,
        asked.window,
        asked.lines,
        asked.budget,
        scrubber,
      )?,
      Some(lens) => {
        let ends = Ends::new(asked.window, asked.lines, room(asked.budget));
        let rev = &record.spec.work.workspace.rev;
        lens_lines(lens, rev, &log, began, ends, scrubber)?
      }
    };
    view::logs(lines, asked.lens.is_none(), asked.budget).map_err(Refusal::internal)
  }

  fn cancel(&self, caller: &Caller, asked: JobRef) -> Result<Cancelled, Refusal> {
    let state = self.host.cancel(caller, &asked.job)?;
    Ok(Cancelled { state })
  }

  fn approvals_list(&self, caller: &Caller) -> Result<Approvals, Refusal> {
    // serve routes approvals to the approver alone; this is its second line.
    if !matches!(caller, Caller::Approver(_)) {
      return Err(Refusal::NotApprover {});
    }
    let jobs = self.host.parked_jobs().map_err(Refusal::internal)?;
    view::approvals(jobs).map_err(Refusal::internal)
  }

  fn approvals_grant(&self, caller: &Caller, grant: ApprovalGrant) -> Result<JobNow, Refusal> {
    self.host.grant(caller, grant, &self.about.host)
  }

  fn mirror(&self) -> Option<&dyn Mirror> {
    self.mirror.as_ref().map(|mirror| mirror as &dyn Mirror)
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

/// The most bytes of the lines that a view of the budget can show.
fn room(budget: Budget) -> usize {
  usize::try_from(budget.bytes()).unwrap_or(usize::MAX)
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
