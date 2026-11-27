//! Refusals: why the host does not do what a call asks.
//!
//! Each function of the trait that the facade implements gives a typed
//! refusal. serve puts it on the wire as the error object of its kind, with
//! its message, its next step, and its fields as the detail. The host gives
//! these refusals itself, so this type is the one home of the host's
//! refusals. cc owns what each refusal means and its next step, and ic owns
//! its shape on the wire.

use serde::Serialize;

use crate::model::grant::Widenings;
use crate::model::ids::{IdentityName, JobId, RepoName, RequestId, Rev, TaskPath, VerbName};
use crate::model::work::WorkError;
use crate::wire::{ErrorKind, Method};

/// Why the host does not do what a call asks. Each variant is one error
/// kind of the host's side, or `internal`. Its fields go on the wire as the
/// error's detail, an object with no tag, because the kind names the
/// variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(untagged)]
pub enum Refusal {
  /// The host does not hold the revision for the project.
  #[error("the host does not hold {rev} of {repo}")]
  RevMissing {
    /// The project.
    repo: RepoName,
    /// The revision.
    rev: Rev,
  },
  /// The host's policy has no project of that name.
  #[error("the host's policy has no project {repo}")]
  RepoUnknown {
    /// The project.
    repo: RepoName,
  },
  /// The host's policy has no such verb for the project.
  #[error("the host's policy has no verb {verb} for {repo}")]
  VerbUnknown {
    /// The project.
    repo: RepoName,
    /// The verb.
    verb: VerbName,
  },
  /// The work breaks a rule of its form.
  #[error("the work breaks a rule of its form: {why}")]
  WorkRefused {
    /// The rule that the work breaks.
    why: WorkError,
  },
  /// The caller used this request id for other work.
  #[error("request {request} was used for other work, which is job {job}")]
  RequestConflict {
    /// The request id.
    request: RequestId,
    /// The job that has the request id. It is always the caller's own.
    job: JobId,
  },
  /// The grant does not allow the work.
  #[error("the work asks for more than the grant gives, in {} way(s)", .widenings.0.len())]
  NotAllowed {
    /// Each way in which the work asks for more than the grant gives.
    widenings: Widenings,
  },
  /// The caller has no job with that id. An agent has only the jobs that it
  /// submitted.
  #[error("the host has no job {job} for this caller")]
  JobUnknown {
    /// The job.
    job: JobId,
  },
  /// The job's work plans no task at that path.
  #[error("job {job} has no task {task}")]
  TaskUnknown {
    /// The job.
    job: JobId,
    /// The task.
    task: TaskPath,
  },
  /// The host has less free space than its policy needs, so it takes no
  /// job.
  #[error("the host has {free_bytes} bytes free, and its policy needs {need_bytes}")]
  DiskLow {
    /// The free space, in bytes.
    free_bytes: u64,
    /// The free space that the policy needs, in bytes.
    need_bytes: u64,
  },
  /// The host's policy has no such identity.
  #[error("the host's policy has no identity {identity}")]
  IdentityUnknown {
    /// The identity.
    identity: IdentityName,
  },
  /// The host failed in a way that the call did not cause.
  #[error("the host failed: {what}")]
  Internal {
    /// What failed. It never holds a secret's value.
    what: String,
  },
}

impl Refusal {
  /// The error kind on the wire.
  pub fn kind(&self) -> ErrorKind {
    match self {
      Refusal::RevMissing { .. } => ErrorKind::RevMissing,
      Refusal::RepoUnknown { .. } => ErrorKind::RepoUnknown,
      Refusal::VerbUnknown { .. } => ErrorKind::VerbUnknown,
      Refusal::WorkRefused { .. } => ErrorKind::WorkRefused,
      Refusal::RequestConflict { .. } => ErrorKind::RequestConflict,
      Refusal::NotAllowed { .. } => ErrorKind::NotAllowed,
      Refusal::JobUnknown { .. } => ErrorKind::JobUnknown,
      Refusal::TaskUnknown { .. } => ErrorKind::TaskUnknown,
      Refusal::DiskLow { .. } => ErrorKind::DiskLow,
      Refusal::IdentityUnknown { .. } => ErrorKind::IdentityUnknown,
      Refusal::Internal { .. } => ErrorKind::Internal,
    }
  }

  /// The step to take next.
  pub fn next(&self) -> String {
    match self {
      Refusal::RevMissing { rev, .. } => format!(
        "send {rev} with {}, then submit again",
        Method::TreePut.as_str()
      ),
      Refusal::RepoUnknown { .. } => "name a project that the host's policy has".to_owned(),
      Refusal::VerbUnknown { repo, .. } => format!("name a verb that {repo} defines"),
      Refusal::WorkRefused { .. } => {
        "change the work as the detail says, then submit again".to_owned()
      }
      Refusal::RequestConflict { job, .. } => {
        format!("send new work with a new request id, or send the work of job {job} again")
      }
      Refusal::NotAllowed { .. } => {
        "ask for no more than the grant gives: the detail names each way".to_owned()
      }
      Refusal::JobUnknown { .. } => format!(
        "name a job that {} gave this caller",
        Method::Submit.as_str()
      ),
      Refusal::TaskUnknown { job, .. } => format!(
        "name a task of job {job}, as {} lists them",
        Method::Status.as_str()
      ),
      Refusal::DiskLow { .. } => {
        "submit again when the host has more free space, or submit to another host".to_owned()
      }
      Refusal::IdentityUnknown { .. } => {
        "connect with an identity that the host's policy names".to_owned()
      }
      Refusal::Internal { .. } => {
        "call again once, and if the host fails again, tell the host's owner".to_owned()
      }
    }
  }
}

/// One refusal of each kind, for tests.
#[cfg(test)]
pub(crate) fn one_of_each() -> Vec<Refusal> {
  use crate::model::grant::Widening;
  use crate::model::ids::LaneName;

  let repo = RepoName::parse("devbin").unwrap();
  let job = JobId::parse("j1").unwrap();
  vec![
    Refusal::RevMissing {
      repo: repo.clone(),
      rev: Rev::parse(&"a".repeat(40)).unwrap(),
    },
    Refusal::RepoUnknown { repo: repo.clone() },
    Refusal::VerbUnknown {
      repo,
      verb: VerbName::parse("test bats").unwrap(),
    },
    Refusal::WorkRefused {
      why: WorkError::NoItems { step: 1 },
    },
    Refusal::RequestConflict {
      request: RequestId::parse("r1").unwrap(),
      job: job.clone(),
    },
    Refusal::NotAllowed {
      widenings: Widenings(vec![
        Widening::Repo,
        Widening::Lane(LaneName::parse("heavy").unwrap()),
      ]),
    },
    Refusal::JobUnknown { job: job.clone() },
    Refusal::TaskUnknown {
      job,
      task: TaskPath::Item { step: 1, item: 2 },
    },
    Refusal::DiskLow {
      free_bytes: 1 << 20,
      need_bytes: 1 << 30,
    },
    Refusal::IdentityUnknown {
      identity: IdentityName::parse("agent-1").unwrap(),
    },
    Refusal::Internal {
      what: "the job store could not be read".to_owned(),
    },
  ]
}

#[cfg(test)]
mod tests {
  use std::collections::BTreeSet;

  use serde_json::json;

  use super::*;

  #[test]
  fn each_kind_of_the_hosts_side_and_internal_has_one_refusal() {
    let codes: Vec<i32> = one_of_each()
      .iter()
      .map(|refusal| refusal.kind().code())
      .collect();
    let distinct: BTreeSet<i32> = codes.iter().copied().collect();
    assert_eq!(distinct.len(), codes.len(), "two refusals share a kind");
    // The host side's kinds take positive codes.
    let want: BTreeSet<i32> = ErrorKind::ALL
      .into_iter()
      .filter(|kind| kind.code() > 0 || *kind == ErrorKind::Internal)
      .map(ErrorKind::code)
      .collect();
    assert_eq!(distinct, want);
  }

  #[test]
  fn each_refusal_has_a_message_a_next_step_and_an_object_for_its_detail() {
    for refusal in one_of_each() {
      assert!(
        !refusal.to_string().trim().is_empty(),
        "{refusal:?} has no message"
      );
      assert!(
        !refusal.next().trim().is_empty(),
        "{refusal:?} names no next step"
      );
      let detail = serde_json::to_value(&refusal).unwrap();
      assert!(detail.is_object(), "{refusal:?} has the detail {detail}");
    }
  }

  #[test]
  fn the_detail_is_the_fields_with_no_tag() {
    let refusal = Refusal::TaskUnknown {
      job: JobId::parse("j1").unwrap(),
      task: TaskPath::Item { step: 1, item: 2 },
    };
    assert_eq!(
      serde_json::to_value(refusal).unwrap(),
      json!({ "job": "j1", "task": "1.2" })
    );
  }
}
