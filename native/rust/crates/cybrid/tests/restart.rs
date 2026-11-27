//! AT-d0b96f83.1: a restart of cybrid loses no job and no exit status.
//!
//! Each test runs its jobs through a host with cybrid's own launcher, so
//! each job's cymgr is this crate's binary, in a session of its own. The
//! test drops the host, as a cybrid that stops does, and opens a new host on
//! the same state directory. The new host finds each job where it stands,
//! and takes it to its end.
//!
//! Each test drops the host at the point that it tests, and no test waits
//! on a clock to get there. A job's first task reads a FIFO that the test
//! holds open, and a host's own work waits at a hold that the test lets go.
//!
//! The helpers give their errors back, and only a test unwraps them, as in
//! cywkr's suite.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::slice;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use cybrisvcs::host::launch::{LaunchError, Launcher, Session, Started, runs};
use cybrisvcs::host::registry::{RegistryError, StateDir};
use cybrisvcs::host::{Config, Host, Policy, Project, Workspaces};
use cybrisvcs::job::files::{JobDir, Program};
use cybrisvcs::job::machine::Rules;
use cybrisvcs::model::calls::{Caller, Submit, Until, Wait};
use cybrisvcs::model::event::{EventKind, Millis};
use cybrisvcs::model::ids::{
  IdError, JobId, LaneName, RepoName, RequestId, Rev, TaskPath, VerbName,
};
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::model::state::TaskEnd;
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::model::work::{Does, OnFail, Run, Seconds, Step, Work, Workspace};
use testkit::dir::TestDir;

const CYBRID: &str = env!("CARGO_BIN_EXE_cybrid");

/// How long a test waits for a job or a host before it fails.
const PATIENCE: Duration = Duration::from_secs(30);

/// How often a test looks again at a job's comlog.
const POLL: Duration = Duration::from_millis(20);

/// The one lane of the policy. It runs one job at a time.
const LANE: &str = "cargo";

/// The project of each job.
const REPO: &str = "devbin";

/// What a helper gives: its value, or the error that a test unwraps.
type Fallible<T> = Result<T, Box<dyn Error>>;

#[test]
fn a_job_whose_cymgr_runs_across_a_restart_is_watched_to_its_end() {
  let dir = TestDir::new("restart-watch");
  let state = StateDir::new(dir.path().join("state"));
  let gate = Gate::new(dir.path()).unwrap();
  let job = Job::held(&gate).unwrap();
  let first = open(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  until(&state, &id, |kind| {
    matches!(kind, EventKind::TaskStarted { .. })
  })
  .unwrap();

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();
  assert!(
    runs(&state.job(&id)).unwrap(),
    "no cymgr runs the job: {:?}",
    kinds(&state, &id).unwrap()
  );
  gate.open();

  ended(&second, slice::from_ref(&id)).unwrap();
  assert_ran(&state, &id, &job).unwrap();
}

#[test]
fn a_job_that_ends_while_no_host_runs_keeps_its_end_and_each_exit_status() {
  let dir = TestDir::new("restart-down");
  let state = StateDir::new(dir.path().join("state"));
  let gate = Gate::new(dir.path()).unwrap();
  let job = Job::held(&gate).unwrap();
  let first = open(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  until(&state, &id, |kind| {
    matches!(kind, EventKind::TaskStarted { .. })
  })
  .unwrap();

  drop(first);
  gate.open();
  until(&state, &id, |kind| {
    matches!(kind, EventKind::JobEnded { .. })
  })
  .unwrap();
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();

  ended(&second, slice::from_ref(&id)).unwrap();
  assert_ran(&state, &id, &job).unwrap();
}

#[test]
fn a_job_that_waits_for_its_lane_across_a_restart_runs_on_the_new_host() {
  let dir = TestDir::new("restart-queue");
  let state = StateDir::new(dir.path().join("state"));
  let gate = Gate::new(dir.path()).unwrap();
  let ahead = Job::held(&gate).unwrap();
  let behind = Job::plain().unwrap();
  let first = open(&state, Empty, Session::new(CYBRID)).unwrap();
  let running = submit(&first, "r1", &ahead).unwrap();
  let queued = submit(&first, "r2", &behind).unwrap();
  until(&state, &running, |kind| {
    matches!(kind, EventKind::TaskStarted { .. })
  })
  .unwrap();
  let before = kinds(&state, &queued).unwrap();
  assert!(
    !before
      .iter()
      .any(|kind| matches!(kind, EventKind::Admitted { .. })),
    "the lane admitted a second job: {before:?}"
  );

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();
  gate.open();

  ended(&second, &[running.clone(), queued.clone()]).unwrap();
  assert_ran(&state, &running, &ahead).unwrap();
  assert_ran(&state, &queued, &behind).unwrap();
}

#[test]
fn a_job_whose_workspace_was_being_made_at_a_restart_gets_it_made_and_runs() {
  let dir = TestDir::new("restart-prepare");
  let state = StateDir::new(dir.path().join("state"));
  let job = Job::plain().unwrap();
  let (hold, ends) = Hold::new();
  let first = open(&state, HeldMake(hold), Session::new(CYBRID)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  ends.came().unwrap();

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();

  ended(&second, slice::from_ref(&id)).unwrap();
  drop(ends);
  assert_ran(&state, &id, &job).unwrap();
}

#[test]
fn a_job_whose_cymgr_was_being_started_at_a_restart_is_started_by_the_new_host() {
  let dir = TestDir::new("restart-launch");
  let state = StateDir::new(dir.path().join("state"));
  let job = Job::plain().unwrap();
  let (hold, ends) = Hold::new();
  let first = open(&state, Empty, HeldStart(hold)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  ends.came().unwrap();

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();

  ended(&second, slice::from_ref(&id)).unwrap();
  drop(ends);
  assert_ran(&state, &id, &job).unwrap();
}

/// A job's steps, the exit code of each step's task, in order, and the
/// verdict that they give.
struct Job {
  steps: Vec<Step>,
  codes: Vec<i32>,
  verdict: Verdict,
}

impl Job {
  /// A job whose first task reads the gate until the test opens it, then
  /// exits with 0, and whose second task exits with 1.
  fn held(gate: &Gate) -> Result<Self, IdError> {
    Ok(Self {
      steps: vec![step("cat", &[gate.path()])?, step("false", &[])?],
      codes: vec![0, 1],
      verdict: Verdict::Fail,
    })
  }

  /// A job whose first task exits with 0, and whose second task exits with
  /// 1.
  fn plain() -> Result<Self, IdError> {
    Ok(Self {
      steps: vec![step("true", &[])?, step("false", &[])?],
      codes: vec![0, 1],
      verdict: Verdict::Fail,
    })
  }
}

/// A step that runs `program` with `args`. If it fails, the next step runs.
fn step(program: &str, args: &[&str]) -> Result<Step, IdError> {
  Ok(Step {
    does: Does::Run(Run {
      verb: VerbName::parse(program)?,
      args: args.iter().map(|arg| (*arg).to_owned()).collect(),
      bound: None,
      lens: None,
    }),
    on_fail: OnFail::Go,
  })
}

/// The host's policy: one project, whose verb surface is `/usr/bin/env`, so
/// that a verb's word is the program that its task runs, and one lane. The
/// launcher `/usr/bin/env -i` has the contract of cywkr.
fn policy() -> Result<Policy, IdError> {
  let lane = LaneName::parse(LANE)?;
  Ok(Policy {
    identities: BTreeSet::new(),
    projects: BTreeMap::from([(
      RepoName::parse(REPO)?,
      Project {
        lane: lane.clone(),
        surface: Program {
          path: PathBuf::from("/usr/bin/env"),
          args: Vec::new(),
        },
        env: BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]),
      },
    )]),
    lanes: BTreeMap::from([(lane, 1)]),
    launcher: Program {
      path: PathBuf::from("/usr/bin/env"),
      args: vec!["-i".to_owned()],
    },
    rules: Rules {
      job_bound: Millis(60_000),
      at_once: 2,
      grace: Millis(2_000),
    },
  })
}

/// Opens a host on the state directory.
fn open(
  state: &StateDir,
  workspaces: impl Workspaces + 'static,
  launcher: impl Launcher + 'static,
) -> Fallible<Host> {
  Ok(Host::open(Config {
    state: state.clone(),
    policy: policy()?,
    launcher: Box::new(launcher),
    workspaces: Box::new(workspaces),
  })?)
}

/// Submits the job's work as the host's own user, with the request id
/// `request`, and gives the job's id.
fn submit(host: &Host, request: &str, job: &Job) -> Fallible<JobId> {
  let work = Work {
    workspace: Workspace {
      repo: RepoName::parse(REPO)?,
      rev: Rev::parse(&"a".repeat(40))?,
    },
    lane: None,
    bound: None,
    steps: job.steps.clone(),
  };
  let submit = Submit {
    request: RequestId::parse(request)?,
    work,
  };
  Ok(host.submit(&Caller::Local, submit)?.job)
}

/// Waits until each of the jobs has ended on the host.
fn ended(host: &Host, jobs: &[JobId]) -> Result<(), Refusal> {
  let wait = Wait {
    jobs: jobs.to_vec(),
    until: Until::All,
    bound: Seconds(PATIENCE.as_secs()),
  };
  let waited = host.wait(&Caller::Local, &wait)?;
  assert!(!waited.bound_passed, "{waited:?}");
  Ok(())
}

/// The kinds of the job's comlog entries, in order.
fn kinds(state: &StateDir, job: &JobId) -> Result<Vec<EventKind>, RegistryError> {
  let record = state.read(job)?;
  Ok(
    record
      .map(|record| record.entries.into_iter().map(|entry| entry.kind).collect())
      .unwrap_or_default(),
  )
}

/// Waits until the job's comlog has an entry that `wanted` takes.
fn until(
  state: &StateDir,
  job: &JobId,
  wanted: impl Fn(&EventKind) -> bool,
) -> Result<(), RegistryError> {
  let deadline = Instant::now() + PATIENCE;
  loop {
    let now = kinds(state, job)?;
    if now.iter().any(&wanted) {
      return Ok(());
    }
    assert!(
      Instant::now() < deadline,
      "job {job} has no such entry: {now:?}"
    );
    thread::sleep(POLL);
  }
}

/// Checks the job's comlog. Its lane admitted it once, and its workspace
/// was ready once. Each task started once, and ended with its exit code.
/// The job ended once, with its verdict.
fn assert_ran(state: &StateDir, id: &JobId, job: &Job) -> Fallible<()> {
  let kinds = kinds(state, id)?;
  let lane = LaneName::parse(LANE)?;
  let tasks: Vec<TaskPath> = (0..)
    .zip(&job.codes)
    .map(|(step, _)| TaskPath::Step { step })
    .collect();

  let admitted: Vec<&LaneName> = kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::Admitted { lane } => Some(lane),
      _ => None,
    })
    .collect();
  assert_eq!(admitted, [&lane], "{kinds:?}");
  let ready = kinds
    .iter()
    .filter(|kind| matches!(kind, EventKind::WorkspaceReady { .. }))
    .count();
  assert_eq!(ready, admitted.len(), "{kinds:?}");

  let started: Vec<TaskPath> = kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::TaskStarted { task } => Some(*task),
      _ => None,
    })
    .collect();
  assert_eq!(started, tasks, "{kinds:?}");

  let ends: Vec<(TaskPath, TaskEnd)> = kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::TaskEnded { task, end, .. } => Some((*task, end.clone())),
      _ => None,
    })
    .collect();
  let want: Vec<(TaskPath, TaskEnd)> = tasks
    .iter()
    .zip(&job.codes)
    .map(|(task, &code)| (*task, TaskEnd::Exited { code }))
    .collect();
  assert_eq!(ends, want, "{kinds:?}");

  let verdicts: Vec<Verdict> = kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::JobEnded { verdict } => Some(*verdict),
      _ => None,
    })
    .collect();
  assert_eq!(verdicts, [job.verdict], "{kinds:?}");
  Ok(())
}

/// A FIFO that a job's task reads, so that the task runs until the test
/// opens the gate. The test holds the FIFO open to read and write, so the
/// task's open never waits. The task reads its end of file when the gate
/// is dropped, so it ends when a test fails, too.
struct Gate {
  path: String,
  _held: File,
}

impl Gate {
  fn new(dir: &Path) -> io::Result<Self> {
    let path = dir.join("gate");
    let made = Command::new("/usr/bin/mkfifo").arg(&path).status()?;
    assert!(made.success(), "mkfifo: {made}");
    let held = OpenOptions::new().read(true).write(true).open(&path)?;
    let path = path
      .to_str()
      .ok_or_else(|| io::Error::other("the gate's path is not UTF-8"))?
      .to_owned();
    Ok(Self { path, _held: held })
  }

  fn path(&self) -> &str {
    &self.path
  }

  /// Lets the task go: it reads its end of file, and exits with 0.
  fn open(self) {
    drop(self);
  }
}

/// A point where a host's thread waits until the test lets it go.
struct Hold {
  came: mpsc::Sender<()>,
  go: Mutex<mpsc::Receiver<()>>,
}

/// The test's ends of a hold. When they are dropped, the thread goes on.
struct HoldEnds {
  came: mpsc::Receiver<()>,
  _go: mpsc::Sender<()>,
}

impl Hold {
  fn new() -> (Self, HoldEnds) {
    let (came, test_came) = mpsc::channel();
    let (test_go, go) = mpsc::channel();
    let hold = Self {
      came,
      go: Mutex::new(go),
    };
    let ends = HoldEnds {
      came: test_came,
      _go: test_go,
    };
    (hold, ends)
  }

  /// Says that the thread has come, and waits until the test drops its
  /// ends. The receive then gives an error, and that error is the signal to
  /// go on. The send fails only when the test has dropped its ends already,
  /// and then nothing waits for the word.
  fn wait(&self) {
    let _said = self.came.send(());
    let _gone = self
      .go
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .recv();
  }
}

impl HoldEnds {
  /// Waits until a host's thread comes to the hold.
  fn came(&self) -> Result<(), RecvTimeoutError> {
    self.came.recv_timeout(PATIENCE)
  }
}

/// Workspaces that are empty directories. The tasks of these tests need no
/// file of a repository.
struct Empty;

impl Workspaces for Empty {
  fn check(&self, _: &Workspace) -> Result<(), Refusal> {
    Ok(())
  }

  fn make(&self, _: &Workspace, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    Ok(fs::create_dir(at)?)
  }

  fn remove(&self, at: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    match fs::remove_dir(at) {
      Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
      _ => Ok(()),
    }
  }
}

/// Workspaces whose make waits at a hold, then fails.
struct HeldMake(Hold);

impl Workspaces for HeldMake {
  fn check(&self, _: &Workspace) -> Result<(), Refusal> {
    Ok(())
  }

  fn make(&self, _: &Workspace, _: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    self.0.wait();
    Err("the test let the make go".into())
  }

  fn remove(&self, _: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    Ok(())
  }
}

/// A launcher whose start waits at a hold, then fails. It starts no cymgr.
struct HeldStart(Hold);

impl Launcher for HeldStart {
  fn start(&self, dir: &JobDir) -> Result<Box<dyn Started>, LaunchError> {
    self.0.wait();
    Err(LaunchError::Io {
      what: "start cymgr",
      dir: dir.root().to_owned(),
      source: io::Error::other("the test let the start go"),
    })
  }
}
