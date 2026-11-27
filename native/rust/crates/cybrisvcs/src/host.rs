//! The host: cybrid's code. It keeps each job in a directory of its own,
//! starts each job's cymgr, and finds each job again when cybrid starts.
//!
//! A job's directory is its whole record, and cybrid keeps no other. So a
//! restart reads the same files that the job wrote:
//!
//! - `job.json`, cymgr's spec, which the host writes before the job's first
//!   event;
//! - `comlog.jsonl`, the comlog. The host writes `Accepted`, `Admitted`, and
//!   `WorkspaceReady`, and cymgr goes on from the last entry. The host
//!   writes the end of a job only when no cymgr runs it;
//! - `workspace/`, the job's workspace at its commit;
//! - `lock`, which cymgr holds while it runs, so a host can see if a cymgr
//!   still runs the job;
//! - `cymgr.log`, cymgr's own output;
//! - `tasks/`, each task's logs and exit status.
//!
//! - [`registry`]: the job directories, and a new job's id.
//! - [`admission`]: the book of requests, jobs, and lanes.
//! - [`launch`]: how cymgr starts, and how the host sees that it has gone.
//! - [`restart`]: what a restart does with each job that it finds.
//! - [`workspace`]: checks, makes, and removes the workspace of a job: a git
//!   repository of its own, at the job's revision, made from the host's
//!   repository of the project.
//!
//! [`Host`] is the coordinator. It takes each submit, admits each job to
//! its lane, makes the job's workspace, starts its cymgr, and waits for it
//! in a thread of the job's own.

pub mod admission;
pub mod launch;
pub mod registry;
pub mod restart;
pub mod workspace;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::host::admission::{Book, LOCAL, Seen, caller_of, name_of};
use crate::host::launch::{LaunchError, Launcher, runs, wait_gone};
use crate::host::registry::{Record, RegistryError, StateDir, write_spec};
use crate::host::restart::{Resume, accepted, resume};
use crate::job::comlog::{self, Comlog, ComlogError};
use crate::job::files::{JobDir, JobSpec, Program};
use crate::job::machine::Rules;
use crate::job::run::wall_clock;
use crate::model::calls::{Caller, JobNow, Submit, Submitted, Until, Wait, Waited};
use crate::model::event::{EventKind, Millis, WorkDigest};
use crate::model::grant::{Widening, Widenings};
use crate::model::ids::{IdentityName, JobId, LaneName, RepoName, Sha256};
use crate::model::refusal::Refusal;
use crate::model::state::{JobState, NotRun, TaskEnd};
use crate::model::verdict::{Outcome, fold};
use crate::model::work::{Work, WorkError, Workspace};
use crate::wire::line::canonical;

/// What the host's policy says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
  /// The agents' identities that the host takes. The host's own user is not
  /// one of them: it needs no entry.
  pub identities: BTreeSet<IdentityName>,
  /// Each project that the host serves.
  pub projects: BTreeMap<RepoName, Project>,
  /// Each lane, and how many jobs it runs at one time.
  pub lanes: BTreeMap<LaneName, u32>,
  /// The program that starts each task: cywkr.
  pub launcher: Program,
  /// What the host gives each job.
  pub rules: Rules,
}

/// What the host's policy says of one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
  /// The lane of a job that names none.
  pub lane: LaneName,
  /// The program that runs a verb in the project's workspace, eg
  /// `bin/devbin`.
  pub surface: Program,
  /// The environment of each task.
  pub env: BTreeMap<String, String>,
}

/// A policy that the host cannot use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
  /// An identity has the name that stands for the host's own user.
  #[error("the policy has an identity named {LOCAL}, which stands for the host's own user")]
  LocalIdentity,
  /// A project's lane is not a lane of the policy.
  #[error("project {repo}'s lane {lane} is not a lane of the policy")]
  NoLane {
    /// The project.
    repo: RepoName,
    /// The lane.
    lane: LaneName,
  },
}

impl Policy {
  /// Checks the rules that the host needs of its policy.
  pub fn check(&self) -> Result<(), PolicyError> {
    if self
      .identities
      .iter()
      .any(|identity| identity.as_str() == LOCAL)
    {
      return Err(PolicyError::LocalIdentity);
    }
    for (repo, project) in &self.projects {
      if !self.lanes.contains_key(&project.lane) {
        return Err(PolicyError::NoLane {
          repo: repo.clone(),
          lane: project.lane.clone(),
        });
      }
    }
    Ok(())
  }

  /// The lane of a job: the one that its work names, or its project's.
  /// `None` if the work names none and the policy has no such project.
  pub fn lane_of(&self, work: &Work) -> Option<LaneName> {
    work.lane.clone().or_else(|| {
      self
        .projects
        .get(&work.workspace.repo)
        .map(|project| project.lane.clone())
    })
  }
}

/// How the host checks and makes a job's workspace. cybrid gives the host
/// the repositories of `host::workspace`. A test gives its own.
pub trait Workspaces: Send + Sync {
  /// Says if the host can make a workspace for `ws`. Admission calls it at
  /// each submit.
  fn check(&self, ws: &Workspace) -> Result<(), Refusal>;

  /// Makes the workspace for `ws` at `at`, which does not exist.
  fn make(&self, ws: &Workspace, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>>;

  /// Removes the workspace at `at`. Nothing at `at` is no error. An empty
  /// directory at `at` is removed too, so a make that stopped half-way does
  /// not stop the next one.
  fn remove(&self, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>>;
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
  /// A job's comlog does not start with its `Accepted` entry.
  #[error("the comlog of job {job} does not start with its Accepted entry")]
  NotAccepted {
    /// The job.
    job: JobId,
  },
  /// A job that has begun has no `Admitted` entry, so the host has no lane
  /// for it.
  #[error("job {job} has begun, and its comlog has no Admitted entry")]
  NotAdmitted {
    /// The job.
    job: JobId,
  },
  /// A job's work cannot be planned.
  #[error("the work of job {job} cannot be planned: {source}")]
  Plan {
    /// The job.
    job: JobId,
    /// Why.
    #[source]
    source: WorkError,
  },
  /// A job that the book holds has no record.
  #[error("job {job} has no record in its directory")]
  NoRecord {
    /// The job.
    job: JobId,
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

  /// Takes a submit from the caller, and gives the job that runs its work.
  pub fn submit(&self, caller: &Caller, submit: Submit) -> Result<Submitted, Refusal> {
    let shared = &self.shared;
    if let Caller::Agent(identity) = caller
      && !shared.policy.identities.contains(identity)
    {
      return Err(Refusal::IdentityUnknown {
        identity: identity.clone(),
      });
    }
    let Submit { request, work } = submit;
    work.plan().map_err(|why| Refusal::WorkRefused { why })?;
    let repo = &work.workspace.repo;
    let project = shared
      .policy
      .projects
      .get(repo)
      .ok_or_else(|| Refusal::RepoUnknown { repo: repo.clone() })?;
    let lane = work.lane.clone().unwrap_or_else(|| project.lane.clone());
    if !shared.policy.lanes.contains_key(&lane) {
      return Err(Refusal::NotAllowed {
        widenings: Widenings(vec![Widening::Lane(lane)]),
      });
    }
    shared.workspaces.check(&work.workspace)?;
    let digest = WorkDigest(Sha256::of(&canonical(&work).map_err(internal)?));
    let who = name_of(caller).map_err(internal)?;

    let mut book = shared.book();
    match book.seen(caller, &request, &digest) {
      Seen::Again(job) => return Ok(Submitted { job }),
      Seen::Conflict(job) => return Err(Refusal::RequestConflict { request, job }),
      Seen::New => {}
    }
    let (job, dir) = shared.state.claim(wall_clock()).map_err(internal)?;
    let spec = JobSpec {
      job: job.clone(),
      workspace: dir.root().join("workspace"),
      rules: shared.policy.rules,
      launcher: shared.policy.launcher.clone(),
      surface: project.surface.clone(),
      env: project.env.clone(),
      work,
    };
    write_spec(&dir, &spec).map_err(internal)?;
    append(
      &dir,
      EventKind::Accepted {
        request: request.clone(),
        identity: who,
        work: digest,
      },
    )
    .map_err(internal)?;
    book.accept(caller.clone(), request, digest, job.clone());
    book.queue(&job, lane);
    drop(book);
    Shared::admit(shared).map_err(internal)?;
    Ok(Submitted { job })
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
      let now = Instant::now();
      if held || now >= deadline {
        return Ok(Waited {
          jobs,
          bound_passed: !held,
        });
      }
      book = shared
        .changed
        .wait_timeout(book, deadline - now)
        .unwrap_or_else(PoisonError::into_inner)
        .0;
    }
  }

  /// The record of the job in its directory, if the caller can see the job.
  pub fn record(&self, caller: &Caller, job: &JobId) -> Result<Record, Refusal> {
    let shared = &self.shared;
    if shared.book().state(caller, job).is_none() {
      return Err(Refusal::JobUnknown { job: job.clone() });
    }
    shared
      .state
      .read(job)
      .map_err(internal)?
      .ok_or_else(|| internal(HostError::NoRecord { job: job.clone() }))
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

  /// Puts a job that the host finds at its start in the book, and says
  /// what its thread does next, if it needs one.
  fn resume(&self, record: &Record) -> Result<Option<Resume>, HostError> {
    let id = &record.id;
    let dir = self.state.job(id);
    let (request, who, work) =
      accepted(&record.entries).ok_or_else(|| HostError::NotAccepted { job: id.clone() })?;
    let mut book = self.book();
    book.accept(caller_of(who), request, work, id.clone());
    let from = resume(&record.entries, self.cymgr_runs(&dir)?);
    match from {
      Resume::Ended { .. } => book.end(id),
      Resume::Lost | Resume::Cancel => {
        self.end_here(&dir, record, from == Resume::Cancel)?;
        book.end(id);
      }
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

  /// Takes each job that has room in its lane, records its lane, and starts
  /// its thread.
  fn admit(shared: &Arc<Self>) -> Result<(), HostError> {
    if shared.stopped() {
      return Ok(());
    }
    let taken = shared.book().admit(&shared.policy.lanes);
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
    self.book().end(job);
    self.changed.notify_all();
    if let Err(error) = Shared::admit(self) {
      eprintln!("cybrid: cannot admit the next job: {error}");
    }
  }

  /// Takes the job from `from` until no cymgr runs it.
  fn to_end(&self, job: &JobId, from: Resume) -> Result<(), HostError> {
    let dir = self.state.job(job);
    if from == Resume::Prepare {
      self.prepare(job, &dir)?;
    }
    if self.stopped() {
      return Ok(());
    }
    if from == Resume::Watch {
      return wait_gone(&dir).map_err(|source| HostError::Cymgr {
        dir: dir.root().to_owned(),
        source,
      });
    }
    self.book().set(job, JobState::Running);
    self
      .launcher
      .start(&dir)?
      .wait()
      .map_err(|source| HostError::Cymgr {
        dir: dir.root().to_owned(),
        source,
      })
  }

  /// Ends the job if its comlog has no end and no cymgr runs it.
  fn settle(&self, job: &JobId) -> Result<(), HostError> {
    let dir = self.state.job(job);
    if self.stopped() || self.cymgr_runs(&dir)? {
      return Ok(());
    }
    let record = self
      .state
      .read(job)?
      .ok_or_else(|| HostError::NoRecord { job: job.clone() })?;
    if comlog::verdict(&record.entries).is_none() {
      self.end_here(&dir, &record, false)?;
    }
    Ok(())
  }

  /// Makes the job's workspace. A workspace that the host cannot make is
  /// no error here: its cymgr then ends each task as a host fault, and the
  /// host's log says why. A host that stopped while the workspace was made
  /// writes nothing more.
  fn prepare(&self, job: &JobId, dir: &JobDir) -> Result<(), HostError> {
    let record = self
      .state
      .read(job)?
      .ok_or_else(|| HostError::NoRecord { job: job.clone() })?;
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
  /// one that was asked to stop before its cymgr began it. For a cancel,
  /// each task with no end ends as not run first. Then the fold of the
  /// task ends gives the job's verdict, and a planned task with no end is
  /// lost.
  fn end_here(&self, dir: &JobDir, record: &Record, cancel: bool) -> Result<(), HostError> {
    let plan = record.spec.work.plan().map_err(|source| HostError::Plan {
      job: record.id.clone(),
      source,
    })?;
    let mut ends = comlog::ends(&record.entries);
    let (mut log, _) = Comlog::open(&dir.comlog())?;
    if cancel {
      for task in &plan {
        if ends.contains_key(&task.path) {
          continue;
        }
        let end = TaskEnd::NotRun {
          why: NotRun::JobCancelled,
        };
        log.append(
          wall_clock(),
          EventKind::TaskEnded {
            task: task.path,
            end: end.clone(),
            took: Millis(0),
            counts: None,
          },
        )?;
        ends.insert(task.path, Outcome { end, counts: None });
      }
    }
    let verdict = fold(&plan, &ends).verdict;
    log.append(wall_clock(), EventKind::JobEnded { verdict })?;
    Ok(())
  }
}

/// Adds one entry at the end of the job's comlog.
fn append(dir: &JobDir, kind: EventKind) -> Result<(), HostError> {
  let (mut log, _) = Comlog::open(&dir.comlog())?;
  log.append(wall_clock(), kind)?;
  Ok(())
}

/// A failure of the host that the call did not cause.
fn internal(error: impl std::fmt::Display) -> Refusal {
  Refusal::Internal {
    what: error.to_string(),
  }
}
