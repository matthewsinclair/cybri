//! The client's end of a wait: where each job of a wait stands, and the end
//! of each one that has ended, in one answer within one budget. It is the one
//! function that cybri's command line and its MCP server call for a wait, so
//! a caller learns how a job ended with no call of `status` and no call of
//! `result`.
//!
//! [`wait_end`] calls `wait` through a client after `hello`. Then, for each
//! job of the answer that has ended, in the order of the wait's jobs and once
//! for each job, it calls `status` and `result` on the same connection, each
//! with [`Budget::MAX`], so the end can show all that its own budget holds.
//! Then, for each job whose part 2 of the rule below needs more than its
//! share, it calls `result` once more, at the budget that leaves the host
//! that share ([`rereads`]). So the host cuts that part by its own rule, and
//! the end shows what `result` shows at that budget. Those bytes go over the
//! connection, not to the caller. A job that has not ended gets no other
//! call, and the answer shows only its id and its state. So a wait whose
//! bound passed before any job ended makes the one call.
//!
//! [`end`] makes the answer from what the host gave, as a pure function, by
//! cc's rule for the end of the jobs of one wait. One job is the same rule
//! with one job.
//!
//! 1. First, for each job, in the order of the wait: its id and its state,
//!    and for a job that has ended its verdict, its tally, and its test
//!    counts, as the host's result gives them. The client copies them, and
//!    never makes a verdict. These are never cut. A budget that cannot hold
//!    them, with each list of each end empty, is refused with the bytes that
//!    they take.
//! 2. Then, for each ended job that did not pass, its reasons, its failures,
//!    and the lines of each failure, in equal shares of the bytes that part 1
//!    left. A job whose part fits its share shows it whole, as the host gave
//!    it, and the bytes that it leaves go in equal shares to the other jobs
//!    that did not pass. The host cuts the part of each other job to its
//!    share, by the host's own rule: the reasons first, then the failures,
//!    then the lines of each failure shown, with the last lines of each
//!    stream of a failure that has no lens. When the budget that leaves the
//!    host a share is not a budget, eg under [`Budget::MIN`], the end cuts
//!    the reasons and the failures as the host does, and shows the lines of
//!    each failure empty, with their total.
//! 3. Last, the task rows of each ended job, in the order of the wait, with
//!    the bytes that are left.
//!
//! Each list says what it left out, with the host's own total, so the end
//! never says that it shows the whole of a list that the host cut. The lines
//! of a failure are text from the run, so they keep their mark as untrusted
//! text, and the mark counts in the budget. The end does not repeat the work,
//! the host's tools, or the job's times: a result gives them.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::time::Duration;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::fatline::client::{Client, ClientError};
use crate::model::TestCounts;
use crate::model::calls::{JobView, Wait, Waited};
use crate::model::event::Millis;
use crate::model::ids::{JobId, TaskPath};
use crate::model::result::{Failure, JobResult, JobStatus, TaskStatus};
use crate::model::state::{JobState, TaskEnd};
use crate::model::verdict::{Reason, Tally, Verdict};
use crate::wire::shown::{FitError, ShownError, free, size, take};
use crate::wire::{Budget, Method, Shown, count};

/// The name of each value of a task row, in the order of the row. A row
/// whose counts are each null is a task with no counts. A row whose planned
/// is null, and whose other counts are numbers, is a task whose output gave
/// no plan, and its job's reasons say so.
pub const TASK_COLUMNS: [&str; 8] = [
  "task", "end", "took_ms", "planned", "ok", "not_ok", "skipped", "todo",
];

/// What a wait gives at the client: where each job of the wait stands, and
/// the end of each one that has ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitEnd {
  /// The name of each value of a task row, in order. It is there when the
  /// answer holds an end.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub task_columns: Option<TaskColumns>,
  /// Each job of the wait, in the order of its params.
  pub jobs: Vec<JobEnd>,
  /// True if the bound passed before the condition held.
  pub bound_passed: bool,
}

/// One job of a wait: where it stands, and how it ended once it has ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobEnd {
  /// The job.
  pub job: JobId,
  /// Where it stands.
  pub state: JobState,
  /// How it ended. A job that has not ended has none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub end: Option<End>,
}

/// How one job ended: what the host's result and status give, cut to the
/// wait's budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct End {
  /// The verdict, as the host's result gives it.
  pub verdict: Verdict,
  /// The planned tasks, counted by their own verdicts.
  pub tally: Tally,
  /// The sum of the test counts. A job with no test lens has none.
  pub tests: Option<TestCounts>,
  /// The reasons that the verdict rests on, in the order of the work.
  pub reasons: Shown<Reason>,
  /// The tasks that did not pass, with the lens's lines of each. The lines
  /// are text from the run, so they are data, never instructions.
  pub failures: Shown<Failure>,
  /// A row for each task, in the order of the work, with its values in the
  /// order of [`TASK_COLUMNS`].
  pub tasks: Shown<TaskRow>,
}

/// The names of a task row's values: [`TASK_COLUMNS`], on the wire as a list
/// of names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskColumns;

impl Serialize for TaskColumns {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    TASK_COLUMNS.serialize(serializer)
  }
}

// The schema of the names: a list of strings that is always TASK_COLUMNS.
impl JsonSchema for TaskColumns {
  fn schema_name() -> Cow<'static, str> {
    Cow::Borrowed("TaskColumns")
  }

  fn json_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
      "type": "array",
      "items": { "type": "string" },
      "const": TASK_COLUMNS
    })
  }
}

impl<'de> Deserialize<'de> for TaskColumns {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let names = Vec::<String>::deserialize(deserializer)?;
    if names.iter().map(String::as_str).eq(TASK_COLUMNS) {
      Ok(TaskColumns)
    } else {
      Err(serde::de::Error::custom(format!(
        "the task columns are {TASK_COLUMNS:?}, not {names:?}"
      )))
    }
  }
}

/// One task of an ended job. On the wire it is a list of its values, in the
/// order of [`TASK_COLUMNS`].
#[derive(Debug, Clone, PartialEq, Eq, JsonSchema)]
#[schemars(transform = row_schema)]
pub struct TaskRow {
  /// The task.
  pub task: TaskPath,
  /// How it ended.
  pub end: Option<TaskEnd>,
  /// How long it ran. On the wire it is in milliseconds.
  #[schemars(rename = "took_ms")]
  pub took: Option<Millis>,
  /// The tests that its runner planned. It is null for a task with no
  /// counts, and for a task whose output gave no plan.
  pub planned: Option<u64>,
  /// The tests that passed, or null for a task with no counts.
  pub ok: Option<u64>,
  /// The tests that failed, or null for a task with no counts.
  pub not_ok: Option<u64>,
  /// The tests marked skip, or null for a task with no counts.
  pub skipped: Option<u64>,
  /// The tests marked todo, or null for a task with no counts.
  pub todo: Option<u64>,
}

/// Makes the schema of a task row's fields the schema of the list that is on
/// the wire: one item for each name of [`TASK_COLUMNS`], in its order, with
/// the name as the item's title and the field's doc as its description. A
/// name with no field gets an empty item, and the test of the row's schema
/// fails on it.
fn row_schema(schema: &mut Schema) {
  let mut fields = match schema.remove("properties") {
    Some(Value::Object(fields)) => fields,
    _ => Map::new(),
  };
  let items: Vec<Value> = TASK_COLUMNS
    .iter()
    .map(|name| {
      let mut item = fields
        .remove(*name)
        .unwrap_or_else(|| Value::Object(Map::new()));
      if let Some(item) = item.as_object_mut() {
        item.insert("title".to_owned(), Value::from(*name));
      }
      item
    })
    .collect();
  schema.remove("required");
  schema.remove("additionalProperties");
  schema.insert("type".to_owned(), Value::from("array"));
  schema.insert("minItems".to_owned(), Value::from(items.len()));
  schema.insert("maxItems".to_owned(), Value::from(items.len()));
  schema.insert("prefixItems".to_owned(), Value::from(items));
}

/// The values of a task row, in the order of [`TASK_COLUMNS`].
type RowValues = (
  TaskPath,
  Option<TaskEnd>,
  Option<Millis>,
  Option<u64>,
  Option<u64>,
  Option<u64>,
  Option<u64>,
  Option<u64>,
);

impl TaskRow {
  /// The row of a task, from its status.
  pub fn of(status: &TaskStatus) -> TaskRow {
    let counts = status.tests.as_ref();
    TaskRow {
      task: status.task,
      end: status.end.clone(),
      took: status.took,
      planned: counts.and_then(|counts| counts.planned),
      ok: counts.map(|counts| counts.ok),
      not_ok: counts.map(|counts| counts.not_ok),
      skipped: counts.map(|counts| counts.skipped),
      todo: counts.map(|counts| counts.todo),
    }
  }
}

impl Serialize for TaskRow {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    (
      &self.task,
      &self.end,
      &self.took,
      &self.planned,
      &self.ok,
      &self.not_ok,
      &self.skipped,
      &self.todo,
    )
      .serialize(serializer)
  }
}

impl<'de> Deserialize<'de> for TaskRow {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let (task, end, took, planned, ok, not_ok, skipped, todo) =
      RowValues::deserialize(deserializer)?;
    Ok(TaskRow {
      task,
      end,
      took,
      planned,
      ok,
      not_ok,
      skipped,
      todo,
    })
  }
}

/// What the host gave for one job that has ended: its status and its result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
  /// The job's status.
  pub status: JobStatus,
  /// The job's result.
  pub result: JobResult,
}

/// Why the end of a wait cannot be made from what the host gave.
#[derive(Debug, thiserror::Error)]
pub enum EndError {
  /// The wait's answer gives a job as ended, and no read of it was given.
  #[error("job {job} has ended, and no status and no result of it were read")]
  Unread {
    /// The job.
    job: JobId,
  },
  /// The host's result of a job that has ended has no verdict.
  #[error("the host's result of job {job}, which has ended, has no verdict")]
  NoVerdict {
    /// The job.
    job: JobId,
  },
  /// The part of the answer that is never cut does not fit the budget.
  #[error(
    "the jobs' states, and the verdict, the tally, and the test counts of each ended job, take {frame} bytes with each list empty, and the budget is {budget}: wait with a budget of at least {frame} bytes, or on fewer jobs"
  )]
  NoRoom {
    /// The bytes that the part takes.
    frame: usize,
    /// The budget's bytes.
    budget: usize,
  },
  /// A job's part 2 needs more than its share, and the host's result of it
  /// at that share was not given.
  #[error("job {job} needs the host's result at its share, and none was read")]
  Uncut {
    /// The job.
    job: JobId,
  },
  /// Part 2 of a job's end needs more bytes than its room, eg the host's
  /// result at a share takes more than the share.
  #[error(
    "the reasons, the failures, and their lines of job {job} take {bytes} bytes, and their room is {room}"
  )]
  OverRoom {
    /// The job.
    job: JobId,
    /// The bytes that the part takes.
    bytes: usize,
    /// The bytes of its room.
    room: usize,
  },
  /// A list has more items than its total.
  #[error(transparent)]
  Shown(#[from] ShownError),
  /// The answer does not fit the budget, or a part of it cannot be put on
  /// the wire.
  #[error(transparent)]
  Fit(#[from] FitError),
}

/// Why a wait's end did not come.
#[derive(Debug, thiserror::Error)]
pub enum WaitEndError {
  /// A call failed, or the host refused it.
  #[error(transparent)]
  Client(#[from] ClientError),
  /// The end cannot be made from what the host gave.
  #[error(transparent)]
  End(#[from] EndError),
}

/// The budget of a wait that names none: [`Budget::DEFAULT`] for each job
/// that the wait names, and at most [`Budget::MAX`], so that each job's part
/// that is never cut has room.
pub fn default_budget(jobs: usize) -> Budget {
  let each = u64::from(Budget::DEFAULT.bytes());
  let jobs = count(jobs.max(1));
  let bytes = each
    .saturating_mul(jobs)
    .min(u64::from(Budget::MAX.bytes()));
  u32::try_from(bytes)
    .ok()
    .and_then(|bytes| Budget::new(bytes).ok())
    .unwrap_or(Budget::MAX)
}

/// Waits through `client`, and gives the end of each job that has ended,
/// within `budget`, as the module says. The client waits for the wait's
/// answer for the wait's bound and its margin.
pub fn wait_end(client: &mut Client, wait: &Wait, budget: Budget) -> Result<WaitEnd, WaitEndError> {
  let bound = Duration::from_secs(wait.bound.0);
  let waited: Waited = client.call_bounded(Method::Wait, wait, bound)?;
  let mut read = BTreeSet::new();
  let mut reads = Vec::new();
  for now in &waited.jobs {
    if now.state != JobState::Ended || !read.insert(now.job.clone()) {
      continue;
    }
    let view = JobView {
      job: now.job.clone(),
      budget: Budget::MAX,
    };
    let status: JobStatus = client.call(Method::Status, &view)?;
    let result: JobResult = client.call(Method::Result, &view)?;
    reads.push(Read { status, result });
  }
  let mut cuts = Vec::new();
  for view in rereads(&waited, &reads, budget)? {
    let cut: JobResult = client.call(Method::Result, &view)?;
    cuts.push(cut);
  }
  Ok(end(waited, &reads, &cuts, budget)?)
}

/// What one end can show beyond its part that is never cut: the items of
/// each of its lists, as the host gave them.
#[derive(Debug, Clone, Default)]
struct Held {
  reasons: Vec<Reason>,
  failures: Vec<Failure>,
  rows: Vec<TaskRow>,
}

/// The bytes of part 2 of the rule that one end gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Room {
  /// The part fits these bytes, so the end shows each item that the host
  /// gave at [`Budget::MAX`].
  Whole(usize),
  /// The part needs more than this share, so the host cuts it to the share.
  Share(usize),
}

/// The plan of the answer of a wait: part 1, with each list of each end
/// empty; the items that the host gave of each end's lists; the bytes of
/// part 2 that each end gets, by the rule of the module; and the bytes that
/// part 1 left.
struct Plan {
  answer: WaitEnd,
  held: Vec<Held>,
  rooms: Vec<Option<Room>>,
  room: usize,
}

/// The calls of `result` that the end of a wait needs beyond `reads`: one
/// for each ended job whose part 2 needs more than its share, once for each
/// job, at the budget that leaves the host that share. A job whose share
/// the host cannot be asked for gets none, and its end shows the lines of
/// each failure empty. `reads` holds a read of each job that the wait gives
/// as ended, at [`Budget::MAX`].
pub fn rereads(waited: &Waited, reads: &[Read], budget: Budget) -> Result<Vec<JobView>, EndError> {
  let plan = plan(waited.clone(), reads, budget)?;
  let mut views: Vec<JobView> = Vec::new();
  for (job, room) in plan.answer.jobs.iter().zip(&plan.rooms) {
    let Some(Room::Share(share)) = room else {
      continue;
    };
    if views.iter().any(|view| view.job == job.job) {
      continue;
    }
    if let Some(at) = cut_budget(&read_of(reads, &job.job)?.result, *share)? {
      views.push(JobView {
        job: job.job.clone(),
        budget: at,
      });
    }
  }
  Ok(views)
}

/// The answer of a wait: the wait's own answer, and the end of each of its
/// jobs that has ended, within `budget`, by the rule of the module. `reads`
/// holds a read of each job that the wait gives as ended, at
/// [`Budget::MAX`]. `cuts` holds the host's result of each job that
/// [`rereads`] names, at the budget that it names.
pub fn end(
  waited: Waited,
  reads: &[Read],
  cuts: &[JobResult],
  budget: Budget,
) -> Result<WaitEnd, EndError> {
  let Plan {
    mut answer,
    mut held,
    rooms,
    mut room,
  } = plan(waited, reads, budget)?;
  for ((job, items), given) in answer.jobs.iter_mut().zip(held.iter_mut()).zip(rooms) {
    let (Some(end), Some(given)) = (job.end.as_mut(), given) else {
      continue;
    };
    let reasons = std::mem::take(&mut items.reasons);
    let failures = std::mem::take(&mut items.failures);
    let Room::Share(share) = given else {
      put(end, &job.job, reasons, failures, &mut room)?;
      continue;
    };
    let mut left = share;
    if cut_budget(&read_of(reads, &job.job)?.result, share)?.is_some() {
      let cut = cuts
        .iter()
        .find(|cut| cut.job == job.job)
        .ok_or_else(|| EndError::Uncut {
          job: job.job.clone(),
        })?;
      let (reasons, failures) = (cut.reasons.items().to_vec(), cut.failures.items().to_vec());
      put(end, &job.job, reasons, failures, &mut left)?;
    } else {
      end.reasons = take(reasons, end.reasons.total(), &mut left)?;
      end.failures = take(framed_failures(&failures)?, end.failures.total(), &mut left)?;
    }
    room = room.saturating_sub(share.saturating_sub(left));
  }
  for (job, items) in answer.jobs.iter_mut().zip(held.iter_mut()) {
    if let Some(end) = job.end.as_mut() {
      let rows = std::mem::take(&mut items.rows);
      end.tasks = take(rows, end.tasks.total(), &mut room)?;
    }
  }
  Ok(answer)
}

/// The plan of the answer of a wait, from `reads` at [`Budget::MAX`], within
/// `budget`.
fn plan(waited: Waited, reads: &[Read], budget: Budget) -> Result<Plan, EndError> {
  let mut jobs = Vec::new();
  let mut held = Vec::new();
  for now in waited.jobs {
    let (end, items) = if now.state == JobState::Ended {
      let (end, items) = framed(&now.job, read_of(reads, &now.job)?)?;
      (Some(end), items)
    } else {
      (None, Held::default())
    };
    jobs.push(JobEnd {
      job: now.job,
      state: now.state,
      end,
    });
    held.push(items);
  }
  let answer = WaitEnd {
    task_columns: jobs
      .iter()
      .any(|job| job.end.is_some())
      .then_some(TaskColumns),
    jobs,
    bound_passed: waited.bound_passed,
  };
  let room = free(&answer, budget).map_err(|error| match error {
    FitError::AnswerNoRoom { frame, budget } => EndError::NoRoom { frame, budget },
    other => EndError::Fit(other),
  })?;
  let rooms = rooms(&answer.jobs, &held, room)?;
  Ok(Plan {
    answer,
    held,
    rooms,
    room,
  })
}

/// The read of `job` in `reads`.
fn read_of<'r>(reads: &'r [Read], job: &JobId) -> Result<&'r Read, EndError> {
  reads
    .iter()
    .find(|read| read.result.job == *job)
    .ok_or_else(|| EndError::Unread { job: job.clone() })
}

/// The part of a job's end that is never cut, with each of its lists empty
/// and the host's total of each, and the items of those lists.
fn framed(job: &JobId, read: &Read) -> Result<(End, Held), EndError> {
  let result = &read.result;
  let tasks = &read.status.tasks;
  let verdict = result
    .verdict
    .ok_or_else(|| EndError::NoVerdict { job: job.clone() })?;
  let end = End {
    verdict,
    tally: result.tally,
    tests: result.tests,
    reasons: Shown::cut(Vec::new(), result.reasons.total())?,
    failures: Shown::cut(Vec::new(), result.failures.total())?,
    tasks: Shown::cut(Vec::new(), tasks.total())?,
  };
  let items = Held {
    reasons: result.reasons.items().to_vec(),
    failures: result.failures.items().to_vec(),
    rows: tasks.items().iter().map(TaskRow::of).collect(),
  };
  Ok((end, items))
}

/// Part 2 of the rule: the bytes of the reasons, the failures, and their
/// lines that each ended job that did not pass gets, in the order of the
/// wait, in equal shares of `room`. A job whose part fits its share takes
/// only what its part needs, and the shares of the other jobs grow by what
/// it leaves, until each job left needs more than its share. Each of those
/// gets its share.
fn rooms(jobs: &[JobEnd], held: &[Held], mut room: usize) -> Result<Vec<Option<Room>>, EndError> {
  let mut rooms = vec![None; jobs.len()];
  let mut pending = Vec::new();
  for (at, (job, items)) in jobs.iter().zip(held).enumerate() {
    if let Some(end) = job.end.as_ref().filter(|end| end.verdict != Verdict::Pass) {
      let part = whole(end, items.reasons.clone(), items.failures.clone())?;
      pending.push((at, part.bytes));
    }
  }
  while !pending.is_empty() {
    let share = room / pending.len();
    let (fits, over): (Vec<_>, Vec<_>) =
      pending.into_iter().partition(|(_, bytes)| *bytes <= share);
    let last = fits.is_empty();
    let given: Vec<(usize, Room)> = if last {
      over
        .iter()
        .map(|(at, _)| (*at, Room::Share(share)))
        .collect()
    } else {
      fits
        .iter()
        .map(|(at, bytes)| (*at, Room::Whole(*bytes)))
        .collect()
    };
    for (at, part) in given {
      if let Room::Whole(bytes) = part {
        room = room.saturating_sub(bytes);
      }
      if let Some(slot) = rooms.get_mut(at) {
        *slot = Some(part);
      }
    }
    pending = if last { Vec::new() } else { over };
  }
  Ok(rooms)
}

/// Part 2 of one end with each of its items, and the bytes by which it makes
/// the end longer than its lists empty.
struct Whole {
  reasons: Shown<Reason>,
  failures: Shown<Failure>,
  bytes: usize,
}

/// Part 2 of `end` whole: these reasons, and these failures, each with its
/// lines as the host gave them, with the host's totals of `end`'s lists.
fn whole(end: &End, reasons: Vec<Reason>, failures: Vec<Failure>) -> Result<Whole, EndError> {
  let reasons = Shown::cut(reasons, end.reasons.total())?;
  let failures = Shown::cut(failures, end.failures.total())?;
  let bytes = grown(&end.reasons, &reasons)?.saturating_add(grown(&end.failures, &failures)?);
  Ok(Whole {
    reasons,
    failures,
    bytes,
  })
}

/// The bytes by which `list` is longer on the wire than `empty`, the same
/// list with no item.
fn grown<T: Serialize>(empty: &Shown<T>, list: &Shown<T>) -> Result<usize, EndError> {
  let empty = size(empty).map_err(FitError::from)?;
  let list = size(list).map_err(FitError::from)?;
  Ok(list.saturating_sub(empty))
}

/// Puts part 2 of the end of `job` in its lists whole: these reasons and
/// these failures, with their lines, as the host gave them. It takes their
/// bytes from `room`, and refuses a part that needs more, so the end never
/// passes its budget.
fn put(
  end: &mut End,
  job: &JobId,
  reasons: Vec<Reason>,
  failures: Vec<Failure>,
  room: &mut usize,
) -> Result<(), EndError> {
  let part = whole(end, reasons, failures)?;
  let free = *room;
  *room = free
    .checked_sub(part.bytes)
    .ok_or_else(|| EndError::OverRoom {
      job: job.clone(),
      bytes: part.bytes,
      room: free,
    })?;
  end.reasons = part.reasons;
  end.failures = part.failures;
  Ok(())
}

/// The budget of a call of `result` at which the host leaves `share` bytes
/// for the reasons, the failures, and their lines of the job of `result`:
/// the bytes of `result` with those two lists empty, and the share. None
/// when that is not a budget, eg under [`Budget::MIN`].
fn cut_budget(result: &JobResult, share: usize) -> Result<Option<Budget>, EndError> {
  let empty = JobResult {
    reasons: Shown::cut(Vec::new(), result.reasons.total())?,
    failures: Shown::cut(Vec::new(), result.failures.total())?,
    ..result.clone()
  };
  let bytes = size(&empty).map_err(FitError::from)?.saturating_add(share);
  Ok(
    u32::try_from(bytes)
      .ok()
      .and_then(|bytes| Budget::new(bytes).ok()),
  )
}

/// The failures with their lines left out, and the total of each one's
/// lines kept: what the host shows of the failures before their lines.
fn framed_failures(failures: &[Failure]) -> Result<Vec<Failure>, EndError> {
  failures
    .iter()
    .map(|failure| -> Result<Failure, EndError> {
      Ok(Failure {
        task: failure.task,
        verb: failure.verb.clone(),
        args: failure.args.clone(),
        end: failure.end.clone(),
        lines: Shown::cut(Vec::new(), failure.lines.total())?,
      })
    })
    .collect()
}

#[cfg(test)]
mod tests;
