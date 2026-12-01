//! The files of one job: what cybrid gives cymgr, and where cymgr writes.
//!
//! A job's directory holds:
//!
//! - `job.json`: the [`JobSpec`], which cybrid writes before it starts
//!   cymgr.
//! - `comlog.jsonl`: the job's events (see [`crate::job::comlog`]).
//! - `workspace/`: the job's workspace, which cybrid makes from its mirror
//!   ([`JobDir::workspace`]).
//! - `lock`: the lock that cymgr holds while it runs the job
//!   ([`JobDir::lock`]).
//! - `cymgr.log`: cymgr's own output, eg why it could not run the job.
//! - `pid`: cymgr's pid, which cymgr writes when it has taken the lock
//!   ([`JobDir::pid`]).
//! - `memory_peak`: the most bytes of memory that the job's unit used,
//!   which cymgr writes at its end when the job runs in a unit of its own
//!   ([`crate::job::peak`]).
//! - `cancel`: a [`CancelAsk`], which cybrid writes whole to cancel the job,
//!   through a `cancel.<pid>.<n>.part` file beside it that takes its name.
//! - `tasks/<task>/`, one for each task that started: `stdout`, `stderr`,
//!   `pid`, `status`, `tmp/`, the task's own temporary directory, and
//!   `errors.<gate>`, the host's copy of each `.errors` file that the task's
//!   seal lines name ([`crate::job::errors`]).
//!
//! A task's lens reads its sealed stdout through [`HostLenses`].

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rustix::fs::OFlags;
use serde::{Deserialize, Serialize};

use crate::lens::{Seal, Tap};
use crate::model::event::Stream;
use crate::model::ids::{IdentityName, JobId, Rev, SecretName, TaskPath, VerbName};
use crate::model::lines::{Ends, Lines};
use crate::model::seal::SealRead;
use crate::model::work::{PlannedTask, Work};
use crate::model::{LensName, TestCounts};

use crate::job::machine::Rules;
use crate::job::run::replace_durably;
use crate::job::scrub::{Scrubber, chunks};

/// cymgr's name: its `argv[0]` in a session, and the stem of its unit's
/// name, `cymgr-<job id>` ([`unit_name`]).
pub const CYMGR: &str = "cymgr";

/// The name of the transient unit of the user's systemd that runs the job
/// `job`, `cymgr-<job id>`, when jobs run in such units. Each byte that a
/// job's id can hold ([`check_name`](crate::model::ids::check_name)) can be
/// in a unit's name.
pub fn unit_name(job: &JobId) -> String {
  format!("{CYMGR}-{job}")
}

/// The name of the variable that cymgr sets to each task's own temporary
/// directory.
pub const TMPDIR: &str = "TMPDIR";

/// The flags of each open of a file that a task or a human can put in the
/// host's way, eg a `.errors` file or a secret's file: read only, no follow
/// of a link, no wait on a pipe that took the file's place, and closed at an
/// exec.
pub(crate) const READ_NO_FOLLOW: OFlags = OFlags::RDONLY
  .union(OFlags::NOFOLLOW)
  .union(OFlags::NONBLOCK)
  .union(OFlags::CLOEXEC);

/// At most `most` bytes of `file`, and one more when the file has more, so
/// that a caller can refuse a longer file whole, and never takes a cut of
/// it.
pub(crate) fn read_most(file: File, most: u64) -> io::Result<Vec<u8>> {
  let mut bytes = Vec::new();
  file.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
  Ok(bytes)
}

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
  /// The secrets that the tasks of some of the work's verbs get. The field is
  /// left out when none get one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub secrets: Option<JobSecrets>,
  /// The SOE version that the host declared when it accepted the job
  /// ([`Policy::soe`](crate::host::policy::Policy::soe)), or `None` when it
  /// declared none. A job keeps it across a restart of cybrid onto another
  /// image. The field is left out when it is none, and a spec that a host
  /// wrote before the field reads as none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub soe: Option<Rev>,
}

/// The secrets that a job's tasks get: where their values are, and for each
/// verb that gets one, the secret that each variable carries. The values are
/// never here: cymgr reads each one at a task's start
/// ([`crate::job::secrets`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobSecrets {
  /// cybrid's directory of secret files, one for each secret, by its name.
  pub dir: PathBuf,
  /// For each verb, the secret that each of its variables carries.
  pub verbs: BTreeMap<VerbName, BTreeMap<String, SecretName>>,
}

/// The file name of cywkr, the program that gives a task its environment
/// and its secrets.
pub const CYWKR: &str = "cywkr";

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

impl Program {
  /// True if cywkr's flag [`cywkr::SECRETS`] after this launcher's own words
  /// reaches cywkr as its first argument: the launcher's last word, its last
  /// argument or its path when it has none, names cywkr. So cywkr alone can
  /// take secrets, and so can a wrapper whose last argument is cywkr's path.
  pub fn takes_secrets(&self) -> bool {
    let last = self
      .args
      .last()
      .map_or(self.path.as_path(), |arg| Path::new(arg.as_str()));
    last.file_name().is_some_and(|name| name == CYWKR)
  }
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
  /// A variable that a task gets breaks [`check_task_vars`]'s rule.
  #[error(transparent)]
  Var(#[from] VarError),
  /// A value holds a NUL byte, which no argument of a process can hold.
  #[error("the {what} holds a NUL byte")]
  Nul {
    /// Which value.
    what: &'static str,
  },
}

/// Why a variable that a task gets is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VarError {
  /// The name is not one that a shell can use.
  #[error("{name:?} is not the name of a variable")]
  BadName {
    /// The name.
    name: String,
  },
  /// The name is TMPDIR, which cymgr sets for each task.
  #[error("{TMPDIR} is set by cymgr for each task, so no other part can set it")]
  Tmpdir,
  /// A secret's variable is one that the task's environment sets too.
  #[error("secret {secret} is carried in {name}, which the task's environment sets too")]
  SetByEnv {
    /// The variable.
    name: String,
    /// The secret.
    secret: SecretName,
  },
}

/// The rule of one variable that a task gets, from its environment or from
/// a secret: a name that a shell can use, and not TMPDIR, which cymgr sets
/// for each task.
pub fn check_var(name: &str) -> Result<(), VarError> {
  if !is_name(name) {
    return Err(VarError::BadName {
      name: name.to_owned(),
    });
  }
  if name == TMPDIR {
    return Err(VarError::Tmpdir);
  }
  Ok(())
}

/// The one rule of the variables that a task gets, from its environment
/// `env` and from `secrets`, its verb's variables that carry secrets: each
/// name keeps [`check_var`]'s rule, and no secret's variable is one that the
/// environment sets. cymgr checks each spec with it, and the host each verb
/// of its policy.
pub fn check_task_vars(
  env: &BTreeMap<String, String>,
  secrets: &BTreeMap<String, SecretName>,
) -> Result<(), VarError> {
  for name in env.keys().chain(secrets.keys()) {
    check_var(name)?;
  }
  match secrets.iter().find(|(name, _)| env.contains_key(*name)) {
    Some((name, secret)) => Err(VarError::SetByEnv {
      name: name.clone(),
      secret: secret.clone(),
    }),
    None => Ok(()),
  }
}

impl JobSpec {
  /// Checks the parts of the spec that the work does not check.
  pub fn check(&self) -> Result<(), SpecError> {
    absolute("workspace", &self.workspace)?;
    if let Some(secrets) = &self.secrets {
      absolute("secrets directory", &secrets.dir)?;
      for carried in secrets.verbs.values() {
        check_task_vars(&self.env, carried)?;
      }
    }
    check_programs(&self.launcher, &self.surface, &self.env)
  }

  /// The variables of a task of `verb` that carry secrets, each with its
  /// secret, or `None` for a verb that gets none.
  pub fn secrets_of(&self, verb: &VerbName) -> Option<&BTreeMap<String, SecretName>> {
    self
      .secrets
      .as_ref()?
      .verbs
      .get(verb)
      .filter(|carried| !carried.is_empty())
  }

  /// The program of a task's process, and its arguments: the launcher's
  /// arguments, cywkr's flag [`cywkr::SECRETS`] for a task that gets
  /// secrets, the environment as `K=V` pairs, the verb surface and its
  /// arguments, the verb's words, then the task's arguments. cywkr reads the
  /// flag only as its first argument, so it comes right after the launcher's
  /// own words ([`Program::takes_secrets`]). No secret's value is among the
  /// arguments.
  pub fn argv(&self, task: &PlannedTask<'_>, tmp: &Path) -> (&Path, Vec<OsString>) {
    let mut args: Vec<OsString> = self.launcher.args.iter().map(OsString::from).collect();
    if self.secrets_of(task.verb).is_some() {
      args.push(OsString::from(cywkr::SECRETS));
    }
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

/// Checks the programs and the environment that each task of a job gets, so
/// that the launcher can read its arguments: the launcher's path is
/// absolute, the surface's path has no `=`, each variable keeps
/// [`check_var`]'s rule, and no text has a NUL. The host's policy is checked
/// with it too, so a policy that no job could run with is refused at its
/// read.
pub fn check_programs(
  launcher: &Program,
  surface: &Program,
  env: &BTreeMap<String, String>,
) -> Result<(), SpecError> {
  absolute("launcher", &launcher.path)?;
  if surface.path.as_os_str().as_encoded_bytes().contains(&b'=') {
    return Err(SpecError::SurfaceHasEquals {
      path: surface.path.clone(),
    });
  }
  check_task_vars(env, &BTreeMap::new())?;
  for value in env.values() {
    no_nul("value of a variable", value)?;
  }
  for (what, program) in [("launcher", launcher), ("verb surface", surface)] {
    no_nul(what, &program.path.to_string_lossy())?;
    for arg in &program.args {
      no_nul(what, arg)?;
    }
  }
  Ok(())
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
pub(crate) fn is_name(name: &str) -> bool {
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

  /// The job's workspace: the tree of the work's revision that the host
  /// makes for the job, in which its tasks run. The spec names it.
  pub fn workspace(&self) -> PathBuf {
    self.root.join("workspace")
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

  /// cymgr's pid, which cymgr writes when it has taken the job's lock. The
  /// pid is cymgr's only while a cymgr holds the lock: a reader looks at
  /// the lock first.
  pub fn pid(&self) -> PathBuf {
    self.root.join("pid")
  }

  /// The most bytes of memory that the job's unit used, in decimal, which
  /// cymgr writes at its end when the job runs in a unit of its own
  /// ([`crate::job::peak`]).
  pub fn memory_peak(&self) -> PathBuf {
    self.root.join("memory_peak")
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

  /// The host's copy of the `.errors` file that the seal line of the gate at
  /// `gate`, counted from 0 in the task's row, names.
  pub fn errors_file(&self, gate: usize) -> PathBuf {
    self.root.join(format!("errors.{gate}"))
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

/// Why a job's cancel file cannot be read or written.
#[derive(Debug, thiserror::Error)]
pub enum CancelError {
  /// The cancel file cannot be read.
  #[error("cannot read the cancel file {path}: {source}")]
  Read {
    /// The cancel file.
    path: PathBuf,
    /// The error of the read.
    #[source]
    source: io::Error,
  },
  /// The cancel file is not a cancel.
  #[error("the cancel file {path} is not a cancel: {source}")]
  Parse {
    /// The cancel file.
    path: PathBuf,
    /// Why it is not a cancel.
    #[source]
    source: serde_json::Error,
  },
  /// The cancel file cannot be written.
  #[error("cannot write the cancel file {path}: {source}")]
  Write {
    /// The cancel file.
    path: PathBuf,
    /// The error of the write.
    #[source]
    source: io::Error,
  },
}

impl JobDir {
  /// The cancel that cybrid asked for, if the job's cancel file is there.
  pub fn read_cancel(&self) -> Result<Option<CancelAsk>, CancelError> {
    let path = self.cancel();
    match fs::read(&path) {
      Ok(bytes) => serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|source| CancelError::Parse { path, source }),
      Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
      Err(source) => Err(CancelError::Read { path, source }),
    }
  }

  /// Writes the job's cancel file whole, by `replace_durably`, so that
  /// cymgr never reads a part of it. It returns when the file is on disk.
  /// Each write has a part file of its own, so two writes at one time each
  /// rename a whole file, and the cancel file is always one of them.
  pub fn write_cancel(&self, ask: &CancelAsk) -> Result<(), CancelError> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let path = self.cancel();
    let write = WRITES.fetch_add(1, Ordering::Relaxed);
    let part = self
      .root
      .join(format!("cancel.{}.{write}.part", std::process::id()));
    let written = serde_json::to_vec(ask)
      .map_err(io::Error::other)
      .and_then(|bytes| replace_durably(&path, &part, |file| file.write_all(&bytes)));
    written.map_err(|source| CancelError::Write { path, source })
  }
}

/// What a task's lens read of its sealed stdout.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LensRead {
  /// The counts of a test lens, or `None` when it found nothing to count.
  pub counts: Option<TestCounts>,
  /// What the seal lens read, for a task whose lens is the seal lens.
  pub seal: Option<SealRead>,
  /// The `.errors` file that each gate of `seal` names, in their order.
  pub errors: Vec<Option<String>>,
}

/// Reads a task's output through a lens.
pub trait Lens {
  /// What the named lens reads of the task's sealed stdout, for a job at
  /// `rev`.
  fn read(&self, lens: &LensName, rev: &Rev, stdout: &Path) -> io::Result<LensRead>;
}

/// The lenses that this host has: a reader for each name of [`LensName`].
#[derive(Debug, Clone, Copy, Default)]
pub struct HostLenses;

impl Lens for HostLenses {
  fn read(&self, lens: &LensName, rev: &Rev, stdout: &Path) -> io::Result<LensRead> {
    // cymgr reads a task's stdout after it took each secret out of it.
    Ok(match read(*lens, rev, stdout, None, None)? {
      Reading::Tap(tap) => LensRead {
        counts: Some(tap.counts()),
        ..LensRead::default()
      },
      Reading::Seal(seal) => LensRead {
        counts: seal.counts(),
        seal: Some(seal.read()),
        errors: seal.errors().to_vec(),
      },
    })
  }
}

impl HostLenses {
  /// Each lens that this host reads, in the order of [`LensName`]: each
  /// name of the list, because the host has a reader for each. facts lists
  /// them.
  pub fn reads() -> Vec<LensName> {
    LensName::ALL.to_vec()
  }

  /// The lines that the named lens gives of a log of a job at `rev`, kept in
  /// `kept`, eg a window of them, with the count of all of them: for the TAP
  /// lens, the lines that explain its failures, and for the seal lens, its
  /// seal lines.
  pub fn lines(
    &self,
    lens: &LensName,
    rev: &Rev,
    log: &Path,
    kept: Ends,
    scrubber: Option<&Scrubber>,
  ) -> io::Result<Lines> {
    Ok(match read(*lens, rev, log, Some(kept), scrubber)? {
      Reading::Tap(tap) => tap.held(),
      Reading::Seal(seal) => seal.held(),
    })
  }
}

/// A lens that has read a whole log.
enum Reading {
  Tap(Tap),
  Seal(Seal),
}

/// Reads a log of a job at `rev` through the named lens, a chunk at a time,
/// scrubbed if there is a scrubber, with its lines for a view in `kept`, if
/// given: the one place that says how the host reads a lens. Each name of
/// [`LensName`] has a reader here.
fn read(
  lens: LensName,
  rev: &Rev,
  log: &Path,
  kept: Option<Ends>,
  scrubber: Option<&Scrubber>,
) -> io::Result<Reading> {
  match lens {
    LensName::Tap => {
      let mut tap = kept.map_or_else(Tap::new, Tap::keeping);
      chunks(scrubber, log, |chunk| tap.feed(chunk))?;
      tap.finish();
      Ok(Reading::Tap(tap))
    }
    LensName::DevbinSeal => {
      let seal = Seal::new(rev);
      let mut seal = match kept {
        Some(kept) => seal.keeping(kept),
        None => seal,
      };
      chunks(scrubber, log, |chunk| seal.feed(chunk))?;
      seal.finish();
      Ok(Reading::Seal(seal))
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
      secrets: None,
      soe: None,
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
        Err(SpecError::Var(VarError::BadName {
          name: name.to_owned()
        })),
        "{name:?}"
      );
    }

    let mut tmpdir = spec();
    tmpdir.env.insert(TMPDIR.to_owned(), "/tmp".to_owned());
    assert_eq!(tmpdir.check(), Err(SpecError::Var(VarError::Tmpdir)));

    let mut nul = spec();
    nul.env.insert("X".to_owned(), "a\0b".to_owned());
    assert!(matches!(nul.check(), Err(SpecError::Nul { .. })));

    assert_eq!(spec().check(), Ok(()));
  }

  /// The spec with the verb of its one step carrying the secret `token` in
  /// the variable `name`.
  fn with_secret(name: &str) -> JobSpec {
    let verb = VerbName::parse("test bats").unwrap();
    let carried = BTreeMap::from([(name.to_owned(), SecretName::parse("token").unwrap())]);
    JobSpec {
      secrets: Some(JobSecrets {
        dir: PathBuf::from("/state/secrets"),
        verbs: BTreeMap::from([(verb, carried)]),
      }),
      ..spec()
    }
  }

  // AT-81f8306a.169: a secret's variable keeps the one rule of a task's
  // variables, check_task_vars, as the environment's do (I1902712): a name
  // that a shell can use, not TMPDIR, and not one that the environment sets.
  #[test]
  fn a_secret_s_variable_keeps_the_rule_of_each_variable_of_a_task() {
    assert_eq!(with_secret("TOKEN").check(), Ok(()));
    assert_eq!(
      with_secret("A B").check(),
      Err(SpecError::Var(VarError::BadName {
        name: "A B".to_owned()
      }))
    );
    assert_eq!(
      with_secret(TMPDIR).check(),
      Err(SpecError::Var(VarError::Tmpdir))
    );
    let mut clash = with_secret("TOKEN");
    clash.env.insert("TOKEN".to_owned(), "x".to_owned());
    assert_eq!(
      clash.check(),
      Err(SpecError::Var(VarError::SetByEnv {
        name: "TOKEN".to_owned(),
        secret: SecretName::parse("token").unwrap(),
      }))
    );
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

  #[test]
  fn cancels_that_are_written_at_one_time_each_leave_a_whole_cancel_file() {
    let dir = crate::job::testdir::TestDir::new("files-cancel-race");
    let job = JobDir::new(dir.path().join("job"));
    fs::create_dir_all(job.root()).unwrap();
    let writes = 50;
    let writers: Vec<_> = ["core", "local"]
      .into_iter()
      .map(|name| {
        let job = job.clone();
        let by = IdentityName::parse(name).unwrap();
        std::thread::spawn(move || {
          for _ in 0..writes {
            job.write_cancel(&CancelAsk { by: by.clone() }).unwrap();
            assert!(job.read_cancel().unwrap().is_some());
          }
        })
      })
      .collect();
    for writer in writers {
      writer.join().unwrap();
    }

    assert!(job.read_cancel().unwrap().is_some());
    let parts: Vec<String> = fs::read_dir(job.root())
      .unwrap()
      .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
      .filter(|name| name.ends_with(".part"))
      .collect();
    assert!(parts.is_empty(), "{parts:?}");
  }
}
