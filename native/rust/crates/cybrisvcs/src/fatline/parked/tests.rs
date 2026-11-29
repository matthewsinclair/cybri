//! The tests of the client's check of the parked jobs that `approvals.list`
//! shows: AT-81f8306a.67 to .69, .120, .121, and .127, for AC-81f8306a.32.

use super::*;
use crate::fatline::testing::{job, parked_job, work};
use crate::model::ids::{RepoName, Rev, Sha256, TaskPath, VerbName};
use crate::model::work::Work;
use crate::wire::shown::Shown;

/// A list of these parked jobs, whole.
fn approvals(jobs: Vec<ParkedJob>) -> Approvals {
  Approvals {
    jobs: Shown::all(jobs),
  }
}

/// The fake's work with its step twice, so that its jobs have two tasks.
fn two_tasks() -> Work {
  let mut work = work();
  let again = work.steps[0].clone();
  work.steps.push(again);
  work
}

/// A digest of no work of these tests.
fn other_digest() -> WorkDigest {
  WorkDigest(Sha256::of(b"other work"))
}

/// The acceptance test AT-81f8306a.67, for AC-81f8306a.32: a job whose
/// digest is not its work's refuses the list, the first job or a later one.
#[test]
fn a_digest_that_is_not_the_work_s_refuses_the_list() {
  listed(&approvals(vec![parked_job(work())])).unwrap();
  let mut lying = parked_job(work());
  lying.digest = other_digest();
  for list in [vec![lying.clone()], vec![parked_job(work()), lying]] {
    let error = listed(&approvals(list)).unwrap_err();
    assert!(matches!(error, ParkedError::Digest { .. }), "{error}");
  }
}

/// The acceptance test AT-81f8306a.68, for AC-81f8306a.32: a job whose repo
/// or rev is not its work's refuses the list.
#[test]
fn a_repo_or_a_rev_that_is_not_the_work_s_refuses_the_list() {
  let mut other_repo = parked_job(work());
  other_repo.repo = RepoName::parse("harmless").unwrap();
  let mut other_rev = parked_job(work());
  other_rev.rev = Rev::parse(&"f".repeat(40)).unwrap();
  for lying in [other_repo, other_rev] {
    let error = listed(&approvals(vec![lying])).unwrap_err();
    assert!(matches!(error, ParkedError::Workspace { .. }), "{error}");
  }
}

/// The acceptance test AT-81f8306a.69, for AC-81f8306a.32: a job whose
/// tasks are not its work's refuses the list: a task left out, or another
/// path, verb, or args.
#[test]
fn a_task_that_is_not_the_work_s_refuses_the_list() {
  listed(&approvals(vec![parked_job(two_tasks())])).unwrap();
  let mut left_out = parked_job(two_tasks());
  left_out.tasks.pop();
  let mut other_path = parked_job(two_tasks());
  other_path.tasks[1].path = TaskPath::Step { step: 0 };
  let mut other_verb = parked_job(two_tasks());
  other_verb.tasks[1].verb = VerbName::parse("release").unwrap();
  let mut other_args = parked_job(two_tasks());
  other_args.tasks[0].args.push("--harmless".to_owned());
  for lying in [left_out, other_path, other_verb, other_args] {
    let error = listed(&approvals(vec![lying])).unwrap_err();
    assert!(matches!(error, ParkedError::Tasks { .. }), "{error}");
  }
}

/// The acceptance test AT-81f8306a.120, for AC-81f8306a.32: a grant is
/// signed only when the job's own work has the digest that it names, and
/// never on the host's word for that digest.
#[test]
fn a_grant_needs_the_digest_of_the_job_s_work() {
  let honest = parked_job(work());
  let list = approvals(vec![honest.clone()]);
  grantable(&list, &job(), honest.digest).unwrap();
  let error = grantable(&list, &job(), other_digest()).unwrap_err();
  assert!(matches!(error, ParkedError::Other { .. }), "{error}");
  let mut lying = honest;
  lying.digest = other_digest();
  let error = grantable(&approvals(vec![lying]), &job(), other_digest()).unwrap_err();
  assert!(matches!(error, ParkedError::Digest { .. }), "{error}");
}

/// The acceptance test AT-81f8306a.121, for AC-81f8306a.32: a grant of a job
/// that the whole list does not show is not signed.
#[test]
fn a_grant_of_a_job_that_the_list_does_not_show_is_not_signed() {
  let list = approvals(vec![parked_job(work())]);
  let absent = JobId::parse("j2").unwrap();
  let error = grantable(&list, &absent, parked_job(work()).digest).unwrap_err();
  assert!(matches!(error, ParkedError::Absent { .. }), "{error}");
}

/// The acceptance test AT-81f8306a.127, for AC-81f8306a.32: a grant of a job
/// that a cut list leaves out is not signed, and says that the list is cut.
#[test]
fn a_grant_of_a_job_that_a_cut_list_leaves_out_says_that_the_list_is_cut() {
  let list = Approvals {
    jobs: Shown::cut(vec![parked_job(work())], 2).unwrap(),
  };
  let left_out = JobId::parse("j2").unwrap();
  let error = grantable(&list, &left_out, parked_job(work()).digest).unwrap_err();
  assert!(
    matches!(
      error,
      ParkedError::Cut {
        shown: 1,
        total: 2,
        ..
      }
    ),
    "{error}"
  );
}
