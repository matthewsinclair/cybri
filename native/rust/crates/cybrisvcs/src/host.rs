//! The host: cybrid's code. It keeps each job in a directory of its own,
//! starts each job's cymgr, and finds each job again when cybrid starts.
//!
//! A job's directory is its whole record, and cybrid keeps no other. So a
//! restart reads the same files that the job wrote:
//!
//! - `job.json`, cymgr's spec, which the host writes before the job's first
//!   event;
//! - `comlog.jsonl`, the comlog. The host writes `Accepted`, `Admitted`,
//!   `WorkspaceReady`, and a parked job's `Granted`, and cymgr goes on from
//!   the last entry. cymgr begins a job only when its comlog holds
//!   `WorkspaceReady`. The host writes a cancel's `CancelAsked`, and the end
//!   of a job, only when no cymgr runs it;
//! - `cancel`, which the host writes to ask the job's cymgr to stop;
//! - `workspace/`, the job's workspace at its commit;
//! - `lock`, which cymgr holds while it runs, so a host can see if a cymgr
//!   still runs the job;
//! - `cymgr.log`, cymgr's own output;
//! - `tasks/`, each task's logs and exit status.
//!
//! - [`registry`]: the job directories, and a new job's id.
//! - [`admission`]: the book of requests, jobs, and lanes.
//! - [`approval`]: the approver of a parked job, and the check of a grant's
//!   signature.
//! - [`cases`]: a file of expected decisions of the policy, and the
//!   policy's decision on each one, for cybrid cases.
//! - [`devbin`]: the pin of a revision's devbin against the manifests that
//!   the policy accepts, for the seal lens.
//! - [`launch`]: how cymgr starts, and how the host sees that it has gone.
//! - `logs`: the lines of a task's logs that a view shows.
//! - [`mirror`]: the host's mirror of each project, which takes the
//!   bundles that a client sends.
//! - [`policy`]: the host's policy, and the file that cybrid reads it from.
//! - [`restart`]: what a restart does with each job that it finds.
//! - [`system`]: the host's memory, load, and disk, for `facts`.
//! - [`view`]: the views of a job that status, result, and logs give, each
//!   fitted to its budget.
//! - [`workspace`]: checks, makes, and removes the workspace of a job: a git
//!   repository of its own, at the job's revision, made from the host's
//!   repository of the project.
//!
//! [`Host`] is the coordinator. It takes each submit, admits each job to
//! its lane, makes the job's workspace, starts its cymgr, and waits for it
//! in a thread of the job's own.

pub mod admission;
pub mod approval;
pub mod cases;
pub mod devbin;
pub mod launch;
mod logs;
pub mod mirror;
pub mod policy;
pub mod registry;
pub mod restart;
pub mod system;
pub mod usage;
pub mod view;
pub mod workspace;

pub use policy::{Grant, LaneLimits, Policy, PolicyError, Project, Rights, Secret};

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::host::admission::{Asked, Book, Launch, Seen};
use crate::host::approval::Checked;
use crate::host::devbin::Pin;
use crate::host::launch::{LaunchError, Launcher, UnitEnd, runs};
use crate::host::registry::{Record, RecordError, RegistryError, StateDir, write_spec};
use crate::host::restart::{Resume, asked_by, resume};
use crate::host::usage::{Usage, job_sum, pid_in};
use crate::host::workspace::{Repos, WorkspaceError};
use crate::job::comlog::{self, Comlog, ComlogError, Entry};
use crate::job::files::{CancelAsk, CancelError, JobDir, JobSecrets, JobSpec, Program};
use crate::job::machine::{Action, Input, Machine, MachineError};
use crate::job::run::wall_clock;
use crate::model::calls::{
  ApprovalGrant, Caller, JobNow, ParkedJob, ParkedTask, Submit, Submitted, Surface, Until, Wait,
  Waited, grant_text,
};
use crate::model::event::{EventKind, Millis, Stream, Timestamp, WorkDigest};
use crate::model::facts::Lane;
use crate::model::ids::{
  HostName, IdentityName, JobId, LaneName, Rev, SecretName, Sha256, TaskPath, VerbName,
};
use crate::model::jobs::{JobRow, JobTask, Jobs, JobsOf};
use crate::model::refusal::Refusal;
use crate::model::state::{JobState, TaskEnd, TaskState};
use crate::model::verdict::{Outcome, fold, outcome_once_ended};
use crate::model::work::{PlannedTask, Work, WorkError, Workspace};
use crate::wire::line::EncodeError;

/// The version of cybrid, which each result and the host's facts name.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The most tools that a host's policy names, so that a result's frame
/// stays within the smallest budget.
pub const TOOLS_MAX: usize = 8;

/// The most bytes of a tool's name, and of its version.
pub const TOOL_TEXT_MAX: usize = 32;

/// How the host checks and makes a job's workspace. cybrid gives the host
/// the repositories of `host::workspace`. A test gives its own. The errors of
/// `make` and `remove` are for the host's log alone: the host gives no client
/// one of them. A job whose workspace the host cannot make has no
/// `WorkspaceReady` entry, so it ends each of its tasks as a host fault.
pub trait Workspaces: Send + Sync {
  /// Says if the host can make a workspace for `ws`. Admission calls it at
  /// each submit.
  fn check(&self, ws: &Workspace) -> Result<(), Refusal>;

  /// What the pin makes of the devbin at `ws`, by the digests of the
  /// manifests that the policy accepts ([`devbin::pin`]). A submit calls it,
  /// after [`Workspaces::check`], for a project that can take the seal lens.
  fn pin(&self, ws: &Workspace, accepted: &BTreeSet<Sha256>) -> Result<Pin, Refusal>;

  /// Makes the workspace for `ws` at `at`, which does not exist.
  fn make(&self, ws: &Workspace, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>>;

  /// Removes the workspace at `at`. Nothing at `at` is no error. An empty
  /// directory at `at` is removed too, so a make that stopped half-way does
  /// not stop the next one.
  fn remove(&self, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>>;
}

/// cybrid's workspaces: the git workspaces of [`workspace`], made from the
/// host's repositories. At a submit, a project that has no repository here
/// gets `repo_unknown`, and a revision that its repository does not hold
/// as a commit gets `rev_missing`. Each other failure of the check is the
/// host's own.
impl Workspaces for Repos {
  fn check(&self, ws: &Workspace) -> Result<(), Refusal> {
    workspace::check(self, ws).map_err(|error| match error {
      WorkspaceError::RepoUnknown { repo } => Refusal::RepoUnknown { repo },
      WorkspaceError::RevMissing { repo, rev } => Refusal::RevMissing { repo, rev },
      other => Refusal::internal(other),
    })
  }

  fn pin(&self, ws: &Workspace, accepted: &BTreeSet<Sha256>) -> Result<Pin, Refusal> {
    let repo = self.path(&ws.repo).map_err(Refusal::internal)?;
    devbin::pin(repo, &ws.rev, accepted).map_err(Refusal::internal)
  }

  fn make(&self, ws: &Workspace, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    Ok(workspace::make(self, ws, at)?)
  }

  fn remove(&self, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    Ok(workspace::remove(at)?)
  }
}

/// What a host needs to open.
pub struct Config {
  /// cybrid's state directory.
  pub state: StateDir,
  /// The host's policy.
  pub policy: Policy,
  /// How the host starts each job's cymgr.
  pub launcher: Box<dyn Launcher>,
  /// How the host makes each job's workspace.
  pub workspaces: Box<dyn Workspaces>,
}

/// Why the host cannot open, or cannot take a job on to its end.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
  /// The policy breaks a rule.
  #[error(transparent)]
  Policy(#[from] PolicyError),
  /// A job's directory cannot be read or written.
  #[error(transparent)]
  Registry(#[from] RegistryError),
  /// A job's comlog cannot be read or written.
  #[error(transparent)]
  Comlog(#[from] ComlogError),
  /// A job's cancel file cannot be read.
  #[error(transparent)]
  Cancel(#[from] CancelError),
  /// cymgr cannot start.
  #[error(transparent)]
  Launch(#[from] LaunchError),
  /// The host cannot see, or wait for, the job's cymgr.
  #[error("cannot see if a cymgr runs the job in {dir}: {source}")]
  Cymgr {
    /// The job's directory.
    dir: PathBuf,
    /// The error of the call.
    #[source]
    source: io::Error,
  },
  /// A job's record cannot give its plan or its acceptance.
  #[error(transparent)]
  Record(#[from] RecordError),
  /// A job that has begun has no `Admitted` entry, so the host has no lane
  /// for it.
  #[error("job {job} has begun, and its comlog has no Admitted entry")]
  NotAdmitted {
    /// The job.
    job: JobId,
  },
  /// The host cannot take the digest of a job's work.
  #[error("cannot take the digest of the work of job {job}: {source}")]
  Digest {
    /// The job.
    job: JobId,
    /// Why.
    #[source]
    source: EncodeError,
  },
  /// A job that the book holds has no record.
  #[error("job {job} has no record in its directory")]
  NoRecord {
    /// The job.
    job: JobId,
  },
  /// The job machine refused a job that the host ends itself.
  #[error("the job machine cannot end job {job}: {source}")]
  Machine {
    /// The job.
    job: JobId,
    /// Why.
    #[source]
    source: MachineError,
  },
}

/// The host's coordinator, the one way to its jobs.
///
/// When a `Host` is dropped, its threads stop acting on their jobs, as a
/// cybrid that stops does. Each cymgr runs on, and a host that opens later
/// on the same state directory finds each job again.
pub struct Host {
  shared: Arc<Shared>,
}

struct Shared {
  state: StateDir,
  policy: Policy,
  launcher: Box<dyn Launcher>,
  workspaces: Box<dyn Workspaces>,
  usage: Usage,
  book: Mutex<Book>,
  changed: Condvar,
  stopped: AtomicBool,
}

impl Host {
  /// Opens the host on its state directory, and resumes each job that it
  /// finds there, as [`restart::resume`] says.
  pub fn open(config: Config) -> Result<Self, HostError> {
    config.policy.check()?;
    let shared = Arc::new(Shared {
      state: config.state,
      policy: config.policy,
      launcher: config.launcher,
      workspaces: config.workspaces,
      usage: Usage::this(),
      book: Mutex::new(Book::default()),
      changed: Condvar::new(),
      stopped: AtomicBool::new(false),
    });
    let mut drive = Vec::new();
    for id in shared.state.ids()? {
      let Some(record) = shared.state.read(&id)? else {
        continue;
      };
      if let Some(from) = shared.resume(&record)? {
        drive.push((id, from));
      }
    }
    for (id, from) in drive {
      Shared::spawn(&shared, id, from);
    }
    Shared::admit(&shared)?;
    Ok(Self { shared })
  }

  /// Admits the caller at `hello`, as the policy says ([`Policy::admit`]),
  /// and gives the caller that the host serves.
  pub fn admit(&self, caller: &Caller) -> Result<Caller, Refusal> {
    self.shared.policy.admit(caller)
  }

  /// The policy in effect for the caller, on the host of that name, as the
  /// policy says ([`Policy::config`]).
  pub fn config(
    &self,
    caller: &Caller,
    host: &HostName,
  ) -> Result<crate::model::config::Config, Refusal> {
    self.shared.policy.config(caller, host)
  }

  /// Takes a submit from the caller, and gives the job that runs its work.
  /// The host first finds if the work's revision takes the seal lens. Then
  /// the policy decides ([`Policy::decide`]): where the work runs, and the
  /// lens of each step. The host keeps the work with each run's lens
  /// filled, so cymgr reads each task through the lens that the answer
  /// names, and the work's digest is that of the filled work.
  pub fn submit(&self, caller: &Caller, submit: Submit) -> Result<Submitted, Refusal> {
    let shared = &self.shared;
    let caller = &self.admit(caller)?;
    let Submit { request, work } = submit;
    let sealed = self.sealed(caller, &work)?;
    let placed = shared.policy.decide(caller, &work, sealed)?;
    let work = placed.fill(work);
    shared.workspaces.check(&work.workspace)?;
    let exit_only_tasks = work
      .exit_only_tasks()
      .map_err(|why| Refusal::WorkRefused { why })?;
    // A work that waits for the human's grant parks: no lane and no task.
    let answer = |job| Submitted {
      job,
      lenses: placed.lenses.clone(),
      exit_only_tasks,
      parked: placed.waits,
    };
    let project = placed.project;
    let digest = WorkDigest::of(&work).map_err(Refusal::internal)?;
    let who = caller.comlog_name().map_err(Refusal::internal)?;
    if placed.waits {
      // The approver signs only a work that the list showed, so a work that
      // the list cannot show is refused now.
      let longest = JobId::parse(&"j".repeat(JobId::MAX)).map_err(Refusal::internal)?;
      let lane = placed.lane.clone();
      let row = row_of(
        project,
        lane,
        &work,
        &project.surface,
        longest,
        caller.identity().cloned(),
        digest,
      )
      .map_err(|why| Refusal::WorkRefused { why })?
      .ok_or_else(|| Refusal::internal("the policy placed the work, but lacks a verb of it"))?;
      if !view::listable(row).map_err(Refusal::internal)? {
        return Err(Refusal::WorkRefused {
          why: WorkError::TooLargeToShow,
        });
      }
    }

    let mut book = shared.book();
    match book.seen(caller, &request, &digest) {
      Seen::Again(job) => return Ok(answer(job)),
      Seen::Conflict(job) => return Err(Refusal::RequestConflict { request, job }),
      Seen::New => {}
    }
    let (job, dir) = shared
      .state
      .claim(wall_clock())
      .map_err(Refusal::internal)?;
    let spec = JobSpec {
      job: job.clone(),
      workspace: dir.workspace(),
      rules: shared.policy.rules.for_work(&work),
      launcher: shared.policy.launcher.clone(),
      surface: project.surface.clone(),
      env: project.env.clone(),
      secrets: job_secrets(&shared.policy, project, &work, shared.state.secrets()),
      soe: shared.policy.soe.clone(),
      work,
    };
    write_spec(&dir, &spec).map_err(Refusal::internal)?;
    append(
      &dir,
      EventKind::Accepted {
        request: request.clone(),
        identity: who,
        work: digest,
        parked: placed.waits,
      },
    )
    .map_err(Refusal::internal)?;
    book.accept(caller.clone(), request, digest, job.clone());
    if placed.waits {
      book.park(&job);
    } else {
      book.queue(&job, placed.lane.clone());
    }
    drop(book);
    Shared::admit(shared).map_err(Refusal::internal)?;
    Ok(answer(job))
  }

  /// True when the work's revision takes the seal lens: its project can
  /// ([`Policy::can_seal`]), and the revision's devbin passes the pin. A
  /// revision whose devbin differs from an accepted manifest gets
  /// `manifest_mismatch`. The policy places the work first, so a caller
  /// learns nothing of a project that it cannot use.
  fn sealed(&self, caller: &Caller, work: &Work) -> Result<bool, Refusal> {
    let shared = &self.shared;
    let (project, _) = shared.policy.place(caller, work)?;
    if !shared.policy.can_seal(project) {
      return Ok(false);
    }
    shared.workspaces.check(&work.workspace)?;
    match shared
      .workspaces
      .pin(&work.workspace, &shared.policy.devbin_manifests)?
    {
      Pin::Seal => Ok(true),
      Pin::Policy => Ok(false),
      Pin::Mismatch { file, files } => Err(Refusal::ManifestMismatch { file, files }),
    }
  }

  /// Each parked job, as `approvals.list` shows it, for the policy's
  /// approver alone: each other caller gets `not_approver`, by the one check
  /// of the approver, [`Policy::approver_for`], which a grant makes too.
  pub(crate) fn approvals(&self, caller: &Caller) -> Result<Vec<ParkedJob>, Refusal> {
    self
      .shared
      .policy
      .approver_for(caller)
      .ok_or(Refusal::NotApprover {})?;
    self.parked_jobs().map_err(Refusal::internal)
  }

  /// Each parked job, as the approver's `approvals.list` shows it, in the
  /// order in which it parked. A job that no grant can run as the list would
  /// show it, as [`parked_row`] says, is not listed, and cybrid's log names
  /// it.
  fn parked_jobs(&self) -> Result<Vec<ParkedJob>, HostError> {
    let shared = &self.shared;
    let ids = shared.book().parked();
    let mut jobs = Vec::with_capacity(ids.len());
    for id in ids {
      let record = shared.read(&id)?;
      match parked_row(&shared.policy, &record)? {
        Ok(job) => jobs.push(job),
        Err(why) => eprintln!("cybrid: {}", no_row(&id, why)),
      }
    }
    Ok(jobs)
  }

  /// `approvals.grant`: lets a parked job run. The caller must be the
  /// policy's approver, and the host checks, in this order: that it has the
  /// job (`job_unknown`), that the job is parked (`not_parked`), that the
  /// grant names the digest of the job's work (`digest_mismatch`), and that
  /// the approver's key signed the [`grant_text`] of the grant with `name`,
  /// the host's name in its policy (`signature_refused`). The grant is in
  /// the job's comlog before the job takes its place in its lane, so a
  /// restart keeps it, and no job runs without it.
  pub(crate) fn grant(
    &self,
    caller: &Caller,
    asked: ApprovalGrant,
    name: &HostName,
  ) -> Result<JobNow, Refusal> {
    let shared = &self.shared;
    let ApprovalGrant {
      job,
      digest,
      signature,
    } = asked;
    let approver = shared
      .policy
      .approver_for(caller)
      .ok_or(Refusal::NotApprover {})?;
    parked_now(&shared.book(), &job)?;
    let record = shared.read(&job).map_err(Refusal::internal)?;
    let row = parked_row(&shared.policy, &record)
      .map_err(Refusal::internal)?
      .map_err(|why| Refusal::internal(no_row(&job, why)))?;
    if row.digest != digest {
      return Err(Refusal::DigestMismatch { job });
    }
    let dir = shared.state.job(&job);
    let text = grant_text(name, &job, &digest);
    let checked =
      approval::check(approver, &text, &signature, dir.root()).map_err(Refusal::internal)?;
    if let Checked::Bad(why) = checked {
      eprintln!("cybrid: job {job}: the grant's signature does not verify: {why}");
      return Err(Refusal::SignatureRefused { job });
    }
    let by = caller.comlog_name().map_err(Refusal::internal)?;
    // A cancel or another grant can have come while ssh-keygen ran, so the
    // book is asked again, and held until the grant is on disk.
    let mut book = shared.book();
    parked_now(&book, &job)?;
    append(&dir, EventKind::Granted { by }).map_err(Refusal::internal)?;
    book.queue(&job, row.lane);
    drop(book);
    Shared::admit(shared).map_err(Refusal::internal)?;
    let state = shared
      .book()
      .stands(&job)
      .ok_or_else(|| Refusal::JobUnknown { job: job.clone() })?;
    Ok(JobNow { job, state })
  }

  /// Waits until the jobs end as `wait` says, or until its bound passes.
  pub fn wait(&self, caller: &Caller, wait: &Wait) -> Result<Waited, Refusal> {
    let shared = &self.shared;
    let deadline = Instant::now() + Duration::from_secs(wait.bound.0);
    let mut book = shared.book();
    loop {
      let mut jobs = Vec::new();
      for job in &wait.jobs {
        let state = book
          .state(caller, job)
          .ok_or_else(|| Refusal::JobUnknown { job: job.clone() })?;
        jobs.push(JobNow {
          job: job.clone(),
          state,
        });
      }
      let ended = jobs
        .iter()
        .filter(|now| now.state == JobState::Ended)
        .count();
      let held = match wait.until {
        Until::Any => ended > 0,
        Until::All => ended == jobs.len(),
      };
      if held {
        return Ok(Waited {
          jobs,
          bound_passed: false,
        });
      }
      // The host stops: the wait ends now, and each job goes on.
      if shared.stopped() {
        return Err(Refusal::HostStopping {});
      }
      let now = Instant::now();
      if now >= deadline {
        return Ok(Waited {
          jobs,
          bound_passed: true,
        });
      }
      book = shared
        .changed
        .wait_timeout(book, deadline - now)
        .unwrap_or_else(PoisonError::into_inner)
        .0;
    }
  }

  /// Stops the host, at a graceful stop of cybrid serve. Its threads stop
  /// acting on their jobs, as when its owner drops it, and each wait in
  /// progress ends with `host_stopping`. Each job goes on, and the next
  /// cybrid on the state directory finds it. The flag is set under the
  /// book's lock, so no wait can miss it between its look and its sleep.
  pub fn stop(&self) {
    let book = self.shared.book();
    self.shared.stopped.store(true, Ordering::SeqCst);
    drop(book);
    self.shared.changed.notify_all();
  }

  /// Where the job stands, if the caller can see it.
  pub fn state(&self, caller: &Caller, job: &JobId) -> Result<JobState, Refusal> {
    self
      .shared
      .book()
      .state(caller, job)
      .ok_or_else(|| Refusal::JobUnknown { job: job.clone() })
  }

  /// Where the job stands, and its record in its directory, if the caller
  /// can see the job. The two agree: the host reads where the job stands
  /// first, and a record that holds the job's end gives `Ended`. The book
  /// ends a job after its comlog holds its end, or after the host failed to
  /// write that end, which its log says. So a job that the book gives as
  /// ended with no end in its record is a failure of the host, and the call
  /// gets `internal`, never a result with no verdict.
  pub fn job(&self, caller: &Caller, job: &JobId) -> Result<(JobState, Record), Refusal> {
    let state = self.state(caller, job)?;
    let record = self.shared.read(job).map_err(Refusal::internal)?;
    if comlog::verdict(&record.entries).is_some() {
      return Ok((JobState::Ended, record));
    }
    if state == JobState::Ended {
      return Err(Refusal::internal(format_args!(
        "job {job} has ended, and its comlog has no end"
      )));
    }
    Ok((state, record))
  }

  /// The answer of `jobs` for the caller: what the host and cybrid use, and
  /// each job that the caller can see, by the reach of `status`
  /// ([`Book::jobs_of`]), with what it and its tasks use, cut to the budget.
  /// The live jobs come first, in the order of their ids, then at most
  /// `asked.ended` of the newest ended jobs. Each value is read now, and a
  /// CPU value only when `asked.cpu` is true.
  pub fn jobs(&self, caller: &Caller, asked: &JobsOf) -> Result<Jobs, Refusal> {
    let (live, ended): (Vec<_>, Vec<_>) = self
      .shared
      .book()
      .jobs_of(caller)
      .into_iter()
      .partition(|(_, state)| state.is_live());
    let newest = usize::try_from(asked.ended).unwrap_or(usize::MAX);
    let usage = &self.shared.usage;
    let host = usage.host(asked.cpu);
    let cybrid = usage.process(process::id(), asked.cpu);
    let mut rows = Vec::new();
    for (job, _) in live.into_iter().chain(ended.into_iter().rev().take(newest)) {
      let (state, record) = self.job(caller, &job)?;
      rows.push(self.shared.job_row(&record, state, asked.cpu)?);
    }
    view::jobs(wall_clock(), host, cybrid, rows, asked.budget).map_err(Refusal::internal)
  }

  /// The path of one stream of a task's log. The caller checks first that
  /// it can see the job, as [`Host::job`] does.
  fn log(&self, job: &JobId, task: TaskPath, stream: Stream) -> PathBuf {
    self.shared.state.job(job).task(task).log(stream)
  }

  /// The path of the host's copy of the `.errors` file of a task's gate. The
  /// caller checks first that it can see the job, as [`Host::job`] does.
  fn errors_file(&self, job: &JobId, task: TaskPath, gate: usize) -> PathBuf {
    self.shared.state.job(job).task(task).errors_file(gate)
  }

  /// The SOE version that the host's policy declares, or none.
  pub fn soe(&self) -> Option<Rev> {
    self.shared.policy.soe.clone()
  }

  /// The host's state directory.
  pub fn state_dir(&self) -> &Path {
    self.shared.state.root()
  }

  /// Asks to cancel the job, and returns when the cancel is on disk, with
  /// where the job stands then. A job that has ended does not change. A
  /// queued job leaves its queue, and each of its tasks ends as not run. A
  /// job whose cymgr has not started ends before its cymgr starts. A running
  /// job's cymgr reads the job's cancel file, and stops the job. So a wait
  /// then gives the job's end.
  pub fn cancel(&self, caller: &Caller, job: &JobId) -> Result<JobState, Refusal> {
    let shared = &self.shared;
    if self.state(caller, job)? == JobState::Ended {
      return Ok(JobState::Ended);
    }
    let by = caller.comlog_name().map_err(Refusal::internal)?;
    let dir = shared.state.job(job);
    dir
      .write_cancel(&CancelAsk { by: by.clone() })
      .map_err(Refusal::internal)?;
    let asked = shared.book().cancel(caller, job, by.clone());
    match asked {
      None => Err(Refusal::JobUnknown { job: job.clone() }),
      Some(Asked::Ended) => Ok(JobState::Ended),
      Some(Asked::Held(state)) => Ok(state),
      Some(Asked::Dequeued) => {
        let record = shared.read(job).map_err(Refusal::internal)?;
        shared
          .end_here(&dir, &record, Some(by))
          .map_err(Refusal::internal)?;
        shared.ended(job);
        Ok(JobState::Ended)
      }
    }
  }

  /// Each lane of the policy: how many jobs it runs at one time, the most
  /// memory of each job, and how many jobs it holds now.
  pub fn lanes(&self) -> Vec<Lane> {
    let in_use = self.shared.book().in_use();
    self
      .shared
      .policy
      .lanes
      .iter()
      .map(|(lane, limits)| Lane {
        lane: lane.clone(),
        capacity: limits.jobs_at_once,
        memory_max_bytes: limits.memory_max_bytes,
        in_use: in_use
          .get(lane)
          .map_or(0, |&held| u32::try_from(held).unwrap_or(u32::MAX)),
      })
      .collect()
  }
}

impl Drop for Host {
  fn drop(&mut self) {
    self.shared.stopped.store(true, Ordering::SeqCst);
  }
}

impl Shared {
  fn book(&self) -> MutexGuard<'_, Book> {
    self.book.lock().unwrap_or_else(PoisonError::into_inner)
  }

  fn stopped(&self) -> bool {
    self.stopped.load(Ordering::SeqCst)
  }

  /// The record of a job that the book holds.
  fn read(&self, job: &JobId) -> Result<Record, HostError> {
    self
      .state
      .read(job)?
      .ok_or_else(|| HostError::NoRecord { job: job.clone() })
  }

  /// The job has ended: it leaves the book's lanes, and each wait sees it.
  fn ended(&self, job: &JobId) {
    self.book().end(job);
    self.changed.notify_all();
  }

  /// Puts a job that the host finds at its start in the book, and says
  /// what its thread does next, if it needs one.
  fn resume(&self, record: &Record) -> Result<Option<Resume>, HostError> {
    let id = &record.id;
    let dir = self.state.job(id);
    let took = record.accepted()?;
    let cancel = dir.read_cancel()?;
    let mut book = self.book();
    book.accept(
      Caller::of_comlog_name(took.identity),
      took.request,
      took.work,
      id.clone(),
    );
    let from = resume(&record.entries, self.cymgr_runs(&dir)?, cancel.is_some());
    match from {
      Resume::Ended { .. } => {
        self.tidy(record);
        book.end(id);
      }
      Resume::Lost => {
        self.end_here(&dir, record, None)?;
        self.tidy(record);
        book.end(id);
      }
      Resume::Cancel => {
        let by = cancel
          .map(|ask| ask.by)
          .or_else(|| asked_by(&record.entries));
        self.end_here(&dir, record, by)?;
        self.tidy(record);
        book.end(id);
      }
      Resume::Park => book.park(id),
      Resume::Queue => match self.policy.lane_of(&record.spec.work) {
        Some(lane) => book.queue(id, lane),
        None => eprintln!("cybrid: job {id} waits, because the policy has no lane for it"),
      },
      Resume::Prepare | Resume::Launch | Resume::Watch => {
        let lane = restart::lane(&record.entries)
          .ok_or_else(|| HostError::NotAdmitted { job: id.clone() })?;
        let state = if from == Resume::Prepare {
          JobState::Preparing
        } else {
          JobState::Running
        };
        book.hold(id, lane, state);
        return Ok(Some(from));
      }
    }
    Ok(None)
  }

  fn cymgr_runs(&self, dir: &JobDir) -> Result<bool, HostError> {
    runs(dir).map_err(|source| HostError::Cymgr {
      dir: dir.root().to_owned(),
      source,
    })
  }

  /// The row of `jobs` for the job of `record`, which stands at `state`.
  /// An ended job gives no use and no task. A live job gives each task, as
  /// `status` gives it. While a cymgr runs the job, the row also gives what
  /// the cymgr alone uses (`own`, by the pid file that cymgr writes), what
  /// each running task's process group uses, and what the whole job uses:
  /// its unit's cgroup when it has one, and otherwise the sum of `own` and
  /// each running task's group, from the same samples. The job's limit is
  /// its lane's.
  fn job_row(&self, record: &Record, state: JobState, cpu: bool) -> Result<JobRow, Refusal> {
    let took = record.accepted().map_err(Refusal::internal)?;
    let mut row = JobRow {
      job: record.id.clone(),
      state,
      identity: Caller::of_comlog_name(took.identity).identity().cloned(),
      request: took.request,
      repo: record.spec.work.workspace.repo.clone(),
      accepted: took.at,
      usage: None,
      own: None,
      tasks: Vec::new(),
    };
    if !state.is_live() {
      return Ok(row);
    }
    let dir = self.state.job(&record.id);
    let running = self.cymgr_runs(&dir).map_err(Refusal::internal)?;
    let plan = record.plan().map_err(Refusal::internal)?;
    for task in view::tasks(record).map_err(Refusal::internal)? {
      let verb = plan
        .iter()
        .find(|planned| planned.path == task.task)
        .map(|planned| planned.verb.clone())
        .ok_or_else(|| Refusal::internal(format_args!("task {} has no plan", task.task)))?;
      let usage = (running && task.state == TaskState::Running)
        .then(|| pid_in(&dir.task(task.task).pid()))
        .flatten()
        .map(|pgid| self.usage.group(pgid, cpu));
      row.tasks.push(JobTask {
        task: task.task,
        verb,
        state: task.state,
        end: task.end,
        took: task.took,
        usage,
      });
    }
    if !running {
      return Ok(row);
    }
    let cymgr = pid_in(&dir.pid());
    row.own = cymgr.map(|pid| self.usage.process(pid, cpu));
    let unit = cymgr.and_then(|pid| self.usage.unit(&record.id, pid, cpu));
    let mut whole = unit.unwrap_or_else(|| {
      let tasks = row.tasks.iter().filter_map(|task| task.usage.as_ref());
      job_sum(&row.own.iter().chain(tasks).collect::<Vec<_>>())
    });
    whole.limit_bytes = memory_max(&self.policy, &record.entries);
    row.usage = Some(whole);
    Ok(row)
  }

  /// Takes each job that has room in its lane, records its lane, and starts
  /// its thread.
  fn admit(shared: &Arc<Self>) -> Result<(), HostError> {
    if shared.stopped() {
      return Ok(());
    }
    let taken = shared.book().admit(&shared.policy.jobs_at_once());
    for (job, lane) in taken {
      append(&shared.state.job(&job), EventKind::Admitted { lane })?;
      Shared::spawn(shared, job, Resume::Prepare);
    }
    Ok(())
  }

  fn spawn(shared: &Arc<Self>, job: JobId, from: Resume) {
    let shared = Arc::clone(shared);
    thread::spawn(move || shared.drive(&job, from));
  }

  /// Takes the job from `from` to its end, then frees its place in its
  /// lane, and admits the next job.
  fn drive(self: &Arc<Self>, job: &JobId, from: Resume) {
    let ended = self.to_end(job, from).and_then(|()| self.settle(job));
    if let Err(error) = ended {
      eprintln!("cybrid: job {job}: {error}");
      if let Err(error) = self.settle(job) {
        eprintln!("cybrid: job {job} has no end: {error}");
      }
    }
    if self.stopped() {
      return;
    }
    match self.read(job) {
      Ok(record) => self.tidy(&record),
      Err(error) => eprintln!("cybrid: job {job}: cannot remove its workspace: {error}"),
    }
    self.ended(job);
    if let Err(error) = Shared::admit(self) {
      eprintln!("cybrid: cannot admit the next job: {error}");
    }
  }

  /// Removes the workspace of a job that has ended. A workspace that the
  /// host cannot remove stays, and the host's log says why.
  fn tidy(&self, record: &Record) {
    if let Err(error) = self.workspaces.remove(&record.spec.workspace) {
      eprintln!(
        "cybrid: job {}: cannot remove its workspace: {error}",
        record.id
      );
    }
  }

  /// Takes the job from `from` until no cymgr runs it. A job whose cymgr an
  /// earlier host started is watched through the launcher, so its end at
  /// the limit of memory is read as after a start (Ic9bb1eb).
  fn to_end(&self, job: &JobId, from: Resume) -> Result<(), HostError> {
    let dir = self.state.job(job);
    if from == Resume::Prepare {
      self.prepare(job, &dir)?;
    }
    if self.stopped() {
      return Ok(());
    }
    let started = if from == Resume::Watch {
      self.launcher.watch(job, &dir)
    } else {
      let launch = self.book().launch(job);
      let record = self.read(job)?;
      if let Launch::Cancelled(by) = launch {
        return self.end_here(&dir, &record, Some(by));
      }
      let memory_max = memory_max(&self.policy, &record.entries);
      self.launcher.start(job, &dir, memory_max)?
    };
    let ended = started.wait().map_err(|source| HostError::Cymgr {
      dir: dir.root().to_owned(),
      source,
    })?;
    if ended == UnitEnd::MemoryLimit {
      let record = self.read(job)?;
      let (mut log, _) = Comlog::open(&dir.comlog())?;
      for kind in limit_ends(&record.entries, wall_clock()) {
        log.append(wall_clock(), kind)?;
      }
    }
    Ok(())
  }

  /// Ends the job if its comlog has no end and no cymgr runs it.
  fn settle(&self, job: &JobId) -> Result<(), HostError> {
    let dir = self.state.job(job);
    if self.stopped() || self.cymgr_runs(&dir)? {
      return Ok(());
    }
    let record = self.read(job)?;
    if comlog::verdict(&record.entries).is_none() {
      self.end_here(&dir, &record, None)?;
    }
    Ok(())
  }

  /// Makes the job's workspace, and writes `WorkspaceReady` only after a
  /// good make. A workspace that the host cannot make is no error here: its
  /// comlog has no `WorkspaceReady` entry, so its cymgr ends each task as a
  /// host fault, and the host's log says why. A host that stopped while the
  /// workspace was made writes nothing more.
  fn prepare(&self, job: &JobId, dir: &JobDir) -> Result<(), HostError> {
    let record = self.read(job)?;
    let spec = &record.spec;
    let made = self
      .workspaces
      .remove(&spec.workspace)
      .and_then(|()| self.workspaces.make(&spec.work.workspace, &spec.workspace));
    if self.stopped() {
      return Ok(());
    }
    match made {
      Ok(()) => append(
        dir,
        EventKind::WorkspaceReady {
          rev: spec.work.workspace.rev.clone(),
        },
      ),
      Err(error) => {
        eprintln!("cybrid: job {job}: cannot make its workspace: {error}");
        Ok(())
      }
    }
  }

  /// Ends a job that no cymgr runs: one whose cymgr is gone with no end, or
  /// one that `cancel` names who asked to stop before its cymgr began it.
  /// A cancel ends the job by the job machine, as cymgr does
  /// ([`cancelled_records`]). With no cancel, the fold of the task ends
  /// gives the job's verdict, and a planned task with no end is lost.
  fn end_here(
    &self,
    dir: &JobDir,
    record: &Record,
    cancel: Option<IdentityName>,
  ) -> Result<(), HostError> {
    let (mut log, _) = Comlog::open(&dir.comlog())?;
    if let Some(by) = cancel {
      let records = cancelled_records(&record.spec, &record.entries, by).map_err(|source| {
        HostError::Machine {
          job: record.id.clone(),
          source,
        }
      })?;
      for kind in records {
        log.append(wall_clock(), kind)?;
      }
      return Ok(());
    }
    let plan = record.plan()?;
    let ends = comlog::ends(&record.entries);
    if let Some(line) = lost_line(&record.id, &plan, &ends) {
      eprintln!("{line}");
    }
    let verdict = fold(&plan, &ends).verdict;
    log.append(wall_clock(), EventKind::JobEnded { verdict })?;
    Ok(())
  }
}

/// The records that end a job that `by` asked to stop before its cymgr
/// began it, from the job machine, as cymgr's coordinator takes them when
/// it finds the cancel file at its start: the ask, each task's end as not
/// run, and the job's end with its verdict. So the job machine is the one
/// rule of such an end. An ask that the comlog holds already is left out,
/// so that the comlog keeps one. Before its job begins, a cancel gives the
/// machine no task to start, stop, or kill (the machine's test of a cancel
/// before the job begins), so the records and the machine's finish are all
/// that it gives.
fn cancelled_records(
  spec: &JobSpec,
  entries: &[Entry],
  by: IdentityName,
) -> Result<Vec<EventKind>, MachineError> {
  let asked = asked_by(entries).is_some();
  let mut machine = Machine::new(&spec.work, spec.rules)?;
  let records = machine
    .on(Input::Cancel { by }, Millis(0))?
    .into_iter()
    .filter_map(|action| match action {
      Action::Record(EventKind::CancelAsked { .. }) if asked => None,
      Action::Record(kind) => Some(kind),
      Action::Spawn { .. } | Action::Term { .. } | Action::Kill { .. } | Action::Finish(_) => None,
    })
    .collect();
  Ok(records)
}

/// The limit of memory of the job's lane, by the lane that the job's comlog
/// `entries` say it was admitted to ([`restart::lane`]), or `None` for no
/// limit.
fn memory_max(policy: &Policy, entries: &[Entry]) -> Option<u64> {
  restart::lane(entries)
    .and_then(|lane| policy.lanes.get(&lane))
    .and_then(|limits| limits.memory_max_bytes)
}

/// The ends that the host writes when the job's unit ended at its limit of
/// memory, at `now`, from the job's comlog `entries`: each task that
/// started and has no end ends at the limit, with the time since its start.
/// The job's other tasks with no end stay with none, so the fold reads them
/// as lost.
fn limit_ends(entries: &[Entry], now: Timestamp) -> Vec<EventKind> {
  let ends = comlog::ends(entries);
  entries
    .iter()
    .filter_map(|entry| match &entry.kind {
      EventKind::TaskStarted { task } if !ends.contains_key(task) => Some(EventKind::TaskEnded {
        task: *task,
        end: TaskEnd::MemoryLimit,
        took: Millis(u64::try_from(now.unix_ms.saturating_sub(entry.at.unix_ms)).unwrap_or(0)),
        counts: None,
        seal: None,
      }),
      _ => None,
    })
    .collect()
}

/// The line for cybrid's log when the host ends a job that no cymgr runs,
/// and some of its planned tasks are lost by the fold's own rule
/// ([`outcome_once_ended`]). Nothing when each task has its end, eg after a
/// cancel. A launcher can see a clean exit when a stop ends the job's unit:
/// systemd counts the stop of a unit as a clean exit. So this line is the
/// one that cybrid's log has of the loss (vc's todo 39).
fn lost_line(
  job: &JobId,
  plan: &[PlannedTask<'_>],
  ends: &BTreeMap<TaskPath, Outcome>,
) -> Option<String> {
  let lost: Vec<String> = plan
    .iter()
    .filter(|task| outcome_once_ended(ends.get(&task.path)).end == TaskEnd::Lost)
    .map(|task| task.path.to_string())
    .collect();
  (!lost.is_empty()).then(|| {
    format!(
      "cybrid: job {job} has no cymgr and no end, so the host ends it, with {} task(s) lost: {}",
      lost.len(),
      lost.join(", ")
    )
  })
}

/// The line that says why the parked job `job` has no row ([`parked_row`]),
/// in the one form that cybrid's log and a refused grant both give.
fn no_row(job: &JobId, why: &str) -> String {
  format!("job {job} waits for a grant, but {why}")
}

/// A parked job's row from its record, or why `approvals.list` shows none:
/// its work on disk is not the work that the host accepted, or the policy no
/// longer has its project, its lane, or a verb of it. A grant reads the same
/// row, so a job that the list does not show cannot be granted.
fn parked_row(
  policy: &Policy,
  record: &Record,
) -> Result<Result<ParkedJob, &'static str>, HostError> {
  let job = record.id.clone();
  let took = record.accepted()?;
  let work = &record.spec.work;
  let on_disk = WorkDigest::of(work).map_err(|source| HostError::Digest {
    job: job.clone(),
    source,
  })?;
  if on_disk != took.work {
    return Ok(Err(
      "its work on disk is not the work that the host accepted",
    ));
  }
  let (Some(project), Some(lane)) = (
    policy.projects.get(&work.workspace.repo),
    policy.lane_of(work),
  ) else {
    return Ok(Err("the policy no longer has its project or its lane"));
  };
  let row = row_of(
    project,
    lane,
    work,
    &record.spec.surface,
    job.clone(),
    Caller::of_comlog_name(took.identity).identity().cloned(),
    took.work,
  )
  .map_err(|source| RecordError::Plan { job, source })?;
  Ok(match row {
    Some(row) => Ok(ParkedJob {
      parked_at: took.at,
      ..row
    }),
    None => Err("the policy no longer has a verb of it"),
  })
}

/// The row that `approvals.list` shows of a job of the project, parked now:
/// who asked, the exact revision, the digest and the whole of its work, the
/// lane that it takes, the surface, and each command that a grant lets run.
/// `None` when the project does not have a verb of the work.
fn row_of(
  project: &Project,
  lane: LaneName,
  work: &Work,
  surface: &Program,
  job: JobId,
  identity: Option<IdentityName>,
  digest: WorkDigest,
) -> Result<Option<ParkedJob>, WorkError> {
  let tasks = work
    .plan()?
    .iter()
    .map(|task| Some(ParkedTask::of(task, project.verbs.get(task.verb)?.class)))
    .collect::<Option<Vec<_>>>();
  Ok(tasks.map(|tasks| ParkedJob {
    job,
    identity,
    repo: work.workspace.repo.clone(),
    rev: work.workspace.rev.clone(),
    digest,
    work: work.clone(),
    lane,
    parked_at: wall_clock(),
    surface: Surface {
      path: surface.path.clone(),
      args: surface.args.clone(),
    },
    tasks,
  }))
}

/// Refuses a grant of a job that the host does not have, or that is not
/// parked.
fn parked_now(book: &Book, job: &JobId) -> Result<(), Refusal> {
  match book.stands(job) {
    None => Err(Refusal::JobUnknown { job: job.clone() }),
    Some(JobState::Parked) => Ok(()),
    Some(state) => Err(Refusal::NotParked {
      job: job.clone(),
      state,
    }),
  }
}

/// The secrets that the tasks of the work get: for each of its verbs that
/// names one, the secret that each variable of the policy carries, with the
/// directory of their files. `None` when no verb of the work names one.
fn job_secrets(
  policy: &Policy,
  project: &Project,
  work: &Work,
  dir: PathBuf,
) -> Option<JobSecrets> {
  let verbs: BTreeMap<VerbName, BTreeMap<String, SecretName>> = work
    .steps
    .iter()
    .filter_map(|step| {
      let verb = &step.does.run().verb;
      let spec = project.verbs.get(verb)?;
      let carried: BTreeMap<String, SecretName> = spec
        .secrets
        .iter()
        .filter_map(|name| Some((policy.secrets.get(name)?.env.clone(), name.clone())))
        .collect();
      (!carried.is_empty()).then(|| (verb.clone(), carried))
    })
    .collect();
  (!verbs.is_empty()).then_some(JobSecrets { dir, verbs })
}

/// Adds one entry at the end of the job's comlog.
fn append(dir: &JobDir, kind: EventKind) -> Result<(), HostError> {
  let (mut log, _) = Comlog::open(&dir.comlog())?;
  log.append(wall_clock(), kind)?;
  Ok(())
}

#[cfg(test)]
mod tests;
