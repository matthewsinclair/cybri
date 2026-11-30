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
use std::num::NonZeroU64;

use crate::host::registry::Record;
use crate::host::restart::accepted;
use crate::host::{TOOL_TEXT_MAX, TOOLS_MAX, VERSION};
use crate::job::comlog;
use crate::model::calls::{Approvals, LogView, ParkedJob, Window};
use crate::model::event::EventKind;
use crate::model::ids::{HostName, JobId, TaskPath, VerbName};
use crate::model::lens::LensName;
use crate::model::lines::Ends;
pub use crate::model::lines::Lines;
use crate::model::result::{Failure, Inputs, JobResult, JobStatus, TaskStatus, Times};
use crate::model::seal::{ErrorsFile, SealVerdict};
use crate::model::state::{JobState, TaskEnd, TaskState};
use crate::model::verdict::{Outcome, fold, planned_reasons};
use crate::model::work::{PlannedTask, WorkError};
use crate::wire::Untrusted;
use crate::wire::budget::Budget;
use crate::wire::shown::{FitError, ListBytes, Shown, ShownError, frame_len, free, size, take};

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

/// Reads a log a chunk at a time, as a lens does. It keeps the lines of one
/// end of it, as many as a count and its budget let it, and it counts each
/// line, kept or not. A last line with no newline is a line too, and a `\r`
/// right before a newline is not a part of its line. A line that is longer
/// than the budget is counted and not kept.
#[derive(Debug)]
pub struct LineCount {
  ends: Ends,
  /// The most bytes of a line that the window can show.
  room: usize,
  /// The start of a line whose newline has not come yet, cut at the room,
  /// because a longer line cannot be shown.
  partial: Vec<u8>,
  /// True when the line that `partial` holds has bytes after the cut.
  cut: bool,
  /// The bytes of the log before that line.
  before: u64,
  /// The bytes of that line so far, its newline with it.
  line: u64,
}

impl LineCount {
  /// A count that has read nothing, and that keeps the first lines, as many
  /// as the budget can show.
  pub fn within(budget: Budget) -> LineCount {
    LineCount::windowed(Window::Head, None, budget)
  }

  /// A count that keeps the lines of the end `window`, at most `most` of
  /// them, as many as the budget can show.
  pub fn windowed(window: Window, most: Option<NonZeroU64>, budget: Budget) -> LineCount {
    let room = usize::try_from(budget.bytes()).unwrap_or(usize::MAX);
    LineCount {
      ends: Ends::new(window, most, room),
      room,
      partial: Vec::new(),
      cut: false,
      before: 0,
      line: 0,
    }
  }

  /// Reads a chunk of the log. A line that the chunk does not end waits for
  /// the next chunk, or for [`LineCount::finish`].
  pub fn feed(&mut self, chunk: &[u8]) {
    for piece in chunk.split_inclusive(|&byte| byte == b'\n') {
      self.line = self
        .line
        .saturating_add(u64::try_from(piece.len()).unwrap_or(u64::MAX));
      match piece.strip_suffix(b"\n") {
        Some(end) => {
          self.hold(end);
          self.end_line();
        }
        None => self.hold(piece),
      }
    }
  }

  /// The lines that the window holds, the count of all of them, and the bytes
  /// of the log.
  pub fn finish(mut self) -> Lines {
    if !self.partial.is_empty() || self.cut {
      self.end_line();
    }
    self.ends.lines(self.before)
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

  /// Gives the window the line that `partial` holds.
  fn end_line(&mut self) {
    let raw = std::mem::take(&mut self.partial);
    if std::mem::take(&mut self.cut) {
      self.ends.unshown();
    } else {
      let raw = raw.strip_suffix(b"\r").unwrap_or(&raw);
      self.ends.push(Untrusted::from_bytes(raw), self.before);
    }
    self.before = self.before.saturating_add(std::mem::take(&mut self.line));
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
  let plan = plan(record)?;
  let started = started(record);
  let ends = comlog::task_ends(&record.entries);
  let job_ended = comlog::verdict(&record.entries).is_some();
  let status = |task: &PlannedTask<'_>| {
    let path = task.path;
    let (state, end, took, tests, seal) = match ends.get(&path) {
      Some((outcome, took)) => (
        TaskState::Ended,
        Some(outcome.end.clone()),
        Some(*took),
        outcome.counts,
        outcome.seal.as_ref().map(|read| read.row.clone()),
      ),
      None if job_ended => (TaskState::Ended, Some(TaskEnd::Lost), None, None, None),
      None if started.contains(&path) => (TaskState::Running, None, None, None, None),
      None => (TaskState::Planned, None, None, None, None),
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
  let steps = count(&lenses);
  let tasks = tasks(record)?;
  let total = count(&tasks);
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
    plan(record)?
      .iter()
      .find(|planned| planned.path == task)
      .map(|planned| planned.verb.clone()),
  )
}

/// The answer of `approvals.list`: the parked jobs, cut to the largest
/// budget that an answer takes.
pub fn approvals(jobs: Vec<ParkedJob>) -> Result<Approvals, ViewError> {
  let total = count(&jobs);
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
  mut lines: BTreeMap<TaskPath, Vec<Lines>>,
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
      let total = lines.get(&task.path).map_or(0, |parts| total_of(parts));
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
  view.lines = fitted(lines.held, total, lines.window, &mut free)?;
  let shown = view.lines.shown();
  view.first_line = (shown > 0).then(|| match lines.window {
    Window::Head => 1,
    Window::Tail => total.saturating_sub(shown).saturating_add(1),
  });
  let shown = usize::try_from(shown).unwrap_or(usize::MAX);
  view.bytes_before = raw.then(|| match lines.window {
    Window::Head => 0,
    Window::Tail => {
      // The shown lines are the last of the held ones.
      let first = lines.before.len().checked_sub(shown);
      let found = first.and_then(|at| lines.before.get(at));
      found.copied().unwrap_or(lines.length)
    }
  });
  Ok(view)
}

/// The items of the held lines that fit the free bytes, from the end of the
/// view that the window shows, in their order.
fn fitted(
  mut held: Vec<Untrusted>,
  total: u64,
  window: Window,
  free: &mut usize,
) -> Result<Shown<Untrusted>, ViewError> {
  match window {
    Window::Head => Ok(take(held, total, free)?),
    Window::Tail => {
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
      Some(part) => fitted(part.held, part.total, part.window, free),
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
    if parts[at].window == Window::Tail {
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
      let skip = match part.window {
        Window::Head => 0,
        Window::Tail => part.held.len().saturating_sub(keep),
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

#[cfg(test)]
mod tests;
