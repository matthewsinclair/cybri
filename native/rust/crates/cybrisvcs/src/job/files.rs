//! The files of one job: what cybrid gives cymgr, and where cymgr writes.
//!
//! A job's directory holds:
//!
//! - `job.json`: the [`JobSpec`], which cybrid writes before it starts
//!   cymgr.
//! - `comlog.jsonl`: the job's events (see [`crate::job::comlog`]).
//! - `cancel`: a [`CancelAsk`], which cybrid writes whole to cancel the job.
//! - `tasks/<task>/`, one for each task that started: `stdout`, `stderr`,
//!   `pid`, `status`, and `tmp/`, the task's own temporary directory.
//!
//! A task's test lens reads its sealed stdout through [`HostLenses`].

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::lens::tap::Tap;
use crate::model::event::Stream;
use crate::model::ids::{IdentityName, JobId, TaskPath};
use crate::model::work::{PlannedTask, Work};
use crate::model::{LensName, TestCounts};

use crate::job::machine::Rules;
use crate::job::seal::for_each_chunk;

/// The name of the variable that cymgr sets to each task's own temporary
/// directory.
pub const TMPDIR: &str = "TMPDIR";

/// The job that cybrid gives cymgr, in `job.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobSpec {
  /// The job.
  pub job: JobId,
  /// The work, as cybrid admitted it.
  pub work: Work,
  /// What the host gives the job.
  pub rules: Rules,
  /// The workspace at the work's rev, which cybrid made. Each task runs in
  /// it.
  pub workspace: PathBuf,
  /// The program that starts each task: cywkr. It has the contract of
  /// `env -i`, so a test can give `/usr/bin/env -i`.
  pub launcher: Program,
  /// The program that runs a verb in the workspace, eg `bin/devbin`.
  pub surface: Program,
  /// The environment of each task. cymgr adds [`TMPDIR`].
  pub env: BTreeMap<String, String>,
}

/// A program and its first arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
  /// The program.
  pub path: PathBuf,
  /// The arguments that come first, before the ones that cymgr adds.
  #[serde(default)]
  pub args: Vec<String>,
}

/// Why cymgr refuses a job's spec.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpecError {
  /// A path that must be absolute is not.
  #[error("the {what} {path} is not an absolute path")]
  NotAbsolute {
    /// Which path.
    what: &'static str,
    /// The path.
    path: PathBuf,
  },
  /// The verb surface's path has an `=`, so the launcher would read it as
  /// a variable.
  #[error("the verb surface {path} has an '=', so the launcher would read it as a variable")]
  SurfaceHasEquals {
    /// The path.
    path: PathBuf,
  },
  /// The name of a variable is not a name that a shell can use.
  #[error("{name:?} is not the name of a variable")]
  BadName {
    /// The name.
    name: String,
  },
  /// The environment sets TMPDIR, which cymgr sets for each task.
  #[error("the environment sets {TMPDIR}, which cymgr sets for each task")]
  SetsTmpdir,
  /// A value holds a NUL byte, which no argument of a process can hold.
  #[error("the {what} holds a NUL byte")]
  Nul {
    /// Which value.
    what: &'static str,
  },
}

impl JobSpec {
  /// Checks the parts of the spec that the work does not check.
  pub fn check(&self) -> Result<(), SpecError> {
    absolute("workspace", &self.workspace)?;
    absolute("launcher", &self.launcher.path)?;
    if self
      .surface
      .path
      .as_os_str()
      .as_encoded_bytes()
      .contains(&b'=')
    {
      return Err(SpecError::SurfaceHasEquals {
        path: self.surface.path.clone(),
      });
    }
    for (name, value) in &self.env {
      if !is_name(name) {
        return Err(SpecError::BadName { name: name.clone() });
      }
      if name == TMPDIR {
        return Err(SpecError::SetsTmpdir);
      }
      no_nul("value of a variable", value)?;
    }
    for (what, program) in [
      ("launcher", &self.launcher),
      ("verb surface", &self.surface),
    ] {
      no_nul(what, &program.path.to_string_lossy())?;
      for arg in &program.args {
        no_nul(what, arg)?;
      }
    }
    Ok(())
  }

  /// The program of a task's process, and its arguments: the launcher's
  /// arguments, the environment as `K=V` pairs, the verb surface and its
  /// arguments, the verb's words, then the task's arguments.
  pub fn argv(&self, task: &PlannedTask<'_>, tmp: &Path) -> (&Path, Vec<OsString>) {
    let mut args: Vec<OsString> = self.launcher.args.iter().map(OsString::from).collect();
    let mut env: BTreeMap<&str, OsString> = self
      .env
      .iter()
      .map(|(name, value)| (name.as_str(), OsString::from(value)))
      .collect();
    env.insert(TMPDIR, tmp.as_os_str().to_owned());
    for (name, value) in env {
      let mut pair = OsString::from(name);
      pair.push("=");
      pair.push(value);
      args.push(pair);
    }
    args.push(self.surface.path.as_os_str().to_owned());
    args.extend(self.surface.args.iter().map(OsString::from));
    args.extend(task.verb.words().iter().map(OsString::from));
    args.extend(task.args.iter().map(OsString::from));
    (&self.launcher.path, args)
  }
}

fn absolute(what: &'static str, path: &Path) -> Result<(), SpecError> {
  if path.is_absolute() {
    Ok(())
  } else {
    Err(SpecError::NotAbsolute {
      what,
      path: path.to_owned(),
    })
  }
}

/// True for a name that a shell can use: a letter or `_`, then letters,
/// digits, and `_`.
fn is_name(name: &str) -> bool {
  let mut bytes = name.bytes();
  bytes
    .next()
    .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
    && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn no_nul(what: &'static str, value: &str) -> Result<(), SpecError> {
  if value.contains('\0') {
    Err(SpecError::Nul { what })
  } else {
    Ok(())
  }
}

/// The paths in one job's directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobDir {
  root: PathBuf,
}

impl JobDir {
  /// The job's directory at `root`.
  pub fn new(root: impl Into<PathBuf>) -> Self {
    Self { root: root.into() }
  }

  /// The directory.
  pub fn root(&self) -> &Path {
    &self.root
  }

  /// The job's spec, which cybrid writes.
  pub fn spec(&self) -> PathBuf {
    self.root.join("job.json")
  }

  /// The job's comlog.
  pub fn comlog(&self) -> PathBuf {
    self.root.join("comlog.jsonl")
  }

  /// The file whose arrival cancels the job.
  pub fn cancel(&self) -> PathBuf {
    self.root.join("cancel")
  }

  /// The lock that cymgr holds while it runs the job. So a host that can
  /// take it knows that no cymgr runs the job.
  pub fn lock(&self) -> PathBuf {
    self.root.join("lock")
  }

  /// cymgr's own output, eg why it could not run the job.
  pub fn cymgr_log(&self) -> PathBuf {
    self.root.join("cymgr.log")
  }

  /// The directory of one task.
  pub fn task(&self, task: TaskPath) -> TaskDir {
    TaskDir {
      root: self.root.join("tasks").join(task.to_string()),
    }
  }
}

/// The paths in one task's directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDir {
  root: PathBuf,
}

impl TaskDir {
  /// The directory.
  pub fn root(&self) -> &Path {
    &self.root
  }

  /// One of the task's two logs.
  pub fn log(&self, stream: Stream) -> PathBuf {
    self.root.join(match stream {
      Stream::Stdout => "stdout",
      Stream::Stderr => "stderr",
    })
  }

  /// The pid of the task's process, which is also its process group.
  pub fn pid(&self) -> PathBuf {
    self.root.join("pid")
  }

  /// How the task's process ended, as JSON.
  pub fn status(&self) -> PathBuf {
    self.root.join("status")
  }

  /// The task's own temporary directory.
  pub fn tmp(&self) -> PathBuf {
    self.root.join("tmp")
  }
}

/// What cybrid writes in a job's `cancel` file. cybrid writes the file
/// whole, eg by a rename, so cymgr never reads a part of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CancelAsk {
  /// The identity that asked for the cancel.
  pub by: IdentityName,
}

/// Counts the tests in a task's output.
pub trait Lens {
  /// The counts of the named lens over the task's sealed stdout, or `None`
  /// if the lens found nothing to count.
  fn counts(&self, lens: &LensName, stdout: &Path) -> io::Result<Option<TestCounts>>;
}

/// The lenses that this host has. A test lens that this host has no reader
/// for gives no counts, so a task that names it cannot pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct HostLenses;

impl Lens for HostLenses {
  fn counts(&self, lens: &LensName, stdout: &Path) -> io::Result<Option<TestCounts>> {
    match lens {
      LensName::Tap => {
        let mut tap = Tap::new();
        for_each_chunk(stdout, |chunk| tap.feed(chunk))?;
        tap.finish();
        Ok(Some(tap.counts()))
      }
      LensName::CargoTest => Ok(None),
    }
  }
}

#[cfg(test)]
mod tests {
  use crate::model::event::Millis;
  use crate::model::ids::{RepoName, Rev, VerbName};
  use crate::model::work::{Does, OnFail, Run, Step, Workspace};

  use super::*;

  fn spec() -> JobSpec {
    JobSpec {
      job: JobId::parse("j1").unwrap(),
      work: Work {
        workspace: Workspace {
          repo: RepoName::parse("devbin").unwrap(),
          rev: Rev::parse(&"a".repeat(40)).unwrap(),
        },
        lane: None,
        bound: None,
        steps: vec![Step {
          does: Does::Run(Run {
            verb: VerbName::parse("test bats").unwrap(),
            args: vec!["tests/unit/a.bats".to_owned()],
            bound: None,
            lens: None,
          }),
          on_fail: OnFail::Stop,
        }],
      },
      rules: Rules {
        job_bound: Millis(60_000),
        at_once: 2,
        grace: Millis(1_000),
      },
      workspace: PathBuf::from("/work/devbin"),
      launcher: Program {
        path: PathBuf::from("/usr/bin/env"),
        args: vec!["-i".to_owned()],
      },
      surface: Program {
        path: PathBuf::from("bin/devbin"),
        args: vec![],
      },
      env: BTreeMap::from([
        ("PATH".to_owned(), "/usr/bin:/bin".to_owned()),
        ("HOME".to_owned(), "/home/cybri".to_owned()),
      ]),
    }
  }

  #[test]
  fn a_spec_comes_back_whole_from_its_json() {
    let spec = spec();
    let json = serde_json::to_string(&spec).unwrap();
    assert_eq!(serde_json::from_str::<JobSpec>(&json).unwrap(), spec);
  }

  #[test]
  fn the_argv_is_the_launcher_then_the_pairs_then_the_surface_the_verb_and_the_args() {
    let spec = spec();
    let plan = spec.work.plan().unwrap();
    let task = &plan[0];
    let tmp = PathBuf::from("/jobs/j1/tasks/0/tmp");

    let (program, args) = spec.argv(task, &tmp);

    assert_eq!(program, spec.launcher.path);
    let mut pairs: BTreeMap<String, String> = spec.env.clone();
    pairs.insert(TMPDIR.to_owned(), tmp.display().to_string());
    let want: Vec<OsString> = spec
      .launcher
      .args
      .iter()
      .cloned()
      .chain(pairs.iter().map(|(name, value)| format!("{name}={value}")))
      .chain([spec.surface.path.display().to_string()])
      .chain(task.verb.words().iter().cloned())
      .chain(task.args.iter().cloned())
      .map(OsString::from)
      .collect();
    assert_eq!(args, want);
  }

  #[test]
  fn a_spec_that_the_launcher_could_misread_is_refused() {
    let relative = JobSpec {
      launcher: Program {
        path: PathBuf::from("cywkr"),
        args: vec![],
      },
      ..spec()
    };
    assert!(matches!(
      relative.check(),
      Err(SpecError::NotAbsolute {
        what: "launcher",
        ..
      })
    ));

    let equals = JobSpec {
      surface: Program {
        path: PathBuf::from("bin/a=b"),
        args: vec![],
      },
      ..spec()
    };
    assert!(matches!(
      equals.check(),
      Err(SpecError::SurfaceHasEquals { .. })
    ));

    for name in ["", "A=B", "1A", "A B"] {
      let mut bad = spec();
      bad.env.insert(name.to_owned(), "x".to_owned());
      assert_eq!(
        bad.check(),
        Err(SpecError::BadName {
          name: name.to_owned()
        }),
        "{name:?}"
      );
    }

    let mut tmpdir = spec();
    tmpdir.env.insert(TMPDIR.to_owned(), "/tmp".to_owned());
    assert_eq!(tmpdir.check(), Err(SpecError::SetsTmpdir));

    let mut nul = spec();
    nul.env.insert("X".to_owned(), "a\0b".to_owned());
    assert!(matches!(nul.check(), Err(SpecError::Nul { .. })));

    assert_eq!(spec().check(), Ok(()));
  }

  #[test]
  fn a_task_s_files_are_under_its_path() {
    let dir = JobDir::new("/jobs/j1");
    let task = TaskPath::Item { step: 1, item: 3 };
    let files = dir.task(task);
    assert_eq!(
      files.root(),
      dir.root().join("tasks").join(task.to_string())
    );
    assert_eq!(files.log(Stream::Stdout), files.root().join("stdout"));
    assert_eq!(files.log(Stream::Stderr), files.root().join("stderr"));
  }
}
