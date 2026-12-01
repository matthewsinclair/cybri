//! The coordinator: it runs one job. It feeds the job machine one input at
//! a time, and does the machine's actions in the order given.
//!
//! A task's process is the launcher. Its arguments are the launcher's own,
//! cywkr's flag for a task that gets secrets, the task's environment as
//! `K=V` pairs, the verb surface and its arguments, the verb's words, and
//! the task's arguments ([`JobSpec::argv`]). No shell reads them. It runs in
//! a process group of its own, in the workspace, with an empty environment
//! of its own, and its stdout and stderr in the task's files. Its stdin is
//! `/dev/null`, or for a task that gets secrets the pipe that hands them to
//! cywkr.
//!
//! When a task's process exits, the coordinator acts in this order. Its exit
//! status goes on disk. SIGKILL goes to the rest of its process group, so no
//! process can write its logs after that. Its process is reaped. Its logs
//! are sealed, and the lens reads its stdout. Then the machine hears of the
//! exit, and records the seals and the end in the comlog.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustix::io::Errno;
use rustix::process::{
  Pid, Signal, WaitId, WaitIdOptions, WaitIdStatus, getpid, getsid, kill_process_group, setsid,
  waitid,
};

use crate::model::event::{Millis, Stream, Timestamp};
use crate::model::ids::TaskPath;
use crate::model::state::HostFault;
use crate::model::verdict::Folded;
use crate::model::work::{PlannedTask, WorkError};
use crate::wire::Untrusted;

use crate::job::comlog::{self, Comlog, ComlogError};
use crate::job::errors;
use crate::job::files::{
  CancelError, HostLenses, JobDir, JobSpec, Lens, LensRead, SpecError, TaskDir,
};
use crate::job::machine::{Action, ExitStatus, Input, Kept, Machine, MachineError};
use crate::job::peak;
use crate::job::scrub::Scrubber;
use crate::job::seal::seal_file;
use crate::job::secrets::{self, SecretError};

/// The longest that the coordinator sleeps between two looks at its tasks
/// and at the cancel file.
const POLL: Duration = Duration::from_millis(10);

/// How long cymgr tries again to take a job's lock that is busy
/// ([`take_lock`]). A look at the lock (`host::launch::runs`, at a restart or
/// for cybrid running) holds a shared lock for a moment, well within it, so a
/// look does not stop a cymgr that starts in that moment. A second cymgr
/// holds the lock for its whole job, so it is refused when the patience
/// ends.
const LOCK_PATIENCE: Duration = Duration::from_secs(1);

/// Why a job could not run to its end.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
  /// The job's spec cannot be read.
  #[error("cannot read the job's spec {path}: {source}")]
  ReadSpec {
    /// The spec.
    path: PathBuf,
    /// The error of the read.
    #[source]
    source: io::Error,
  },
  /// The job's spec is not a spec.
  #[error("the job's spec {path} is not a spec: {source}")]
  ParseSpec {
    /// The spec.
    path: PathBuf,
    /// Why it is not a spec.
    #[source]
    source: serde_json::Error,
  },
  /// cymgr refuses the job's spec.
  #[error("the job's spec is refused: {0}")]
  Spec(#[from] SpecError),
  /// The work cannot run.
  #[error("the work cannot run: {0}")]
  Work(#[from] WorkError),
  /// The machine refused an input.
  #[error("the job machine refused an input: {0}")]
  Machine(#[from] MachineError),
  /// The comlog failed.
  #[error(transparent)]
  Comlog(#[from] ComlogError),
  /// A signal to a task's process group failed.
  #[error("cannot signal task {task}: {source}")]
  Signal {
    /// The task.
    task: TaskPath,
    /// The error of the signal.
    #[source]
    source: io::Error,
  },
  /// A wait for a task's process failed.
  #[error("cannot wait for task {task}: {source}")]
  Wait {
    /// The task.
    task: TaskPath,
    /// The error of the wait.
    #[source]
    source: io::Error,
  },
  /// A task's process changed state, but it did not exit and no signal
  /// killed it.
  #[error("task {task} changed state, but did not exit and was not killed")]
  Status {
    /// The task.
    task: TaskPath,
  },
  /// The machine named a task that the work does not plan.
  #[error("the job machine named task {task}, which the work does not plan")]
  Unplanned {
    /// The task.
    task: TaskPath,
  },
  /// The machine named a task that has no process.
  #[error("the job machine named task {task}, which has no process")]
  NoProcess {
    /// The task.
    task: TaskPath,
  },
  /// The cancel file cannot be read, or is not a cancel.
  #[error(transparent)]
  Cancel(#[from] CancelError),
  /// Another cymgr holds the job's lock, so it runs the job.
  #[error("another cymgr holds the job's lock {path}")]
  Locked {
    /// The lock.
    path: PathBuf,
  },
  /// The job's lock cannot be opened or taken.
  #[error("cannot take the job's lock {path}: {source}")]
  Lock {
    /// The lock.
    path: PathBuf,
    /// The error of the call.
    #[source]
    source: io::Error,
  },
  /// The comlog shows that the job ran before. cymgr runs a job once, so no
  /// task runs twice.
  #[error("the comlog {path} shows that the job ran before")]
  RanBefore {
    /// The comlog.
    path: PathBuf,
  },
}

/// Puts this process in a session of its own, so that a signal to cybrid's
/// session, eg at a restart of cybrid, does not reach the job. systemd makes
/// the main process of each unit a session leader, and then `setsid` gives
/// EPERM: a session that this process leads already is its own.
pub fn own_session() -> Result<(), Errno> {
  match setsid() {
    Ok(_) => Ok(()),
    Err(Errno::PERM) if getsid(None)? == getpid() => Ok(()),
    Err(errno) => Err(errno),
  }
}

/// Reads the job's spec from its directory, and runs the job to its end.
/// Each task's test lens reads through the lenses that this host has.
///
/// After it reads the spec, it takes the job's lock, and holds it until it
/// returns. So a host can see if a cymgr still runs the job, after a
/// restart too. Then it refuses a comlog that shows that the job ran before.
/// Then it writes its pid in the job's directory ([`JobDir::pid`]). At the
/// job's end, while it still holds the lock, it writes the memory peak of
/// the job's unit, when the job runs in a unit of its own ([`peak`]). A pid
/// or a peak that it cannot write puts a line in cymgr's log, and the job
/// runs on.
pub fn run_dir(dir: &JobDir) -> Result<Folded, RunError> {
  let path = dir.spec();
  let text = fs::read(&path).map_err(|source| RunError::ReadSpec {
    path: path.clone(),
    source,
  })?;
  let spec: JobSpec =
    serde_json::from_slice(&text).map_err(|source| RunError::ParseSpec { path, source })?;
  let path = dir.lock();
  let _lock = take_lock(&path, LOCK_PATIENCE).map_err(|error| match error {
    LockError::Held => RunError::Locked { path },
    LockError::Io(source) => RunError::Lock { path, source },
  })?;
  let before = comlog::read(&dir.comlog())?.entries;
  if comlog::began(&before) || comlog::verdict(&before).is_some() {
    return Err(RunError::RanBefore { path: dir.comlog() });
  }
  let pid = dir.pid();
  if let Err(error) = write_durably(&pid, process::id().to_string().as_bytes()) {
    eprintln!("cymgr: cannot write its pid {}: {error}", pid.display());
  }
  let ran = run(dir, &spec, &HostLenses);
  peak::record_peak(dir, &spec.job);
  ran
}

/// Why a process cannot take a lock ([`take_lock`]).
#[derive(Debug)]
pub enum LockError {
  /// Another process holds the lock.
  Held,
  /// The lock cannot be opened or taken.
  Io(io::Error),
}

/// Takes the lock at `path`, which this process holds while the file is
/// open: the one way in which a cybrid takes its state directory's lock
/// ([`StateDir::lock`](crate::host::registry::StateDir::lock)) and a cymgr
/// its job's ([`JobDir::lock`]). The lock goes when the process exits, in
/// whatever way it exits. A busy lock is tried again every `POLL` until
/// `patience` ends.
pub fn take_lock(path: &Path, patience: Duration) -> Result<File, LockError> {
  let file = OpenOptions::new()
    .create(true)
    .truncate(false)
    .write(true)
    .open(path)
    .map_err(LockError::Io)?;
  let deadline = Instant::now() + patience;
  loop {
    match file.try_lock() {
      Ok(()) => return Ok(file),
      Err(TryLockError::WouldBlock) if Instant::now() < deadline => thread::sleep(POLL),
      Err(TryLockError::WouldBlock) => return Err(LockError::Held),
      Err(TryLockError::Error(source)) => return Err(LockError::Io(source)),
    }
  }
}

/// Runs a job to its end, and gives its verdict and what the verdict rests
/// on. Each event of the job goes in the comlog in the job's directory.
///
/// An error stops the job: each task that still runs gets SIGKILL first.
pub fn run(dir: &JobDir, spec: &JobSpec, lens: &dyn Lens) -> Result<Folded, RunError> {
  spec.check()?;
  let plan: BTreeMap<TaskPath, PlannedTask<'_>> = spec
    .work
    .plan()?
    .into_iter()
    .map(|task| (task.path, task))
    .collect();
  let mut machine = Machine::new(&spec.work, spec.rules)?;
  let (mut comlog, held) = Comlog::open(&dir.comlog())?;
  if let Some(torn) = held.torn {
    eprintln!(
      "cymgr: a crash left a torn last line of {} bytes in the comlog {}, and it is cut",
      torn.bytes,
      dir.comlog().display()
    );
  }
  let clock = Clock(Instant::now());
  let mut tasks = Tasks::default();
  // A cancel that the host wrote before this cymgr began goes in first, so
  // the job starts no task: the machine ends each one as not run.
  let mut inbox = VecDeque::new();
  let mut cancel_seen = false;
  if let Some(ask) = dir.read_cancel()? {
    cancel_seen = true;
    inbox.push_back((Input::Cancel { by: ask.by }, clock.now()));
  }
  inbox.push_back((first_input(spec, &held.entries), clock.now()));
  loop {
    while let Some((input, at)) = inbox.pop_front() {
      for action in machine.on(input, at)? {
        match action {
          Action::Spawn { task } => {
            let planned = plan.get(&task).ok_or(RunError::Unplanned { task })?;
            let input = tasks.spawn(dir, spec, planned);
            inbox.push_back((input, clock.now()));
          }
          Action::Term { task } => tasks.signal(task, Signal::TERM)?,
          Action::Kill { task } => tasks.signal(task, Signal::KILL)?,
          Action::Record(kind) => comlog.append(wall_clock(), kind)?,
          Action::Finish(folded) => return Ok(folded),
        }
      }
    }
    thread::sleep(pause(machine.next_wake(), clock.now()));
    let now = clock.now();
    for (task, status) in tasks.exited()? {
      let planned = plan.get(&task).ok_or(RunError::Unplanned { task })?;
      let input = tasks.reap(dir, planned, status, lens, spec)?;
      inbox.push_back((input, now));
    }
    if !cancel_seen && let Some(ask) = dir.read_cancel()? {
      cancel_seen = true;
      inbox.push_back((Input::Cancel { by: ask.by }, now));
    }
    if machine.next_wake().is_some_and(|wake| wake <= now) {
      inbox.push_back((Input::Tick, now));
    }
  }
}

/// The first input of a job: `Begin` when the comlog's `entries` hold the
/// host's `WorkspaceReady` entry, by the one rule of
/// [`comlog::workspace_ready`]. Otherwise the host did not make the
/// workspace, and the machine ends each task as a host fault.
fn first_input(spec: &JobSpec, entries: &[comlog::Entry]) -> Input {
  if comlog::workspace_ready(entries) {
    return Input::Begin;
  }
  Input::WorkspaceFailed {
    detail: Untrusted::from_text(&format!(
      "the host did not make the workspace {}, and cybrid's log says why",
      spec.workspace.display()
    )),
  }
}

/// How long to sleep before the next look: until the machine's next wake,
/// and never longer than [`POLL`].
fn pause(wake: Option<Millis>, now: Millis) -> Duration {
  wake.map_or(POLL, |wake| {
    Duration::from_millis(wake.0.saturating_sub(now.0)).min(POLL)
  })
}

/// The machine's clock: the time since the job began.
struct Clock(Instant);

impl Clock {
  fn now(&self) -> Millis {
    Millis(u64::try_from(self.0.elapsed().as_millis()).unwrap_or(u64::MAX))
  }
}

/// The time now, for an entry of the comlog, and for a client's sample,
/// eg cybri-top's.
pub fn wall_clock() -> Timestamp {
  let unix_ms = match SystemTime::now().duration_since(UNIX_EPOCH) {
    Ok(since) => i64::try_from(since.as_millis()).unwrap_or(i64::MAX),
    Err(before) => i64::try_from(before.duration().as_millis()).map_or(i64::MIN, |ms| -ms),
  };
  Timestamp { unix_ms }
}

/// The processes of the tasks that run now, by task.
#[derive(Default)]
struct Tasks {
  running: BTreeMap<TaskPath, Child>,
  /// The scrubber of each running task that got a secret.
  scrubbers: BTreeMap<TaskPath, Scrubber>,
}

impl Tasks {
  /// Starts a task's process, and gives the machine's input: `Started`, or
  /// `SpawnFailed` with what went wrong.
  fn spawn(&mut self, dir: &JobDir, spec: &JobSpec, task: &PlannedTask<'_>) -> Input {
    match start(&dir.task(task.path), spec, task) {
      Ok((child, scrubber)) => {
        self.running.insert(task.path, child);
        if let Some(scrubber) = scrubber {
          self.scrubbers.insert(task.path, scrubber);
        }
        Input::Started { task: task.path }
      }
      Err(error) => Input::SpawnFailed {
        task: task.path,
        detail: Untrusted::from_text(&error.to_string()),
      },
    }
  }

  /// Sends a signal to a task's process group.
  fn signal(&self, task: TaskPath, signal: Signal) -> Result<(), RunError> {
    let child = self
      .running
      .get(&task)
      .ok_or(RunError::NoProcess { task })?;
    signal_group(Pid::from_child(child), signal).map_err(|source| RunError::Signal { task, source })
  }

  /// The tasks whose process has exited, in the order of the work, with how
  /// each ended. The processes are not reaped yet, so each process group
  /// keeps its id until its task is reaped.
  fn exited(&self) -> Result<Vec<(TaskPath, ExitStatus)>, RunError> {
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    let mut out = Vec::new();
    for (&task, child) in &self.running {
      let found =
        waitid(WaitId::Pid(Pid::from_child(child)), options).map_err(|errno| RunError::Wait {
          task,
          source: errno.into(),
        })?;
      if let Some(found) = found {
        out.push((task, exit_status(task, &found)?));
      }
    }
    Ok(out)
  }

  /// Reaps a task whose process has exited, and gives the machine's input.
  /// First the exit status goes on disk. Then SIGKILL goes to the rest of
  /// the process group, the process is reaped, the logs are sealed, and the
  /// lens reads the stdout.
  fn reap(
    &mut self,
    dir: &JobDir,
    task: &PlannedTask<'_>,
    status: ExitStatus,
    lens: &dyn Lens,
    spec: &JobSpec,
  ) -> Result<Input, RunError> {
    let path = task.path;
    let files = dir.task(path);
    let written = serde_json::to_vec(&status)
      .map_err(io::Error::other)
      .and_then(|json| write_durably(&files.status(), &json));
    let child = self
      .running
      .get_mut(&path)
      .ok_or(RunError::NoProcess { task: path })?;
    signal_group(Pid::from_child(child), Signal::KILL)
      .map_err(|source| RunError::Signal { task: path, source })?;
    child
      .wait()
      .map_err(|source| RunError::Wait { task: path, source })?;
    self.running.remove(&path);
    let scrubber = self.scrubbers.remove(&path);
    let (kept, read) = keep(&files, task, lens, spec, scrubber.as_ref(), written)
      .unwrap_or_else(|fault| (fault, LensRead::default()));
    Ok(Input::Exited {
      task: path,
      status,
      kept,
      counts: read.counts,
      seal: read.seal.map(Box::new),
    })
  }
}

impl Drop for Tasks {
  /// Stops each task that still runs, eg when the job stops on an error, so
  /// that no process is left that nothing watches.
  fn drop(&mut self) {
    for (&task, child) in &mut self.running {
      stop(task, child);
    }
  }
}

/// Why a task's process did not start. The machine ends the task as a host
/// fault, with this text as the detail.
#[derive(Debug, thiserror::Error)]
enum StartError {
  /// A file or a directory of the task could not be made.
  #[error("cannot make {path}: {source}")]
  Make { path: PathBuf, source: io::Error },
  /// The launcher could not start.
  #[error("cannot start {program}: {source}")]
  Spawn { program: PathBuf, source: io::Error },
  /// The process started, but its pid could not go on disk, so cymgr
  /// stopped it.
  #[error("cannot write {path}: {source}")]
  Pid { path: PathBuf, source: io::Error },
  /// A secret that the task's verb names cannot be given to it.
  #[error(transparent)]
  Secret(#[from] SecretError),
  /// The process started, but it could not take its secrets, so cymgr
  /// stopped it.
  #[error("cannot give the task its secrets: {source}")]
  Pipe { source: io::Error },
}

/// Starts one task's process, puts its pid on disk, then hands it the
/// secrets that its verb names on its stdin, and closes it. A task with no
/// secret has no stdin. The pipe of the secrets is made before the process
/// starts, so a task whose secrets cywkr would refuse does not start.
fn start(
  files: &TaskDir,
  spec: &JobSpec,
  task: &PlannedTask<'_>,
) -> Result<(Child, Option<Scrubber>), StartError> {
  let tmp = files.tmp();
  fs::create_dir_all(&tmp).map_err(|source| StartError::Make {
    path: tmp.clone(),
    source,
  })?;
  let stdout = create(&files.log(Stream::Stdout))?;
  let stderr = create(&files.log(Stream::Stderr))?;
  let carried = spec
    .secrets
    .as_ref()
    .zip(spec.secrets_of(task.verb))
    .map(|(secrets, carried)| secrets::values(&secrets.dir, carried))
    .transpose()?;
  let pipe = carried.as_deref().map(secrets::pipe).transpose()?;
  let (program, args) = spec.argv(task, &tmp);
  let mut child = Command::new(program)
    .args(args)
    .env_clear()
    .current_dir(&spec.workspace)
    .stdin(if pipe.is_some() {
      Stdio::piped()
    } else {
      Stdio::null()
    })
    .stdout(stdout)
    .stderr(stderr)
    .process_group(0)
    .spawn()
    .map_err(|source| StartError::Spawn {
      program: program.to_owned(),
      source,
    })?;
  let path = files.pid();
  if let Err(source) = write_durably(&path, child.id().to_string().as_bytes()) {
    stop(task.path, &mut child);
    return Err(StartError::Pid { path, source });
  }
  if let Some(bytes) = &pipe
    && let Err(source) = hand(&mut child, bytes)
  {
    stop(task.path, &mut child);
    return Err(StartError::Pipe { source });
  }
  Ok((child, carried.as_deref().map(secrets::scrubber)))
}

/// Writes the secrets on the task's stdin, and closes it.
fn hand(child: &mut Child, bytes: &[u8]) -> io::Result<()> {
  let Some(mut stdin) = child.stdin.take() else {
    return Err(io::Error::other("the process has no stdin"));
  };
  stdin.write_all(bytes)
}

fn create(path: &Path) -> Result<File, StartError> {
  File::create(path).map_err(|source| StartError::Make {
    path: path.to_owned(),
    source,
  })
}

/// Writes a small file, and returns when the file and its name in its
/// directory are on disk.
pub(crate) fn write_durably(path: &Path, bytes: &[u8]) -> io::Result<()> {
  let mut file = File::create(path)?;
  file.write_all(bytes)?;
  file.sync_all()?;
  sync_dir_of(path)
}

/// Replaces the file at `path` whole, and returns when the new file and its
/// name are on disk. `write` fills a new file at `part`, beside it, which is
/// synced and then takes the name. So a read finds the old file or the new
/// one, never part of either, and a crash leaves one of them whole. A write
/// that fails leaves the old file as it was. Each part of a job that
/// replaces a file replaces it here.
pub(crate) fn replace_durably(
  path: &Path,
  part: &Path,
  write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
  let mut file = File::create(part)?;
  write(&mut file)?;
  file.sync_all()?;
  fs::rename(part, path)?;
  sync_dir_of(path)
}

/// Syncs the directory that holds the file at `path`, so that the file's
/// name in it is on disk.
fn sync_dir_of(path: &Path) -> io::Result<()> {
  let dir = match path.parent() {
    Some(dir) if !dir.as_os_str().is_empty() => dir,
    _ => Path::new("."),
  };
  File::open(dir)?.sync_all()
}

/// Whether a signal to a process group whose processes are all zombies
/// fails with EPERM. macOS does this. Linux sends the signal, which no
/// zombie gets, and gives no error.
const ZOMBIES_REFUSE_SIGNALS: bool = cfg!(target_os = "macos");

/// Sends a signal to each process in the group that `leader` leads.
fn signal_group(leader: Pid, signal: Signal) -> io::Result<()> {
  signal_outcome(
    kill_process_group(leader, signal),
    ZOMBIES_REFUSE_SIGNALS,
    || leader_has_exited(leader),
  )
}

/// What the result of a signal to a task's process group means.
///
/// ESRCH means that no process is left in the group. Where zombies refuse
/// signals, EPERM after the leader has exited means that each process left
/// in the group is a zombie, which no signal can reach. Any other EPERM
/// means that a live process refused the signal, eg a set-user-ID program,
/// and it is an error, so that the job does not wait for that process.
///
/// One case is not told apart: on macOS, a live set-user-ID process in a
/// group whose leader has exited. The threat model covers it (T6).
fn signal_outcome(
  sent: Result<(), Errno>,
  zombies_refuse: bool,
  leader_exited: impl Fn() -> io::Result<bool>,
) -> io::Result<()> {
  match sent {
    Ok(()) | Err(Errno::SRCH) => Ok(()),
    Err(Errno::PERM) if zombies_refuse => {
      if leader_exited()? {
        Ok(())
      } else {
        Err(Errno::PERM.into())
      }
    }
    Err(errno) => Err(errno.into()),
  }
}

/// Whether the leader's process has exited and waits to be reaped. It reaps
/// nothing.
fn leader_has_exited(leader: Pid) -> io::Result<bool> {
  let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
  Ok(waitid(WaitId::Pid(leader), options)?.is_some())
}

/// Kills a task's whole process group and reaps its process. It has no
/// caller to give an error to, so it reports one on stderr.
fn stop(task: TaskPath, child: &mut Child) {
  match signal_group(Pid::from_child(child), Signal::KILL) {
    Ok(()) => {
      if let Err(error) = child.wait() {
        eprintln!("cymgr: cannot reap task {task}: {error}");
      }
    }
    Err(error) => eprintln!("cymgr: cannot kill task {task}: {error}"),
  }
}

/// How a process ended, from what `waitid` found.
fn exit_status(task: TaskPath, found: &WaitIdStatus) -> Result<ExitStatus, RunError> {
  match (found.exit_status(), found.terminating_signal()) {
    (Some(code), _) => Ok(ExitStatus::Code(code)),
    (None, Some(signal)) => Ok(ExitStatus::Signal(signal)),
    (None, None) => Err(RunError::Status { task }),
  }
}

/// What the coordinator keeps of a task whose process group is gone. A task
/// that got a secret first has each form of it taken out of its logs, so the
/// seals, the lens, and each later read see no value. Then come the seals of
/// its logs, what its lens reads of its stdout, and a scrubbed copy of each
/// `.errors` file that its seal lines name. A failure gives a fault,
/// which ends the task as a host fault. A `.errors` file that the host cannot
/// keep is none: its gate's row says why.
fn keep(
  files: &TaskDir,
  task: &PlannedTask<'_>,
  lens: &dyn Lens,
  spec: &JobSpec,
  scrubber: Option<&Scrubber>,
  status: io::Result<()>,
) -> Result<(Kept, LensRead), Kept> {
  status.map_err(|error| fault(HostFault::Disk, "write", &files.status(), &error))?;
  let stdout_path = files.log(Stream::Stdout);
  let stderr_path = files.log(Stream::Stderr);
  if let Some(scrubber) = scrubber {
    for path in [&stdout_path, &stderr_path] {
      scrubber
        .rewrite(path)
        .map_err(|error| fault(HostFault::Log, "take the secrets out of", path, &error))?;
    }
  }
  let stdout =
    seal_file(&stdout_path).map_err(|error| fault(HostFault::Log, "seal", &stdout_path, &error))?;
  let stderr =
    seal_file(&stderr_path).map_err(|error| fault(HostFault::Log, "seal", &stderr_path, &error))?;
  let mut read = match task.lens {
    Some(name) => lens
      .read(name, &spec.work.workspace.rev, &stdout_path)
      .map_err(|error| {
        fault(
          HostFault::Log,
          "read through its lens",
          &stdout_path,
          &error,
        )
      })?,
    None => LensRead::default(),
  };
  if let Some(seal) = &mut read.seal {
    for (at, (gate, path)) in seal.row.gates.iter_mut().zip(&read.errors).enumerate() {
      gate.errors_file = path
        .as_deref()
        .map(|path| errors::keep(&spec.workspace, path, &files.errors_file(at), scrubber));
    }
  }
  Ok((Kept::Logs { stdout, stderr }, read))
}

fn fault(kind: HostFault, what: &str, path: &Path, error: &io::Error) -> Kept {
  Kept::Fault {
    fault: kind,
    detail: Untrusted::from_text(&format!("cannot {what} {}: {error}", path.display())),
  }
}

// AT-55cd5c82.1: these tests prove AC-55cd5c82.1. Each task runs with no
// shell (a_task_s_arguments_reach_its_program_and_no_shell_reads_them), in a
// process group of its own (a_task_runs_in_a_process_group_of_its_own), and
// under a bound (a_task_past_its_bound_gets_sigterm_and_ends_as_bound). Its
// log and its exit status are on disk before the fold
// (a_task_that_fails_leaves_its_status_on_disk_and_its_events_in_order).
#[cfg(test)]
mod tests {
  use crate::model::event::EventKind;
  use crate::model::ids::{IdentityName, VerbName};
  use crate::model::state::{NotRun, TaskEnd};
  use crate::model::verdict::{Verdict, fold};
  use crate::model::work::{Does, OnFail, Run, Step};

  use std::collections::BTreeSet;

  use super::*;
  use crate::job::comlog;
  use crate::job::files::{CancelAsk, Program, TMPDIR};
  use crate::job::testdir::{self, TestDir, spec, step};
  use crate::lens::seal;
  use crate::model::calls::Side;
  use crate::model::lines::Ends;
  use crate::model::seal::{GateName, SealMark};
  use crate::model::{LensName, TestCounts};
  use crate::wire::budget::Budget;

  /// The task of a work of one step.
  const FIRST: TaskPath = TaskPath::Step { step: 0 };

  /// How long a test waits for a process that should be gone.
  const PATIENCE: Duration = Duration::from_secs(10);

  /// A step that prints `text`, which `lens` reads.
  fn printed_step(text: &str, lens: LensName) -> Step {
    Step {
      does: Does::Run(Run {
        verb: VerbName::parse("printf").unwrap(),
        args: vec!["%s".to_owned(), text.to_owned()],
        bound: None,
        lens: Some(lens),
      }),
      on_fail: OnFail::Stop,
    }
  }

  /// A step that prints `text`, which the TAP lens reads.
  fn tap_step(text: &str) -> Step {
    printed_step(text, LensName::Tap)
  }

  /// A job's directory as the host leaves it for cymgr: its comlog holds
  /// the host's `WorkspaceReady` entry for the revision of [`spec`].
  fn job_dir(dir: &TestDir) -> JobDir {
    let job = bare_job_dir(dir);
    let (mut log, _) = Comlog::open(&job.comlog()).unwrap();
    log.append(wall_clock(), ready()).unwrap();
    job
  }

  /// The host's entry that the workspace of [`spec`] is ready.
  fn ready() -> EventKind {
    EventKind::WorkspaceReady {
      rev: testdir::rev(),
    }
  }

  /// A job's directory whose comlog has no entry, as the host leaves it
  /// when it could not make the job's workspace.
  fn bare_job_dir(dir: &TestDir) -> JobDir {
    let root = dir.path().join("job");
    fs::create_dir_all(&root).unwrap();
    JobDir::new(root)
  }

  fn kinds(job: &JobDir) -> Vec<EventKind> {
    let contents = comlog::read(&job.comlog()).unwrap();
    assert_eq!(contents.torn, None);
    contents
      .entries
      .into_iter()
      .map(|entry| entry.kind)
      .collect()
  }

  fn task_ends(job: &JobDir) -> Vec<(TaskPath, TaskEnd)> {
    kinds(job)
      .into_iter()
      .filter_map(|kind| match kind {
        EventKind::TaskEnded { task, end, .. } => Some((task, end)),
        _ => None,
      })
      .collect()
  }

  fn status(job: &JobDir) -> ExitStatus {
    serde_json::from_slice(&fs::read(job.task(FIRST).status()).unwrap()).unwrap()
  }

  /// Waits until no process has the pid, and says if it is gone.
  fn gone(pid: Pid) -> bool {
    let deadline = Instant::now() + PATIENCE;
    while rustix::process::test_kill_process(pid).is_ok() && Instant::now() < deadline {
      thread::sleep(POLL);
    }
    rustix::process::test_kill_process(pid) == Err(Errno::SRCH)
  }

  fn pid_in(path: &Path) -> Pid {
    let text = fs::read_to_string(path).unwrap();
    Pid::from_raw(text.trim().parse().unwrap()).unwrap()
  }

  #[test]
  fn a_task_s_arguments_reach_its_program_and_no_shell_reads_them() {
    let dir = TestDir::new("run-echo");
    let args = ["$HOME", "a;b", "*", "`id`", "$(id)", "two words"];
    let spec = spec(&dir, vec![step("echo", &args, None)]);
    let job = job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    assert_eq!(folded.verdict, Verdict::Pass, "{:?}", task_ends(&job));
    let stdout = job.task(FIRST).log(Stream::Stdout);
    assert_eq!(
      fs::read_to_string(&stdout).unwrap(),
      format!("{}\n", args.join(" "))
    );
    let seal = kinds(&job).into_iter().find_map(|kind| match kind {
      EventKind::LogSealed {
        task,
        stream: Stream::Stdout,
        seal,
      } if task == FIRST => Some(seal),
      _ => None,
    });
    assert_eq!(seal, Some(seal_file(&stdout).unwrap()));
  }

  #[test]
  fn a_task_s_environment_is_its_pairs_and_its_tmpdir_and_nothing_else() {
    let dir = TestDir::new("run-env");
    // This launcher keeps the environment it gets, so the task shows what
    // cymgr gives the launcher.
    let spec = JobSpec {
      launcher: Program {
        path: PathBuf::from("/usr/bin/env"),
        args: vec![],
      },
      ..spec(&dir, vec![step("env", &[], None)])
    };
    let job = job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    assert_eq!(folded.verdict, Verdict::Pass, "{:?}", task_ends(&job));
    let files = job.task(FIRST);
    let mut got: Vec<String> = fs::read_to_string(files.log(Stream::Stdout))
      .unwrap()
      .lines()
      .map(str::to_owned)
      .collect();
    got.sort();
    let mut want: Vec<String> = spec
      .env
      .iter()
      .map(|(name, value)| format!("{name}={value}"))
      .chain([format!("{TMPDIR}={}", files.tmp().display())])
      .collect();
    want.sort();
    assert_eq!(got, want);
  }

  #[test]
  fn a_task_runs_in_a_process_group_of_its_own() {
    let dir = TestDir::new("run-pgid");
    let spec = spec(&dir, vec![step("sh", &["-c", "ps -o pgid= -p $$"], None)]);
    let job = job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    assert_eq!(folded.verdict, Verdict::Pass, "{:?}", task_ends(&job));
    let files = job.task(FIRST);
    let pgid = fs::read_to_string(files.log(Stream::Stdout)).unwrap();
    assert_eq!(pgid.trim(), fs::read_to_string(files.pid()).unwrap());
  }

  #[test]
  fn a_task_past_its_bound_gets_sigterm_and_ends_as_bound() {
    let dir = TestDir::new("run-bound");
    let (bound, sleep) = (1, 30);
    let seconds = sleep.to_string();
    let spec = spec(&dir, vec![step("sleep", &[seconds.as_str()], Some(bound))]);
    let job = job_dir(&dir);
    let began = Instant::now();

    let folded = run(&job, &spec, &HostLenses).unwrap();

    let took = began.elapsed();
    assert!(took >= Duration::from_secs(bound), "{took:?}");
    assert!(took < Duration::from_secs(sleep), "{took:?}");
    assert_eq!(task_ends(&job), [(FIRST, TaskEnd::Bound)]);
    assert_eq!(status(&job), ExitStatus::Signal(Signal::TERM.as_raw()));
    assert_eq!(folded.verdict, Verdict::Incomplete);
  }

  #[test]
  fn a_cancel_stops_a_running_task_and_the_comlog_names_who_asked() {
    let dir = TestDir::new("run-cancel");
    let sleep = 30;
    let seconds = sleep.to_string();
    let spec = spec(&dir, vec![step("sleep", &[seconds.as_str()], None)]);
    let job = job_dir(&dir);
    let by = IdentityName::parse("core").unwrap();
    let asker = {
      let (job, by) = (job.clone(), by.clone());
      thread::spawn(move || {
        let deadline = Instant::now() + PATIENCE;
        while !job.task(FIRST).pid().exists() && Instant::now() < deadline {
          thread::sleep(POLL);
        }
        job.write_cancel(&CancelAsk { by }).unwrap();
      })
    };

    let began = Instant::now();

    let folded = run(&job, &spec, &HostLenses).unwrap();
    let took = began.elapsed();
    asker.join().unwrap();

    assert!(took < Duration::from_secs(sleep), "{took:?}");
    assert_eq!(task_ends(&job), [(FIRST, TaskEnd::Cancelled)]);
    assert_eq!(status(&job), ExitStatus::Signal(Signal::TERM.as_raw()));
    assert!(kinds(&job).contains(&EventKind::CancelAsked { by }));
    assert_eq!(folded.verdict, Verdict::Incomplete);
  }

  #[test]
  fn a_cancel_on_disk_before_cymgr_begins_ends_each_task_as_not_run() {
    let dir = TestDir::new("run-cancel-first");
    let steps = vec![step("true", &[], None), step("true", &[], None)];
    let spec = spec(&dir, steps);
    let job = job_dir(&dir);
    let by = IdentityName::parse("core").unwrap();
    job.write_cancel(&CancelAsk { by: by.clone() }).unwrap();

    let folded = run(&job, &spec, &HostLenses).unwrap();

    let not_run = TaskEnd::NotRun {
      why: NotRun::JobCancelled,
    };
    let second = TaskPath::Step { step: 1 };
    assert_eq!(
      task_ends(&job),
      [(FIRST, not_run.clone()), (second, not_run)]
    );
    assert!(!job.task(FIRST).pid().exists(), "a task started");
    let kinds = kinds(&job);
    assert!(
      !kinds
        .iter()
        .any(|kind| matches!(kind, EventKind::TaskStarted { .. })),
      "{kinds:?}"
    );
    assert!(kinds.contains(&EventKind::CancelAsked { by }));
    assert_eq!(folded.verdict, Verdict::Incomplete);
  }

  #[test]
  fn a_task_that_fails_leaves_its_status_on_disk_and_its_events_in_order() {
    let dir = TestDir::new("run-false");
    let spec = spec(&dir, vec![step("false", &[], None)]);
    let job = job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    let ExitStatus::Code(code) = status(&job) else {
      panic!("{:?}", status(&job));
    };
    assert_ne!(code, 0);
    let kinds = kinds(&job);
    let took = kinds.iter().find_map(|kind| match kind {
      EventKind::TaskEnded { took, .. } => Some(*took),
      _ => None,
    });
    let files = job.task(FIRST);
    let want = vec![
      ready(),
      EventKind::TaskStarted { task: FIRST },
      EventKind::LogSealed {
        task: FIRST,
        stream: Stream::Stdout,
        seal: seal_file(&files.log(Stream::Stdout)).unwrap(),
      },
      EventKind::LogSealed {
        task: FIRST,
        stream: Stream::Stderr,
        seal: seal_file(&files.log(Stream::Stderr)).unwrap(),
      },
      EventKind::TaskEnded {
        task: FIRST,
        end: TaskEnd::Exited { code },
        took: took.unwrap(),
        counts: None,
        seal: None,
      },
      EventKind::JobEnded {
        verdict: Verdict::Fail,
      },
    ];
    assert_eq!(kinds, want);
    assert_eq!(folded.verdict, Verdict::Fail);
  }

  #[test]
  fn the_comlog_folds_again_to_the_verdict_of_the_run() {
    let dir = TestDir::new("run-refold");
    let spec = spec(
      &dir,
      vec![step("true", &[], None), step("false", &[], None)],
    );
    let job = job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    let contents = comlog::read(&job.comlog()).unwrap();
    assert_eq!(contents.torn, None);
    let ends = comlog::ends(&contents.entries);
    assert_eq!(fold(&spec.work.plan().unwrap(), &ends), folded);
  }

  #[test]
  fn what_is_left_of_a_task_s_process_group_is_killed_when_the_task_exits() {
    let dir = TestDir::new("run-group");
    let spec = spec(&dir, vec![step("sh", &["-c", "sleep 30 & echo $!"], None)]);
    let job = job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    assert_eq!(folded.verdict, Verdict::Pass, "{:?}", task_ends(&job));
    assert!(gone(pid_in(&job.task(FIRST).log(Stream::Stdout))));
  }

  #[test]
  fn a_launcher_that_does_not_exist_ends_the_task_as_a_host_fault() {
    let dir = TestDir::new("run-no-launcher");
    let spec = JobSpec {
      launcher: Program {
        path: dir.path().join("no-such-cywkr"),
        args: vec![],
      },
      ..spec(&dir, vec![step("true", &[], None)])
    };
    let job = job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    assert!(
      matches!(
        task_ends(&job).as_slice(),
        [(task, TaskEnd::HostFault { fault: HostFault::Spawn, .. })] if *task == FIRST
      ),
      "{:?}",
      task_ends(&job)
    );
    assert_eq!(folded.verdict, Verdict::Error);
  }

  /// The detail of each task's end, when each task ended as a host fault of
  /// the workspace.
  fn workspace_faults(job: &JobDir) -> Vec<String> {
    task_ends(job)
      .into_iter()
      .map(|(task, end)| match end {
        TaskEnd::HostFault {
          fault: HostFault::Workspace,
          detail,
        } => detail.as_str().to_owned(),
        other => panic!("task {task} ended as {other:?}"),
      })
      .collect()
  }

  // AT-81f8306a.155: cymgr begins a job only on its comlog's WorkspaceReady
  // entry (I87f041b). A directory at the workspace's path, with files in
  // it, as a make that failed can leave, does not begin the job: each task
  // ends as a host fault of the workspace, whose detail names the path, and
  // no task runs.
  #[test]
  fn a_job_whose_comlog_has_no_workspace_ready_entry_ends_each_task_as_a_host_fault() {
    let dir = TestDir::new("run-not-ready");
    let steps = vec![step("true", &[], None), step("true", &[], None)];
    let spec = spec(&dir, steps);
    fs::write(
      spec.workspace.join("half"),
      "a make that failed left this\n",
    )
    .unwrap();
    let job = bare_job_dir(&dir);

    let folded = run(&job, &spec, &HostLenses).unwrap();

    let details = workspace_faults(&job);
    assert_eq!(details.len(), spec.work.plan().unwrap().len());
    let path = spec.workspace.display().to_string();
    assert!(
      details.iter().all(|detail| detail.contains(&path)),
      "{details:?}"
    );
    assert!(!job.task(FIRST).root().exists());
    assert_eq!(folded.verdict, Verdict::Error);
  }

  #[test]
  fn esrch_is_no_error_and_another_errno_is_an_error() {
    let never = || -> io::Result<bool> { panic!("the leader is not looked at") };
    assert!(signal_outcome(Ok(()), true, never).is_ok());
    assert!(signal_outcome(Err(Errno::SRCH), true, never).is_ok());
    let error = signal_outcome(Err(Errno::INVAL), true, never).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(Errno::INVAL.raw_os_error()));
  }

  #[test]
  fn eperm_is_no_error_only_where_zombies_refuse_and_the_leader_has_exited() {
    let perm = Some(Errno::PERM.raw_os_error());
    assert!(signal_outcome(Err(Errno::PERM), true, || Ok(true)).is_ok());
    let alive = signal_outcome(Err(Errno::PERM), true, || Ok(false)).unwrap_err();
    assert_eq!(alive.raw_os_error(), perm);
    let elsewhere = signal_outcome(Err(Errno::PERM), false, || Ok(true)).unwrap_err();
    assert_eq!(elsewhere.raw_os_error(), perm);
  }

  #[test]
  fn a_failed_look_at_the_leader_is_an_error() {
    const LOOK: &str = "the look at the leader failed";
    let failed = signal_outcome(Err(Errno::PERM), true, || Err(io::Error::other(LOOK)));
    assert_eq!(failed.unwrap_err().to_string(), LOOK);
  }

  /// Waits until the process has exited, and reaps nothing. Says if it has
  /// exited.
  fn exits(pid: Pid) -> bool {
    let exited = || leader_has_exited(pid).is_ok_and(|exited| exited);
    let deadline = Instant::now() + PATIENCE;
    while !exited() && Instant::now() < deadline {
      thread::sleep(POLL);
    }
    exited()
  }

  #[test]
  fn a_leader_has_exited_when_it_is_gone_and_before_it_is_reaped() {
    let mut child = Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let pid = Pid::from_child(&child);
    let while_running = leader_has_exited(pid);
    child.kill().unwrap();
    let once_gone = exits(pid);
    child.wait().unwrap();

    assert!(!while_running.unwrap());
    assert!(once_gone);
  }

  #[test]
  fn an_error_stops_the_job_and_kills_each_task_that_still_runs() {
    let dir = TestDir::new("run-bad-cancel");
    let spec = spec(&dir, vec![step("sleep", &["30"], None)]);
    let job = job_dir(&dir);
    let writer = {
      let job = job.clone();
      thread::spawn(move || {
        let deadline = Instant::now() + PATIENCE;
        while !job.task(FIRST).pid().exists() && Instant::now() < deadline {
          thread::sleep(POLL);
        }
        fs::write(job.cancel(), "not a cancel").unwrap();
      })
    };

    let result = run(&job, &spec, &HostLenses);
    writer.join().unwrap();

    assert!(
      matches!(result, Err(RunError::Cancel(CancelError::Parse { .. }))),
      "{result:?}"
    );
    assert!(gone(pid_in(&job.task(FIRST).pid())));
  }

  #[test]
  fn a_cancel_file_that_is_not_a_cancel_before_cymgr_begins_stops_the_job_with_no_task() {
    let dir = TestDir::new("run-bad-cancel-first");
    let spec = spec(&dir, vec![step("true", &[], None)]);
    let job = job_dir(&dir);
    fs::write(job.cancel(), "not a cancel").unwrap();

    let result = run(&job, &spec, &HostLenses);

    assert!(
      matches!(result, Err(RunError::Cancel(CancelError::Parse { .. }))),
      "{result:?}"
    );
    assert!(!job.task(FIRST).pid().exists(), "a task started");
  }

  // AT-0.50 (STaeb93a7, AC-0.9): cymgr writes its own pid in the job's
  // directory when it has taken the job's lock, so a reader of the job's
  // use finds cymgr.
  #[test]
  fn a_job_runs_from_the_spec_in_its_directory_and_cymgr_writes_its_pid() {
    let dir = TestDir::new("run-dir");
    let spec = spec(&dir, vec![step("true", &[], None)]);
    let job = job_dir(&dir);
    fs::write(job.spec(), serde_json::to_vec(&spec).unwrap()).unwrap();

    let folded = run_dir(&job).unwrap();

    assert_eq!(folded.verdict, Verdict::Pass, "{:?}", task_ends(&job));
    let pid = fs::read_to_string(job.pid()).unwrap();
    assert_eq!(pid, process::id().to_string());
  }

  #[test]
  fn a_spec_that_is_missing_or_not_a_spec_is_refused() {
    let dir = TestDir::new("run-dir-bad");
    let job = job_dir(&dir);
    let before = comlog::read(&job.comlog()).unwrap();
    let missing = run_dir(&job);
    assert!(
      matches!(&missing, Err(RunError::ReadSpec { path, .. }) if *path == job.spec()),
      "{missing:?}"
    );

    fs::write(job.spec(), "{}").unwrap();
    let junk = run_dir(&job);
    assert!(matches!(junk, Err(RunError::ParseSpec { .. })), "{junk:?}");
    assert_eq!(comlog::read(&job.comlog()).unwrap(), before);
  }

  /// A job directory with a spec of one step that runs `true`.
  fn job_with_spec(dir: &TestDir) -> JobDir {
    let spec = spec(dir, vec![step("true", &[], None)]);
    let job = job_dir(dir);
    fs::write(job.spec(), serde_json::to_vec(&spec).unwrap()).unwrap();
    job
  }

  // AT-81f8306a.161: a cymgr whose lock is busy for a moment, as a look at
  // the lock makes it, tries again and runs the job (I204218a).
  #[test]
  fn a_cymgr_whose_lock_a_look_holds_for_a_moment_runs_the_job() {
    let dir = TestDir::new("run-dir-look");
    let job = job_with_spec(&dir);
    let look = File::create(job.lock()).unwrap();
    look.lock_shared().unwrap();
    let released = thread::spawn(move || {
      thread::sleep(LOCK_PATIENCE / 4);
      drop(look);
    });

    let folded = run_dir(&job).unwrap();

    released.join().unwrap();
    assert_eq!(folded.verdict, Verdict::Pass, "{:?}", task_ends(&job));
  }

  // AT-81f8306a.168: a replace puts the new bytes in the file's place whole
  // and leaves no part, and a write that fails leaves the old file as it
  // was (Iaa186fb).
  #[test]
  fn a_replace_puts_the_new_file_in_place_and_a_failed_write_keeps_the_old_one() {
    let dir = TestDir::new("run-replace");
    let path = dir.path().join("file");
    let part = dir.path().join("file.part");
    fs::write(&path, "old\n").unwrap();

    replace_durably(&path, &part, |file| file.write_all(b"new\n")).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
    assert!(!part.exists());

    let failed = replace_durably(&path, &part, |file| {
      file.write_all(b"half")?;
      Err(io::Error::other("the writer failed"))
    });
    assert!(failed.is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
  }

  #[test]
  fn a_second_cymgr_is_refused_while_the_first_holds_the_job_s_lock() {
    let dir = TestDir::new("run-dir-locked");
    let job = job_with_spec(&dir);
    let before = comlog::read(&job.comlog()).unwrap();
    let held = File::create(job.lock()).unwrap();
    held.try_lock().unwrap();

    let second = run_dir(&job);

    assert!(
      matches!(&second, Err(RunError::Locked { path }) if *path == job.lock()),
      "{second:?}"
    );
    assert_eq!(comlog::read(&job.comlog()).unwrap(), before);
  }

  /// The job's lock is free once run_dir returns. Each test of this binary
  /// runs in one process, so a child that another test forks through std's
  /// fork and exec, while run_dir holds the lock, gets a copy of the lock's
  /// open file description, and a flock stays held through that copy until
  /// the child's exec closes it (issue I7c8e874). So the test waits for the
  /// lock as for a process that should be gone, and a lock that is still
  /// held after PATIENCE has a holder that does not go.
  #[test]
  fn the_job_s_lock_is_free_when_cymgr_returns() {
    let dir = TestDir::new("run-dir-free");
    let job = job_with_spec(&dir);

    run_dir(&job).unwrap();

    let lock = File::open(job.lock()).unwrap();
    let deadline = Instant::now() + PATIENCE;
    loop {
      match lock.try_lock() {
        Ok(()) => break,
        Err(TryLockError::WouldBlock) if Instant::now() < deadline => thread::sleep(POLL),
        Err(error) => {
          panic!("the job's lock is held {PATIENCE:?} after run_dir returned: {error:?}")
        }
      }
    }
  }

  #[test]
  fn a_job_whose_comlog_shows_a_task_s_start_is_not_run_again() {
    let dir = TestDir::new("run-dir-again");
    let job = job_with_spec(&dir);
    let (mut log, _) = Comlog::open(&job.comlog()).unwrap();
    log
      .append(wall_clock(), EventKind::TaskStarted { task: FIRST })
      .unwrap();
    let before = kinds(&job);

    let again = run_dir(&job);

    assert!(
      matches!(again, Err(RunError::RanBefore { .. })),
      "{again:?}"
    );
    assert_eq!(kinds(&job), before);
  }

  #[test]
  fn a_task_s_tap_reaches_the_fold_through_the_host_s_lens() {
    let dir = TestDir::new("run-tap");
    let tests: u64 = 3;
    let lines: String = (1..=tests).map(|n| format!("ok {n}\n")).collect();
    let spec = spec(&dir, vec![tap_step(&format!("1..{tests}\n{lines}"))]);
    let job = job_dir(&dir);
    fs::write(job.spec(), serde_json::to_vec(&spec).unwrap()).unwrap();

    let folded = run_dir(&job).unwrap();

    let want = TestCounts {
      planned: Some(tests),
      ok: tests,
      ..TestCounts::default()
    };
    assert_eq!(folded.tests, Some(want), "{:?}", task_ends(&job));
    assert_eq!(folded.verdict, Verdict::Pass);
  }

  // AT-81f8306a.36: cymgr reads a seal task's stdout through the seal lens
  // for the job's revision, the comlog keeps what the lens read with the
  // task's end, and the fold passes the task on its green gate, with the
  // gate's counts as its tests. The lines through the lens are the seal
  // lines (C7).
  #[test]
  fn a_task_s_seal_lines_reach_its_comlog_and_the_fold_through_the_host_s_lens() {
    let dir = TestDir::new("run-seal");
    let mut spec = spec(&dir, Vec::new());
    let rev = spec.work.workspace.rev.clone();
    let passed: u64 = 3;
    let line = |commit: &str| {
      let fields = serde_json::json!({
        "verdict": "green",
        "exit": 0,
        "gate": "SHELL",
        "counts": {"passed": passed, "failed": 0, "skipped": 0},
        "commit": commit,
        "commit_at_close": commit,
      });
      format!("{}{} {fields}", seal::PREFIX, seal::VERSION)
    };
    let children = [line(&"b".repeat(40))];
    let taken = line(&format!("{} +dirty", rev.as_str()));
    let printed = [children[0].as_str(), taken.as_str()];
    spec.work.steps = vec![printed_step(
      &format!("{}\n", printed.join("\n")),
      LensName::DevbinSeal,
    )];
    let job = job_dir(&dir);
    fs::write(job.spec(), serde_json::to_vec(&spec).unwrap()).unwrap();

    let folded = run_dir(&job).unwrap();

    let want = TestCounts {
      planned: Some(passed),
      ok: passed,
      ..TestCounts::default()
    };
    assert_eq!(folded.verdict, Verdict::Pass, "{:?}", task_ends(&job));
    assert_eq!(folded.tests, Some(want));
    let read = kinds(&job)
      .into_iter()
      .find_map(|kind| match kind {
        EventKind::TaskEnded { seal, .. } => seal,
        _ => None,
      })
      .unwrap();
    assert_eq!(read.unread, None);
    assert_eq!(read.row.ignored, u64::try_from(children.len()).unwrap());
    assert_eq!(read.row.marks, BTreeSet::from([SealMark::Dirty]));
    assert_eq!(
      read
        .row
        .gates
        .iter()
        .map(|gate| gate.gate.clone())
        .collect::<Vec<_>>(),
      [GateName::parse("SHELL")]
    );
    let log = job.task(FIRST).log(Stream::Stdout);
    let room = usize::try_from(Budget::DEFAULT.bytes()).unwrap();
    let lines = HostLenses
      .lines(
        &LensName::DevbinSeal,
        &rev,
        &log,
        Ends::new(Side::Start, None, room),
        None,
      )
      .unwrap();
    assert_eq!(lines.held, printed.map(Untrusted::from_text));
  }
}
