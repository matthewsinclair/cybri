//! What a restart does with each job that it finds.
//!
//! A job's comlog, and whether a cymgr holds the job's lock, say where the
//! job stands. The host never runs a task twice. So a job whose cymgr began
//! it and is gone, with no end, is lost, and the host ends it.

use crate::job::comlog::{self, Entry};
use crate::model::event::{EventKind, WorkDigest};
use crate::model::ids::{IdentityName, LaneName, RequestId};
use crate::model::verdict::Verdict;

/// What a restart does with one job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
  /// The job waits for its lane.
  Queue,
  /// The job has its lane, and its workspace is not ready: make it again.
  Prepare,
  /// The job's workspace is ready, and no cymgr began it: start its cymgr.
  Launch,
  /// A cymgr runs the job: wait until it ends.
  Watch,
  /// The job's cymgr began it and is gone, and the job has no end. Each
  /// task with no end is lost, and the host ends the job.
  Lost,
  /// The job was asked to stop before its cymgr began it. Each task ends as
  /// not run, and the host ends the job.
  Cancel,
  /// The job has ended.
  Ended {
    /// Its verdict.
    verdict: Verdict,
  },
}

/// Says what a restart does with a job, from its comlog's entries and from
/// whether a cymgr holds the job's lock.
pub fn resume(entries: &[Entry], cymgr_runs: bool) -> Resume {
  if let Some(verdict) = comlog::verdict(entries) {
    Resume::Ended { verdict }
  } else if cymgr_runs {
    Resume::Watch
  } else if comlog::began(entries) {
    Resume::Lost
  } else if entries
    .iter()
    .any(|entry| matches!(entry.kind, EventKind::CancelAsked { .. }))
  {
    Resume::Cancel
  } else if lane(entries).is_none() {
    Resume::Queue
  } else if entries
    .iter()
    .any(|entry| matches!(entry.kind, EventKind::WorkspaceReady { .. }))
  {
    Resume::Launch
  } else {
    Resume::Prepare
  }
}

/// The lane that admitted the job, if one did.
pub fn lane(entries: &[Entry]) -> Option<LaneName> {
  entries.iter().find_map(|entry| match &entry.kind {
    EventKind::Admitted { lane } => Some(lane.clone()),
    _ => None,
  })
}

/// The request id, the caller's name, and the work's digest from the job's
/// `Accepted` entry, which must be its first.
pub fn accepted(entries: &[Entry]) -> Option<(RequestId, IdentityName, WorkDigest)> {
  match &entries.first()?.kind {
    EventKind::Accepted {
      request,
      identity,
      work,
    } => Some((request.clone(), identity.clone(), *work)),
    _ => None,
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::event::{Millis, Timestamp, WorkDigest};
  use crate::model::ids::{IdentityName, RequestId, Rev, Sha256, TaskPath};
  use crate::model::state::TaskEnd;

  const AT: Timestamp = Timestamp {
    unix_ms: 1_764_259_200_000,
  };

  const TASK: TaskPath = TaskPath::Step { step: 0 };

  fn entries(kinds: Vec<EventKind>) -> Vec<Entry> {
    (1..)
      .zip(kinds)
      .map(|(seq, kind)| Entry { seq, at: AT, kind })
      .collect()
  }

  fn accepted_kind() -> EventKind {
    EventKind::Accepted {
      request: RequestId::parse("r1").unwrap(),
      identity: IdentityName::parse("core").unwrap(),
      work: WorkDigest(Sha256::of(b"work")),
    }
  }

  fn admitted() -> EventKind {
    EventKind::Admitted {
      lane: LaneName::parse("cargo").unwrap(),
    }
  }

  fn ready() -> EventKind {
    EventKind::WorkspaceReady {
      rev: Rev::parse(&"a".repeat(40)).unwrap(),
    }
  }

  fn asked() -> EventKind {
    EventKind::CancelAsked {
      by: IdentityName::parse("core").unwrap(),
    }
  }

  #[test]
  fn a_job_resumes_from_the_last_step_that_its_comlog_holds() {
    let cases = [
      (vec![accepted_kind()], Resume::Queue),
      (vec![accepted_kind(), admitted()], Resume::Prepare),
      (vec![accepted_kind(), admitted(), ready()], Resume::Launch),
    ];
    for (kinds, want) in cases {
      assert_eq!(resume(&entries(kinds.clone()), false), want, "{kinds:?}");
    }
  }

  #[test]
  fn a_job_whose_cymgr_runs_is_watched_and_one_whose_cymgr_is_gone_is_lost() {
    let begun = entries(vec![
      accepted_kind(),
      admitted(),
      ready(),
      EventKind::TaskStarted { task: TASK },
    ]);
    assert_eq!(resume(&begun, true), Resume::Watch);
    assert_eq!(resume(&begun, false), Resume::Lost);

    let launched = entries(vec![accepted_kind(), admitted(), ready()]);
    assert_eq!(resume(&launched, true), Resume::Watch);
  }

  #[test]
  fn a_job_that_has_ended_stays_ended_while_its_cymgr_exits() {
    let ended = entries(vec![
      accepted_kind(),
      admitted(),
      ready(),
      EventKind::TaskStarted { task: TASK },
      EventKind::TaskEnded {
        task: TASK,
        end: TaskEnd::Exited { code: 1 },
        took: Millis(5),
        counts: None,
      },
      EventKind::JobEnded {
        verdict: Verdict::Fail,
      },
    ]);
    for cymgr_runs in [false, true] {
      assert_eq!(
        resume(&ended, cymgr_runs),
        Resume::Ended {
          verdict: Verdict::Fail
        }
      );
    }
  }

  #[test]
  fn a_job_asked_to_stop_before_its_cymgr_began_it_is_cancelled() {
    let queued = entries(vec![accepted_kind(), asked()]);
    assert_eq!(resume(&queued, false), Resume::Cancel);
    let ready = entries(vec![accepted_kind(), admitted(), ready(), asked()]);
    assert_eq!(resume(&ready, false), Resume::Cancel);
    assert_eq!(resume(&ready, true), Resume::Watch);
  }

  #[test]
  fn the_accepted_entry_is_the_first_or_the_job_has_none() {
    let first = accepted(&entries(vec![accepted_kind(), admitted()]));
    let Some((request, identity, work)) = first else {
      panic!("no accepted entry");
    };
    assert_eq!(request, RequestId::parse("r1").unwrap());
    assert_eq!(identity, IdentityName::parse("core").unwrap());
    assert_eq!(work, WorkDigest(Sha256::of(b"work")));
    assert_eq!(accepted(&entries(vec![admitted(), accepted_kind()])), None);
    assert_eq!(accepted(&[]), None);
  }

  #[test]
  fn the_lane_is_the_one_that_admitted_the_job() {
    assert_eq!(lane(&entries(vec![accepted_kind()])), None);
    assert_eq!(
      lane(&entries(vec![accepted_kind(), admitted()])),
      Some(LaneName::parse("cargo").unwrap())
    );
  }
}
