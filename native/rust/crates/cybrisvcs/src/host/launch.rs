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

use crate::job::files::JobDir;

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
  /// The job's directory has no last part that can name the job's unit.
  #[error("the job's directory {dir} has no last part that can name its unit")]
  NoUnit {
    /// The job's directory.
    dir: PathBuf,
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

/// Starts each job's cymgr. cybrid gives its host one launcher.
pub trait Launcher: Send + Sync {
  /// Starts cymgr for the job in `dir`, as `cybrid job <dir>`, and gives
  /// back what the host waits on. The doc of each launcher says how cymgr
  /// gets its name, and how far the start has gone when it returns.
  fn start(&self, dir: &JobDir) -> Result<Box<dyn Started>, LaunchError>;
}

/// A cymgr that a launcher started.
pub trait Started: Send {
  /// Waits until the job's cymgr has gone.
  fn wait(self: Box<Self>) -> io::Result<()>;
}

/// The launcher when the policy's `jobs_run_in` is session, or is not
/// there. cymgr is a child of cybrid, with `argv[0]` `cymgr`, and it puts
/// itself in a session of its own (`job::run::own_session`). So a signal to
/// cybrid's session does not reach the job, and the job goes on when cybrid
/// stops. The start returns when cymgr's process has started.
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
  fn start(&self, dir: &JobDir) -> Result<Box<dyn Started>, LaunchError> {
    let mut command = Command::new(&self.cybrid);
    command.arg0("cymgr").arg("job").arg(dir.root());
    let cymgr = spawn_logged(dir, &mut command, "start cymgr")?;
    Ok(Box::new(SessionChild {
      cymgr,
      dir: dir.clone(),
    }))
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

/// The line for cybrid's log when `what`, the process that a launcher waits
/// for, ended with `status`. Nothing for a success: cymgr gives it when its
/// job ran to its end, whatever the verdict.
fn fault(what: &str, status: ExitStatus) -> Option<String> {
  (!status.success()).then(|| format!("cybrid: {what} ended with {status}"))
}

/// Puts the line of [`fault`] in cybrid's log, if there is one.
fn log_fault(what: &str, status: ExitStatus) {
  if let Some(line) = fault(what, status) {
    eprintln!("{line}");
  }
}

/// A cymgr that [`Session`] started: a child of this process.
struct SessionChild {
  cymgr: Child,
  dir: JobDir,
}

impl Started for SessionChild {
  fn wait(self: Box<Self>) -> io::Result<()> {
    let SessionChild { mut cymgr, dir } = *self;
    let status = cymgr.wait()?;
    log_fault(
      &format!("cymgr of the job in {}", dir.root().display()),
      status,
    );
    Ok(())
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

/// The name of the unit of the job in `dir`, `cymgr-<job id>`, from the
/// last part of the job's directory. Nothing for a directory with no last
/// part that is text.
fn unit_name(dir: &JobDir) -> Option<String> {
  let id = dir.root().file_name()?.to_str()?;
  Some(format!("cymgr-{id}"))
}

/// The arguments of systemd-run for the job in `dir`, in the unit `unit`:
/// the user's manager, the unit's name, its collection when it ends, a wait
/// until it ends, systemd-run's own streams as the unit's, the working
/// directory of cybrid, and the command. So the unit's output and its errors
/// go to cymgr's log, with systemd-run's own errors.
fn unit_command(cybrid: &Path, dir: &JobDir, unit: &str) -> Vec<OsString> {
  vec![
    OsString::from("--user"),
    OsString::from(format!("--unit={unit}")),
    OsString::from("--collect"),
    OsString::from("--quiet"),
    OsString::from("--wait"),
    OsString::from("--pipe"),
    OsString::from("--same-dir"),
    OsString::from("--"),
    cybrid.as_os_str().to_owned(),
    OsString::from("job"),
    dir.root().as_os_str().to_owned(),
  ]
}

impl Launcher for UserUnit {
  fn start(&self, dir: &JobDir) -> Result<Box<dyn Started>, LaunchError> {
    let unit = unit_name(dir).ok_or_else(|| LaunchError::NoUnit {
      dir: dir.root().to_owned(),
    })?;
    let mut command = Command::new("systemd-run");
    command.args(unit_command(&self.cybrid, dir, &unit));
    let systemd_run = spawn_logged(dir, &mut command, "start systemd-run")?;
    Ok(Box::new(UnitJob {
      systemd_run,
      unit,
      dir: dir.clone(),
    }))
  }
}

/// A job that [`UserUnit`] started: the systemd-run that waits for the job's
/// unit, and the unit's name.
struct UnitJob {
  systemd_run: Child,
  unit: String,
  dir: JobDir,
}

impl Started for UnitJob {
  /// Waits until systemd-run has exited, then until no cymgr holds the job's
  /// lock. The wait does not look at the lock before: the unit starts before
  /// its cymgr takes the lock, and a look at the lock in that time can stop
  /// the cymgr ([`runs`]). A status of systemd-run that is not success puts
  /// a line in cybrid's log, eg when systemd refused the unit, when the
  /// unit's program did not start, or when cymgr failed. One limit: if
  /// systemd-run loses its link to systemd in the unit's first moments,
  /// before cymgr takes the lock, the wait ends while cymgr starts.
  fn wait(self: Box<Self>) -> io::Result<()> {
    let UnitJob {
      mut systemd_run,
      unit,
      dir,
    } = *self;
    let status = systemd_run.wait()?;
    log_fault(&format!("systemd-run for the unit {unit}"), status);
    wait_gone(&dir)
  }
}

/// True if a cymgr holds the job's lock, so a cymgr runs the job.
///
/// The look takes a shared lock for a moment. A cymgr that starts in that
/// moment cannot take the lock, and stops with no change to the job. So a
/// host looks only at a job that it did not start in its own life.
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

#[cfg(test)]
mod tests {
  use std::os::unix::process::ExitStatusExt;
  use std::sync::mpsc;
  use std::thread;
  use std::time::Duration;

  use super::*;
  use crate::host::registry::StateDir;
  use crate::job::testdir::TestDir;
  use crate::model::ids::JobId;

  /// How long a test sees a wait go on before it takes the wait as one that
  /// waits. A wait that ends at once ends well inside it, so a planted
  /// defect shows.
  const STILL: Duration = Duration::from_millis(500);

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

  #[test]
  fn a_job_s_unit_is_named_for_the_job_and_runs_cybrid_job_by_its_own_path_with_no_shell() {
    let job = StateDir::new("/var/cybri/state").job(&JobId::parse("1764300000000-1").unwrap());
    let unit = unit_name(&job).unwrap();
    assert_eq!(unit, "cymgr-1764300000000-1");
    let mut want: Vec<OsString> = [
      "--user",
      "--unit=cymgr-1764300000000-1",
      "--collect",
      "--quiet",
      "--wait",
      "--pipe",
      "--same-dir",
      "--",
      "/opt/cybri/bin/cybrid",
      "job",
    ]
    .map(OsString::from)
    .into();
    want.push(OsString::from(job.root()));
    assert_eq!(
      unit_command(Path::new("/opt/cybri/bin/cybrid"), &job, &unit),
      want
    );
  }

  #[test]
  fn a_job_directory_with_no_last_part_has_no_unit() {
    assert_eq!(unit_name(&JobDir::new("/")), None);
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

  #[test]
  fn the_process_that_a_launcher_waits_for_gives_a_line_for_cybrid_s_log_only_when_it_fails() {
    assert_eq!(
      fault("cymgr of the job in /j", ExitStatus::from_raw(0)),
      None
    );
    // The wait status of a process that exits with 1.
    let failed = ExitStatus::from_raw(1 << 8);
    assert_eq!(
      fault("systemd-run for the unit cymgr-1", failed).as_deref(),
      Some("cybrid: systemd-run for the unit cymgr-1 ended with exit status: 1")
    );
  }
}
