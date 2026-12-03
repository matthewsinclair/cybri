//! The helpers that cybrid's tests of the host share: the policy of a test
//! host, the jobs that the tests run, the points where a test holds a host's
//! thread, and the workspaces and launchers of a test.
//!
//! Each test runs its jobs through a host with cybrid's own launcher, so
//! each job's cymgr is this crate's binary, in a session of its own. No test
//! waits on a clock to reach a point: a job's task reads a FIFO that the test
//! holds open, and a host's own work waits at a hold that the test lets go.
//!
//! The helpers give their errors back, and only a test unwraps them, as in
//! cywkr's suite. A wait ([`in_time`]) that runs past the tests' patience
//! gives an error that says what did not come, and a check of an answer, eg
//! [`each_ended`], asserts, so a test that fails says what it saw.
//!
//! The tests of cybrid's binary share a [`Home`]: its policy file, its
//! state directory, its socket, and its project. The tests of the daemon
//! mode run a [`Daemon`] in it, and a test that calls it through its socket
//! takes a [`client`] of it and the [`calls`] through a client.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use cybrisvcs::facade::Facade;
use cybrisvcs::fatline::client::{Client, ClientError, Endpoint, Ssh};
use cybrisvcs::fatline::testing::{client_peer, fake_ssh};
use cybrisvcs::host::devbin::Pin;
use cybrisvcs::host::launch::{LaunchError, Launcher, Session, Started, UnitEnd};
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::host::view::About;
use cybrisvcs::host::workspace::{commit_staged, git_text};
use cybrisvcs::host::{Config, Grant, Host, LaneLimits, Policy, Project, Rights, Workspaces};
use cybrisvcs::job::files::{JobDir, Program};
use cybrisvcs::job::machine::Rules;
use cybrisvcs::model::calls::{Caller, Submit, Until, Wait, Waited};
use cybrisvcs::model::event::{EventKind, Millis, Stream};
use cybrisvcs::model::grant::{Ceiling, EffectClass};
use cybrisvcs::model::ids::{
  HostName, IdError, IdentityName, JobId, LaneName, RepoName, RequestId, Rev, Sha256, TaskPath,
  VerbName,
};
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::model::state::JobState;
use cybrisvcs::model::verbs::{ArgType, ArgsShape, OptionName, OptionShape, ValuesShape, VerbSpec};
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::model::work::{Does, OnFail, Run, Seconds, Step, Work, Workspace};
use cybrisvcs::wire::socket::{STATE_HOME_VAR, socket_path};
use testkit::dir::TestDir;

/// The cybrid binary of this build.
pub(crate) const CYBRID: &str = env!("CARGO_BIN_EXE_cybrid");

/// A fake ssh in `dir` that runs the binary `cybrid bridge --identity
/// <identity>` as sshd runs a key's forced command: with the remote command
/// that the client named, its last argument, in `SSH_ORIGINAL_COMMAND`, and
/// with `state` as its state home. With `ran`, it first marks that it ran,
/// at that path. Each test of the bridge through ssh, in bridge.rs and in
/// cli.rs, makes its fake here.
pub(crate) fn bridge_by_ssh(dir: &Path, state: &Path, identity: &str, ran: Option<&Path>) -> Ssh {
  let mark = ran.map_or_else(String::new, |ran| format!("touch '{}'\n", ran.display()));
  let body = format!(
    "{mark}for arg; do last=$arg; done\nexport SSH_ORIGINAL_COMMAND=\"$last\"\nexport {STATE_HOME_VAR}='{}'\nexec '{CYBRID}' bridge --identity {identity}",
    state.display(),
  );
  fake_ssh(dir, &body)
}

/// How long a test waits for a job or a host before it fails.
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);

/// How often a test looks again at what it waits for.
pub(crate) const POLL: Duration = Duration::from_millis(20);

/// The one lane of the policy. It runs one job at a time.
pub(crate) const LANE: &str = "cargo";

/// The project of each job.
pub(crate) const REPO: &str = "devbin";

/// The agent that the policy takes.
pub(crate) const AGENT: &str = "core";

/// The name of the test host.
pub(crate) const HOST: &str = "testhost";

/// The programs that a job of the test project can run, each as a verb.
pub(crate) const VERBS: [&str; 6] = ["false", "ls", "printf", "seq", "sh", "true"];

/// The verb of the test host whose runs print TAP in the tests, so the
/// policy gives it the TAP lens, and the host fills a run of it with that
/// lens.
pub(crate) const TAP_VERB: &str = "printf";

/// The script of a held task, whose gate is `gate`, eg `$1`: it opens the
/// gate first, then runs `say`, then reads the gate to its end. So once its
/// log shows what `say` printed, the task holds the gate open, and it reads
/// its end of file when the test drops the gate. Each held task of the
/// tests runs it.
pub(crate) fn hold_script(gate: &str, say: &str) -> String {
  format!(r#"exec 3<"{gate}"; {say}; exec cat <&3"#)
}

/// The line that a held task writes once it holds the gate.
pub(crate) const HELD: &str = "held";

/// What a held task says once it holds its gate: [`HELD`].
fn say_held() -> String {
  format!("echo {HELD}")
}

/// What a helper gives: its value, or the error that a test unwraps.
pub(crate) type Fallible<T> = Result<T, Box<dyn Error>>;

/// A job's steps, the exit code of each step's task, in order, and the
/// verdict that they give.
pub(crate) struct Job {
  pub(crate) steps: Vec<Step>,
  pub(crate) codes: Vec<i32>,
  pub(crate) verdict: Verdict,
}

impl Job {
  /// A job whose first task reads the gate until the test opens it, then
  /// exits with 0, and whose second task exits with 1. A test waits for
  /// the first task with [`holding`] before it lets the gate go.
  pub(crate) fn held(gate: &Gate) -> Result<Self, IdError> {
    let hold = hold_script("$1", &say_held());
    Ok(Self {
      steps: vec![
        step("sh", &["-c", &hold, "sh", gate.path()])?,
        step("false", &[])?,
      ],
      codes: vec![0, 1],
      verdict: Verdict::Fail,
    })
  }

  /// A job whose first task exits with 0, and whose second task exits with
  /// 1.
  pub(crate) fn plain() -> Result<Self, IdError> {
    Ok(Self {
      steps: vec![step("true", &[])?, step("false", &[])?],
      codes: vec![0, 1],
      verdict: Verdict::Fail,
    })
  }
}

/// A step that runs `program` with `args`. If it fails, the next step runs.
pub(crate) fn step(program: &str, args: &[&str]) -> Result<Step, IdError> {
  seen_by(program, args, None)
}

/// A step that runs `program` with `args`, and puts `lens` on its output.
pub(crate) fn seen_by(
  program: &str,
  args: &[&str],
  lens: Option<LensName>,
) -> Result<Step, IdError> {
  Ok(Step {
    does: Does::Run(Run {
      verb: VerbName::parse(program)?,
      args: args.iter().map(|arg| (*arg).to_owned()).collect(),
      bound: None,
      lens,
    }),
    on_fail: OnFail::Go,
  })
}

/// The host's policy: one project, whose verb surface is `/usr/bin/env`, so
/// that a verb's word is the program that its task runs, one lane, and one
/// agent, whose grant names the project. Each verb builds, with no secret,
/// and the agent and the host's own user run it with no approval.
/// [`TAP_VERB`] takes the TAP lens, and each other verb no lens. The
/// launcher `/usr/bin/env -i` has the contract of cywkr. It keeps no floor
/// of free space, no approver, and no secret.
pub(crate) fn policy() -> Fallible<Policy> {
  let lane = LaneName::parse(LANE)?;
  let verbs = VERBS
    .into_iter()
    .map(|verb| Ok((VerbName::parse(verb)?, build_verb(verb)?)))
    .collect::<Fallible<_>>()?;
  let repo = RepoName::parse(REPO)?;
  let grant = Grant {
    projects: BTreeSet::from([repo.clone()]),
    rights: rights(),
  };
  Ok(Policy {
    identities: BTreeMap::from([(IdentityName::parse(AGENT)?, grant)]),
    local: rights(),
    approver: None,
    secrets: BTreeMap::new(),
    devbin_manifests: BTreeSet::new(),
    min_free_bytes: 0,
    soe: None,
    projects: BTreeMap::from([(
      repo,
      Project {
        lane: lane.clone(),
        surface: Program {
          path: PathBuf::from("/usr/bin/env"),
          args: Vec::new(),
        },
        verbs,
        env: BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]),
      },
    )]),
    lanes: BTreeMap::from([(
      lane,
      LaneLimits {
        jobs_at_once: 1,
        memory_max_bytes: None,
      },
    )]),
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

/// The most bytes of one value of a verb of the test host, and of a
/// [`Home`]'s policy file: enough for a script or a path of a test.
pub(crate) const ARG_TEXT_MOST: u32 = 4096;

/// The most values of one run of a verb of the test host, eg `sh -c` with
/// its script, its name, and one argument.
pub(crate) const ARGS_MOST: u32 = 8;

/// The entry of the test host's `verb`: it builds, with the TAP lens for
/// [`TAP_VERB`] and no lens for each other verb, and no secret. Its shape
/// takes `-c`, which `sh -c` needs, and up to [`ARGS_MOST`] values of text,
/// so that each run of the tests fits it.
fn build_verb(verb: &str) -> Fallible<VerbSpec> {
  Ok(VerbSpec {
    class: EffectClass::Build,
    lens: (verb == TAP_VERB).then_some(LensName::Tap),
    secrets: BTreeSet::new(),
    args: ArgsShape {
      options: BTreeMap::from([(OptionName::parse("-c")?, OptionShape { value: None })]),
      values: Some(ValuesShape {
        kind: ArgType::Text(ARG_TEXT_MOST),
        min: 0,
        max: ARGS_MOST,
      }),
    },
  })
}

/// The rights of the test host's agent and of its own user: each verb that
/// builds runs with no approval, with no secret, and with 4 open transfers.
fn rights() -> Rights {
  Rights {
    ceiling: Ceiling::Change,
    secrets: BTreeSet::new(),
    transfers_at_once: 4,
  }
}

/// What the test host says of itself.
pub(crate) fn about() -> Fallible<About> {
  Ok(About::new(
    HostName::parse(HOST)?,
    BTreeMap::from([("env".to_owned(), "1".to_owned())]),
  )?)
}

/// Opens a host with the test policy on the state directory.
pub(crate) fn open(
  state: &StateDir,
  workspaces: impl Workspaces + 'static,
  launcher: impl Launcher + 'static,
) -> Fallible<Host> {
  open_with(policy()?, state, workspaces, launcher)
}

/// Opens a host with `policy` on the state directory: the one way in which
/// the tests open a host.
pub(crate) fn open_with(
  policy: Policy,
  state: &StateDir,
  workspaces: impl Workspaces + 'static,
  launcher: impl Launcher + 'static,
) -> Fallible<Host> {
  Ok(Host::open(Config {
    state: state.clone(),
    policy,
    launcher: Box::new(launcher),
    workspaces: Box::new(workspaces),
  })?)
}

/// Opens the facade over a host with `policy` on the state directory.
pub(crate) fn facade_with(
  policy: Policy,
  state: &StateDir,
  workspaces: impl Workspaces + 'static,
  launcher: impl Launcher + 'static,
) -> Fallible<Facade> {
  let host = open_with(policy, state, workspaces, launcher)?;
  Ok(Facade::new(host, about()?))
}

/// Opens the facade over a host with the test policy on the state
/// directory.
pub(crate) fn facade(
  state: &StateDir,
  workspaces: impl Workspaces + 'static,
  launcher: impl Launcher + 'static,
) -> Fallible<Facade> {
  facade_with(policy()?, state, workspaces, launcher)
}

/// The work of a job of the test project, with its steps.
pub(crate) fn work(steps: Vec<Step>) -> Fallible<Work> {
  Ok(Work {
    workspace: Workspace {
      repo: RepoName::parse(REPO)?,
      rev: Rev::parse(&"a".repeat(40))?,
    },
    lane: None,
    bound: None,
    steps,
  })
}

/// The submit of the job's work, with the request id `request`.
pub(crate) fn submit_of(request: &str, job: &Job) -> Fallible<Submit> {
  Ok(Submit {
    request: RequestId::parse(request)?,
    work: work(job.steps.clone())?,
  })
}

/// Submits the job's work as the host's own user, with the request id
/// `request`, and gives the job's id.
pub(crate) fn submit(host: &Host, request: &str, job: &Job) -> Fallible<JobId> {
  Ok(host.submit(&Caller::Local, submit_of(request, job)?)?.job)
}

/// The wait for each of the jobs to end, within the tests' patience.
pub(crate) fn wait_all(jobs: &[JobId]) -> Wait {
  Wait {
    jobs: jobs.to_vec(),
    until: Until::All,
    bound: Seconds(PATIENCE.as_secs()),
  }
}

/// Waits until each of the jobs has ended on the host.
pub(crate) fn ended(host: &Host, jobs: &[JobId]) -> Result<(), Refusal> {
  each_ended(&host.wait(&Caller::Local, &wait_all(jobs))?);
  Ok(())
}

/// Checks that a wait for each of its jobs saw each one end: its bound did
/// not pass, and each job stands ended. Each wait of the tests for jobs'
/// ends checks its answer here, through the host, the facade, or a client.
pub(crate) fn each_ended(waited: &Waited) {
  assert!(!waited.bound_passed, "{waited:?}");
  assert!(
    waited.jobs.iter().all(|now| now.state == JobState::Ended),
    "{waited:?}"
  );
}

/// Asks `ready` every [`POLL`] until it gives a value, and gives that
/// value, or `None` once the tests' [`PATIENCE`] ends first: the one wait of
/// the tests for a state that comes in time. The caller says what did not
/// come.
pub(crate) fn in_time<T>(mut ready: impl FnMut() -> Fallible<Option<T>>) -> Fallible<Option<T>> {
  let deadline = Instant::now() + PATIENCE;
  loop {
    if let Some(value) = ready()? {
      return Ok(Some(value));
    }
    if Instant::now() > deadline {
      return Ok(None);
    }
    thread::sleep(POLL);
  }
}

/// The kinds of the job's comlog entries, in order. A job with no record is
/// an error, so that a check of its kinds never passes on an empty list.
pub(crate) fn kinds(state: &StateDir, job: &JobId) -> Fallible<Vec<EventKind>> {
  let record = state
    .read(job)?
    .ok_or_else(|| format!("job {job} has no record"))?;
  Ok(record.entries.into_iter().map(|entry| entry.kind).collect())
}

/// Waits until the job's comlog has an entry that `wanted` takes.
pub(crate) fn until(
  state: &StateDir,
  job: &JobId,
  wanted: impl Fn(&EventKind) -> bool,
) -> Fallible<()> {
  let came = in_time(|| Ok(kinds(state, job)?.iter().any(&wanted).then_some(())))?;
  if came.is_none() {
    let now = kinds(state, job)?;
    return Err(format!("job {job} has no such entry: {now:?}").into());
  }
  Ok(())
}

/// Waits until the first task of a [`Job::held`] holds its gate: it says
/// [`HELD`].
pub(crate) fn holding(state: &StateDir, job: &JobId) -> Fallible<()> {
  said(state, job, HELD)
}

/// Waits until the job's first task says `line`: its stdout has the line,
/// and the job's comlog says that the task started. cymgr records the start
/// after it starts the task, so the task can say the line first. Once the
/// comlog has the start, each answer that reads it gives the task as
/// running, and the task's pid file is on disk.
pub(crate) fn said(state: &StateDir, job: &JobId, line: &str) -> Fallible<()> {
  let first = TaskPath::Step { step: 0 };
  let log = state.job(job).task(first).log(Stream::Stdout);
  let started = EventKind::TaskStarted { task: first };
  let came = in_time(|| {
    let says = match fs::read_to_string(&log) {
      Ok(text) => text.lines().any(|each| each == line),
      Err(error) if error.kind() == io::ErrorKind::NotFound => false,
      Err(error) => return Err(error.into()),
    };
    Ok((says && kinds(state, job)?.contains(&started)).then_some(()))
  })?;
  if came.is_none() {
    let now = kinds(state, job)?;
    let why = format!("the first task of job {job} does not say {line}: {now:?}");
    return Err(why.into());
  }
  Ok(())
}

/// A FIFO that a job's task reads, so that the task runs until the test
/// opens the gate. The test holds the FIFO open to read and write, so the
/// task's open never waits while the gate is held. A task must hold the
/// FIFO open before the test drops the gate, or its open waits for a
/// writer that never comes: so a test waits for [`holding`] first. The task
/// reads its end of file when the gate is dropped, so it ends when a test
/// fails, too.
pub(crate) struct Gate {
  path: String,
  _held: File,
}

impl Gate {
  /// A gate in `dir`.
  pub(crate) fn new(dir: &Path) -> io::Result<Self> {
    let path = dir.join("gate");
    let made = Command::new("/usr/bin/mkfifo").arg(&path).status()?;
    if !made.success() {
      return Err(io::Error::other(format!("mkfifo: {made}")));
    }
    let held = OpenOptions::new().read(true).write(true).open(&path)?;
    let path = path
      .to_str()
      .ok_or_else(|| io::Error::other("the gate's path is not UTF-8"))?
      .to_owned();
    Ok(Self { path, _held: held })
  }

  /// The gate's path.
  pub(crate) fn path(&self) -> &str {
    &self.path
  }

  /// Lets the task go: it reads its end of file, and exits with 0.
  pub(crate) fn open(self) {
    drop(self);
  }
}

/// A point where a host's thread waits until the test lets it go.
pub(crate) struct Hold {
  came: mpsc::Sender<()>,
  go: Mutex<mpsc::Receiver<()>>,
}

/// The test's ends of a hold. When they are dropped, the thread goes on.
pub(crate) struct HoldEnds {
  came: mpsc::Receiver<()>,
  _go: mpsc::Sender<()>,
}

impl Hold {
  /// A hold, and the test's ends of it.
  pub(crate) fn new() -> (Self, HoldEnds) {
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
  pub(crate) fn wait(&self) {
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
  pub(crate) fn came(&self) -> Result<(), RecvTimeoutError> {
    self.came.recv_timeout(PATIENCE)
  }
}

/// Workspaces that are empty directories. The tasks of these tests need no
/// file of a repository.
pub(crate) struct Empty;

impl Workspaces for Empty {
  fn check(&self, _: &Workspace) -> Result<(), Refusal> {
    Ok(())
  }

  fn pin(&self, _: &Workspace, _: &BTreeSet<Sha256>) -> Result<Pin, Refusal> {
    Ok(Pin::Policy)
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
pub(crate) struct HeldMake(pub(crate) Hold);

impl Workspaces for HeldMake {
  fn check(&self, _: &Workspace) -> Result<(), Refusal> {
    Ok(())
  }

  fn pin(&self, _: &Workspace, _: &BTreeSet<Sha256>) -> Result<Pin, Refusal> {
    Ok(Pin::Policy)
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
pub(crate) struct HeldStart(pub(crate) Hold);

impl Launcher for HeldStart {
  fn start(
    &self,
    _: &JobId,
    dir: &JobDir,
    _: Option<u64>,
  ) -> Result<Box<dyn Started>, LaunchError> {
    self.0.wait();
    Err(LaunchError::Io {
      what: "start cymgr",
      dir: dir.root().to_owned(),
      source: io::Error::other("the test let the start go"),
    })
  }

  fn watch(&self, job: &JobId, dir: &JobDir) -> Box<dyn Started> {
    Session::new(CYBRID).watch(job, dir)
  }
}

/// cybrid's own launcher, which counts each start.
pub(crate) struct Counted(pub(crate) Arc<AtomicUsize>);

impl Launcher for Counted {
  fn start(
    &self,
    job: &JobId,
    dir: &JobDir,
    memory_max: Option<u64>,
  ) -> Result<Box<dyn Started>, LaunchError> {
    self.0.fetch_add(1, Ordering::SeqCst);
    Session::new(CYBRID).start(job, dir, memory_max)
  }

  fn watch(&self, job: &JobId, dir: &JobDir) -> Box<dyn Started> {
    Session::new(CYBRID).watch(job, dir)
  }
}

/// A launcher whose start waits at a hold, then starts cymgr as cybrid's
/// own launcher does.
pub(crate) struct HeldSession(pub(crate) Hold);

impl Launcher for HeldSession {
  fn start(
    &self,
    job: &JobId,
    dir: &JobDir,
    memory_max: Option<u64>,
  ) -> Result<Box<dyn Started>, LaunchError> {
    self.0.wait();
    Session::new(CYBRID).start(job, dir, memory_max)
  }

  fn watch(&self, job: &JobId, dir: &JobDir) -> Box<dyn Started> {
    Session::new(CYBRID).watch(job, dir)
  }
}

/// cybrid's own launcher, whose watch ends the job as systemd does at the
/// job's limit of memory: it kills the job's cymgr, then the process group
/// of the job's first task, and says that the job reached its limit. The
/// first task's parent is the cymgr, because cywkr execs the step.
pub(crate) struct AtLimit;

impl Launcher for AtLimit {
  fn start(
    &self,
    job: &JobId,
    dir: &JobDir,
    memory_max: Option<u64>,
  ) -> Result<Box<dyn Started>, LaunchError> {
    Session::new(CYBRID).start(job, dir, memory_max)
  }

  fn watch(&self, job: &JobId, dir: &JobDir) -> Box<dyn Started> {
    Box::new(KilledAtLimit {
      watched: Session::new(CYBRID).watch(job, dir),
      pid: dir.task(TaskPath::Step { step: 0 }).pid(),
    })
  }
}

/// The watch of [`AtLimit`]: the session's own watch, and the pid file of
/// the job's first task.
struct KilledAtLimit {
  watched: Box<dyn Started>,
  pid: PathBuf,
}

impl Started for KilledAtLimit {
  fn wait(self: Box<Self>) -> io::Result<UnitEnd> {
    let task = fs::read_to_string(&self.pid)?;
    let task = task.trim();
    let parent = Command::new("ps")
      .args(["-o", "ppid=", "-p", task])
      .output()?;
    let cymgr = String::from_utf8_lossy(&parent.stdout).trim().to_owned();
    if !parent.status.success() || cymgr.is_empty() {
      return Err(io::Error::other(format!("no parent of the task {task}")));
    }
    send_signal("KILL", &cymgr)?;
    send_signal("KILL", &format!("-{task}"))?;
    self.watched.wait()?;
    Ok(UnitEnd::MemoryLimit)
  }
}

/// Sends the signal, by its name for kill, eg `KILL`, to `target`: a pid,
/// or a process group as `-<pgid>`.
pub(crate) fn send_signal(signal: &str, target: &str) -> io::Result<()> {
  let sent = Command::new("/bin/kill")
    .args(["-s", signal, "--", target])
    .status()?;
  if sent.success() {
    Ok(())
  } else {
    Err(io::Error::other(format!(
      "kill -s {signal} -- {target}: {sent}"
    )))
  }
}

/// A clone of the home's repository, at `name` in the home's directory.
pub(crate) fn clone_of(home: &Home, name: &str) -> Fallible<PathBuf> {
  let dir = home.dir.path();
  let repo = dir.join("repo").display().to_string();
  git_text(dir, &["clone", "--quiet", &repo, name])?;
  Ok(dir.join(name))
}

/// Commits the file `name`, which holds `bytes`, in the repository, and
/// gives the commit.
pub(crate) fn commit_file(repository: &Path, name: &str, bytes: &[u8]) -> Fallible<Rev> {
  fs::write(repository.join(name), bytes)?;
  git_text(repository, &["add", name])?;
  Ok(commit_staged(repository, name)?)
}

/// The home of a host whose policy keeps a floor of free space that no
/// disk has, so its mirror refuses the first chunk of each bundle with
/// disk_low.
pub(crate) fn full_home(name: &str) -> Fallible<Home> {
  let home = Home::new(name)?;
  let policy = fs::read_to_string(&home.policy)?;
  let floor = r#""min_free_bytes": 0"#;
  if !policy.contains(floor) {
    return Err(format!("the home's policy has no {floor}: {policy}").into());
  }
  let full = format!(r#""min_free_bytes": {}"#, u64::MAX);
  fs::write(&home.policy, policy.replace(floor, &full))?;
  Ok(home)
}

/// The entry of a verb of a [`Home`]'s policy file, with `lens` as JSON:
/// `"tap"` for `pass` and `fail`, whose output is TAP, and `null` for
/// `hold`. It builds, with no secret, and takes up to one value of text,
/// eg the FIFO that `hold` reads.
fn verb_entry(lens: &str) -> String {
  format!(
    r#"{{"class": "build", "lens": {lens}, "secrets": [], "args": {{"options": {{}}, "values": {{"type": {{"text": {ARG_TEXT_MOST}}}, "min": 0, "max": 1}}}}}}"#
  )
}

/// The verb surface of the test project of a [`Home`]. Each verb is one
/// word: `pass` and `fail` print TAP, and `hold` is a held task whose gate
/// is the FIFO that it names ([`hold_script`]).
fn surface_script() -> String {
  let hold = hold_script("$2", &say_held());
  format!(
    "#!/bin/sh
case \"$1\" in
  pass) printf '1..1\\nok 1 - it passes\\n' ;;
  fail) printf '1..1\\nnot ok 1 - it fails\\n# why it fails\\n' ;;
  hold) {hold} ;;
  *) echo \"no verb $1\" >&2; exit 2 ;;
esac
"
  )
}

/// A cybrid's home: its policy file, its state directory, its socket, and
/// the project's repository at its one commit.
pub(crate) struct Home {
  pub(crate) dir: TestDir,
  pub(crate) policy: PathBuf,
  pub(crate) state_dir: PathBuf,
  pub(crate) xdg: PathBuf,
  pub(crate) socket: PathBuf,
  pub(crate) rev: Rev,
}

impl Home {
  /// A home in a test directory of its own.
  pub(crate) fn new(name: &str) -> Fallible<Self> {
    let dir = TestDir::new(name);
    let repo = dir.path().join("repo");
    fs::create_dir_all(repo.join("bin"))?;
    let surface = repo.join("bin").join("surface");
    fs::write(&surface, surface_script())?;
    fs::set_permissions(&surface, fs::Permissions::from_mode(0o755))?;
    git_text(&repo, &["init", "-q"])?;
    git_text(&repo, &["add", "bin/surface"])?;
    let rev = commit_staged(&repo, "the surface")?;

    let state_dir = dir.path().join("state");
    let xdg = dir.path().join("x");
    let socket = socket_path(Some(xdg.as_os_str()), None)?;
    let policy = dir.path().join("policy.json");
    let text = format!(
      r#"{{
  "host": "{HOST}",
  "state_dir": "{state}",
  "max_connections": 4,
  "local": {{"ceiling": "change", "secrets": [], "transfers_at_once": 4}},
  "approver": null,
  "secrets": {{}},
  "devbin": {{"manifests": []}},
  "min_free_bytes": 0,
  "lanes": {{"{LANE}": {{"jobs_at_once": 1, "memory_max_bytes": null}}}},
  "launcher": {{"path": "/usr/bin/env", "args": ["-i"]}},
  "rules": {{"job_bound_s": 60, "tasks_at_once": 2, "grace_ms": 2000}},
  "tools": {{"sh": "1"}},
  "projects": {{
    "{REPO}": {{
      "repository": "{repo}",
      "surface": {{"path": "bin/surface"}},
      "verbs": {{
        "fail": {tap},
        "hold": {plain},
        "pass": {tap}
      }},
      "lane": "{LANE}",
      "env": {{"PATH": "/usr/bin:/bin"}}
    }}
  }}
}}"#,
      state = state_dir.display(),
      repo = repo.display(),
      tap = verb_entry(r#""tap""#),
      plain = verb_entry("null"),
    );
    fs::write(&policy, text)?;
    Ok(Self {
      dir,
      policy,
      state_dir,
      xdg,
      socket,
      rev,
    })
  }

  /// The work of a job of the project at its commit.
  pub(crate) fn work(&self, steps: &[(&str, &[&str], Option<LensName>)]) -> Fallible<Work> {
    Ok(Work {
      workspace: Workspace {
        repo: RepoName::parse(REPO)?,
        rev: self.rev.clone(),
      },
      lane: None,
      bound: None,
      steps: steps
        .iter()
        .map(|(verb, args, lens)| seen_by(verb, args, *lens))
        .collect::<Result<_, _>>()?,
    })
  }

  /// The command that starts the cybrid of this home, with an environment
  /// of the test's own: its home, its state home, and the test's PATH, so
  /// that cybrid finds git.
  pub(crate) fn command(&self) -> Command {
    let mut command = Command::new(CYBRID);
    command
      .arg("serve")
      .arg(&self.policy)
      .env_clear()
      .env("HOME", self.dir.path())
      .env("XDG_STATE_HOME", &self.xdg)
      .env("PATH", env::var_os("PATH").unwrap_or_default())
      .stdin(Stdio::null());
    command
  }
}

/// A cybrid in its daemon mode, which the test stops when it is dropped.
pub(crate) struct Daemon {
  child: Child,
  log: PathBuf,
}

impl Daemon {
  /// Starts the cybrid of the home, and waits until its socket takes a
  /// connection.
  pub(crate) fn start(home: &Home, log: &str) -> Fallible<Self> {
    Self::spawn(home, home.command(), log)
  }

  /// Starts the cybrid of the home as [`Daemon::start`] does, as the leader
  /// of a process group of its own, as launchd and a terminal start a
  /// program. A signal to the group, eg ctrl-c in a terminal, then reaches
  /// cybrid and each process that stays in its group.
  pub(crate) fn start_leader(home: &Home, log: &str) -> Fallible<Self> {
    let mut command = home.command();
    command.process_group(0);
    Self::spawn(home, command, log)
  }

  /// Starts cybrid by `command`, with its stdout and stderr in the file
  /// `log` in the home, and waits until its socket takes a connection.
  fn spawn(home: &Home, mut command: Command, log: &str) -> Fallible<Self> {
    let log = home.dir.path().join(log);
    let out = File::create(&log)?;
    let child = command.stdout(out.try_clone()?).stderr(out).spawn()?;
    let mut daemon = Self { child, log };
    let listening = in_time(|| {
      if UnixStream::connect(&home.socket).is_ok() {
        return Ok(Some(()));
      }
      match daemon.child.try_wait()? {
        Some(status) => Err(format!("cybrid exited with {status}: {}", daemon.said()?).into()),
        None => Ok(None),
      }
    })?;
    if listening.is_none() {
      return Err(format!("cybrid did not listen: {}", daemon.said()?).into());
    }
    Ok(daemon)
  }

  /// What cybrid wrote to its stdout and stderr.
  pub(crate) fn said(&self) -> Fallible<String> {
    Ok(fs::read_to_string(&self.log)?)
  }

  /// Stops cybrid, as a signal that it does not catch stops it.
  pub(crate) fn stop(&mut self) -> Fallible<()> {
    if self.child.try_wait()?.is_none() {
      self.child.kill()?;
    }
    self.child.wait()?;
    Ok(())
  }

  /// Sends the signal, by its name for kill, eg `TERM`, to the process
  /// group that cybrid leads, as launchd does at a stop and a terminal does
  /// at ctrl-c. cybrid must have started by [`Daemon::start_leader`].
  pub(crate) fn signal_group(&self, signal: &str) -> Fallible<()> {
    Ok(send_signal(signal, &format!("-{}", self.child.id()))?)
  }

  /// Waits until cybrid exits, within the tests' patience, and gives its
  /// exit status.
  pub(crate) fn exited(&mut self) -> Fallible<ExitStatus> {
    match in_time(|| Ok(self.child.try_wait()?))? {
      Some(status) => Ok(status),
      None => Err(format!("cybrid did not exit: {}", self.said()?).into()),
    }
  }
}

impl Drop for Daemon {
  fn drop(&mut self) {
    if let Err(error) = self.stop() {
      eprintln!("cannot stop the test's cybrid: {error}");
    }
  }
}

/// A client of the home's cybrid, which names fatline's test peer in its
/// `hello`.
pub(crate) fn client(home: &Home) -> Result<Client, ClientError> {
  Client::connect(&Endpoint::Socket(home.socket.clone()), &client_peer())
}

/// The calls of a cybrid in its daemon mode through a client, which the
/// tests of daemon.rs and of stop.rs share.
pub(crate) mod calls {
  use cybrisvcs::fatline::client::{Client, ClientError};
  use cybrisvcs::model::calls::{JobView, Submit, Submitted};
  use cybrisvcs::model::ids::{JobId, RequestId};
  use cybrisvcs::model::result::JobResult;
  use cybrisvcs::model::work::Work;
  use cybrisvcs::wire::budget::Budget;
  use cybrisvcs::wire::method::Method;

  use super::Fallible;

  /// Submits the work through the client, with the request id `request`.
  pub(crate) fn submit(client: &mut Client, request: &str, work: Work) -> Fallible<JobId> {
    let submit = Submit {
      request: RequestId::parse(request)?,
      work,
    };
    let submitted: Submitted = client.call(Method::Submit, &submit)?;
    Ok(submitted.job)
  }

  /// The job's result through the client.
  pub(crate) fn result(client: &mut Client, job: &JobId) -> Result<JobResult, ClientError> {
    let view = JobView {
      job: job.clone(),
      budget: Budget::DEFAULT,
    };
    client.call(Method::Result, &view)
  }
}
