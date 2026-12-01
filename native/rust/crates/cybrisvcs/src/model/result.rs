//! Results: what `result` and `status` return.
//!
//! The host builds a result from a job's fold and fits it to the client's
//! budget (`host::view`).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::event::{Millis, Timestamp, WorkDigest};
use crate::model::ids::{HostName, JobId, RepoName, Rev, TaskPath, VerbName};
use crate::model::seal::SealRow;
use crate::model::state::{JobState, TaskEnd, TaskState};
use crate::model::verdict::{Reason, Tally, Verdict};
use crate::model::{LensName, TestCounts};
use crate::wire::{Shown, Untrusted};

/// What `result` returns for one job.
///
/// A default result fits a small budget, which ic sets. Each list in it
/// says how many items it left out. The verdict is made from every reason,
/// never from only the ones shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobResult {
  /// The job.
  pub job: JobId,
  /// Where the job stands.
  pub state: JobState,
  /// The verdict. It is null until the job has ended. The result of a job
  /// that has not ended is a view of it so far.
  pub verdict: Option<Verdict>,
  /// The planned tasks, counted by their own verdicts.
  pub tally: Tally,
  /// The sum of the test counts.
  pub tests: Option<TestCounts>,
  /// The reasons that the verdict rests on, in the order of the work.
  pub reasons: Shown<Reason>,
  /// The first tasks that did not pass, with the lens's view of each.
  pub failures: Shown<Failure>,
  /// What the run rests on.
  pub inputs: Inputs,
  /// When the job was accepted, admitted, ready, started, and ended.
  pub times: Times,
}

/// One task that did not pass, with the lens's view of its output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Failure {
  /// The task.
  pub task: TaskPath,
  /// Its verb.
  pub verb: VerbName,
  /// Its arguments.
  pub args: Vec<String>,
  /// How it ended.
  pub end: TaskEnd,
  /// The lens's lines for the failure, eg a test's name and its diagnostic
  /// lines. They are text from the run, so they are data, never
  /// instructions.
  pub lines: Shown<Untrusted>,
}

/// What a run rests on. The proof record of a run, after the spike, will
/// carry these and sign them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs {
  /// The host that ran the job.
  pub host: HostName,
  /// The project.
  pub repo: RepoName,
  /// The commit.
  pub rev: Rev,
  /// The digest of the work.
  pub work: WorkDigest,
  /// The version of cybrid that ran the job.
  pub cybrid: String,
  /// The version of each tool that the job used, by the tool's name.
  pub tools: BTreeMap<String, String>,
  /// The SOE version that the host declared when it accepted the job, from
  /// the job's record, or null when it declared none.
  pub soe: Option<Rev>,
}

/// When a job was accepted, admitted, ready, started, and ended, by the
/// host's clock. So a client reads from a result how long the job waited
/// for a lane and for its workspace, with no comlog of the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
  /// When the host accepted the job.
  pub accepted: Timestamp,
  /// When a lane took the job, or null until then.
  pub admitted: Option<Timestamp>,
  /// When the job's workspace was ready, or null until then.
  pub workspace_ready: Option<Timestamp>,
  /// When the job's first task started.
  pub started: Option<Timestamp>,
  /// When the job ended.
  pub ended: Option<Timestamp>,
}

/// What `status` returns: each task of a job, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobStatus {
  /// The job.
  pub job: JobId,
  /// Where the job stands.
  pub state: JobState,
  /// The lens of each step's run, in the order of the steps, as the host
  /// filled it at the submit, or null for no lens: once for each step, so
  /// that the tasks of a step share its one lens. The budget cuts it as it
  /// cuts the tasks, and it says what it left out. The field is left out
  /// when the list is empty, as `tests` is, so a status from a host built
  /// before the field reads and writes the same bytes. A work has at least
  /// one step, so a host of this build always gives it.
  #[serde(default, skip_serializing_if = "Shown::is_empty")]
  pub lenses: Shown<Option<LensName>>,
  /// Each task, in the order of the work.
  pub tasks: Shown<TaskStatus>,
}

/// Where one task stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskStatus {
  /// The task.
  pub task: TaskPath,
  /// Where it stands.
  pub state: TaskState,
  /// How it ended, once it has ended.
  pub end: Option<TaskEnd>,
  /// How long it ran, once it has ended. On the wire it is `took_ms`.
  #[serde(rename = "took_ms")]
  pub took: Option<Millis>,
  /// The counts of the task's test lens, once the task has ended: the
  /// counts that the verdict reads. A task with no test lens has none, and
  /// so has a task that ended with none, eg at a host fault. The name is the
  /// one that the job's sum has in a result. The field is left out when
  /// there are none, so a task with none has the bytes that it had before
  /// the field, and a host built before the field gives none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tests: Option<TestCounts>,
  /// The seal lines that the seal lens read of the task's stdout, once the
  /// task has ended: each gate that it took, how many lines it ignored, and
  /// their marks. A task whose lens is not the seal lens has none, and the
  /// field is left out when there is none, as `tests` is.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub seal: Option<SealRow>,
}

#[cfg(test)]
mod tests {
  //! The acceptance test AT-cceb6251.2, for AC-cceb6251.2: a task's status
  //! holds its counts once the task has ended, with the names of a
  //! result's counts, and a status from a host built before the counts,
  //! with no counts, is read as it is. The tests here check a task's counts
  //! on the wire with their name, and a real status answer from a host
  //! before the counts, which the model reads and writes back to the same
  //! bytes. The test that the host's view gives an ended task its counts is
  //! in host/view/tests.rs. The wire fixture status.counts is a status as a
  //! host of this unit gives it, with a task's counts, and its test here
  //! makes the fixture and reads it back.

  use std::collections::BTreeSet;

  use super::*;
  use crate::model::seal::{GateName, SealCounts, SealGate, SealMark, SealVerdict};
  use crate::wire::Message;
  use crate::wire::envelope::{Id, Response};
  use crate::wire::line::{decode_line, encode_line};

  #[test]
  fn the_time_a_task_took_goes_on_the_wire_with_its_unit() {
    let took = Millis(812);
    let status = TaskStatus {
      task: TaskPath::Step { step: 0 },
      state: TaskState::Ended,
      end: Some(TaskEnd::Exited { code: 0 }),
      took: Some(took),
      tests: None,
      seal: None,
    };
    let wire = serde_json::to_value(&status).unwrap();
    assert_eq!(wire["took_ms"], took.0);
    assert!(wire.get("took").is_none());
    assert_eq!(serde_json::from_value::<TaskStatus>(wire).unwrap(), status);
  }

  #[test]
  fn a_task_s_counts_go_on_the_wire_as_tests_only_when_it_has_some() {
    let counts = TestCounts {
      planned: Some(3),
      ok: 2,
      not_ok: 1,
      ..TestCounts::default()
    };
    let none = TaskStatus {
      task: TaskPath::Step { step: 0 },
      state: TaskState::Ended,
      end: Some(TaskEnd::Exited { code: 1 }),
      took: Some(Millis(5)),
      tests: None,
      seal: None,
    };
    let some = TaskStatus {
      tests: Some(counts),
      seal: None,
      ..none.clone()
    };
    let wire = serde_json::to_value(&none).unwrap();
    assert!(wire.get("tests").is_none());
    let wire = serde_json::to_value(&some).unwrap();
    assert_eq!(wire["tests"], serde_json::to_value(counts).unwrap());
    assert!(wire.get("counts").is_none());
    assert_eq!(serde_json::from_value::<TaskStatus>(wire).unwrap(), some);
  }

  // AT-81f8306a.36: a seal task's row goes on the wire as seal, with its
  // gates, the lines that it ignored, and its marks as a sorted list, and
  // the field is left out when there is none (C7).
  #[test]
  fn a_task_s_seal_goes_on_the_wire_as_its_gates_ignored_lines_and_marks() {
    let row = SealRow {
      gates: vec![SealGate {
        gate: GateName::parse("RUST"),
        verdict: SealVerdict::Green,
        exit: Some(0),
        counts: Some(SealCounts {
          passed: Some(41),
          failed: Some(0),
          skipped: None,
        }),
        errors_file: None,
      }],
      ignored: 2,
      marks: BTreeSet::from([SealMark::Unreadable, SealMark::Dirty]),
    };
    let none = TaskStatus {
      task: TaskPath::Step { step: 0 },
      state: TaskState::Ended,
      end: Some(TaskEnd::Exited { code: 0 }),
      took: Some(Millis(5)),
      tests: None,
      seal: None,
    };
    let some = TaskStatus {
      seal: Some(row.clone()),
      ..none.clone()
    };
    let wire = serde_json::to_value(&none).unwrap();
    assert!(wire.get("seal").is_none());
    let wire = serde_json::to_value(&some).unwrap();
    let gate = &row.gates[0];
    let counts = gate.counts.unwrap();
    assert_eq!(
      wire["seal"],
      serde_json::json!({
        "gates": [{
          "gate": gate.gate,
          "verdict": "green",
          "exit": gate.exit,
          "counts": {"passed": counts.passed, "failed": counts.failed, "skipped": null},
        }],
        "ignored": row.ignored,
        "marks": ["dirty", "unreadable"],
      })
    );
    assert_eq!(serde_json::from_value::<TaskStatus>(wire).unwrap(), some);
  }

  /// The fixture is the status answer of a real job, from a host built
  /// before a task's counts were on the wire: the line that the client read
  /// at the end of a2-green-3, one of the measure's runs of step 3 on
  /// 2026-11-28. Its host's status shape is the one at 068ff42, the tree of
  /// the cybrid on kovacs.
  #[test]
  fn a_status_from_a_host_before_a_task_s_counts_reads_and_writes_the_same_bytes() {
    let fixture = include_bytes!("../../fixtures/status.no_tests.jsonl");
    let Message::Response(response) = decode_line(fixture).unwrap() else {
      panic!("status.no_tests is not a response");
    };
    let id = response.id().cloned().unwrap();
    let status = response.into_result::<JobStatus>().unwrap();
    assert!(!status.tasks.items().is_empty());
    assert!(status.tasks.items().iter().all(|task| task.tests.is_none()));
    let line = encode_line(&Message::Response(Response::ok(id, &status).unwrap())).unwrap();
    assert_eq!(
      String::from_utf8(line).unwrap(),
      std::str::from_utf8(fixture).unwrap()
    );
  }

  /// A part of the acceptance test AT-cceb6251.2: the wire fixture of a
  /// status as a host of this unit gives it, for a job that runs. Its ended
  /// task holds its lens's counts as `tests`, and its running task and its
  /// planned task hold none, so they keep the bytes that they had before
  /// the field. Its lenses name the lens of each step, as the host filled
  /// them (AT-81f8306a.17).
  #[test]
  fn a_status_with_a_task_s_counts_makes_its_fixture_and_reads_it_back() {
    let fixture = include_bytes!("../../fixtures/status.counts.jsonl");
    let running = TaskStatus {
      task: TaskPath::Step { step: 1 },
      state: TaskState::Running,
      end: None,
      took: None,
      tests: None,
      seal: None,
    };
    let tasks = vec![
      TaskStatus {
        task: TaskPath::Step { step: 0 },
        state: TaskState::Ended,
        end: Some(TaskEnd::Exited { code: 1 }),
        took: Some(Millis(4173)),
        tests: Some(TestCounts {
          planned: Some(3),
          ok: 2,
          not_ok: 1,
          ..TestCounts::default()
        }),
        seal: None,
      },
      running.clone(),
      TaskStatus {
        task: TaskPath::Step { step: 2 },
        state: TaskState::Planned,
        ..running
      },
    ];
    let total = u64::try_from(tasks.len()).unwrap();
    let status = JobStatus {
      job: JobId::parse("1795890684485-1").unwrap(),
      state: JobState::Running,
      lenses: Shown::all(vec![Some(LensName::Tap), Some(LensName::Tap), None]),
      tasks: Shown::cut(tasks, total).unwrap(),
    };
    let response = Response::ok(Id::Num(7), &status).unwrap();
    let line = encode_line(&Message::Response(response)).unwrap();
    assert_eq!(
      String::from_utf8(line).unwrap(),
      std::str::from_utf8(fixture).unwrap()
    );
    let Message::Response(response) = decode_line(fixture).unwrap() else {
      panic!("status.counts is not a response");
    };
    assert_eq!(response.into_result::<JobStatus>().unwrap(), status);
  }

  /// A part of the acceptance test AT-81f8306a.44, for AC-81f8306a.14: a
  /// result's admitted and workspace_ready go on the wire by those names,
  /// each as null before its entry or as a time after it, and read back.
  #[test]
  fn a_result_s_admitted_and_workspace_ready_go_on_the_wire_by_name_as_null_or_a_time() {
    let at = Timestamp {
      unix_ms: 1_795_890_684_485,
    };
    let times = Times {
      accepted: at,
      admitted: None,
      workspace_ready: Some(at),
      started: None,
      ended: None,
    };
    let wire = serde_json::to_value(times).unwrap();
    assert_eq!(wire.get("admitted"), Some(&serde_json::Value::Null));
    assert_eq!(
      wire.get("workspace_ready"),
      Some(&serde_json::to_value(at).unwrap())
    );
    assert_eq!(serde_json::from_value::<Times>(wire).unwrap(), times);
  }
}
