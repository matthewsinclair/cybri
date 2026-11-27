//! cybrid: the daemon, one for each host. A mode of it runs each job.
//!
//! The binary is thin. It gives its arguments to [`main`], which reads them
//! with [`parse`] and runs the mode with [`run`]. Each mode calls cybrisvcs.
//!
//! - `cybrid job <dir>` runs the job in `dir`. cybrid starts this mode for
//!   each job, by its own path, with `argv[0]` `cymgr`, so cymgr is the name
//!   of the process for each job.
//!
//! The daemon's own mode is not built yet.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use cybrisvcs::job::files::JobDir;
use cybrisvcs::job::run::{own_session, run_dir};

/// How cybrid is used.
pub const USAGE: &str = "usage: cybrid job <job-dir>";

/// The exit code when cybrid's arguments ask for no mode that it has.
pub const USAGE_CODE: u8 = 2;

/// The exit code when the mode could not run to its end.
pub const FAILED: u8 = 1;

/// What cybrid's arguments ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
  /// Run the job in this directory.
  Job {
    /// The job's directory.
    dir: PathBuf,
  },
}

/// Why cybrid's arguments ask for no mode that it has.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UsageError {
  /// No mode is named.
  #[error("no mode is named")]
  NoMode,
  /// cybrid has no mode of this name.
  #[error("cybrid has no mode {0:?}")]
  UnknownMode(OsString),
  /// The job mode takes one argument, the job's directory, and this many
  /// came.
  #[error("the job mode takes one job directory, and {0} arguments came")]
  JobArgs(usize),
}

/// Reads cybrid's arguments, without `argv[0]`.
pub fn parse(args: &[OsString]) -> Result<Mode, UsageError> {
  let Some((mode, rest)) = args.split_first() else {
    return Err(UsageError::NoMode);
  };
  if mode != "job" {
    return Err(UsageError::UnknownMode(mode.clone()));
  }
  match rest {
    [dir] => Ok(Mode::Job {
      dir: PathBuf::from(dir),
    }),
    _ => Err(UsageError::JobArgs(rest.len())),
  }
}

/// Runs cybrid on its arguments, without `argv[0]`, and gives its exit code.
pub fn main(args: &[OsString]) -> ExitCode {
  match parse(args) {
    Ok(mode) => run(&mode),
    Err(error) => {
      eprintln!("cybrid: {error}\n{USAGE}");
      ExitCode::from(USAGE_CODE)
    }
  }
}

/// Runs a mode, and gives its exit code.
///
/// The job mode exits with 0 when the job ran to its end, whatever the
/// verdict: the verdict is in the job's comlog.
pub fn run(mode: &Mode) -> ExitCode {
  match mode {
    Mode::Job { dir } => {
      if let Err(errno) = own_session() {
        eprintln!("cymgr: cannot start a session of its own: {errno}");
        return ExitCode::from(FAILED);
      }
      match run_dir(&JobDir::new(dir)) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
          eprintln!("cymgr: {error}");
          ExitCode::from(FAILED)
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn args(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
  }

  #[test]
  fn job_and_a_directory_ask_for_the_job_mode() {
    let dir = "/var/cybri/jobs/j1";
    assert_eq!(
      parse(&args(&["job", dir])),
      Ok(Mode::Job {
        dir: PathBuf::from(dir)
      })
    );
  }

  #[test]
  fn no_mode_or_another_mode_is_refused() {
    assert_eq!(parse(&args(&[])), Err(UsageError::NoMode));
    assert_eq!(
      parse(&args(&["serve"])),
      Err(UsageError::UnknownMode(OsString::from("serve")))
    );
  }

  #[test]
  fn the_job_mode_takes_exactly_one_directory() {
    let none = ["job"];
    assert_eq!(
      parse(&args(&none)),
      Err(UsageError::JobArgs(none.len() - 1))
    );
    let two = ["job", "a", "b"];
    assert_eq!(parse(&args(&two)), Err(UsageError::JobArgs(two.len() - 1)));
  }
}
