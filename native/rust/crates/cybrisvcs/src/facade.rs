//! The facade: the one surface that each binary calls.
//!
//! [`Facade`] implements fatline's trait [`Answer`] over the host. Each call
//! reads what it needs, calls the host, and fits the answer to its budget.
//! What each call means, and each refusal, is the host's
//! ([`host`](crate::host)), and each view is a pure function of what the
//! host read ([`view`]). The lines of a task's logs come from the host too
//! ([`Host::task_lines`], [`Host::failure_lines`]). So the facade holds no
//! rule of its own. cybrid serves it on its socket, and a test can call it
//! in process.
//!
//! A facade with the host's mirror ([`Facade::with_mirror`]) answers the
//! tree methods, as [`host::mirror`](crate::host::mirror) says. cybrid
//! serve's facade always has it.

use std::env;

use crate::fatline::serve::{Answer, Mirror};
use crate::host::mirror::HostMirror;
use crate::host::policy::HostOs;
use crate::host::view::{self, About};
use crate::host::{Host, system};
use crate::job::files::HostLenses;
use crate::job::run::wall_clock;
use crate::model::calls::{
  ApprovalGrant, Approvals, Caller, Cancelled, JobNow, JobRef, JobView, LogView, LogsOf, Submit,
  Submitted, Wait, Waited,
};
use crate::model::config::Config;
use crate::model::facts::Facts;
use crate::model::jobs::{Jobs, JobsOf};
use crate::model::refusal::Refusal;
use crate::model::result::{JobResult, JobStatus};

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
      os: HostOs::this().as_str().to_owned(),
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
    let lines = self.host.failure_lines(&record, asked.budget)?;
    view::result(&record, state, &self.about, lines, asked.budget).map_err(Refusal::internal)
  }

  fn logs(&self, caller: &Caller, asked: LogsOf) -> Result<LogView, Refusal> {
    let (_, record) = self.host.job(caller, &asked.job)?;
    let lines = self.host.task_lines(&record, &asked)?;
    view::logs(lines, asked.lens.is_none(), asked.budget).map_err(Refusal::internal)
  }

  fn cancel(&self, caller: &Caller, asked: JobRef) -> Result<Cancelled, Refusal> {
    let state = self.host.cancel(caller, &asked.job)?;
    Ok(Cancelled { state })
  }

  // cc's bank B3 gives the host's reads. Until it lands, the method is
  // routed and refuses each call.
  fn jobs(&self, _: &Caller, _: JobsOf) -> Result<Jobs, Refusal> {
    Err(Refusal::internal("this build of cybrid does not read its jobs' use"))
  }

  fn approvals_list(&self, caller: &Caller) -> Result<Approvals, Refusal> {
    // serve routes approvals to the approver alone; the host checks the
    // caller again, as it does for a grant.
    let jobs = self.host.approvals(caller)?;
    view::approvals(jobs).map_err(Refusal::internal)
  }

  fn approvals_grant(&self, caller: &Caller, grant: ApprovalGrant) -> Result<JobNow, Refusal> {
    self.host.grant(caller, grant, &self.about.host)
  }

  fn mirror(&self) -> Option<&dyn Mirror> {
    self.mirror.as_ref().map(|mirror| mirror as &dyn Mirror)
  }
}
