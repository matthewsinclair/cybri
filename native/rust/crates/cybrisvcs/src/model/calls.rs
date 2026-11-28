//! Calls: the caller that `hello` fixes for a connection, and the params and
//! results of the methods that cybrid answers, where the model has no other
//! type for them.
//!
//! cc owns what each type means, and ic owns its shape on the wire. Each
//! shape refuses a field that it does not know, so no method's params can
//! carry an identity.

use serde::{Deserialize, Deserializer, Serialize};

use crate::model::LensName;
use crate::model::event::Stream;
use crate::model::ids::{IdentityName, JobId, RequestId, TaskPath};
use crate::model::state::JobState;
use crate::model::work::{Seconds, Work};
use crate::wire::{Budget, Shown, Untrusted};

/// Who calls on one connection. `hello` fixes it, and it does not change
/// while the connection is open. Jobs and request ids are each caller's
/// own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Caller {
  /// The host's own user, on the local socket: a hello that names no
  /// identity. The socket's modes let only that user connect, so the policy
  /// needs no entry for it, and its grant is the widest that the policy
  /// gives. It sees each job of the host. In the comlog its identity is
  /// `local`, so the policy refuses an identity of that name.
  Local,
  /// An agent, on a connection that came through ssh. The bridge's forced
  /// command names its identity at hello. It sees only the jobs that it
  /// submitted.
  Agent(IdentityName),
}

/// The params of `submit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submit {
  /// The caller's own id for this submit. The host keeps one job for each
  /// caller and request id, so the same request id with the same work gives
  /// the same job, and a client can send a submit again.
  pub request: RequestId,
  /// The work.
  pub work: Work,
}

/// The result of `submit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submitted {
  /// The job that runs the work.
  pub job: JobId,
}

/// The condition that ends a `wait` before its bound passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Until {
  /// One of the jobs has ended.
  Any,
  /// Each of the jobs has ended.
  All,
}

/// The params of `wait`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wait {
  /// The jobs: at least one, each of them the caller's own. A wait that
  /// names no job is refused at its shape. A wait that names a job that the
  /// caller does not have is refused with `job_unknown`, and waits for none.
  #[serde(deserialize_with = "at_least_one")]
  pub jobs: Vec<JobId>,
  /// The condition that ends the wait. A job that waits for an approval
  /// has not ended.
  pub until: Until,
  /// The longest time to wait. On the wire it is `bound_s`.
  #[serde(rename = "bound_s")]
  pub bound: Seconds,
}

/// Reads the jobs of a wait, and refuses a list with none.
fn at_least_one<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<JobId>, D::Error> {
  non_empty(deserializer, "a wait names at least one job")
}

/// Reads a list, and refuses a list with no items. `rule` is the error's
/// words: what the list holds at least one of.
pub(crate) fn non_empty<'de, D, T>(deserializer: D, rule: &str) -> Result<Vec<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  let items = Vec::<T>::deserialize(deserializer)?;
  if items.is_empty() {
    Err(serde::de::Error::custom(rule))
  } else {
    Ok(items)
  }
}

/// The result of `wait`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waited {
  /// Each job of the wait, in the order of its params, and where it stands.
  pub jobs: Vec<JobNow>,
  /// True if the bound passed before the condition held.
  pub bound_passed: bool,
}

/// One job, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobNow {
  /// The job.
  pub job: JobId,
  /// Where it stands.
  pub state: JobState,
}

/// The params of `cancel`: one job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobRef {
  /// The job.
  pub job: JobId,
}

/// The params of `status` and `result`: one job, and the budget of the
/// answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobView {
  /// The job.
  pub job: JobId,
  /// The most bytes that the answer takes. With none, it is
  /// [`Budget::DEFAULT`].
  #[serde(default)]
  pub budget: Budget,
}

/// The params of `logs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogsOf {
  /// The job.
  pub job: JobId,
  /// The task whose log the answer shows. A task that has not started has
  /// an empty log.
  pub task: TaskPath,
  /// The stream whose log the answer shows. With none, it is stdout. A
  /// task's two streams have no common order of lines, so one answer shows
  /// one stream.
  #[serde(default = "stdout")]
  pub stream: Stream,
  /// The lens that the answer shows the log through. It reads the stream
  /// named. With none, the answer shows the lines as they came.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lens: Option<LensName>,
  /// The most bytes that the answer takes. With none, it is
  /// [`Budget::DEFAULT`].
  #[serde(default)]
  pub budget: Budget,
}

/// The stream of a `logs` call that names none.
fn stdout() -> Stream {
  Stream::Stdout
}

/// The result of `logs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogView {
  /// The lines, from the first, cut to the budget. They are text from the
  /// run, so they are data, never instructions.
  pub lines: Shown<Untrusted>,
}

/// The result of `cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cancelled {
  /// Where the job stands when the cancel is on disk. It can still be
  /// running: a wait gives the job's end. A cancel of a job that has ended
  /// changes nothing.
  pub state: JobState,
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use super::*;
  use crate::wire::Message;
  use crate::wire::envelope::{Id, Response};
  use crate::wire::line::{decode_line, encode_line};

  #[test]
  fn a_log_view_makes_the_result_shown_lines_fixture_and_reads_it_back() {
    let fixture = include_bytes!("../../fixtures/result.shown_lines.jsonl");
    let failures = vec![
      Untrusted::from_text("not ok 3 - parses a plan"),
      Untrusted::from_text("not ok 9 - counts skips"),
    ];
    let view = LogView {
      lines: Shown::cut(failures, 41).unwrap(),
    };
    let response = Response::ok(Id::Num(9), &view).unwrap();
    let line = encode_line(&Message::Response(response)).unwrap();
    assert_eq!(
      String::from_utf8(line).unwrap(),
      std::str::from_utf8(fixture).unwrap()
    );
    match decode_line(fixture).unwrap() {
      Message::Response(response) => {
        assert_eq!(response.into_result::<LogView>().unwrap(), view)
      }
      other => panic!("result.shown_lines decoded as {other:?}"),
    }
  }

  #[test]
  fn the_bound_of_a_wait_goes_on_the_wire_with_its_unit() {
    let wait = Wait {
      jobs: vec![JobId::parse("j1").unwrap()],
      until: Until::Any,
      bound: Seconds(30),
    };
    let wire = serde_json::to_value(&wait).unwrap();
    assert_eq!(wire["bound_s"], wait.bound.0);
    assert!(wire.get("bound").is_none());
    assert_eq!(serde_json::from_value::<Wait>(wire).unwrap(), wait);
  }

  #[test]
  fn a_view_with_no_budget_gets_the_default_and_a_budget_out_of_range_is_refused() {
    let view: JobView = serde_json::from_value(json!({ "job": "j1" })).unwrap();
    assert_eq!(view.budget, Budget::DEFAULT);
    let small = Budget::MIN.bytes() - 1;
    let refused = serde_json::from_value::<JobView>(json!({ "job": "j1", "budget": small }));
    assert!(refused.is_err(), "a budget of {small} bytes was taken");
  }

  #[test]
  fn a_wait_that_names_no_job_is_refused_at_its_shape() {
    let mut wait = json!({ "jobs": ["j1"], "until": "any", "bound_s": 30 });
    assert!(serde_json::from_value::<Wait>(wait.clone()).is_ok());
    wait["jobs"] = json!([]);
    assert!(
      serde_json::from_value::<Wait>(wait).is_err(),
      "a wait for no job was taken"
    );
  }

  #[test]
  fn logs_that_name_no_stream_show_stdout() {
    let logs: LogsOf = serde_json::from_value(json!({ "job": "j1", "task": "0" })).unwrap();
    assert_eq!(logs.stream, Stream::Stdout);
    assert_eq!(logs.lens, None);
    assert_eq!(logs.budget, Budget::DEFAULT);
    let wire = serde_json::to_value(&logs).unwrap();
    assert_eq!(wire["stream"], "stdout");
  }
}
