//! The comlog: the events of each job, in order.
//!
//! A job that waits for the human's grant is parked by its `Accepted` event,
//! and its `Granted` event lets it take its lane.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::model::TestCounts;
use crate::model::ids::{IdentityName, JobId, LaneName, RequestId, Rev, Sha256, TaskPath};
use crate::model::seal::SealRead;
use crate::model::state::TaskEnd;
use crate::model::verdict::Verdict;
use crate::model::work::Work;
use crate::wire::line::{EncodeError, canonical};
use crate::wire::rfc3339;
use crate::wire::wire_names::wire_names;

/// A time by the host's clock, to the millisecond. On the wire it has one
/// text form, RFC 3339 in UTC: see [`crate::wire::rfc3339`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
  /// Milliseconds since 1970-01-01 00:00:00 UTC.
  pub unix_ms: i64,
}

// The schema of a time is its form on the wire: RFC 3339 text, with the
// type's own words. serde's form is not the derive's, so it is by hand.
impl JsonSchema for Timestamp {
  fn schema_name() -> Cow<'static, str> {
    Cow::Borrowed("Timestamp")
  }

  fn json_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
      "type": "string",
      "format": "date-time",
      "description": "A time by the host's clock, to the millisecond, as RFC 3339 text in UTC."
    })
  }
}

impl Serialize for Timestamp {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    let text = rfc3339::format(self.unix_ms).ok_or_else(|| {
      <S::Error as serde::ser::Error>::custom(format!(
        "{} ms is outside the years {:04} to {:04}, which a time on the wire can hold",
        self.unix_ms,
        rfc3339::YEARS.start(),
        rfc3339::YEARS.end()
      ))
    })?;
    serializer.serialize_str(&text)
  }
}

impl<'de> Deserialize<'de> for Timestamp {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let text = String::deserialize(deserializer)?;
    rfc3339::parse(&text)
      .map(|unix_ms| Timestamp { unix_ms })
      .ok_or_else(|| {
        <D::Error as serde::de::Error>::custom(format!(
          "{text:?} is not a time in its one form, eg {}",
          rfc3339::EXAMPLE
        ))
      })
  }
}

/// A length of time in milliseconds.
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct Millis(pub u64);

impl Millis {
  /// `seconds` in milliseconds, or `None` when they are too many to hold:
  /// the one way in which a bound in seconds becomes milliseconds. A caller
  /// decides what a bound that does not fit means.
  pub fn of_seconds(seconds: u64) -> Option<Millis> {
    seconds.checked_mul(1000).map(Millis)
  }
}

/// The digest of a work: the SHA-256 of [`crate::wire::line::canonical`] of the
/// work as the host read it from the submit, never of the client's bytes. So
/// the client's spacing, its field order, and a default that it leaves out do
/// not change it. The host keeps it with the request id, and checks a
/// repeated submit against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkDigest(pub Sha256);

impl WorkDigest {
  /// The digest of `work`, which the host takes of each work that it accepts,
  /// and the approver's client takes of each work that it shows.
  pub fn of(work: &Work) -> Result<Self, EncodeError> {
    Ok(Self(Sha256::of(&canonical(work)?)))
  }
}

/// One event of a job, as a call that gives a client the events of a host
/// puts it on the wire.
///
/// The host writes an event to its job's comlog before it acts on what
/// comes next, with its place in the comlog, its time, and its kind. It
/// never changes or removes an event while it keeps the job. This type
/// adds the job and the event's place among all the events on the host. No
/// call gives events yet, so the host does not assign that place yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
  /// The job.
  pub job: JobId,
  /// The event's place in its job's comlog: 1 for the first event, then 1
  /// more for each event. A gap means that an event is missing.
  pub seq: u64,
  /// The event's place among all the events on the host, for a call that
  /// gives a client the events after the last one that it has. So the
  /// client misses no change between two calls.
  pub host_seq: u64,
  /// When the host recorded the event.
  pub at: Timestamp,
  /// What happened.
  pub kind: EventKind,
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
  /// The host accepted the job.
  Accepted {
    /// The client's id for the submit.
    request: RequestId,
    /// The identity that sent it.
    identity: IdentityName,
    /// The digest of the work.
    work: WorkDigest,
    /// True when the job waits for the human's grant: it takes no lane and
    /// starts no task until then. It is a part of this event, so no crash
    /// leaves a job that needs a grant without it. The field is left out when
    /// false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    parked: bool,
  },
  /// The approver granted the parked job: from now on it can take its lane.
  Granted {
    /// The approver.
    by: IdentityName,
  },
  /// The job got its lane.
  Admitted {
    /// The lane.
    lane: LaneName,
  },
  /// The workspace is ready at this commit.
  WorkspaceReady {
    /// The commit.
    rev: Rev,
  },
  /// A task's process started.
  TaskStarted {
    /// The task.
    task: TaskPath,
  },
  /// A task ended.
  TaskEnded {
    /// The task.
    task: TaskPath,
    /// How it ended.
    end: TaskEnd,
    /// How long it ran. On the wire it is `took_ms`.
    #[serde(rename = "took_ms")]
    took: Millis,
    /// The counts of its test lens, if it has one.
    counts: Option<TestCounts>,
    /// What the seal lens read of its stdout, when its lens is the seal
    /// lens. The field is left out when there is none, so a comlog from a
    /// cymgr before the field reads as it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seal: Option<SealRead>,
  },
  /// A stream of a task's raw output is whole and sealed.
  LogSealed {
    /// The task.
    task: TaskPath,
    /// The stream.
    stream: Stream,
    /// The seal.
    seal: LogSeal,
  },
  /// A client asked to cancel the job.
  CancelAsked {
    /// The identity that asked.
    by: IdentityName,
  },
  /// The job ended with this verdict. It is the last event of the job.
  JobEnded {
    /// The verdict.
    verdict: Verdict,
  },
}

wire_names! {
  /// A stream of a task's output. [`Stream::ALL`] holds the two in the
  /// order in which a result shows the streams of a failure that has no
  /// lens: stderr, then stdout.
  #[derive(PartialOrd, Ord, Default)]
  pub enum Stream {
    /// Standard error.
    Stderr => "stderr",
    /// Standard output. It is the default: a `logs` call that names no
    /// stream shows stdout.
    #[default]
    Stdout => "stdout",
  }
}

/// The seal on one stream of one task's raw output.
///
/// The raw output stays on the host, whole. A lens makes views of it and
/// never changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogSeal {
  /// The length in bytes.
  pub bytes: u64,
  /// The number of lines.
  pub lines: u64,
  /// The digest of the bytes.
  pub sha256: Sha256,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn an_event_comes_back_whole_from_the_wire() {
    let event = Event {
      job: JobId::parse("j1").unwrap(),
      seq: 3,
      host_seq: 41,
      at: Timestamp {
        unix_ms: 1_764_259_200_000,
      },
      kind: EventKind::TaskEnded {
        task: TaskPath::Item { step: 1, item: 4 },
        end: TaskEnd::Exited { code: 0 },
        took: Millis(812),
        counts: Some(TestCounts {
          planned: Some(3),
          ok: 3,
          ..TestCounts::default()
        }),
        seal: None,
      },
    };
    let json = serde_json::to_string(&event).unwrap();
    assert_eq!(serde_json::from_str::<Event>(&json).unwrap(), event);
  }

  #[test]
  fn the_wire_names_carry_their_units_and_a_time_is_text() {
    let took = Millis(812);
    let at = Timestamp {
      unix_ms: 1_764_259_200_000,
    };
    let event = Event {
      job: JobId::parse("j1").unwrap(),
      seq: 1,
      host_seq: 1,
      at,
      kind: EventKind::TaskEnded {
        task: TaskPath::Step { step: 0 },
        end: TaskEnd::Exited { code: 0 },
        took,
        counts: None,
        seal: None,
      },
    };
    let wire = serde_json::to_value(&event).unwrap();
    assert_eq!(wire["kind"]["task_ended"]["took_ms"], took.0);
    assert!(wire["kind"]["task_ended"].get("took").is_none());
    let text = wire["at"]
      .as_str()
      .expect("a time goes on the wire as text");
    assert_eq!(rfc3339::parse(text), Some(at.unix_ms));
  }

  #[test]
  fn a_time_that_the_form_cannot_hold_is_never_written() {
    let far = Timestamp { unix_ms: i64::MAX };
    assert!(serde_json::to_string(&far).is_err());
  }

  /// The acceptance test AT-0.17 of STaeb93a7, for AC-0.6: a time's schema
  /// is the text that the wire carries, RFC 3339 with the format date-time,
  /// and that text reads back as the same time.
  #[test]
  fn a_time_s_schema_is_the_text_that_the_wire_carries() {
    let schema = crate::wire::schema::schema_of::<Timestamp>();
    let time = Timestamp { unix_ms: 0 };
    let wire = serde_json::to_value(time).unwrap();
    assert!(wire.is_string(), "{wire}");
    assert_eq!(schema["type"], "string");
    assert_eq!(schema["format"], "date-time");
    assert_eq!(serde_json::from_value::<Timestamp>(wire).unwrap(), time);
  }
}
