//! The views of a job that `status`, `result`, and `logs` give.
//!
//! Each view is a pure function of what the host read: a job's record, and
//! for a result the lines of the tasks that did not pass. Each answer fits
//! the caller's budget. The view measures the answer with each of its lists
//! empty. Then each list gets the bytes that are still free, in the order
//! of its view: in the order of the answer, but for `status`, which fits its
//! tasks before its lenses, which come first in the answer. So an answer
//! never takes more than its budget, and each
//! list says what it left out. A list that gets no room shows none of its
//! items, and says how many it has.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;

use crate::host::registry::{Record, RecordError};
use crate::host::{TOOL_TEXT_MAX, TOOLS_MAX, VERSION};
use crate::job::comlog;
use crate::model::calls::{Approvals, LogView, ParkedJob, Side};
use crate::model::event::{EventKind, Timestamp};
use crate::model::ids::{HostName, TaskPath, VerbName};
use crate::model::jobs::{HostUse, JobRow, Jobs, ProcUse};
use crate::model::lens::LensName;
pub use crate::model::lines::Lines;
use crate::model::lines::{Ends, Split, Splitter};
use crate::model::result::{Failure, Inputs, JobResult, JobStatus, TaskStatus, Times};
use crate::model::seal::{ErrorsFile, SealVerdict};
use crate::model::state::{JobState, TaskState};
use crate::model::verdict::{Outcome, fold, outcome_once_ended, planned_reasons};
use crate::model::work::PlannedTask;
use crate::wire::budget::Budget;
use crate::wire::shown::{FitError, ListBytes, Shown, ShownError, frame_len, free, size, take};
use crate::wire::{Untrusted, count};

/// What a host says of itself in each result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
  /// The host's name.
  pub host: HostName,
  /// The version of cybrid.
  pub cybrid: String,
  /// The version of each tool that the host has for jobs, by the tool's
  /// name.
  pub tools: BTreeMap<String, String>,
}

/// Tools that a result's frame cannot hold within the smallest budget.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolsError {
  /// More tools than [`TOOLS_MAX`].
  #[error("the policy names {count} tools, and a host names at most {TOOLS_MAX}")]
  TooMany {
    /// How many tools the policy names.
    count: usize,
  },
  /// A tool's name or version is empty, is longer than [`TOOL_TEXT_MAX`]
  /// bytes, or has a byte that JSON does not write as itself.
  #[error(
    "the tool {name:?} has a name or a version that is empty, is longer than {TOOL_TEXT_MAX} bytes, or is not printable ASCII with no quote and no backslash"
  )]
  BadText {
    /// The tool's name.
    name: String,
  },
}

impl About {
  /// What this cybrid says of itself: the host's name, cybrid's own
  /// version, and the host's tools. At most [`TOOLS_MAX`] tools, each with a
  /// name and a version of 1 to [`TOOL_TEXT_MAX`] bytes of printable ASCII
  /// with no quote and no backslash. JSON writes each of those bytes as
  /// itself, so a tool's text takes on the wire the bytes that it holds,
  /// and a result's frame stays within the smallest budget.
  pub fn new(host: HostName, tools: BTreeMap<String, String>) -> Result<About, ToolsError> {
    if tools.len() > TOOLS_MAX {
      return Err(ToolsError::TooMany { count: tools.len() });
    }
    let fits =
      |text: &str| (1..=TOOL_TEXT_MAX).contains(&text.len()) && text.bytes().all(writes_as_itself);
    if let Some((name, _)) = tools
      .iter()
      .find(|(name, version)| !fits(name) || !fits(version))
    {
      return Err(ToolsError::BadText { name: name.clone() });
    }
    Ok(About {
      host,
      cybrid: VERSION.to_owned(),
      tools,
    })
  }
}

/// True for a byte that JSON writes as itself: printable ASCII, but not `"`
/// and not `\`.
fn writes_as_itself(byte: u8) -> bool {
  (b' '..=b'~').contains(&byte) && byte != b'"' && byte != b'\\'
}

/// Reads a log a chunk at a time, by the one rule of a line ([`Splitter`]),
/// as each lens does. It keeps the lines of one end of it, as many as a
/// count and its budget let it, and it counts each line, kept or not. A line
/// that is longer than the budget is counted and not kept.
#[derive(Debug)]
pub struct LineCount {
  ends: Ends,
  /// The log's lines, each cut at the budget.
  split: Splitter,
  /// The bytes of the log before the line that waits.
  before: u64,
}

impl LineCount {
  /// A count that has read nothing, and that keeps the first lines, as many
  /// as the budget can show.
  pub fn within(budget: Budget) -> LineCount {
    LineCount::windowed(Side::Start, None, budget)
  }

  /// A count that keeps the lines from the side `side`, at most `most` of
  /// them, as many as the budget can show.
  pub fn windowed(side: Side, most: Option<NonZeroU64>, budget: Budget) -> LineCount {
    let room = budget.room();
    LineCount {
      ends: Ends::new(side, most, room),
      split: Splitter::new(room),
      before: 0,
    }
  }

  /// Reads a chunk of the log. A line that the chunk does not end waits for
  /// the next chunk, or for [`LineCount::finish`].
  pub fn feed(&mut self, chunk: &[u8]) {
    self.split.feed(chunk, |line| {
      take_line(&mut self.ends, &mut self.before, line)
    });
  }

  /// The lines that the window holds, the count of all of them, and the bytes
  /// of the log.
  pub fn finish(mut self) -> Lines {
    self
      .split
      .finish(|line| take_line(&mut self.ends, &mut self.before, line));
    self.ends.lines(self.before)
  }
}

/// Gives the window one line of the log, which `before` bytes of the log come
/// before: a line cut at the budget is counted, and no window shows it.
fn take_line(ends: &mut Ends, before: &mut u64, line: Split<'_>) {
  if line.is_cut() {
    ends.unshown();
  } else {
    ends.push(Untrusted::from_bytes(line.kept), *before);
  }
  *before = before.saturating_add(line.raw);
}

/// Why a view cannot be made.
#[derive(Debug, thiserror::Error)]
pub enum ViewError {
  /// The job's record cannot give its plan or its acceptance.
  #[error(transparent)]
  Record(#[from] RecordError),
  /// A part of the answer cannot be put on the wire, or the answer or one
  /// of its lists does not fit the budget.
  #[error(transparent)]
  Fit(#[from] FitError),
  /// A list has more items than its total.
  #[error(transparent)]
  Shown(#[from] ShownError),
}

/// Where each planned task of the job stands, in the order of the work. A
/// task with no end runs once it has started. Once the job has ended, a
/// task with no end is lost, so a view never shows it as running. An ended
/// task shows the counts of its test lens from its end, and the row of what
/// the seal lens read, and a task with no end shows neither.
pub fn tasks(record: &Record) -> Result<Vec<TaskStatus>, ViewError> {
  let plan = record.plan()?;
  let started = started(record);
  let ends = comlog::task_ends(&record.entries);
  let job_ended = comlog::verdict(&record.entries).is_some();
  let status = |task: &PlannedTask<'_>| {
    let path = task.path;
    let found = ends.get(&path);
    let (state, end, took, tests, seal) = if found.is_some() || job_ended {
      let outcome = outcome_once_ended(found.map(|(outcome, _)| outcome));
      (
        TaskState::Ended,
        Some(outcome.end.clone()),
        found.map(|(_, took)| *took),
        outcome.counts,
        outcome.seal.as_ref().map(|read| read.row.clone()),
      )
    } else if started.contains(&path) {
      (TaskState::Running, None, None, None, None)
    } else {
      (TaskState::Planned, None, None, None, None)
    };
    TaskStatus {
      task: path,
      state,
      end,
      took,
      tests,
      seal,
    }
  };
  Ok(plan.iter().map(status).collect())
}

/// The job's status: the lens of each step, as the host filled it, and each
/// task and where it stands, within the budget. The tasks take the free
/// bytes first, and then the lenses: where the tasks stand is what a status
/// is for, and the submit's answer named each lens. A real work's lenses
/// take a few bytes, so a status shows them all.
pub fn status(record: &Record, state: JobState, budget: Budget) -> Result<JobStatus, ViewError> {
  let lenses = record.spec.work.lenses();
  let steps = count(lenses.len());
  let tasks = tasks(record)?;
  let total = count(tasks.len());
  let mut view = JobStatus {
    job: record.id.clone(),
    state,
    lenses: Shown::cut(Vec::new(), steps)?,
    tasks: Shown::cut(Vec::new(), total)?,
  };
  let mut free = free(&view, budget)?;
  view.tasks = take(tasks, total, &mut free)?;
  view.lenses = take(lenses, steps, &mut free)?;
  Ok(view)
}

/// The answer of `jobs`, taken at `at`: what the host and cybrid use, and
/// the first of `rows` that fit the budget. A row goes whole, with its
/// tasks, or not at all, and the answer says how many rows it has.
pub fn jobs(
  at: Timestamp,
  host: HostUse,
  cybrid: ProcUse,
  rows: Vec<JobRow>,
  budget: Budget,
) -> Result<Jobs, ViewError> {
  let total = count(rows.len());
  let mut view = Jobs {
    at,
    host,
    cybrid,
    jobs: Shown::cut(Vec::new(), total)?,
  };
  let mut free = free(&view, budget)?;
  view.jobs = take(rows, total, &mut free)?;
  Ok(view)
}

/// The tasks that the job's result shows as failures, in the order of the
/// work, each with the lens that its work names: each task that has ended
/// and did not pass, and, once the job has ended, each task with no end.
/// The host reads the lines of these tasks through their lenses for
/// [`result`]. A failure whose task names no lens shows the last lines of
/// each of its streams that is not empty (`Host::failure_lines`).
pub fn failures(record: &Record) -> Result<Vec<(TaskPath, Option<LensName>)>, ViewError> {
  let plan = record.plan()?;
  let ends = comlog::ends(&record.entries);
  let ended = comlog::verdict(&record.entries).is_some();
  Ok(
    failed(&plan, &ends, ended)
      .into_iter()
      .map(|task| (task.path, task.lens.copied()))
      .collect(),
  )
}

/// The gates of a task, counted from 0 in its row, whose `.errors` copies
/// explain its failure: each gate that is not green and whose file the host
/// kept. [`result`]'s lines of a failed seal task come from these, in their
/// order.
pub fn kept_errors(record: &Record, task: TaskPath) -> Vec<usize> {
  let ends = comlog::ends(&record.entries);
  let Some(seal) = ends.get(&task).and_then(|outcome| outcome.seal.as_ref()) else {
    return Vec::new();
  };
  seal
    .row
    .gates
    .iter()
    .enumerate()
    .filter(|(_, gate)| {
      gate.verdict != SealVerdict::Green && gate.errors_file == Some(ErrorsFile::Kept)
    })
    .map(|(at, _)| at)
    .collect()
}

/// True if the job's comlog holds the seal of a log of the task, so cymgr
/// kept its logs, with each secret taken out of them.
pub fn sealed(record: &Record, task: TaskPath) -> bool {
  record.entries.iter().any(
    |entry| matches!(&entry.kind, EventKind::LogSealed { task: sealed, .. } if *sealed == task),
  )
}

/// The verb of the task at `task`, if the job's work plans one there.
pub fn verb_of(record: &Record, task: TaskPath) -> Result<Option<VerbName>, ViewError> {
  Ok(
    record
      .plan()?
      .iter()
      .find(|planned| planned.path == task)
      .map(|planned| planned.verb.clone()),
  )
}

/// The answer of `approvals.list`: the parked jobs, cut to the largest
/// budget that an answer takes.
pub fn approvals(jobs: Vec<ParkedJob>) -> Result<Approvals, ViewError> {
  let total = count(jobs.len());
  let mut view = Approvals {
    jobs: Shown::cut(Vec::new(), total)?,
  };
  let mut free = free(&view, Budget::MAX)?;
  view.jobs = take(jobs, total, &mut free)?;
  Ok(view)
}

/// True when `approvals.list` can show `row`: it fits in an answer by
/// itself, however many jobs the list says it leaves out.
pub fn listable(row: ParkedJob) -> Result<bool, ViewError> {
  let total = u64::MAX;
  let view = Approvals {
    jobs: Shown::cut(Vec::new(), total)?,
  };
  let mut free = free(&view, Budget::MAX)?;
  Ok(take(vec![row], total, &mut free)?.shown() == 1)
}

/// True if the job's work plans a task at `task`.
pub fn plans(record: &Record, task: TaskPath) -> Result<bool, ViewError> {
  Ok(record.plan()?.iter().any(|planned| planned.path == task))
}

/// Each task of the job that has started, by its record. A task that has
/// started has its two log files, because cymgr makes them before it starts
/// the task.
pub fn started(record: &Record) -> BTreeSet<TaskPath> {
  record
    .entries
    .iter()
    .filter_map(|entry| match &entry.kind {
      EventKind::TaskStarted { task } => Some(*task),
      _ => None,
    })
    .collect()
}

/// The job's result, within the budget. Before the job's end, its verdict
/// is null, and it folds only the tasks that have ended. Its reasons come
/// first, then its failures, then the lines of each failure that it shows,
/// each with the bytes that are left. `lines` holds the lines of each task
/// that [`failures`] gives, and `about` the host's own facts.
pub fn result(
  record: &Record,
  state: JobState,
  about: &About,
  mut lines: BTreeMap<TaskPath, Vec<Lines>>,
  budget: Budget,
) -> Result<JobResult, ViewError> {
  let plan = record.plan()?;
  let ends = comlog::ends(&record.entries);
  let verdict = comlog::verdict(&record.entries);
  let counted = counted(&plan, &ends, verdict.is_some());
  let folded = fold(&counted, &ends);
  let mut tally = folded.tally;
  tally.planned = count(plan.len());
  let work = record.accepted()?.work;
  let workspace = &record.spec.work.workspace;
  let failed: Vec<Failure> = failed(&plan, &ends, verdict.is_some())
    .iter()
    .map(|task| {
      let total = lines.get(&task.path).map_or(0, |parts| total_of(parts));
      Ok(Failure {
        task: task.path,
        verb: task.verb.clone(),
        args: task.args.clone(),
        end: outcome_once_ended(ends.get(&task.path)).end.clone(),
        lines: Shown::cut(Vec::new(), total)?,
      })
    })
    .collect::<Result<_, ViewError>>()?;
  let reasons_total = count(folded.reasons.len());
  let failures_total = count(failed.len());
  let mut view = JobResult {
    job: record.id.clone(),
    state,
    verdict,
    tally,
    tests: folded.tests,
    reasons: Shown::cut(Vec::new(), reasons_total)?,
    failures: Shown::cut(Vec::new(), failures_total)?,
    inputs: Inputs {
      host: about.host.clone(),
      repo: workspace.repo.clone(),
      rev: workspace.rev.clone(),
      work,
      cybrid: about.cybrid.clone(),
      tools: about.tools.clone(),
      soe: record.spec.soe.clone(),
    },
    times: times(record)?,
  };
  let mut free = free(&view, budget)?;
  view.reasons = take(folded.reasons, reasons_total, &mut free)?;
  let mut shown = take(failed, failures_total, &mut free)?.into_items();
  for failure in &mut shown {
    if let Some(parts) = lines.remove(&failure.task) {
      failure.lines = shared(parts, &mut free)?;
    }
  }
  view.failures = Shown::cut(shown, failures_total)?;
  Ok(view)
}

/// The lines of one stream of a task's log, within the budget.
pub fn logs(lines: Lines, raw: bool, budget: Budget) -> Result<LogView, ViewError> {
  let total = lines.total;
  // The answer is measured with the widest values that its numbers can
  // take, so the values that it gives never pass the budget.
  let mut view = LogView {
    lines: Shown::cut(Vec::new(), total)?,
    first_line: Some(total.max(1)),
    bytes_before: raw.then_some(lines.length),
  };
  let mut free = free(&view, budget)?;
  view.lines = fitted(lines.held, total, lines.side, &mut free)?;
  let shown = view.lines.shown();
  view.first_line = (shown > 0).then(|| match lines.side {
    Side::Start => 1,
    Side::End => total.saturating_sub(shown).saturating_add(1),
  });
  let shown = usize::try_from(shown).unwrap_or(usize::MAX);
  view.bytes_before = raw.then(|| match lines.side {
    Side::Start => 0,
    Side::End => {
      // The shown lines are the last of the held ones.
      let first = lines.before.len().checked_sub(shown);
      let found = first.and_then(|at| lines.before.get(at));
      found.copied().unwrap_or(lines.length)
    }
  });
  Ok(view)
}

/// The items of the held lines that fit the free bytes, from the side `side`
/// of the view, in their order.
fn fitted(
  mut held: Vec<Untrusted>,
  total: u64,
  side: Side,
  free: &mut usize,
) -> Result<Shown<Untrusted>, ViewError> {
  match side {
    Side::Start => Ok(take(held, total, free)?),
    Side::End => {
      held.reverse();
      let mut items = take(held, total, free)?.into_items();
      items.reverse();
      Ok(Shown::cut(items, total)?)
    }
  }
}

/// The count of all the lines of a failure's parts.
fn total_of(parts: &[Lines]) -> u64 {
  parts
    .iter()
    .fold(0, |total, part| total.saturating_add(part.total))
}

/// A failure's lines from its parts, in their order: one part, or more, as
/// the two streams of a failure that has no lens. Each part takes its own end
/// of an even share of the free bytes, and a part that needs less than its
/// share leaves the rest to the others.
fn shared(parts: Vec<Lines>, free: &mut usize) -> Result<Shown<Untrusted>, ViewError> {
  let total = total_of(&parts);
  if parts.len() <= 1 {
    return match parts.into_iter().next() {
      Some(part) => fitted(part.held, part.total, part.side, free),
      None => Ok(Shown::cut(Vec::new(), 0)?),
    };
  }
  let empty = Shown::<Untrusted>::cut(Vec::new(), total)?;
  let place = size(&empty).map_err(FitError::from)?.saturating_add(*free);
  let mut room = place.saturating_sub(frame_len(total));
  let sizes = parts
    .iter()
    .map(|part| {
      part
        .held
        .iter()
        .map(line_size)
        .collect::<Result<Vec<_>, _>>()
    })
    .collect::<Result<Vec<_>, _>>()?;
  let need = |at: usize| ListBytes::of(&sizes[at]).bytes();
  let mut order: Vec<usize> = (0..parts.len()).collect();
  order.sort_by_key(|&at| need(at));
  // The parts' lines go in one list, so each line takes its bytes and the
  // comma that the list gives it, as ListBytes counts them.
  let mut list = ListBytes::default();
  let mut keep = vec![0; parts.len()];
  for (done, &at) in order.iter().enumerate() {
    let mut share = room / (order.len() - done);
    let mut from_end = sizes[at].clone();
    if parts[at].side == Side::End {
      from_end.reverse();
    }
    for line in from_end {
      let cost = list.with(line).saturating_sub(list.bytes());
      if cost > share {
        break;
      }
      share -= cost;
      room = room.saturating_sub(cost);
      list.push(line);
      keep[at] += 1;
    }
  }
  let items: Vec<Untrusted> = parts
    .into_iter()
    .zip(keep)
    .flat_map(|(part, keep)| {
      let skip = match part.side {
        Side::Start => 0,
        Side::End => part.held.len().saturating_sub(keep),
      };
      part.held.into_iter().skip(skip).take(keep)
    })
    .collect();
  let shown = Shown::cut(items, total)?;
  *free = place.saturating_sub(size(&shown).map_err(FitError::from)?);
  Ok(shown)
}

/// The bytes that one line takes on the wire, with no comma.
fn line_size(line: &Untrusted) -> Result<usize, ViewError> {
  Ok(size(line).map_err(FitError::from)?)
}

/// The tasks that the fold counts: each one once the job has ended, and
/// before its end each one that has ended.
fn counted<'w>(
  plan: &[PlannedTask<'w>],
  ends: &BTreeMap<TaskPath, Outcome>,
  ended: bool,
) -> Vec<PlannedTask<'w>> {
  plan
    .iter()
    .filter(|task| ended || ends.contains_key(&task.path))
    .cloned()
    .collect()
}

/// The tasks that a result shows as failures, in the order of the work:
/// each one that the fold counts and that did not pass. [`failures`] and
/// [`result`] both take them from here, so the lines that the host reads
/// are always the lines of the failures that the result shows.
fn failed<'w>(
  plan: &[PlannedTask<'w>],
  ends: &BTreeMap<TaskPath, Outcome>,
  ended: bool,
) -> Vec<PlannedTask<'w>> {
  counted(plan, ends, ended)
    .into_iter()
    .filter(|task| !planned_reasons(task, ends).is_empty())
    .collect()
}

/// When the job was accepted, admitted, and ready, when its first task
/// started, and when it ended: each the time of the job's first comlog entry
/// of its kind.
fn times(record: &Record) -> Result<Times, ViewError> {
  let at = |wanted: fn(&EventKind) -> bool| {
    record
      .entries
      .iter()
      .find(|entry| wanted(&entry.kind))
      .map(|entry| entry.at)
  };
  let took = record.accepted()?;
  Ok(Times {
    accepted: took.at,
    admitted: at(|kind| matches!(kind, EventKind::Admitted { .. })),
    workspace_ready: at(|kind| matches!(kind, EventKind::WorkspaceReady { .. })),
    started: at(|kind| matches!(kind, EventKind::TaskStarted { .. })),
    ended: at(|kind| matches!(kind, EventKind::JobEnded { .. })),
  })
}

#[cfg(test)]
mod tests;
