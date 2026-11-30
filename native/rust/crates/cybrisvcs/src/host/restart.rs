//! What a restart does with each job that it finds.
//!
//! A job's comlog, whether a cymgr holds the job's lock, and whether the
//! job's cancel file is there say where the job stands. The host never runs
//! a task twice. So a job whose cymgr began it and is gone, with no end, is
//! lost, and the host ends it.

use crate::job::comlog::{self, Entry};
use crate::model::event::{EventKind, Timestamp, WorkDigest};
use crate::model::ids::{IdentityName, LaneName, RequestId};
use crate::model::verdict::Verdict;

/// What a restart does with one job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
  /// The job waits for the human's grant.
  Park,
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
  /// The job was asked to stop before its cymgr began it: its cancel file
  /// is there, or its comlog has the ask. Each task ends as not run, and
  /// the host ends the job.
  Cancel,
  /// The job has ended.
  Ended {
    /// Its verdict.
    verdict: Verdict,
  },
}

/// Says what a restart does with a job, from its comlog's entries, from
/// whether a cymgr holds the job's lock, and from whether the job's cancel
/// file is there.
pub fn resume(entries: &[Entry], cymgr_runs: bool, cancel_file: bool) -> Resume {
  if let Some(verdict) = comlog::verdict(entries) {
    Resume::Ended { verdict }
  } else if cymgr_runs {
    Resume::Watch
  } else if comlog::began(entries) {
    Resume::Lost
  } else if cancel_file || asked_by(entries).is_some() {
    Resume::Cancel
  } else if parked(entries) {
    Resume::Park
  } else if lane(entries).is_none() {
    Resume::Queue
  } else if comlog::workspace_ready(entries) {
    Resume::Launch
  } else {
    Resume::Prepare
  }
}

/// The identity that the comlog says asked to cancel the job, if one did.
pub fn asked_by(entries: &[Entry]) -> Option<IdentityName> {
  entries.iter().find_map(|entry| match &entry.kind {
    EventKind::CancelAsked { by } => Some(by.clone()),
    _ => None,
  })
}

/// True when the job waits for the human's grant: its `Accepted` entry says
/// that it parked, and no `Granted` entry follows.
pub fn parked(entries: &[Entry]) -> bool {
  accepted(entries).is_some_and(|accepted| accepted.parked)
    && !entries
      .iter()
      .any(|entry| matches!(entry.kind, EventKind::Granted { .. }))
}

/// The lane that admitted the job, if one did. A job has one `Admitted`
/// entry, because a restart never queues an admitted job again. It is the
/// one reader of that entry: a restart and the host's limit of memory both
/// call it.
pub fn lane(entries: &[Entry]) -> Option<LaneName> {
  entries.iter().find_map(|entry| match &entry.kind {
    EventKind::Admitted { lane } => Some(lane.clone()),
    _ => None,
  })
}

/// A job's `Accepted` entry: when the host took the job, and what it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acceptance {
  /// When the host took the job.
  pub at: Timestamp,
  /// The client's id for the submit.
  pub request: RequestId,
  /// The caller's name in the comlog.
  pub identity: IdentityName,
  /// The digest of the work.
  pub work: WorkDigest,
  /// True when the job parked to wait for the human's grant.
  pub parked: bool,
}

/// The job's `Accepted` entry, whole, which must be its first. It is the
/// one reader of that entry: a restart, a parked job's row, and the views
/// of a job each call it.
pub fn accepted(entries: &[Entry]) -> Option<Acceptance> {
  let first = entries.first()?;
  match &first.kind {
    EventKind::Accepted {
      request,
      identity,
      work,
      parked,
    } => Some(Acceptance {
      at: first.at,
      request: request.clone(),
      identity: identity.clone(),
      work: *work,
      parked: *parked,
    }),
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
      parked: false,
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

  fn parked_kind() -> EventKind {
    match accepted_kind() {
      EventKind::Accepted {
        request,
        identity,
        work,
        ..
      } => EventKind::Accepted {
        request,
        identity,
        work,
        parked: true,
      },
      other => other,
    }
  }

  fn granted() -> EventKind {
    EventKind::Granted {
      by: IdentityName::parse("hv").unwrap(),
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
      assert_eq!(
        resume(&entries(kinds.clone()), false, false),
        want,
        "{kinds:?}"
      );
    }
  }

  // AT-81f8306a.113: a parked job stays parked until its comlog holds a
  // grant, and then it goes on as a queued job does (.17).
  #[test]
  fn a_parked_job_goes_on_only_after_its_grant() {
    let cases = [
      (vec![parked_kind()], Resume::Park),
      (vec![parked_kind(), granted()], Resume::Queue),
      (vec![parked_kind(), granted(), admitted()], Resume::Prepare),
    ];
    for (kinds, want) in cases {
      assert_eq!(
        resume(&entries(kinds.clone()), false, false),
        want,
        "{kinds:?}"
      );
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
    assert_eq!(resume(&begun, true, false), Resume::Watch);
    assert_eq!(resume(&begun, false, false), Resume::Lost);

    let launched = entries(vec![accepted_kind(), admitted(), ready()]);
    assert_eq!(resume(&launched, true, false), Resume::Watch);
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
        seal: None,
      },
      EventKind::JobEnded {
        verdict: Verdict::Fail,
      },
    ]);
    for cymgr_runs in [false, true] {
      assert_eq!(
        resume(&ended, cymgr_runs, false),
        Resume::Ended {
          verdict: Verdict::Fail
        }
      );
    }
  }

  #[test]
  fn a_job_asked_to_stop_before_its_cymgr_began_it_is_cancelled() {
    let queued = entries(vec![accepted_kind(), asked()]);
    assert_eq!(resume(&queued, false, false), Resume::Cancel);
    let made = entries(vec![accepted_kind(), admitted(), ready(), asked()]);
    assert_eq!(resume(&made, false, false), Resume::Cancel);
    assert_eq!(resume(&made, true, false), Resume::Watch);
    assert_eq!(asked_by(&made), Some(IdentityName::parse("core").unwrap()));
    assert_eq!(asked_by(&entries(vec![accepted_kind()])), None);
  }

  #[test]
  fn a_cancel_file_cancels_a_job_that_no_cymgr_began_and_no_other_job() {
    let queued = entries(vec![accepted_kind()]);
    assert_eq!(resume(&queued, false, true), Resume::Cancel);
    let made = entries(vec![accepted_kind(), admitted(), ready()]);
    assert_eq!(resume(&made, false, true), Resume::Cancel);
    assert_eq!(resume(&made, true, true), Resume::Watch);
    let begun = entries(vec![
      accepted_kind(),
      admitted(),
      ready(),
      EventKind::TaskStarted { task: TASK },
    ]);
    assert_eq!(resume(&begun, false, true), Resume::Lost);
  }

  #[test]
  fn the_accepted_entry_is_the_first_or_the_job_has_none() {
    let first = accepted(&entries(vec![accepted_kind(), admitted()]));
    assert_eq!(
      first,
      Some(Acceptance {
        at: AT,
        request: RequestId::parse("r1").unwrap(),
        identity: IdentityName::parse("core").unwrap(),
        work: WorkDigest(Sha256::of(b"work")),
        parked: false,
      })
    );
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
