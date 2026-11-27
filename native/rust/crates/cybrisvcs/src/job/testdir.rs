//! Test helpers: testkit's directory of its own for each test, and the spec
//! of a job whose steps run programs that each host has.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub use testkit::dir::TestDir;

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
