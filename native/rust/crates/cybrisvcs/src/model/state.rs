//! States: where a job and a task stand, and how a task ended.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::wire::Untrusted;

/// Where a job stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
  /// The host has accepted the job, and it waits for the human's grant
  /// before its admission, with no lane and no task: its plan has a verb
  /// that publishes, or a verb above its caller's ceiling. A grant moves it
  /// to queued. A cancel ends it, and a restart of cybrid keeps it parked.
  /// The job's bound does not count the time that it is parked.
  Parked,
  /// The host has accepted the job. It waits for its lane.
  Queued,
  /// The host has admitted the job, and makes its workspace.
  Preparing,
  /// At least one task runs.
  Running,
  /// Every task has ended. The job has a verdict, and its state never
  /// changes again.
  Ended,
}

impl JobState {
  /// True for each state but ended: the job is parked, queued, preparing,
  /// or running. It is the one home of that rule.
  pub fn is_live(self) -> bool {
    self != JobState::Ended
  }
}

/// Where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
  /// It has not started.
  Planned,
  /// Its process runs.
  Running,
  /// It has ended. Its end never changes.
  Ended,
}

/// How a task ended.
///
/// This is a fact that the host records, never a judgement. The fold makes
/// the verdict from it: see [`crate::model::verdict`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskEnd {
  /// The process exited by itself, with this code.
  Exited {
    /// The exit code.
    code: i32,
  },
  /// A signal that the host did not send stopped the process.
  Signalled {
    /// The signal's number.
    signal: i32,
  },
  /// The host stopped the task at its bound, or at its job's bound.
  Bound,
  /// The job reached its lane's limit of memory, and the host's systemd
  /// stopped the job's unit with the result oom-kill. The host writes it for
  /// each task of the job that had started and had no end.
  MemoryLimit,
  /// The host stopped the task because a client cancelled the job.
  Cancelled,
  /// The process is gone, and no exit status was recorded: eg its cymgr
  /// stopped, or the host restarted. The host never shows such a task as
  /// running.
  Lost,
  /// The task did not start.
  NotRun {
    /// Why it did not start.
    why: NotRun,
  },
  /// The host could not run the task, or could not keep its log whole.
  HostFault {
    /// What the host could not do.
    fault: HostFault,
    /// The host's words about the fault. They can hold text from a tool,
    /// eg git, so they are not trusted.
    detail: Untrusted,
  },
}

/// Why a task did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotRun {
  /// An earlier step did not pass, and it said to stop.
  EarlierStep {
    /// The index of that step.
    step: u32,
  },
  /// A client cancelled the job before the task started.
  JobCancelled,
  /// The job reached its bound before the task started.
  JobBound,
}

/// What the host could not do.
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HostFault {
  /// It could not make the workspace.
  Workspace,
  /// It could not start the process.
  Spawn,
  /// It could not write the task's exit status, eg because the disk is full.
  Disk,
  /// After the task's process was gone, it could not take the secrets out of
  /// the task's logs, seal them, or read them through the task's lens. So
  /// the task's logs may not be whole, sealed, or read.
  Log,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn each_kind_of_end_comes_back_whole_from_the_wire() {
    let ends = [
      TaskEnd::Exited { code: 1 },
      TaskEnd::Signalled { signal: 9 },
      TaskEnd::Bound,
      TaskEnd::MemoryLimit,
      TaskEnd::Cancelled,
      TaskEnd::Lost,
      TaskEnd::NotRun {
        why: NotRun::EarlierStep { step: 2 },
      },
      TaskEnd::HostFault {
        fault: HostFault::Disk,
        detail: Untrusted::from_text("no space left on device"),
      },
    ];
    for end in ends {
      let json = serde_json::to_string(&end).unwrap();
      assert_eq!(
        serde_json::from_str::<TaskEnd>(&json).unwrap(),
        end,
        "{json}"
      );
    }
  }
}
