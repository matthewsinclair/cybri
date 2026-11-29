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
//! Those bytes go over the connection, not to the caller. A job that has not
//! ended gets no other call, and the answer shows only its id and its state.
//! So a wait whose bound passed before any job ended makes the one call.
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
//!    left. A job that needs less than its share takes what it needs, and the
//!    bytes that it leaves go in equal shares to the other jobs that did not
//!    pass. In a job's share, its reasons come first, then its failures, then
//!    the lines of each failure shown, in the order of a result.
//! 3. Last, the task rows of each ended job, in the order of the wait, with
//!    the bytes that are left.
//!
//! Each list says what it left out, with the host's own total, so the end
//! never says that it shows the whole of a list that the host cut. The lines
//! of a failure are text from the run, so they keep their mark as untrusted
//! text, and the mark counts in the budget. The end does not repeat the work,
//! the host's tools, or the job's times: a result gives them.

use std::collections::BTreeSet;
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::fatline::client::{Client, ClientError};
use crate::model::TestCounts;
use crate::model::calls::{JobView, Wait, Waited};
use crate::model::event::Millis;
use crate::model::ids::{JobId, TaskPath};
use crate::model::result::{Failure, JobResult, JobStatus, TaskStatus};
use crate::model::state::{JobState, TaskEnd};
use crate::model::verdict::{Reason, Tally, Verdict};
use crate::wire::shown::{FitError, ShownError, free, take};
use crate::wire::{Budget, Method, Shown};

/// The name of each value of a task row, in the order of the row. A row
/// whose counts are each null is a task with no counts. A row whose planned
/// is null, and whose other counts are numbers, is a task whose output gave
/// no plan, and its job's reasons say so.
pub const TASK_COLUMNS: [&str; 8] = [
  "task", "end", "took_ms", "planned", "ok", "not_ok", "skipped", "todo",
];

/// What a wait gives at the client: where each job of the wait stands, and
/// the end of each one that has ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRow {
  /// The task.
  pub task: TaskPath,
  /// How it ended.
  pub end: Option<TaskEnd>,
  /// How long it ran. On the wire it is in milliseconds.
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
  let jobs = u64::try_from(jobs.max(1)).unwrap_or(u64::MAX);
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
  Ok(end(waited, &reads, budget)?)
}

/// What one end can show beyond its part that is never cut: the items of
/// each of its lists, as the host gave them.
#[derive(Debug, Clone, Default)]
struct Held {
  reasons: Vec<Reason>,
  failures: Vec<Failure>,
  rows: Vec<TaskRow>,
}

/// The answer of a wait: the wait's own answer, and the end of each of its
/// jobs that has ended, from `reads`, within `budget`, by the rule of the
/// module. `reads` holds a read of each job that the wait gives as ended.
pub fn end(waited: Waited, reads: &[Read], budget: Budget) -> Result<WaitEnd, EndError> {
  let mut jobs = Vec::new();
  let mut held = Vec::new();
  for now in waited.jobs {
    let (end, items) = if now.state == JobState::Ended {
      let read = reads
        .iter()
        .find(|read| read.result.job == now.job)
        .ok_or_else(|| EndError::Unread {
          job: now.job.clone(),
        })?;
      let (end, items) = framed(&now.job, read)?;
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
  let mut answer = WaitEnd {
    task_columns: jobs
      .iter()
      .any(|job| job.end.is_some())
      .then_some(TaskColumns),
    jobs,
    bound_passed: waited.bound_passed,
  };
  let mut room = free(&answer, budget).map_err(|error| match error {
    FitError::AnswerNoRoom { frame, budget } => EndError::NoRoom { frame, budget },
    other => EndError::Fit(other),
  })?;
  share_failures(&mut answer.jobs, &mut held, &mut room)?;
  for (job, items) in answer.jobs.iter_mut().zip(held.iter_mut()) {
    if let Some(end) = job.end.as_mut() {
      let rows = std::mem::take(&mut items.rows);
      end.tasks = take(rows, end.tasks.total(), &mut room)?;
    }
  }
  Ok(answer)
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

/// Part 2 of the rule: the reasons, the failures, and their lines of each
/// ended job that did not pass, in equal shares of `room`. A job whose part
/// fits its share takes it whole, and the shares of the other jobs grow by
/// what it leaves, until each job left needs more than its share. Each of
/// those then takes its share, in the order of the wait. The bytes that a
/// share does not use stay in `room`, for the rows.
fn share_failures(
  jobs: &mut [JobEnd],
  held: &mut [Held],
  room: &mut usize,
) -> Result<(), EndError> {
  let mut pending = Vec::new();
  for (at, (job, items)) in jobs.iter().zip(held.iter()).enumerate() {
    if let Some(end) = job.end.as_ref().filter(|end| end.verdict != Verdict::Pass) {
      pending.push((at, needs(end, items)?));
    }
  }
  while !pending.is_empty() {
    let share = *room / pending.len();
    let (whole, cut): (Vec<_>, Vec<_>) = pending.into_iter().partition(|(_, need)| *need <= share);
    let last = whole.is_empty();
    let parts = if last {
      cut.iter().map(|(at, _)| (*at, share)).collect()
    } else {
      whole
    };
    for (at, part) in parts {
      let (Some(job), Some(items)) = (jobs.get_mut(at), held.get_mut(at)) else {
        continue;
      };
      if let Some(end) = job.end.as_mut() {
        let mut left = part;
        fill(end, items, &mut left)?;
        *room = room.saturating_sub(part.saturating_sub(left));
      }
    }
    pending = if last { Vec::new() } else { cut };
  }
  Ok(())
}

/// The bytes that part 2 of one end takes when none of it is cut. The host
/// fitted its result to [`Budget::MAX`], so the part never needs more.
fn needs(end: &End, items: &Held) -> Result<usize, EndError> {
  let all = usize::try_from(Budget::MAX.bytes()).unwrap_or(usize::MAX);
  let mut left = all;
  fill(&mut end.clone(), &mut items.clone(), &mut left)?;
  Ok(all.saturating_sub(left))
}

/// Puts part 2 of one end in its lists, within `room`, in the order of a
/// result: the reasons, then the failures, each with its lines empty, then
/// the lines of each failure shown.
fn fill(end: &mut End, items: &mut Held, room: &mut usize) -> Result<(), EndError> {
  end.reasons = take(
    std::mem::take(&mut items.reasons),
    end.reasons.total(),
    room,
  )?;
  let whole = std::mem::take(&mut items.failures);
  let framed = whole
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
    .collect::<Result<Vec<_>, EndError>>()?;
  let total = end.failures.total();
  let mut shown = take(framed, total, room)?.into_items();
  for (failure, held) in shown.iter_mut().zip(whole) {
    let lines_total = held.lines.total();
    failure.lines = take(held.lines.into_items(), lines_total, room)?;
  }
  end.failures = Shown::cut(shown, total)?;
  Ok(())
}

#[cfg(test)]
mod tests;
