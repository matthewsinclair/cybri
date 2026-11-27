//! How the host starts a job's cymgr, and how it sees that a cymgr has gone.
//!
//! cymgr holds the job's lock while it runs (`job::run::run_dir`). The host
//! that started a cymgr waits for it through its launcher. A host that
//! starts later, eg after a restart, sees from the lock if a cymgr still
//! runs the job, and waits for the lock.

use std::fs::{File, TryLockError};
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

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
}

/// Starts each job's cymgr. cybrid gives its host one launcher.
pub trait Launcher: Send + Sync {
  /// Starts cymgr for the job in `dir`, as `cybrid job <dir>` with `argv[0]`
  /// `cymgr`. It returns when the process has started, and it gives back
  /// what the host waits on.
  fn start(&self, dir: &JobDir) -> Result<Box<dyn Started>, LaunchError>;
}

/// A cymgr that a launcher started.
pub trait Started: Send {
  /// Waits until the cymgr has exited.
  fn wait(self: Box<Self>) -> io::Result<()>;
}

/// The launcher for a host with no systemd user instance. cymgr is a child
/// of cybrid, and it puts itself in a session of its own
/// (`job::run::own_session`). So a signal to cybrid's session does not
/// reach the job, and the job goes on when cybrid stops.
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
    let failed = |what: &'static str| {
      move |source: io::Error| LaunchError::Io {
        what,
        dir: dir.root().to_owned(),
        source,
      }
    };
    let out = File::create(dir.cymgr_log()).map_err(failed("make cymgr's log"))?;
    let err = out.try_clone().map_err(failed("open cymgr's log"))?;
    let child = Command::new(&self.cybrid)
      .arg0("cymgr")
      .arg("job")
      .arg(dir.root())
      .stdin(Stdio::null())
      .stdout(out)
      .stderr(err)
      .spawn()
      .map_err(failed("start cymgr"))?;
    Ok(Box::new(SessionChild(child)))
  }
}

/// A cymgr that [`Session`] started: a child of this process.
struct SessionChild(Child);

impl Started for SessionChild {
  fn wait(self: Box<Self>) -> io::Result<()> {
    let SessionChild(mut child) = *self;
    child.wait().map(drop)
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
  use std::sync::mpsc;
  use std::thread;

  use super::*;
  use crate::job::testdir::TestDir;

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
    assert!(runs(&job).unwrap());

    release.send(()).unwrap();
    wait_gone(&job).unwrap();
    holder.join().unwrap();

    assert!(!runs(&job).unwrap());
  }
}
