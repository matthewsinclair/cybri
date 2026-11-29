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
use std::path::{Path, PathBuf};

use crate::fatline::serve::{Answer, Mirror};
use crate::host::mirror::HostMirror;
use crate::host::view::{self, About, LineCount, Lines};
use crate::host::{Host, system};
use crate::job::files::HostLenses;
use crate::job::run::wall_clock;
use crate::job::seal::for_each_chunk;
use crate::model::calls::{
  Caller, Cancelled, JobRef, JobView, LogView, LogsOf, Submit, Submitted, Wait, Waited,
};
use crate::model::config::Config;
use crate::model::event::Stream;
use crate::model::facts::Facts;
use crate::model::ids::Rev;
use crate::model::lens::LensName;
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
      let Some(lens) = lens else {
        continue;
      };
      // A seal task that failed shows the .errors copies of its gates that
      // are not green, and its seal lines when the host kept none.
      let kept = view::kept_errors(&record, task);
      let held = if kept.is_empty() {
        let log = self.host.log(&record.id, task, Stream::Stdout);
        let rev = &record.spec.work.workspace.rev;
        lens_lines(lens, rev, &log, started.contains(&task), asked.budget)?
      } else {
        let copies: Vec<PathBuf> = kept
          .into_iter()
          .map(|gate| self.host.errors_file(&record.id, task, gate))
          .collect();
        files_lines(&copies, asked.budget)?
      };
      lines.insert(task, held);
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
    let lines = match asked.lens {
      None => raw_lines(&log, began, asked.budget)?,
      Some(lens) => lens_lines(
        lens,
        &record.spec.work.workspace.rev,
        &log,
        began,
        asked.budget,
      )?,
    };
    view::logs(lines, asked.budget).map_err(Refusal::internal)
  }

  fn cancel(&self, caller: &Caller, asked: JobRef) -> Result<Cancelled, Refusal> {
    let state = self.host.cancel(caller, &asked.job)?;
    Ok(Cancelled { state })
  }

  fn mirror(&self) -> Option<&dyn Mirror> {
    self.mirror.as_ref().map(|mirror| mirror as &dyn Mirror)
  }
}

/// The lines of a log, as [`LineCount`] keeps them within the budget.
/// `began` says if the task has started.
fn raw_lines(log: &Path, began: bool, budget: Budget) -> Result<Lines, Refusal> {
  let mut count = LineCount::within(budget);
  match for_each_chunk(log, |chunk| count.feed(chunk)) {
    Ok(()) => Ok(count.finish()),
    Err(error) => unread(log, began, &error),
  }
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

/// The lines that the lens gives of a log of a job at `rev`, within the
/// budget. `began` says if the task has started.
fn lens_lines(
  lens: LensName,
  rev: &Rev,
  log: &Path,
  began: bool,
  budget: Budget,
) -> Result<Lines, Refusal> {
  match HostLenses.lines(&lens, rev, log, budget) {
    Ok(shown) => Ok(Lines::of_lens(shown)),
    Err(error) => unread(log, began, &error),
  }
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
