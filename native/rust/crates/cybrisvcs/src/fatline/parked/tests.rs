//! The tests of the client's check of the parked jobs that `approvals.list`
//! shows: AT-81f8306a.67 to .69 and .120 to .121, for AC-81f8306a.32.

use std::path::PathBuf;

use super::*;
use crate::fatline::testing::{job, work};
use crate::model::calls::{ParkedTask, Surface};
use crate::model::event::Timestamp;
use crate::model::grant::EffectClass;
use crate::model::ids::{LaneName, RepoName, Sha256};
use crate::wire::shown::Shown;

/// The parked job of the fake's work, as an honest host shows it.
fn honest() -> ParkedJob {
  let work = work();
  let tasks = work
    .plan()
    .unwrap()
    .into_iter()
    .map(|task| ParkedTask {
      path: task.path,
      verb: task.verb.clone(),
      class: EffectClass::Build,
      args: task.args,
    })
    .collect();
  ParkedJob {
    job: job(),
    identity: None,
    repo: work.workspace.repo.clone(),
    rev: work.workspace.rev.clone(),
    digest: WorkDigest::of(&work).unwrap(),
    lane: LaneName::parse("bats").unwrap(),
    parked_at: Timestamp { unix_ms: 0 },
    surface: Surface {
      path: PathBuf::from("bin/devbin"),
      args: Vec::new(),
    },
    tasks,
    work,
  }
}

/// A list of these parked jobs.
fn approvals(jobs: Vec<ParkedJob>) -> Approvals {
  Approvals {
    jobs: Shown::all(jobs),
  }
}

/// The acceptance test AT-81f8306a.67, for AC-81f8306a.32: a job whose
/// digest is not its work's refuses the list.
#[test]
fn a_digest_that_is_not_the_work_s_refuses_the_list() {
  listed(&approvals(vec![honest()])).unwrap();
  let mut lying = honest();
  lying.digest = WorkDigest(Sha256::of(b"other work"));
  let error = listed(&approvals(vec![lying])).unwrap_err();
  assert!(matches!(error, ParkedError::Digest { .. }), "{error}");
}

/// The acceptance test AT-81f8306a.68, for AC-81f8306a.32: a job whose repo
/// or rev is not its work's refuses the list.
#[test]
fn a_repo_that_is_not_the_work_s_refuses_the_list() {
  let mut lying = honest();
  lying.repo = RepoName::parse("harmless").unwrap();
  let error = listed(&approvals(vec![lying])).unwrap_err();
  assert!(matches!(error, ParkedError::Workspace { .. }), "{error}");
}

/// The acceptance test AT-81f8306a.69, for AC-81f8306a.32: a job whose
/// tasks are not its work's refuses the list.
#[test]
fn a_task_that_is_not_the_work_s_refuses_the_list() {
  let mut lying = honest();
  lying.tasks[0].args.push("--harmless".to_owned());
  let error = listed(&approvals(vec![lying])).unwrap_err();
  assert!(matches!(error, ParkedError::Tasks { .. }), "{error}");
}

/// The acceptance test AT-81f8306a.120, for AC-81f8306a.32: a grant is
/// signed only when the job's work has the digest that it names.
#[test]
fn a_grant_needs_the_digest_of_the_job_s_work() {
  let list = approvals(vec![honest()]);
  grantable(&list, &job(), honest().digest).unwrap();
  let other = WorkDigest(Sha256::of(b"other work"));
  let error = grantable(&list, &job(), other).unwrap_err();
  assert!(matches!(error, ParkedError::Other { .. }), "{error}");
}

/// The acceptance test AT-81f8306a.121, for AC-81f8306a.32: a grant of a job
/// that the list does not show is not signed.
#[test]
fn a_grant_of_a_job_that_the_list_does_not_show_is_not_signed() {
  let list = approvals(vec![honest()]);
  let absent = JobId::parse("j2").unwrap();
  let error = grantable(&list, &absent, honest().digest).unwrap_err();
  assert!(matches!(error, ParkedError::Absent { .. }), "{error}");
}
