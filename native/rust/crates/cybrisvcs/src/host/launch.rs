//! How the host starts a job's cymgr, and how it sees that a cymgr has gone.
//!
//! cymgr holds the job's lock while it runs (`job::run::run_dir`). The host
//! that started a cymgr waits for it through its launcher. A host that
//! starts later, eg after a restart, sees from the lock if a cymgr still
//! runs the job, and waits for the lock.
//!
//! The policy file's `jobs_run_in` chooses the launcher ([`JobsRunIn`]):
//! [`Session`], each job's cymgr a child of cybrid in a session of its own,
//! or [`UserUnit`], each job in a transient unit of the user's systemd.
//! cymgr exits with 0 when its job ran to its end, whatever the verdict. So
//! the wait of each launcher puts a line in cybrid's log when the process
//! that it waits for ends with another status.

use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::host::registry::{RegistryError, StateDir};
use crate::job::files::{CYMGR, JobDir, unit_name};
use crate::model::ids::JobId;

/// The mode of cybrid that runs one job as its cymgr: `cybrid job <dir>`.
/// Each launcher starts it, and cybrid's parse reads it.
pub const JOB_MODE: &str = "job";

/// Why a cymgr did not start.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
  /// An I/O call failed.
  #[error("cannot {what} for the job in {dir}: {source}")]
  Io {
    /// What the call was for.
    what: &'static str,
    /// The job's directory.
    dir: PathBuf,
    /// The error of the call.
    #[source]
    source: io::Error,
  },
}

/// How cybrid starts each job's cymgr: the policy file's `jobs_run_in`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JobsRunIn {
  /// In a session of its own, as a child of cybrid: [`Session`]. It works
  /// on each host, so it is the launcher when the field is not there.
  #[default]
  Session,
  /// In a transient unit of the user's systemd: [`UserUnit`]. Only a Linux
  /// host has it.
  SystemdUser,
}

impl JobsRunIn {
  /// Each way, in the order of its name.
  pub const ALL: [JobsRunIn; 2] = [JobsRunIn::Session, JobsRunIn::SystemdUser];

  /// The way's name, as the policy file's `jobs_run_in` gives it.
  pub const fn as_str(self) -> &'static str {
    match self {
      JobsRunIn::Session => "session",
      JobsRunIn::SystemdUser => "systemd_user",
    }
  }

  /// The way that `name` names, as the policy file gives it.
  pub fn parse(name: &str) -> Option<JobsRunIn> {
    JobsRunIn::ALL.into_iter().find(|way| way.as_str() == name)
  }
}

/// Starts each job's cymgr. cybrid gives its host one launcher.
pub trait Launcher: Send + Sync {
  /// Starts cymgr for the job `job`, whose directory is `dir`, as `cybrid
  /// job <dir>`, and gives back what the host waits on. `memory_max` is the
  /// most bytes of memory that the job can use, its lane's limit, or `None`
  /// for no limit. The doc of each launcher says how cymgr gets its name,
  /// how far the start has gone when it returns, and how it applies the
  /// limit.
  fn start(
    &self,
    job: &JobId,
    dir: &JobDir,
    memory_max: Option<u64>,
  ) -> Result<Box<dyn Started>, LaunchError>;

  /// Gives back what a host waits on for the job `job`, whose directory is
  /// `dir`, when a cymgr that an earlier host started runs it, eg after a
  /// restart. The wait reads how the job ended as the wait after a start
  /// does, so a job's end does not depend on the host that started it.
  fn watch(&self, job: &JobId, dir: &JobDir) -> Box<dyn Started>;
}

/// A cymgr that a launcher started.
pub trait Started: Send {
  /// Waits until the job's cymgr has gone, and says how the job's process
  /// tree ended, as the launcher saw it.
  fn wait(self: Box<Self>) -> io::Result<UnitEnd>;
}

/// How a job's process tree ended, as its launcher saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitEnd {
  /// It ended with no fact of the launcher's own: cymgr's comlog says how
  /// each task ended.
  Ended,
  /// The job reached its limit of memory, and systemd stopped its unit with
  /// the result oom-kill. So each task that ran then ends at the limit.
  MemoryLimit,
}

/// The launcher when the policy's `jobs_run_in` is session, or is not
/// there. cymgr is a child of cybrid, with `argv[0]` `cymgr`, and it puts
/// itself in a session of its own (`job::run::own_session`). So a signal to
/// cybrid's session does not reach the job, and the job goes on when cybrid
/// stops. The start returns when cymgr's process has started. A session
/// applies no limit of memory: the policy's read refuses a lane with a
/// limit when jobs do not run in systemd's user units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
  cybrid: PathBuf,
}

impl Session {
  /// The launcher that starts the cybrid at `cybrid`, which is cybrid's own
  /// path.
  pub fn new(cybrid: impl Into<PathBuf>) -> Self {
    Self {
      cybrid: cybrid.into(),
    }
  }
}

impl Launcher for Session {
  fn start(
    &self,
    job: &JobId,
    dir: &JobDir,
    _: Option<u64>,
  ) -> Result<Box<dyn Started>, LaunchError> {
    let mut command = Command::new(&self.cybrid);
    command.arg0(CYMGR).arg(JOB_MODE).arg(dir.root());
    let cymgr = spawn_logged(dir, &mut command, "start cymgr")?;
    Ok(Box::new(SessionChild {
      cymgr,
      job: job.clone(),
    }))
  }

  /// Waits until no cymgr holds the job's lock. A session has no fact of
  /// its own on how the job ended.
  fn watch(&self, _: &JobId, dir: &JobDir) -> Box<dyn Started> {
    Box::new(Watched { dir: dir.clone() })
  }
}

/// A job whose cymgr an earlier host started in a session: the job's
/// directory, whose lock the wait reads.
struct Watched {
  dir: JobDir,
}

impl Started for Watched {
  fn wait(self: Box<Self>) -> io::Result<UnitEnd> {
    wait_gone(&self.dir)?;
    Ok(UnitEnd::Ended)
  }
}

/// Starts `command` for the job in `dir`, with no input, and with its output
/// and its errors in cymgr's log, which it makes empty first. `what` says
/// what the start is for, if it fails.
fn spawn_logged(
  dir: &JobDir,
  command: &mut Command,
  what: &'static str,
) -> Result<Child, LaunchError> {
  let failed = |what: &'static str| {
    move |source: io::Error| LaunchError::Io {
      what,
      dir: dir.root().to_owned(),
      source,
    }
  };
  let out = File::create(dir.cymgr_log()).map_err(failed("make cymgr's log"))?;
  let err = out.try_clone().map_err(failed("open cymgr's log"))?;
  command
    .stdin(Stdio::null())
    .stdout(out)
    .stderr(err)
    .spawn()
    .map_err(failed(what))
}

/// The line for cybrid's log, in the host's form for a job, when `what`,
/// the process that a launcher waits for to run the job `job`, ended with
/// `status`. Nothing for a success: cymgr gives it when its job ran to its
/// end, whatever the verdict.
fn fault(job: &JobId, what: &str, status: ExitStatus) -> Option<String> {
  (!status.success()).then(|| format!("cybrid: job {job}: {what} ended with {status}"))
}

/// Puts the line of [`fault`] in cybrid's log, if there is one.
fn log_fault(job: &JobId, what: &str, status: ExitStatus) {
  if let Some(line) = fault(job, what, status) {
    eprintln!("{line}");
  }
}

/// A cymgr that [`Session`] started: a child of this process.
struct SessionChild {
  cymgr: Child,
  job: JobId,
}

impl Started for SessionChild {
  fn wait(self: Box<Self>) -> io::Result<UnitEnd> {
    let SessionChild { mut cymgr, job } = *self;
    let status = cymgr.wait()?;
    log_fault(&job, CYMGR, status);
    Ok(UnitEnd::Ended)
  }
}

/// The launcher when the policy's `jobs_run_in` is systemd_user: each job in
/// a transient unit of the user's systemd. A restart of cybrid does not
/// reach the job, because the job is in a unit of its own, and a stop of
/// that unit kills each process of the job, by systemd's default kill mode.
///
/// The unit is named `cymgr-<job id>`, so cymgr stays the name of each
/// job's process (hv's decision 22). The name is unique only in one state
/// directory, because a job's id is its milliseconds and a count. So two
/// cybrids under one user's manager can make the same name at the same
/// time. Then systemd refuses the second unit, and its job ends with its
/// tasks lost. The unit runs `cybrid job <dir>` by cybrid's own path, with
/// no shell, and with no variable of cybrid's own: the unit's environment is
/// the user manager's. `argv[0]` is cybrid's path: systemd-run takes the
/// program's path from the command's first word, and it has no form that
/// sets `argv[0]` apart. Nothing reads `argv[0]`.
///
/// The start returns when systemd-run has started, before the unit runs.
/// systemd-run is cybrid's child while the unit runs, and it exits with the
/// unit's status when the unit has ended. A signal that stops systemd-run,
/// eg at a stop of cybrid, does not stop the unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserUnit {
  cybrid: PathBuf,
}

impl UserUnit {
  /// The launcher that starts the cybrid at `cybrid`, which is cybrid's own
  /// path.
  pub fn new(cybrid: impl Into<PathBuf>) -> Self {
    Self {
      cybrid: cybrid.into(),
    }
  }
}

/// The arguments of systemd-run for the job in `dir`, in the unit `unit`:
/// the user's manager, the unit's name, a wait until it ends, systemd-run's
/// own streams as the unit's, the working directory of cybrid, `MemoryMax`
/// at the job's limit of memory, [`NO_SWAP`], and [`KILL_AT_LIMIT`], if it
/// has one, and the command. So the unit's output and its errors go to
/// cymgr's log, with systemd-run's own lines: the unit's name at the start,
/// and its summary at the end, eg its result and its memory peak, which a
/// record run reads. No lens reads cymgr's log: each task has logs of its
/// own. The unit is not collected when it fails: it stays until the launcher
/// has read its result ([`unit_end_of`]).
fn unit_command(cybrid: &Path, dir: &JobDir, unit: &str, memory_max: Option<u64>) -> Vec<OsString> {
  let mut args = vec![
    OsString::from("--user"),
    OsString::from(format!("--unit={unit}")),
    OsString::from("--wait"),
    OsString::from("--pipe"),
    OsString::from("--same-dir"),
  ];
  if let Some(bytes) = memory_max {
    args.push(OsString::from(format!("--property=MemoryMax={bytes}")));
    args.push(OsString::from(NO_SWAP));
    args.push(OsString::from(KILL_AT_LIMIT));
  }
  args.extend([
    OsString::from("--"),
    cybrid.as_os_str().to_owned(),
    OsString::from(JOB_MODE),
    dir.root().as_os_str().to_owned(),
  ]);
  args
}

/// The property that stops a job with a limit of memory from using swap, so
/// that its limit is a hard limit on every host, and systemd ends it at the
/// limit and does not swap it out (hv's ruling, vc's decision 9).
const NO_SWAP: &str = "--property=MemorySwapMax=0";

/// The property that ends each process of a job's unit together at the job's
/// limit of memory, whatever policy the host has as its default. Under
/// `stop` or `continue`, the kernel ends one process alone, so cymgr can
/// write that its task ended by a signal. Under `kill`, cymgr ends with its
/// tasks and writes no end, so the host writes the limit (issue I49e8d74).
const KILL_AT_LIMIT: &str = "--property=OOMPolicy=kill";

/// The program that asks the user's systemd about a unit, and resets it.
const SYSTEMCTL: &str = "systemctl";

/// How long a host waits for a job's unit to settle after its cymgr has
/// gone. systemd sets the unit's result when each process of the unit has
/// ended, a moment after cymgr lets its lock go.
const UNIT_SETTLE: Duration = Duration::from_secs(10);

/// How often the host asks systemd about a unit that has not settled.
const UNIT_POLL: Duration = Duration::from_millis(100);

/// What systemd says of a job's unit after its cymgr has gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UnitState {
  /// How the job's process tree ended.
  end: UnitEnd,
  /// True for a failed unit, which stays loaded until it is reset.
  failed: bool,
}

/// What `show`, systemd's lines `ActiveState=<state>` and `Result=<result>`
/// for a unit, says of the unit. Nothing while the unit has not settled:
/// it is active, or on its way in or out. A failed unit ended by its
/// result: `oom-kill` is the end at the job's limit of memory, and each
/// other result is no fact of the launcher's own. An inactive unit ended
/// with no fact of the launcher's own: systemd unloads a unit that ended
/// with success, and it gives a unit that it does not know as inactive.
fn unit_state(show: &str) -> Option<UnitState> {
  let value = |key: &str| {
    show
      .lines()
      .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
      .map(str::trim)
  };
  match value("ActiveState")? {
    "failed" => Some(UnitState {
      end: if value("Result") == Some("oom-kill") {
        UnitEnd::MemoryLimit
      } else {
        UnitEnd::Ended
      },
      failed: true,
    }),
    "inactive" => Some(UnitState {
      end: UnitEnd::Ended,
      failed: false,
    }),
    _ => None,
  }
}

/// How the unit `unit` of the job `job` ended, when its cymgr has gone:
/// what systemd says of it through `systemctl` ([`unit_state`]), asked
/// every [`UNIT_POLL`] until it settles, for at most [`UNIT_SETTLE`]. Then
/// the launcher resets a failed unit, so that systemd unloads it. An answer that the launcher
/// cannot read, or a unit that does not settle, puts a line in cybrid's
/// log, and the job's tasks with no end are then lost. The wait after a
/// start and the wait after a restart both read a unit's end here.
fn unit_end_of(systemctl: &Path, job: &JobId, unit: &str) -> UnitEnd {
  let deadline = Instant::now() + UNIT_SETTLE;
  let state = loop {
    match show_unit(systemctl, unit) {
      Ok(show) => {
        if let Some(state) = unit_state(&show) {
          break state;
        }
      }
      Err(why) => {
        eprintln!("cybrid: job {job}: cannot read the end of the unit {unit}: {why}");
        return UnitEnd::Ended;
      }
    }
    if Instant::now() >= deadline {
      eprintln!(
        "cybrid: job {job}: the unit {unit} did not settle within {} s after its cymgr went",
        UNIT_SETTLE.as_secs()
      );
      return UnitEnd::Ended;
    }
    thread::sleep(UNIT_POLL);
  };
  if state.failed {
    reset_unit(systemctl, job, unit);
  }
  state.end
}

/// systemd's lines for the `ActiveState` and the `Result` of the unit
/// `unit`, or why the launcher cannot read them.
fn show_unit(systemctl: &Path, unit: &str) -> io::Result<String> {
  let output = Command::new(systemctl)
    .args(["--user", "show", "--property=ActiveState,Result", unit])
    .stdin(Stdio::null())
    .output()?;
  if output.status.success() {
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
  } else {
    let ended = format!("systemctl ended with {}", output.status);
    Err(io::Error::other(ended))
  }
}

/// Resets the failed unit `unit` of the job `job`, so that systemd unloads
/// it. A reset that fails puts a line in cybrid's log.
fn reset_unit(systemctl: &Path, job: &JobId, unit: &str) {
  let reset = Command::new(systemctl)
    .args(["--user", "reset-failed", unit])
    .stdin(Stdio::null())
    .status();
  match reset {
    Ok(status) if status.success() => {}
    Ok(status) => eprintln!(
      "cybrid: job {job}: cannot reset the failed unit {unit}: systemctl ended with {status}"
    ),
    Err(error) => eprintln!("cybrid: job {job}: cannot reset the failed unit {unit}: {error}"),
  }
}

impl Launcher for UserUnit {
  fn start(
    &self,
    job: &JobId,
    dir: &JobDir,
    memory_max: Option<u64>,
  ) -> Result<Box<dyn Started>, LaunchError> {
    let unit = unit_name(job);
    let mut command = Command::new("systemd-run");
    command.args(unit_command(&self.cybrid, dir, &unit, memory_max));
    let systemd_run = spawn_logged(dir, &mut command, "start systemd-run")?;
    Ok(Box::new(UnitJob {
      systemd_run,
      job: job.clone(),
      unit,
      dir: dir.clone(),
    }))
  }

  /// Waits until no cymgr holds the job's lock, then asks systemd how the
  /// job's unit ended, as the wait after a start does.
  fn watch(&self, job: &JobId, dir: &JobDir) -> Box<dyn Started> {
    Box::new(WatchedUnit {
      job: job.clone(),
      unit: unit_name(job),
      dir: dir.clone(),
    })
  }
}

/// A job that [`UserUnit`] started: the systemd-run that waits for the job's
/// unit, the job, and the unit's name.
struct UnitJob {
  systemd_run: Child,
  job: JobId,
  unit: String,
  dir: JobDir,
}

impl Started for UnitJob {
  /// Waits until systemd-run has exited, then as a watch does
  /// ([`WatchedUnit`]): until no cymgr holds the job's lock, then for the
  /// unit's end. The wait does not look at the lock before: the unit starts
  /// before its cymgr takes the lock, and a look at the lock in that time
  /// can stop the cymgr ([`runs`]). A status of systemd-run that is not
  /// success puts a line in cybrid's log, eg when systemd refused the unit,
  /// when the unit's program did not start, or when cymgr failed. One
  /// limit: if systemd-run loses its link to systemd in the unit's first
  /// moments, before cymgr takes the lock, the wait ends while cymgr
  /// starts.
  fn wait(self: Box<Self>) -> io::Result<UnitEnd> {
    let UnitJob {
      mut systemd_run,
      job,
      unit,
      dir,
    } = *self;
    let status = systemd_run.wait()?;
    log_fault(&job, &format!("systemd-run for the unit {unit}"), status);
    Box::new(WatchedUnit { job, unit, dir }).wait()
  }
}

/// A job in a unit: the job, its unit's name, and its directory, whose lock
/// the wait reads.
struct WatchedUnit {
  job: JobId,
  unit: String,
  dir: JobDir,
}

impl Started for WatchedUnit {
  /// Waits until no cymgr holds the job's lock, then reads how the unit
  /// ended ([`unit_end_of`]), which says if the job ended at its limit of
  /// memory.
  fn wait(self: Box<Self>) -> io::Result<UnitEnd> {
    wait_gone(&self.dir)?;
    Ok(unit_end_of(Path::new(SYSTEMCTL), &self.job, &self.unit))
  }
}

/// True if a cymgr holds the job's lock, so a cymgr runs the job.
///
/// The look takes a shared lock for a moment. A cymgr that starts in that
/// moment finds its lock busy, and tries again until its patience ends
/// (`job::run`), so a look does not stop it.
pub fn runs(dir: &JobDir) -> io::Result<bool> {
  let Some(lock) = open_lock(&dir.lock())? else {
    return Ok(false);
  };
  match lock.try_lock_shared() {
    Ok(()) => Ok(false),
    Err(TryLockError::WouldBlock) => Ok(true),
    Err(TryLockError::Error(error)) => Err(error),
  }
}

/// Waits until no cymgr holds the job's lock. Call it for a job whose cymgr
/// [`runs`]: a cymgr that has not yet taken the lock does not hold the wait.
pub fn wait_gone(dir: &JobDir) -> io::Result<()> {
  match open_lock(&dir.lock())? {
    Some(lock) => lock.lock_shared(),
    None => Ok(()),
  }
}

/// The job's lock, or `None` if no cymgr has made it.
fn open_lock(path: &Path) -> io::Result<Option<File>> {
  match File::open(path) {
    Ok(lock) => Ok(Some(lock)),
    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(error),
  }
}

/// A job that a cymgr runs now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
  /// The job.
  pub job: JobId,
  /// The transient unit of the user's systemd that holds the job's cymgr,
  /// in the form that `systemctl --user stop` takes, when the host's jobs
  /// run in such units ([`JobsRunIn::SystemdUser`]), and `None` otherwise.
  pub unit: Option<String>,
}

/// Why the jobs that run could not be listed.
#[derive(Debug, thiserror::Error)]
pub enum RunningError {
  /// The state directory's list of jobs cannot be read.
  #[error(transparent)]
  Jobs(#[from] RegistryError),
  /// A job's lock cannot be looked at.
  #[error("cannot look at the lock of job {job}: {source}")]
  Lock {
    /// The job.
    job: JobId,
    /// Why the look failed.
    #[source]
    source: io::Error,
  },
}

/// The jobs of the state directory that a cymgr runs now, by their locks
/// ([`runs`], the host's own rule), in the order in which the host took
/// them. Each has its unit when `run_in` puts each job in a unit of its
/// own. cybrid running prints them, so that a script that stops or removes
/// a host finds its jobs from Rust's own rules.
pub fn running(state: &StateDir, run_in: JobsRunIn) -> Result<Vec<Running>, RunningError> {
  let mut found = Vec::new();
  for job in state.ids()? {
    let dir = state.job(&job);
    let held = runs(&dir).map_err(|source| RunningError::Lock {
      job: job.clone(),
      source,
    })?;
    if held {
      let unit = match run_in {
        JobsRunIn::Session => None,
        JobsRunIn::SystemdUser => Some(unit_name(&job)),
      };
      found.push(Running { job, unit });
    }
  }
  Ok(found)
}

#[cfg(test)]
mod tests {
  use std::fs;
  use std::os::unix::fs::PermissionsExt;
  use std::os::unix::process::ExitStatusExt;
  use std::sync::mpsc;

  use super::*;
  use crate::job::testdir::TestDir;
  use crate::model::event::Timestamp;

  /// How long a test sees a wait go on before it takes the wait as one that
  /// waits. A wait that ends at once ends well inside it, so a planted
  /// defect shows.
  const STILL: Duration = Duration::from_millis(500);

  /// How long a test waits for a lock that should be free, as job::run's
  /// tests do (I40574f4).
  const PATIENCE: Duration = Duration::from_secs(10);

  /// The time between two tries of a lock that should be free.
  const POLL: Duration = Duration::from_millis(10);

  /// A stub of systemctl in `dir`, which puts each call's arguments on a
  /// line of its own in [`calls`]. It answers the first `unsettled` asks
  /// with a unit on its way out, then each ask with `answer`, in the form
  /// of printf. With no answer, each ask exits with 1. A reset exits with 0.
  fn stub_systemctl(dir: &Path, unsettled: usize, answer: Option<&str>) -> PathBuf {
    let program = dir.join("systemctl");
    let log = dir.join("calls");
    let settled = match answer {
      Some(answer) => format!("printf '{answer}'"),
      None => "exit 1".to_owned(),
    };
    let script = format!(
      "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n[ \"$2\" = show ] || exit 0\n\
       if [ \"$(grep -c ' show ' '{}')\" -le {unsettled} ]; then\n\
       printf 'ActiveState=deactivating\\nResult=success\\n'\nelse\n{settled}\nfi\n",
      log.display(),
      log.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
  }

  /// Each call that the stub of [`stub_systemctl`] in `dir` took, in order.
  fn calls(dir: &Path) -> Vec<String> {
    let text = fs::read_to_string(dir.join("calls")).unwrap();
    text.lines().map(str::to_owned).collect()
  }

  // AT-0d4c4793.53: a unit's end is asked of systemd until the unit
  // settles, and a failed unit is then reset, so that systemd unloads it.
  // A unit that ended with success is not reset. An answer that cannot be
  // read gives no fact of the launcher's own, and resets nothing
  // (Ic9bb1eb).
  #[test]
  fn a_unit_is_asked_about_until_it_settles_and_only_a_failed_unit_is_reset() {
    let job = JobId::parse("j1").unwrap();
    let unit = unit_name(&job);
    let show = format!("--user show --property=ActiveState,Result {unit}");
    let unsettled = 2;

    let dir = TestDir::new("launch-settle-limit");
    let failed = Some(r"ActiveState=failed\nResult=oom-kill\n");
    let systemctl = stub_systemctl(dir.path(), unsettled, failed);
    assert_eq!(unit_end_of(&systemctl, &job, &unit), UnitEnd::MemoryLimit);
    let mut want = vec![show.clone(); unsettled + 1];
    want.push(format!("--user reset-failed {unit}"));
    assert_eq!(calls(dir.path()), want);

    let dir = TestDir::new("launch-settle-gone");
    let gone = Some(r"ActiveState=inactive\nResult=success\n");
    let systemctl = stub_systemctl(dir.path(), 0, gone);
    assert_eq!(unit_end_of(&systemctl, &job, &unit), UnitEnd::Ended);
    assert_eq!(calls(dir.path()), std::slice::from_ref(&show));

    let dir = TestDir::new("launch-settle-unread");
    let systemctl = stub_systemctl(dir.path(), 0, None);
    assert_eq!(unit_end_of(&systemctl, &job, &unit), UnitEnd::Ended);
    assert_eq!(calls(dir.path()), [show]);
  }

  /// Holds the job's lock, as a cymgr does while it runs, until a send on
  /// the sender that it gives back.
  fn hold_lock(job: &JobDir) -> (mpsc::Sender<()>, thread::JoinHandle<()>) {
    let (held, is_held) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let lock = job.lock();
    let holder = thread::spawn(move || {
      let file = File::create(lock).unwrap();
      file.lock().unwrap();
      held.send(()).unwrap();
      released.recv().unwrap();
    });
    is_held.recv().unwrap();
    (release, holder)
  }

  // AT-81f8306a.162: the jobs that run are the jobs of the state directory
  // whose lock a cymgr holds, in the order in which the host took them, each
  // with its unit when the jobs run in units of the user's systemd
  // (I204218a).
  #[test]
  fn the_jobs_that_run_are_those_whose_lock_is_held_with_a_unit_when_jobs_run_in_units() {
    let dir = TestDir::new("launch-running");
    let state = StateDir::new(dir.path());
    let at = |unix_ms| Timestamp { unix_ms };
    let (first, first_dir) = state.claim(at(1)).unwrap();
    let (_, second_dir) = state.claim(at(2)).unwrap();
    let (third, third_dir) = state.claim(at(3)).unwrap();
    File::create(second_dir.lock()).unwrap();
    let held = [hold_lock(&third_dir), hold_lock(&first_dir)];

    let ran = |job: &JobId, unit: Option<String>| Running {
      job: job.clone(),
      unit,
    };
    assert_eq!(
      running(&state, JobsRunIn::Session).unwrap(),
      [ran(&first, None), ran(&third, None)]
    );
    assert_eq!(
      running(&state, JobsRunIn::SystemdUser).unwrap(),
      [
        ran(&first, Some(unit_name(&first))),
        ran(&third, Some(unit_name(&third))),
      ]
    );

    for (release, holder) in held {
      release.send(()).unwrap();
      holder.join().unwrap();
    }
    // Each test of this binary runs in one process, so a child that another
    // test forks through std's fork and exec, while a holder holds its lock,
    // gets a copy of the lock's open file description, and the flock stays
    // held through that copy until the child's exec closes it (I40574f4). So
    // the test asks again until PATIENCE passes, and a job that still runs
    // after it has a holder that does not go.
    let deadline = Instant::now() + PATIENCE;
    loop {
      let left = running(&state, JobsRunIn::SystemdUser).unwrap();
      if left.is_empty() {
        break;
      }
      assert!(
        Instant::now() < deadline,
        "jobs run {PATIENCE:?} after their locks went: {left:?}"
      );
      thread::sleep(POLL);
    }
  }

  #[test]
  fn no_cymgr_runs_a_job_whose_lock_is_missing_or_free() {
    let dir = TestDir::new("launch-free");
    let job = JobDir::new(dir.path());
    assert!(!runs(&job).unwrap());

    File::create(job.lock()).unwrap();
    assert!(!runs(&job).unwrap());
    wait_gone(&job).unwrap();
  }

  #[test]
  fn a_cymgr_runs_while_its_lock_is_held_and_the_wait_ends_when_it_goes() {
    let dir = TestDir::new("launch-held");
    let job = JobDir::new(dir.path());
    let (release, holder) = hold_lock(&job);
    assert!(runs(&job).unwrap());

    release.send(()).unwrap();
    wait_gone(&job).unwrap();
    holder.join().unwrap();

    assert!(!runs(&job).unwrap());
  }

  // AT-0d4c4793.50: a job's unit is named from the job's id, cymgr-<job id>,
  // and runs cybrid job by its own path with no shell (Ie336160).
  #[test]
  fn a_job_s_unit_is_named_for_the_job_and_runs_cybrid_job_by_its_own_path_with_no_shell() {
    let id = JobId::parse("1764300000000-1").unwrap();
    let job = StateDir::new("/var/cybri/state").job(&id);
    let unit = unit_name(&id);
    assert_eq!(unit, format!("{CYMGR}-1764300000000-1"));
    let named = format!("--unit={unit}");
    let mut want: Vec<OsString> = [
      "--user",
      named.as_str(),
      "--wait",
      "--pipe",
      "--same-dir",
      "--",
      "/opt/cybri/bin/cybrid",
      JOB_MODE,
    ]
    .map(OsString::from)
    .into();
    want.push(OsString::from(job.root()));
    assert_eq!(
      unit_command(Path::new("/opt/cybri/bin/cybrid"), &job, &unit, None),
      want
    );
  }

  /// Checks that a job with a limit of memory gets `property` on its unit,
  /// once and before the command, and that a job with no limit gets no
  /// property `name`.
  fn only_a_limit_gives(name: &str, property: &str) {
    let id = JobId::parse("1764300000000-1").unwrap();
    let job = StateDir::new("/var/cybri/state").job(&id);
    let unit = unit_name(&id);
    let cybrid = Path::new("/opt/cybri/bin/cybrid");
    let limited = unit_command(cybrid, &job, &unit, Some(1_u64 << 30));
    let plain = unit_command(cybrid, &job, &unit, None);
    let named: Vec<usize> = limited
      .iter()
      .enumerate()
      .filter(|(_, arg)| arg.to_string_lossy().contains(name))
      .map(|(at, _)| at)
      .collect();
    let command = limited.iter().position(|arg| arg == "--").unwrap();
    assert_eq!(named.len(), 1, "{limited:?}");
    assert_eq!(limited[named[0]], property, "{limited:?}");
    assert!(named[0] < command, "the property comes before the command");
    assert!(
      !plain.iter().any(|arg| arg.to_string_lossy().contains(name)),
      "no limit, no {name}: {plain:?}"
    );
  }

  // AT-0d4c4793.58: a job with a limit of memory gets MemorySwapMax=0 on its
  // unit, once and before the command, so that its limit is a hard limit
  // and systemd does not swap it out. A job with no limit gets no swap
  // property (hv's ruling, vc's decision 9).
  #[test]
  fn a_job_with_a_limit_of_memory_gets_no_swap_and_a_job_with_no_limit_gets_no_swap_property() {
    only_a_limit_gives("MemorySwapMax", NO_SWAP);
  }

  // I49e8d74: a job with a limit of memory gets OOMPolicy=kill on its unit,
  // once and before the command, so that the kernel ends cymgr with its
  // tasks at the limit, whatever policy the host has as its default. A job
  // with no limit gets no policy.
  #[test]
  fn a_job_with_a_limit_of_memory_gets_oom_policy_kill_and_a_job_with_no_limit_gets_no_policy() {
    only_a_limit_gives("OOMPolicy", KILL_AT_LIMIT);
  }

  // AT-81f8306a.32: a job's unit gets MemoryMax at its lane's limit, before
  // the command, and a job with no limit gets none. systemd-run keeps its
  // summary, with the memory peak, for the record run. The unit's result
  // oom-kill is the end at the limit, and each other result is no fact of
  // the launcher's own (C26).
  #[test]
  fn a_job_s_unit_gets_memory_max_at_its_limit_and_oom_kill_reads_as_the_limit() {
    let id = JobId::parse("1764300000000-1").unwrap();
    let job = StateDir::new("/var/cybri/state").job(&id);
    let unit = unit_name(&id);
    let cybrid = Path::new("/opt/cybri/bin/cybrid");
    let limit = 8 * (1_u64 << 30);
    let limited = unit_command(cybrid, &job, &unit, Some(limit));
    let plain = unit_command(cybrid, &job, &unit, None);
    let property = OsString::from(format!("--property=MemoryMax={limit}"));
    let at = limited.iter().position(|arg| *arg == property).unwrap();
    let command = limited.iter().position(|arg| arg == "--").unwrap();
    assert!(at < command, "the property comes before the command");
    // The limit adds MemoryMax and, by the tests of AT-0d4c4793.58 and
    // I49e8d74, NO_SWAP and KILL_AT_LIMIT.
    let without: Vec<OsString> = limited
      .iter()
      .filter(|arg| **arg != property && *arg != NO_SWAP && *arg != KILL_AT_LIMIT)
      .cloned()
      .collect();
    assert_eq!(without, plain, "the limit adds its memory properties alone");
    assert!(
      !plain
        .iter()
        .any(|arg| arg.to_string_lossy().contains("MemoryMax")),
      "no limit, no property"
    );
    assert!(
      !limited.iter().any(|arg| arg == "--collect"),
      "a failed unit stays until its result is read"
    );
    assert!(
      !limited.iter().any(|arg| arg == "--quiet"),
      "systemd-run puts its summary, with the memory peak, in cymgr's log"
    );

    let failed = |result: &str| unit_state(&format!("ActiveState=failed\nResult={result}\n"));
    let at_limit = UnitState {
      end: UnitEnd::MemoryLimit,
      failed: true,
    };
    assert_eq!(failed("oom-kill"), Some(at_limit));
    for other in ["exit-code", "signal", "timeout", "success", ""] {
      let ended = UnitState {
        end: UnitEnd::Ended,
        failed: true,
      };
      assert_eq!(failed(other), Some(ended), "{other:?}");
    }
  }

  // AT-0d4c4793.52: a unit's end comes from systemd's ActiveState and
  // Result, in either order. A failed unit is reset. An inactive unit,
  // which is also systemd's answer for a unit that ended with success and
  // was unloaded, ended with no fact of the launcher's own. A unit that has
  // not settled, or an answer with no ActiveState, has no end yet, so the
  // host asks again (Ic9bb1eb).
  #[test]
  fn a_unit_s_end_is_read_from_its_state_and_result_and_only_a_settled_unit_has_one() {
    let at_limit = Some(UnitState {
      end: UnitEnd::MemoryLimit,
      failed: true,
    });
    assert_eq!(
      unit_state("Result=oom-kill\nActiveState=failed\n"),
      at_limit
    );
    let gone = Some(UnitState {
      end: UnitEnd::Ended,
      failed: false,
    });
    assert_eq!(unit_state("ActiveState=inactive\nResult=success\n"), gone);
    for unsettled in ["active", "activating", "deactivating", "reloading"] {
      let show = format!("ActiveState={unsettled}\nResult=success\n");
      assert_eq!(unit_state(&show), None, "{unsettled}");
    }
    assert_eq!(unit_state("Result=oom-kill\n"), None);
    assert_eq!(unit_state(""), None);
  }

  #[test]
  fn a_job_in_a_unit_is_waited_for_until_systemd_run_exits_and_then_until_no_cymgr_holds_the_lock()
  {
    let dir = TestDir::new("launch-unit");
    let job = JobDir::new(dir.path());
    let mut systemd_run = Command::new("cat")
      .stdin(Stdio::piped())
      .stdout(Stdio::null())
      .spawn()
      .unwrap();
    let input = systemd_run.stdin.take().unwrap();
    let started: Box<dyn Started> = Box::new(UnitJob {
      systemd_run,
      job: JobId::parse("launch-unit").unwrap(),
      unit: "cymgr-launch-unit".to_owned(),
      dir: job.clone(),
    });
    let (ended, has_ended) = mpsc::channel();
    let waiter = thread::spawn(move || ended.send(started.wait().is_ok()).unwrap());

    // systemd-run runs, and no cymgr holds the lock.
    assert_eq!(
      has_ended.recv_timeout(STILL),
      Err(mpsc::RecvTimeoutError::Timeout)
    );
    let (release, holder) = hold_lock(&job);
    drop(input);
    // systemd-run has exited, and a cymgr holds the lock.
    assert_eq!(
      has_ended.recv_timeout(STILL),
      Err(mpsc::RecvTimeoutError::Timeout)
    );
    release.send(()).unwrap();
    assert!(has_ended.recv().unwrap());
    holder.join().unwrap();
    waiter.join().unwrap();
  }

  // AT-0d4c4793.51: the process that a launcher waits for gives a line for
  // cybrid's log only when it fails, in the host's form for a job,
  // "cybrid: job <id>: ..." (Ie336160).
  #[test]
  fn the_process_that_a_launcher_waits_for_gives_a_line_for_cybrid_s_log_only_when_it_fails() {
    let job = JobId::parse("j1").unwrap();
    assert_eq!(fault(&job, CYMGR, ExitStatus::from_raw(0)), None);
    // The wait status of a process that exits with 1.
    let failed = ExitStatus::from_raw(1 << 8);
    assert_eq!(
      fault(&job, "systemd-run for the unit cymgr-j1", failed).as_deref(),
      Some("cybrid: job j1: systemd-run for the unit cymgr-j1 ended with exit status: 1")
    );
  }
}
