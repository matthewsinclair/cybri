//! Test helpers: testkit's directory of its own for each test, the spec of
//! a job whose steps run programs that each host has, git, as the host
//! runs it, and the record of a job, as the host reads it for a view.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub use testkit::dir::TestDir;

use crate::host::registry::Record;
use crate::host::view::About;
use crate::host::workspace::git;
use crate::job::comlog::Entry;
use crate::job::files::{JobSpec, Program};
use crate::job::machine::Rules;
use crate::model::event::{EventKind, Millis, Timestamp, WorkDigest};
use crate::model::ids::{
  HostName, IdentityName, JobId, RepoName, RequestId, Rev, Sha256, TaskPath, VerbName,
};
use crate::model::state::TaskEnd;
use crate::model::verdict::Verdict;
use crate::model::work::{Does, OnFail, Run, Seconds, Step, Work, Workspace};

/// A step that runs the verb `verb` with `args`, under a bound of `bound`
/// seconds if it has one. A failure stops the job.
pub fn step(verb: &str, args: &[&str], bound: Option<u64>) -> Step {
  Step {
    does: Does::Run(Run {
      verb: VerbName::parse(verb).unwrap(),
      args: args.iter().map(|arg| (*arg).to_owned()).collect(),
      bound: bound.map(Seconds),
      lens: None,
    }),
    on_fail: OnFail::Stop,
  }
}

/// The revision of each job that [`spec`] makes.
pub fn rev() -> Rev {
  Rev::parse(&"a".repeat(40)).unwrap()
}

/// A job whose launcher is `/usr/bin/env -i`, which has the contract of
/// cywkr, and whose verb surface is `/usr/bin/env`. So a verb's word is
/// the program that the task runs. Its workspace is made in `dir`.
pub fn spec(dir: &TestDir, steps: Vec<Step>) -> JobSpec {
  let workspace = dir.path().join("workspace");
  fs::create_dir_all(&workspace).unwrap();
  JobSpec {
    job: JobId::parse("j1").unwrap(),
    work: Work {
      workspace: Workspace {
        repo: RepoName::parse("devbin").unwrap(),
        rev: rev(),
      },
      lane: None,
      bound: None,
      steps,
    },
    rules: Rules {
      job_bound: Millis(60_000),
      at_once: 2,
      grace: Millis(2_000),
    },
    workspace,
    launcher: Program {
      path: PathBuf::from("/usr/bin/env"),
      args: vec!["-i".to_owned()],
    },
    surface: Program {
      path: PathBuf::from("/usr/bin/env"),
      args: vec![],
    },
    env: BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]),
    secrets: None,
  }
}

/// Runs git in `dir` as the host runs it, and gives its stdout without its
/// last newline. A commit takes the fixed identity that the host gives each
/// git command.
pub fn git_ok(dir: &Path, args: &[&str]) -> String {
  let output = git(dir).unwrap().args(args).output().unwrap();
  assert!(
    output.status.success(),
    "git {args:?} in {}: {}",
    dir.display(),
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8(output.stdout)
    .unwrap()
    .trim_end()
    .to_owned()
}

/// Adds the file `name` to the repository at `repo`, commits it, and gives
/// the id of the commit.
pub fn commit(repo: &Path, name: &str) -> Rev {
  fs::write(repo.join(name), format!("{name}\n")).unwrap();
  git_ok(repo, &["add", name]);
  git_ok(repo, &["commit", "--quiet", "--message", name]);
  Rev::parse(&git_ok(repo, &["rev-parse", "HEAD"])).unwrap()
}

/// The time of each entry of a [`record`].
pub const AT: Timestamp = Timestamp {
  unix_ms: 1_764_259_200_000,
};

/// How long each task took that [`exited`] ends.
pub const TOOK: Millis = Millis(5);

/// The path of step `step` of a work.
pub fn step_path(step: u32) -> TaskPath {
  TaskPath::Step { step }
}

/// The record of a job with `steps` steps, whose comlog has its Accepted
/// entry and then `kinds`, as the host reads it for a view.
pub fn record(dir: &TestDir, steps: u32, kinds: Vec<EventKind>) -> Record {
  let steps = (0..steps).map(|_| step("true", &[], None)).collect();
  let spec = spec(dir, steps);
  let accepted = EventKind::Accepted {
    request: RequestId::parse("r1").unwrap(),
    identity: IdentityName::parse("core").unwrap(),
    work: WorkDigest(Sha256::of(b"work")),
    parked: false,
  };
  let entries = (1..)
    .zip(std::iter::once(accepted).chain(kinds))
    .map(|(seq, kind)| Entry { seq, at: AT, kind })
    .collect();
  Record {
    id: spec.job.clone(),
    spec,
    entries,
    torn: None,
  }
}

/// The start of step `step`.
pub fn started(step: u32) -> EventKind {
  EventKind::TaskStarted {
    task: step_path(step),
  }
}

/// The end of step `step`, which exited with `code` after [`TOOK`].
pub fn exited(step: u32, code: i32) -> EventKind {
  EventKind::TaskEnded {
    task: step_path(step),
    end: TaskEnd::Exited { code },
    took: TOOK,
    counts: None,
    seal: None,
  }
}

/// The end of a job, with `verdict`.
pub fn job_ended(verdict: Verdict) -> EventKind {
  EventKind::JobEnded { verdict }
}

/// What a test's host says of itself in each result.
pub fn about() -> About {
  About {
    host: HostName::parse("rhadamanth").unwrap(),
    cybrid: crate::host::VERSION.to_owned(),
    tools: BTreeMap::new(),
  }
}
