//! The views of a job that `status`, `result`, and `logs` give.
//!
//! Each view is a pure function of what the host read: a job's record, and
//! for a result the lines of the tasks that did not pass. Each answer fits
//! the caller's budget. The view measures the answer with each of its lists
//! empty. Then each list, in the order of the answer, gets the bytes that
//! are still free. So an answer never takes more than its budget, and each
//! list says what it left out. A list that gets no room shows none of its
//! items, and says how many it has.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::host::registry::Record;
use crate::host::restart::accepted;
use crate::host::{TOOL_TEXT_MAX, TOOLS_MAX, VERSION};
use crate::job::comlog;
use crate::model::calls::LogView;
use crate::model::event::EventKind;
use crate::model::ids::{HostName, JobId, TaskPath};
use crate::model::lens::LensName;
use crate::model::result::{Failure, Inputs, JobResult, JobStatus, TaskStatus, Times};
use crate::model::state::{JobState, TaskEnd, TaskState};
use crate::model::verdict::{Outcome, fold, planned_reasons};
use crate::model::work::{PlannedTask, WorkError};
use crate::wire::Untrusted;
use crate::wire::budget::Budget;
use crate::wire::line::EncodeError;
use crate::wire::shown::{FitError, Shown, ShownError, fit_within};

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

/// The lines of one task's log, as a view takes them: the first lines, and
/// the count of all the lines.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lines {
  /// The first lines.
  pub first: Vec<Untrusted>,
  /// The count of all the lines.
  pub total: u64,
}

impl Lines {
  /// The lines that a lens gives: the ones that it shows, and the count of
  /// all of them.
  pub fn of_lens(shown: Shown<Untrusted>) -> Lines {
    let total = shown.total();
    Lines {
      first: shown.into_items(),
      total,
    }
  }
}

/// Reads a log a chunk at a time, as a lens does. It keeps the first lines,
/// as many as its budget can show, and it counts each line, kept or not. A
/// last line with no newline is a line too, and a `\r` right before a
/// newline is not a part of its line. A line that is longer than the budget
/// is counted and not kept, and no later line is kept.
#[derive(Debug)]
pub struct LineCount {
  /// The bytes that the kept lines can take on the wire.
  room: usize,
  first: Vec<Untrusted>,
  /// The bytes that the kept lines take on the wire.
  kept: usize,
  /// True once a line did not fit. No later line is kept, so that the kept
  /// lines stay the first ones.
  full: bool,
  total: u64,
  /// The start of a line whose newline has not come yet, cut at the room,
  /// because a longer line cannot be shown.
  partial: Vec<u8>,
  /// True when the line that `partial` holds has bytes after the cut.
  cut: bool,
}

impl LineCount {
  /// A count that has read nothing, and that keeps as many lines as the
  /// budget can show.
  pub fn within(budget: Budget) -> LineCount {
    LineCount {
      room: usize::try_from(budget.bytes()).unwrap_or(usize::MAX),
      first: Vec::new(),
      kept: 0,
      full: false,
      total: 0,
      partial: Vec::new(),
      cut: false,
    }
  }

  /// Reads a chunk of the log. A line that the chunk does not end waits for
  /// the next chunk, or for [`LineCount::finish`].
  pub fn feed(&mut self, chunk: &[u8]) {
    for piece in chunk.split_inclusive(|&byte| byte == b'\n') {
      match piece.strip_suffix(b"\n") {
        Some(end) => {
          self.hold(end);
          self.line();
        }
        None => self.hold(piece),
      }
    }
  }

  /// The lines: the first ones that the budget can show, and the count of
  /// all of them.
  pub fn finish(mut self) -> Lines {
    if !self.partial.is_empty() || self.cut {
      self.line();
    }
    Lines {
      first: self.first,
      total: self.total,
    }
  }

  /// Adds bytes to the line that waits for its newline, up to the cut.
  fn hold(&mut self, bytes: &[u8]) {
    let room = self.room.saturating_sub(self.partial.len());
    if bytes.len() > room {
      self.cut = true;
    }
    self
      .partial
      .extend_from_slice(bytes.get(..room).unwrap_or(bytes));
  }

  /// Counts the line that `partial` holds, and keeps it while it fits.
  fn line(&mut self) {
    self.total = self.total.saturating_add(1);
    let raw = std::mem::take(&mut self.partial);
    let cut = std::mem::take(&mut self.cut);
    if self.full {
      return;
    }
    let raw = raw.strip_suffix(b"\r").unwrap_or(&raw);
    let line = Untrusted::from_bytes(raw);
    // INVARIANT: an Untrusted is a string, and serde_json cannot fail to
    // write a string. So the size here is never the stand-in.
    let size = serde_json::to_vec(&line).map_or(usize::MAX, |json| json.len());
    let comma = usize::from(!self.first.is_empty());
    if cut || self.kept.saturating_add(comma).saturating_add(size) > self.room {
      self.full = true;
      return;
    }
    self.kept += comma + size;
    self.first.push(line);
  }
}

/// Why a view cannot be made.
#[derive(Debug, thiserror::Error)]
pub enum ViewError {
  /// The job's work cannot be planned.
  #[error("the work of job {job} cannot be planned: {source}")]
  Plan {
    /// The job.
    job: JobId,
    /// Why.
    #[source]
    source: WorkError,
  },
  /// The job's comlog does not start with its `Accepted` entry.
  #[error("the comlog of job {job} does not start with its Accepted entry")]
  NotAccepted {
    /// The job.
    job: JobId,
  },
  /// The answer, with its lists empty, does not fit the budget.
  #[error("the answer with no items takes {frame} bytes, and the budget is {budget}")]
  NoRoom {
    /// The bytes that the answer takes with its lists empty.
    frame: usize,
    /// The budget's bytes.
    budget: usize,
  },
  /// A part of the answer cannot be put on the wire.
  #[error(transparent)]
  Encode(#[from] EncodeError),
  /// A list cannot be fitted.
  #[error(transparent)]
  Fit(#[from] FitError),
  /// A list has more items than its total.
  #[error(transparent)]
  Shown(#[from] ShownError),
}

/// Where each planned task of the job stands, in the order of the work. A
/// task with no end runs once it has started. Once the job has ended, a
/// task with no end is lost, so a view never shows it as running. An ended
/// task shows the counts of its test lens from its end, and a task with no
/// end shows none.
pub fn tasks(record: &Record) -> Result<Vec<TaskStatus>, ViewError> {
  let plan = plan(record)?;
  let started = started(record);
  let ends = comlog::task_ends(&record.entries);
  let job_ended = comlog::verdict(&record.entries).is_some();
  let status = |task: &PlannedTask<'_>| {
    let path = task.path;
    let (state, end, took, tests) = match ends.get(&path) {
      Some((outcome, took)) => (
        TaskState::Ended,
        Some(outcome.end.clone()),
        Some(*took),
        outcome.counts,
      ),
      None if job_ended => (TaskState::Ended, Some(TaskEnd::Lost), None, None),
      None if started.contains(&path) => (TaskState::Running, None, None, None),
      None => (TaskState::Planned, None, None, None),
    };
    TaskStatus {
      task: path,
      state,
      end,
      took,
      tests,
    }
  };
  Ok(plan.iter().map(status).collect())
}

/// The job's status: each task and where it stands, within the budget.
pub fn status(record: &Record, state: JobState, budget: Budget) -> Result<JobStatus, ViewError> {
  let tasks = tasks(record)?;
  let total = count(&tasks);
  let mut view = JobStatus {
    job: record.id.clone(),
    state,
    tasks: Shown::cut(Vec::new(), total)?,
  };
  let mut free = free(&view, budget)?;
  view.tasks = take(tasks, total, &mut free)?;
  Ok(view)
}

/// The tasks that the job's result shows as failures, in the order of the
/// work, each with the lens that its work names: each task that has ended
/// and did not pass, and, once the job has ended, each task with no end.
/// The host reads the lines of these tasks through their lenses for
/// [`result`]. A failure whose task names no lens shows no lines, and a
/// caller reads its log with `logs`.
pub fn failures(record: &Record) -> Result<Vec<(TaskPath, Option<LensName>)>, ViewError> {
  let plan = plan(record)?;
  let ends = comlog::ends(&record.entries);
  let ended = comlog::verdict(&record.entries).is_some();
  Ok(
    failed(&plan, &ends, ended)
      .into_iter()
      .map(|task| (task.path, task.lens.copied()))
      .collect(),
  )
}

/// True if the job's work plans a task at `task`.
pub fn plans(record: &Record, task: TaskPath) -> Result<bool, ViewError> {
  Ok(plan(record)?.iter().any(|planned| planned.path == task))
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
  mut lines: BTreeMap<TaskPath, Lines>,
  budget: Budget,
) -> Result<JobResult, ViewError> {
  let plan = plan(record)?;
  let ends = comlog::ends(&record.entries);
  let verdict = comlog::verdict(&record.entries);
  let counted = counted(&plan, &ends, verdict.is_some());
  let folded = fold(&counted, &ends);
  let mut tally = folded.tally;
  tally.planned = count(&plan);
  let (_, _, work) = accepted(&record.entries).ok_or_else(|| ViewError::NotAccepted {
    job: record.id.clone(),
  })?;
  let workspace = &record.spec.work.workspace;
  let failed: Vec<Failure> = failed(&plan, &ends, verdict.is_some())
    .iter()
    .map(|task| {
      let total = lines.get(&task.path).map_or(0, |held| held.total);
      Ok(Failure {
        task: task.path,
        verb: task.verb.clone(),
        args: task.args.clone(),
        end: ends
          .get(&task.path)
          .map_or(TaskEnd::Lost, |outcome| outcome.end.clone()),
        lines: Shown::cut(Vec::new(), total)?,
      })
    })
    .collect::<Result<_, ViewError>>()?;
  let reasons_total = count(&folded.reasons);
  let failures_total = count(&failed);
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
    },
    times: times(record)?,
  };
  let mut free = free(&view, budget)?;
  view.reasons = take(folded.reasons, reasons_total, &mut free)?;
  let mut shown = take(failed, failures_total, &mut free)?.into_items();
  for failure in &mut shown {
    if let Some(held) = lines.remove(&failure.task) {
      failure.lines = take(held.first, held.total, &mut free)?;
    }
  }
  view.failures = Shown::cut(shown, failures_total)?;
  Ok(view)
}

/// The lines of one stream of a task's log, within the budget.
pub fn logs(lines: Lines, budget: Budget) -> Result<LogView, ViewError> {
  let mut view = LogView {
    lines: Shown::cut(Vec::new(), lines.total)?,
  };
  let mut free = free(&view, budget)?;
  view.lines = take(lines.first, lines.total, &mut free)?;
  Ok(view)
}

/// The job's plan.
fn plan(record: &Record) -> Result<Vec<PlannedTask<'_>>, ViewError> {
  record.spec.work.plan().map_err(|source| ViewError::Plan {
    job: record.id.clone(),
    source,
  })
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

/// When the job was accepted, when its first task started, and when it
/// ended.
fn times(record: &Record) -> Result<Times, ViewError> {
  let at = |wanted: fn(&EventKind) -> bool| {
    record
      .entries
      .iter()
      .find(|entry| wanted(&entry.kind))
      .map(|entry| entry.at)
  };
  let accepted = record
    .entries
    .first()
    .filter(|entry| matches!(entry.kind, EventKind::Accepted { .. }))
    .map(|entry| entry.at)
    .ok_or_else(|| ViewError::NotAccepted {
      job: record.id.clone(),
    })?;
  Ok(Times {
    accepted,
    started: at(|kind| matches!(kind, EventKind::TaskStarted { .. })),
    ended: at(|kind| matches!(kind, EventKind::JobEnded { .. })),
  })
}

/// The count of a list, as a list's total.
fn count<T>(items: &[T]) -> u64 {
  u64::try_from(items.len()).unwrap_or(u64::MAX)
}

/// The bytes that the value takes on the wire, as compact JSON.
fn size<T: Serialize>(value: &T) -> Result<usize, ViewError> {
  Ok(serde_json::to_vec(value).map_err(EncodeError::from)?.len())
}

/// The bytes that the budget leaves after the answer with its lists empty.
fn free<T: Serialize>(answer: &T, budget: Budget) -> Result<usize, ViewError> {
  let frame = size(answer)?;
  let budget = usize::try_from(budget.bytes()).unwrap_or(usize::MAX);
  budget
    .checked_sub(frame)
    .ok_or(ViewError::NoRoom { frame, budget })
}

/// The first of `items`, of a list of `total`, that fit the list's place in
/// the answer and the bytes that are free. The answer was measured with this
/// list empty, so the list may take that place and the free bytes, and the
/// bytes that it takes are no longer free.
fn take<T: Serialize>(items: Vec<T>, total: u64, free: &mut usize) -> Result<Shown<T>, ViewError> {
  let empty = Shown::<T>::cut(Vec::new(), total)?;
  let place = size(&empty)?.saturating_add(*free);
  let shown = match fit_within(items, total, place) {
    Ok(shown) => shown,
    Err(FitError::NoRoom { .. }) => empty,
    Err(error) => return Err(error.into()),
  };
  *free = place.saturating_sub(size(&shown)?);
  Ok(shown)
}

#[cfg(test)]
mod tests;
