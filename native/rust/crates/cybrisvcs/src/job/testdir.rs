//! Test helpers: testkit's directory of its own for each test, the spec of
//! a job whose steps run programs that each host has, and git, as the host
//! runs it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub use testkit::dir::TestDir;

use crate::host::workspace::git;
use crate::job::files::{JobSpec, Program};
use crate::job::machine::Rules;
use crate::model::event::Millis;
use crate::model::ids::{JobId, RepoName, Rev, VerbName};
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
        rev: Rev::parse(&"a".repeat(40)).unwrap(),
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
  }
}

/// Runs git in `dir` as the host runs it, and gives its stdout without its
/// last newline. A commit needs a name and an email, and no config file
/// gives them here.
pub fn git_ok(dir: &Path, args: &[&str]) -> String {
  let output = git(dir)
    .unwrap()
    .args(["-c", "user.name=cybri"])
    .args(["-c", "user.email=cybri@example.com"])
    .args(args)
    .output()
    .unwrap();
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
