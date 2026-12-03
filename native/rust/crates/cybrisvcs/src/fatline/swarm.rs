//! The swarm: what `cybri-top` shows of each host of a list, as one graph
//! (STaeb93a7). Each function here is pure. `cybri-top` reads the hosts and
//! calls them, and prints what they give (PFIC).
//!
//! - [`node`] makes a host's node of the graph from what its cybrid gave.
//! - [`percent`] and [`rates`] make the CPU percent of each value from two
//!   samples: the wire carries counters, never a rate.
//! - [`counts`] counts the graph, for the view's header.
//! - [`table`] renders the graph as the rows of one table, and [`text`]
//!   prints the table, so the snapshot and each frame of the live view come
//!   from one render. The web view draws the same table.
//!
//! The graph's own serde form is the JSON of `cybri-top --json`, so the text
//! and the JSON cannot differ.

use std::collections::BTreeMap;
use std::fmt::Display;

use serde::Serialize;

use crate::fatline::client::ClientError;
use crate::model::event::Timestamp;
use crate::model::facts::Facts;
use crate::model::jobs::{JobRow, JobUse, Jobs, ProcUse, Unread};
use crate::model::state::TaskState;
use crate::wire::error::ErrorObject;
use crate::wire::hello::HelloOk;

/// The name of the JSON's shape. It changes only with a change that a reader
/// can see.
pub const SCHEMA: &str = "cybri.swarm/1";

/// The key of the host's own CPU in [`HostNode::cpu_pct`].
pub const HOST_KEY: &str = "host";

/// The key of cybrid's CPU in [`HostNode::cpu_pct`].
pub const CYBRID_KEY: &str = "cybrid";

/// The key of a job's own cymgr's CPU: the job's id and this suffix.
pub const OWN_SUFFIX: &str = "/own";

/// The words in a cell that has no value.
pub const NO_VALUE: &str = "-";

/// The swarm at one sample.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Swarm {
  /// The name of the JSON's shape, [`SCHEMA`].
  pub schema: &'static str,
  /// When the client took the sample, by its own clock.
  pub at: Timestamp,
  /// The seconds between two samples, with CPU or a live view.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub interval_s: Option<u64>,
  /// Each host of the list, in the list's order.
  pub hosts: Vec<HostNode>,
}

/// One host of the swarm.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HostNode {
  /// The host's name in the list.
  pub name: String,
  /// Why the client could not reach the host's cybrid, when it could not.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub fault: Option<Fault>,
  /// The version of the host's cybrid, from its hello.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub cybrid: Option<String>,
  /// The host's facts, or why there are none.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub facts: Option<Reading<Facts>>,
  /// The host's jobs and use, or why there are none.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub jobs: Option<Reading<Jobs>>,
  /// The CPU percent of each value that two samples gave, by its key (see
  /// [`rates`]), where 100 is one core, and for the host all its cores.
  #[serde(skip_serializing_if = "BTreeMap::is_empty")]
  pub cpu_pct: BTreeMap<String, f64>,
}

/// What a method gave: its answer, or why it gave none.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reading<T> {
  /// The answer.
  Read(T),
  /// The host's hello does not name the method: an older cybrid.
  NotServed,
  /// The call failed.
  Failed(Fault),
}

/// Why a call or a connection failed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
  /// The host refused, with its error object.
  Refused(ErrorObject),
  /// The client failed, in its own words, eg a socket that is not there.
  Failed(String),
}

impl Fault {
  /// The fault of a client's error.
  pub fn of(error: &ClientError) -> Fault {
    match error {
      ClientError::Refused(object) | ClientError::Version(object) => Fault::Refused(object.clone()),
      other => Fault::Failed(other.to_string()),
    }
  }

  /// The fault in one line, for the text view.
  pub fn words(&self) -> String {
    match self {
      Fault::Refused(object) => {
        let kind = object.kind().as_str();
        format!("refused: {} ({kind})", object.message())
      }
      Fault::Failed(words) => format!("unreachable: {words}"),
    }
  }
}

/// What a host's cybrid gave in one sample, after its hello.
#[derive(Debug, Clone, PartialEq)]
pub struct Reached {
  /// The answer to hello.
  pub hello: HelloOk,
  /// The answer to facts.
  pub facts: Result<Facts, Fault>,
  /// The answer to jobs, or none when hello does not name it.
  pub jobs: Option<Result<Jobs, Fault>>,
}

/// The node of the host `name`, from what its cybrid gave, or from why the
/// client could not reach it.
pub fn node(name: &str, reached: Result<Reached, Fault>) -> HostNode {
  let mut node = HostNode {
    name: name.to_owned(),
    fault: None,
    cybrid: None,
    facts: None,
    jobs: None,
    cpu_pct: BTreeMap::new(),
  };
  match reached {
    Ok(reached) => {
      node.cybrid = Some(reached.hello.peer.version);
      node.facts = Some(reading(reached.facts));
      node.jobs = Some(reached.jobs.map_or(Reading::NotServed, reading));
    }
    Err(fault) => node.fault = Some(fault),
  }
  node
}

/// The reading of one answer.
fn reading<T>(answer: Result<T, Fault>) -> Reading<T> {
  match answer {
    Ok(value) => Reading::Read(value),
    Err(fault) => Reading::Failed(fault),
  }
}

/// The CPU percent from two samples of a counter, each with its time in
/// nanoseconds: (cpu2 - cpu1) / (t2 - t1), where 100 is one core. None when
/// the counter went back (eg a process that restarted), or when no time
/// passed.
pub fn percent(before: (u64, u64), after: (u64, u64)) -> Option<f64> {
  let (cpu1, at1) = before;
  let (cpu2, at2) = after;
  let used = cpu2.checked_sub(cpu1)?;
  let passed = at2.checked_sub(at1).filter(|passed| *passed > 0)?;
  Some(used as f64 / passed as f64 * 100.0)
}

/// Puts in `after` the CPU percent of each value that `before` has too: the
/// host's (of all its cores), cybrid's, each job's, each job's own cymgr's,
/// and each task's. A host, a job, or a task is matched by its name, id, or
/// path. A value that is in one sample only gets no percent, so the first
/// sample of a live view has none.
pub fn rates(before: &Swarm, after: &mut Swarm) {
  for host in &mut after.hosts {
    let Some(old) = before.hosts.iter().find(|old| old.name == host.name) else {
      continue;
    };
    let (Some(Reading::Read(was)), Some(Reading::Read(now))) = (&old.jobs, &host.jobs) else {
      continue;
    };
    host.cpu_pct = cpu_pct(was, now);
  }
}

/// The CPU percent of each value of `now` that `was` has too, by its key.
fn cpu_pct(was: &Jobs, now: &Jobs) -> BTreeMap<String, f64> {
  let mut pct = BTreeMap::new();
  let host = |jobs: &Jobs| {
    let cpu = jobs.host.cpu.as_ref()?;
    Some((cpu.busy_ns?, cpu.total_ns?))
  };
  insert(&mut pct, HOST_KEY, host(was), host(now));
  let cybrid = (proc_sample(&was.cybrid), proc_sample(&now.cybrid));
  insert(&mut pct, CYBRID_KEY, cybrid.0, cybrid.1);
  for row in now.jobs.items() {
    let Some(old) = was.jobs.items().iter().find(|old| old.job == row.job) else {
      continue;
    };
    let key = row.job.to_string();
    let usage = |row: &JobRow| row.usage.as_ref().and_then(job_sample);
    insert(&mut pct, &key, usage(old), usage(row));
    let own = |row: &JobRow| row.own.as_ref().and_then(proc_sample);
    insert(&mut pct, &format!("{key}{OWN_SUFFIX}"), own(old), own(row));
    for task in &row.tasks {
      let was_task = old.tasks.iter().find(|was_task| was_task.task == task.task);
      let before = was_task.and_then(|was_task| was_task.usage.as_ref());
      let before = before.and_then(proc_sample);
      let after = task.usage.as_ref().and_then(proc_sample);
      insert(&mut pct, &format!("{key}/{}", task.task), before, after);
    }
  }
  pct
}

/// Puts the percent of two samples at `key`, when both have a value.
fn insert(
  pct: &mut BTreeMap<String, f64>,
  key: &str,
  was: Option<(u64, u64)>,
  now: Option<(u64, u64)>,
) {
  if let Some(share) = was.zip(now).and_then(|(was, now)| percent(was, now)) {
    pct.insert(key.to_owned(), share);
  }
}

/// A set of processes' CPU counter and its time, when it has one.
fn proc_sample(usage: &ProcUse) -> Option<(u64, u64)> {
  Some((usage.cpu_ns?, usage.at_ns))
}

/// A job's CPU counter and its time, when it has one.
fn job_sample(usage: &JobUse) -> Option<(u64, u64)> {
  Some((usage.cpu_ns?, usage.at_ns))
}

/// The counts of the view's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
  /// The hosts of the list.
  pub hosts: usize,
  /// The hosts whose cybrid answered hello.
  pub reachable: usize,
  /// The live jobs that the swarm shows.
  pub live_jobs: usize,
  /// The tasks that run, of the jobs that the swarm shows.
  pub running_tasks: usize,
}

/// Counts the swarm, from the same jobs that [`table`] shows.
pub fn counts(swarm: &Swarm) -> Counts {
  let mut counts = Counts {
    hosts: swarm.hosts.len(),
    ..Counts::default()
  };
  for host in &swarm.hosts {
    if host.fault.is_none() {
      counts.reachable += 1;
    }
    for row in shown_jobs(host) {
      if row.state.is_live() {
        counts.live_jobs += 1;
      }
      counts.running_tasks += running(row);
    }
  }
  counts
}

/// The jobs of a host that the swarm shows: none when its jobs were not
/// read.
fn shown_jobs(host: &HostNode) -> &[JobRow] {
  match &host.jobs {
    Some(Reading::Read(jobs)) => jobs.jobs.items(),
    _ => &[],
  }
}

/// How many tasks of a job run.
fn running(row: &JobRow) -> usize {
  let tasks = row.tasks.iter();
  tasks
    .filter(|task| task.state == TaskState::Running)
    .count()
}

/// A column of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
  /// The host's name.
  Host,
  /// The version of the host's cybrid.
  Cybrid,
  /// A job's id, or a task under it.
  Job,
  /// Where a job or a task stands.
  State,
  /// A job's tasks, counted.
  Tasks,
  /// The CPU percent, only with CPU.
  Cpu,
  /// The memory.
  Mem,
  /// The age of a job.
  Age,
}

impl Column {
  /// Each column, in the table's order.
  pub const ALL: [Column; 8] = [
    Column::Host,
    Column::Cybrid,
    Column::Job,
    Column::State,
    Column::Tasks,
    Column::Cpu,
    Column::Mem,
    Column::Age,
  ];

  /// The column's name over the table: the one home of each.
  pub fn name(self) -> &'static str {
    match self {
      Column::Host => "HOST",
      Column::Cybrid => "CYBRID",
      Column::Job => "JOB",
      Column::State => "STATE",
      Column::Tasks => "TASKS",
      Column::Cpu => "CPU%",
      Column::Mem => "MEM",
      Column::Age => "AGE",
    }
  }

  /// Whether a table of `shape` has the column.
  fn shown(self, shape: Shape) -> bool {
    shape.cpu || self != Column::Cpu
  }
}

/// How the table is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shape {
  /// One row for each task under its job, and one for the job's own cymgr.
  pub wide: bool,
  /// The CPU% column.
  pub cpu: bool,
}

/// The view as one table: its header lines, the names of its columns, its
/// rows, each with one cell for each column, and the notes under its rows.
/// Its serde form is what the page of `cybri-top --url` draws, so the page
/// shows the terminal's table and renders nothing of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Table {
  /// The header lines, above the table.
  pub header: Vec<String>,
  /// The names of the columns.
  pub columns: Vec<&'static str>,
  /// The rows.
  pub rows: Vec<Vec<String>>,
  /// A line under a row and outside the columns, by the index of its row: a
  /// host's fault, whose words are too long for a column (Ie2e0e7c).
  pub notes: BTreeMap<usize, String>,
}

/// Renders the swarm as one table, in the order of its hosts and of each
/// host's jobs.
pub fn table(swarm: &Swarm, shape: Shape) -> Table {
  let columns = Column::ALL
    .into_iter()
    .filter(|column| column.shown(shape))
    .map(Column::name)
    .collect();
  let mut rows = Vec::new();
  for host in &swarm.hosts {
    host_rows(host, shape, &mut rows);
  }
  let notes = rows
    .iter_mut()
    .enumerate()
    .filter_map(|(place, row)| row.note.take().map(|note| (place, note)))
    .collect();
  let rows = rows.into_iter().map(|row| row.cells(shape)).collect();
  Table {
    header: header(swarm),
    columns,
    rows,
    notes,
  }
}

/// One row before it is cut to the shape: a cell for each column, and the
/// note under it, if it has one.
#[derive(Default)]
struct Row {
  cells: [String; Column::ALL.len()],
  note: Option<String>,
}

impl Row {
  /// Puts `text` in the cell of `column`.
  fn set(&mut self, column: Column, text: String) {
    self.cells[column as usize] = text;
  }

  /// The cells of the columns that a table of `shape` has.
  fn cells(self, shape: Shape) -> Vec<String> {
    Column::ALL
      .into_iter()
      .zip(self.cells)
      .filter(|(column, _)| column.shown(shape))
      .map(|(_, cell)| cell)
      .collect()
  }
}

/// The rows of one host: its own row, then each of its jobs.
fn host_rows(host: &HostNode, shape: Shape, rows: &mut Vec<Row>) {
  let mut row = Row::default();
  row.set(Column::Host, host.name.clone());
  let cybrid = host.cybrid.as_deref().unwrap_or(NO_VALUE);
  row.set(Column::Cybrid, cybrid.to_owned());
  if let Some(fault) = &host.fault {
    row.note = Some(fault.words());
    rows.push(row);
    return;
  }
  match &host.jobs {
    Some(Reading::Read(jobs)) => {
      row.set(Column::Cpu, pct_text(host.cpu_pct.get(CYBRID_KEY)));
      row.set(Column::Mem, proc_memory(&jobs.cybrid));
      rows.push(row);
      for job in jobs.jobs.items() {
        job_rows(host, jobs, job, shape, rows);
      }
      if !jobs.jobs.is_whole() {
        let (shown, total) = (jobs.jobs.shown(), quantity(jobs.jobs.total(), "job"));
        let mut more = Row::default();
        more.set(Column::Job, format!("shown {shown} of {total}"));
        rows.push(more);
      }
    }
    Some(Reading::Failed(fault)) => {
      row.note = Some(format!("jobs {}", fault.words()));
      rows.push(row);
    }
    Some(Reading::NotServed) | None => {
      row.set(Column::Job, "jobs not served".to_owned());
      row.set(Column::Cpu, NO_VALUE.to_owned());
      row.set(Column::Mem, NO_VALUE.to_owned());
      rows.push(row);
    }
  }
}

/// The rows of one job: its own, and with `wide` its own cymgr's and each
/// task's.
fn job_rows(host: &HostNode, jobs: &Jobs, job: &JobRow, shape: Shape, rows: &mut Vec<Row>) {
  let key = job.job.to_string();
  let mut row = Row::default();
  row.set(Column::Job, key.clone());
  row.set(Column::State, word(&job.state));
  row.set(Column::Tasks, tasks_text(job));
  row.set(Column::Cpu, pct_text(host.cpu_pct.get(&key)));
  row.set(Column::Mem, or_none(job.usage.as_ref(), job_memory));
  row.set(Column::Age, age(jobs.at, job.accepted));
  rows.push(row);
  if !shape.wide {
    return;
  }
  if let Some(own) = &job.own {
    let own_key = format!("{key}{OWN_SUFFIX}");
    let mut row = Row::default();
    row.set(Column::Cpu, pct_text(host.cpu_pct.get(&own_key)));
    row.set(Column::Job, format!("  {own_key}"));
    row.set(Column::Mem, proc_memory(own));
    rows.push(row);
  }
  for task in &job.tasks {
    let task_key = format!("{key}/{}", task.task);
    let mut row = Row::default();
    row.set(Column::Job, format!("  {} {}", task.task, task.verb));
    row.set(Column::State, word(&task.state));
    row.set(Column::Cpu, pct_text(host.cpu_pct.get(&task_key)));
    row.set(Column::Mem, or_none(task.usage.as_ref(), proc_memory));
    rows.push(row);
  }
}

/// The text of a value, or [`NO_VALUE`] when there is none.
fn or_none<T>(value: Option<&T>, text: fn(&T) -> String) -> String {
  value.map_or_else(|| NO_VALUE.to_owned(), text)
}

/// A job's tasks in a few words, eg "3/5 running, 2 ended". An ended job
/// lists no tasks.
fn tasks_text(job: &JobRow) -> String {
  if job.tasks.is_empty() {
    return NO_VALUE.to_owned();
  }
  let ended = job
    .tasks
    .iter()
    .filter(|task| task.state == TaskState::Ended)
    .count();
  let (running_word, ended_word) = (word(&TaskState::Running), word(&TaskState::Ended));
  let (running, all) = (running(job), job.tasks.len());
  format!("{running}/{all} {running_word}, {ended} {ended_word}")
}

/// The word of a value from its own text on the wire, eg a state's name or
/// a time: the one home of the words.
fn word<T: Serialize>(value: &T) -> String {
  match serde_json::to_value(value) {
    Ok(serde_json::Value::String(word)) => word,
    _ => NO_VALUE.to_owned(),
  }
}

/// A percent with one place after the point, or [`NO_VALUE`].
fn pct_text(pct: Option<&f64>) -> String {
  pct.map_or_else(|| NO_VALUE.to_owned(), |pct| format!("{pct:.1}"))
}

/// The memory of a set of processes, or why it has none.
fn proc_memory(usage: &ProcUse) -> String {
  memory_text(usage.memory_bytes, usage.unread.as_ref())
}

/// The memory of a job, with its limit where one binds it, and the mark
/// "groups only" where it has no cgroup.
fn job_memory(usage: &JobUse) -> String {
  let mut text = memory_text(usage.memory_bytes, usage.unread.as_ref());
  if let Some(limit) = usage.limit_bytes {
    text = format!("{text}/{}", bytes_text(limit));
  }
  if usage.groups_only {
    text.push_str(" groups only");
  }
  text
}

/// Bytes, or the reason that there are none.
fn memory_text(bytes: Option<u64>, unread: Option<&Unread>) -> String {
  match (bytes, unread) {
    (Some(bytes), _) => bytes_text(bytes),
    (None, Some(Unread::Fault { .. })) => "fault".to_owned(),
    (None, Some(unread)) => word(unread),
    (None, None) => NO_VALUE.to_owned(),
  }
}

/// The units of [`bytes_text`], each 1024 times the one before.
const UNITS: [&str; 5] = ["B", "K", "M", "G", "T"];

/// The size of each unit of [`UNITS`] in the one before it.
const UNIT_STEP: f64 = 1024.0;

/// Bytes in the largest unit that leaves at least 1, eg 2.4G, as top shows
/// them.
pub fn bytes_text(bytes: u64) -> String {
  let mut value = bytes as f64;
  let mut unit = 0;
  while value >= UNIT_STEP && unit + 1 < UNITS.len() {
    value /= UNIT_STEP;
    unit += 1;
  }
  if unit == 0 {
    format!("{bytes}{}", UNITS[0])
  } else {
    format!("{value:.1}{}", UNITS[unit])
  }
}

/// The time from `from` to `to` as minutes and seconds, eg 1m12, or
/// [`NO_VALUE`] when `to` is before `from`.
fn age(to: Timestamp, from: Timestamp) -> String {
  match u64::try_from(to.unix_ms - from.unix_ms) {
    Ok(ms) => {
      let seconds = ms / 1000;
      format!("{}m{:02}", seconds / 60, seconds % 60)
    }
    Err(_) => NO_VALUE.to_owned(),
  }
}

/// A count and its noun, eg "1 host" or "3 hosts".
pub fn quantity<N: Copy + Display + PartialEq + From<u8>>(count: N, noun: &str) -> String {
  let plural = if count == N::from(1) { "" } else { "s" };
  format!("{count} {noun}{plural}")
}

/// The header lines: the swarm's counts, then one line for each reachable
/// host, as top gives the machine's lines above its table.
fn header(swarm: &Swarm) -> Vec<String> {
  let counts = counts(swarm);
  let (hosts, reachable) = (quantity(counts.hosts, "host"), counts.reachable);
  let live = quantity(counts.live_jobs, "job");
  let running = quantity(counts.running_tasks, "task");
  let at = word(&swarm.at);
  let mut first =
    format!("SWARM  {hosts} ({reachable} reachable)  {live} live  {running} running  {at}");
  if let Some(interval) = swarm.interval_s {
    first.push_str(&format!("  every {interval}s"));
  }
  let mut lines = vec![first];
  lines.extend(swarm.hosts.iter().filter_map(host_line));
  lines
}

/// A host's line under the header: its cores, load, CPU, and memory.
fn host_line(host: &HostNode) -> Option<String> {
  let Some(Reading::Read(facts)) = &host.facts else {
    return None;
  };
  let [one, five, fifteen] = facts.load;
  let (name, cores) = (&host.name, quantity(facts.cores, "core"));
  let mut line = format!("  {name}  {cores}  load {one:.2} {five:.2} {fifteen:.2}");
  if let Some(pct) = host.cpu_pct.get(HOST_KEY) {
    line.push_str(&format!("  cpu {pct:.1}%"));
  }
  if let Some(Reading::Read(jobs)) = &host.jobs {
    let memory = &jobs.host.memory;
    if let Some((used, total)) = memory.used_bytes.zip(memory.total_bytes) {
      let (used, total) = (bytes_text(used), bytes_text(total));
      line.push_str(&format!("  mem {used}/{total}"));
    }
  }
  Some(line)
}

/// The indent of a note under its row.
const NOTE_INDENT: &str = "  ";

/// Prints a table: its header lines, then its columns and rows, each column
/// as wide as its widest cell, and each note on its own line under its row.
/// A note gives no column its width.
pub fn text(table: &Table) -> String {
  let mut widths: Vec<usize> = table.columns.iter().map(|name| name.len()).collect();
  for row in &table.rows {
    for (width, cell) in widths.iter_mut().zip(row) {
      *width = (*width).max(cell.chars().count());
    }
  }
  let line = |cells: Vec<&str>| {
    let padded: Vec<String> = cells
      .iter()
      .zip(&widths)
      .map(|(cell, &width)| format!("{cell:<width$}"))
      .collect();
    padded.join("  ").trim_end().to_owned()
  };
  let mut lines = table.header.clone();
  lines.push(line(table.columns.clone()));
  for (place, row) in table.rows.iter().enumerate() {
    lines.push(line(row.iter().map(String::as_str).collect()));
    if let Some(note) = table.notes.get(&place) {
      lines.push(format!("{NOTE_INDENT}{note}"));
    }
  }
  lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests;
