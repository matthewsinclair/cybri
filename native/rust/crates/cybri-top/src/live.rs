//! `cybri-top --live`: a sample each interval, until it is stopped
//! (STaeb93a7, AC-0.12 and AC-0.13).
//!
//! - [`screen`] draws the text view on the terminal's alternate screen, in
//!   raw mode, with ratatui and its crossterm backend (hv's word on H1). Each
//!   frame is the snapshot's text of that sample, cut to the terminal's
//!   height ([`fitted`]). It draws again when the terminal's size changes.
//!   `q`, Ctrl-C, and SIGTERM end it, and on each way out it leaves raw mode
//!   and the alternate screen, so the terminal is as it was.
//! - [`stream`] prints one JSON document on each line, one each interval,
//!   and ends with no error at SIGINT, at SIGTERM, or when its reader closes
//!   the pipe. A line is written whole or not at all.
//! - [`lines`] is the loop of [`stream`], with the line that it writes from
//!   each sample as an argument. Each stream of `--url` is this loop too,
//!   with a frame in the place of the document (`crate::web::frame`).
//!
//! With `--cpu`, the first sample has no CPU percent, and each later sample
//! the percent since the sample before.

use std::io::{self, ErrorKind, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use cybrisvcs::fatline::client::{Client, ClientError, Endpoint};
use cybrisvcs::fatline::swarm::{self, Swarm, Table};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::widgets::Paragraph;
use signal_hook::consts::{SIGINT, SIGTERM};

use crate::{Options, document, take};

/// How long a wait looks for a key or a signal before it looks again.
pub(crate) const POLL_STEP: Duration = Duration::from_millis(100);

/// Sets `stop` at SIGINT and at SIGTERM, so a live run ends at the end of
/// what it is doing, and never part way through a line or a frame.
pub fn on_signals(stop: &Arc<AtomicBool>) -> io::Result<()> {
  for signal in [SIGINT, SIGTERM] {
    signal_hook::flag::register(signal, Arc::clone(stop))?;
  }
  Ok(())
}

/// Waits `interval`, and gives true if `stop` was set before it passed.
pub fn waited(stop: &AtomicBool, interval: Duration) -> bool {
  let until = Instant::now() + interval;
  loop {
    if stop.load(Ordering::SeqCst) {
      return true;
    }
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
      return false;
    }
    thread::sleep(left.min(POLL_STEP));
  }
}

/// The next sample, with the CPU percent since `before` when there is one.
fn next(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
  before: Option<&Swarm>,
) -> Swarm {
  let mut now = take(options, hosts, connect);
  if let Some(before) = before.filter(|_| options.shape.cpu) {
    swarm::rates(before, &mut now);
  }
  now
}

/// Prints one JSON document on each line, one each interval, to `out`,
/// until `wait` says that a signal came, or until `out`'s reader has closed
/// the pipe: [`lines`], with the document of each sample.
pub fn stream(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
  out: &mut dyn Write,
  wait: &dyn Fn(Duration) -> bool,
) -> io::Result<()> {
  lines(options, hosts, connect, out, wait, &document)
}

/// Writes one line each interval to `out`, which `line` makes from each
/// sample, until `wait` says that a signal came, or until `out`'s reader
/// has closed the pipe. Each line goes in one write.
pub fn lines(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
  out: &mut dyn Write,
  wait: &dyn Fn(Duration) -> bool,
  line: &dyn Fn(&Swarm) -> serde_json::Result<String>,
) -> io::Result<()> {
  let interval = Duration::from_secs(options.interval_s);
  let mut before: Option<Swarm> = None;
  loop {
    let now = next(options, hosts, connect, before.as_ref());
    let text = line(&now).map_err(io::Error::other)? + "\n";
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
      Err(error) if error.kind() == ErrorKind::BrokenPipe => return Ok(()),
      written => written?,
    }
    if wait(interval) {
      return Ok(());
    }
    before = Some(now);
  }
}

/// Draws the text view on the alternate screen each interval, until `q`,
/// Ctrl-C, or `stop`. The terminal is restored on each way out, before an
/// error is given back.
pub fn screen(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
  stop: &AtomicBool,
) -> io::Result<()> {
  let mut terminal = started(ratatui::try_init(), ratatui::try_restore)?;
  let drawn = frames(&mut terminal, options, hosts, connect, stop);
  after_restore(drawn, ratatui::try_restore())
}

/// The terminal of a start, or its error. A start that fails part way can
/// leave raw mode on, so `restore` runs before the error is given back. A
/// start that succeeds restores nothing.
pub fn started<T>(init: io::Result<T>, restore: impl FnOnce() -> io::Result<()>) -> io::Result<T> {
  match init {
    Ok(terminal) => Ok(terminal),
    Err(error) => after_restore(Err(error), restore()),
  }
}

/// `result`, after a restore of the terminal that gave `restored`. An error
/// of the restore is given back, and when `result` is an error too, its
/// error names the restore's, so neither is lost.
pub fn after_restore<T>(result: io::Result<T>, restored: io::Result<()>) -> io::Result<T> {
  match (result, restored) {
    (Err(error), Err(restore)) => Err(io::Error::new(
      error.kind(),
      format!("{error}; terminal restore failed: {restore}"),
    )),
    (result, restored) => restored.and(result),
  }
}

/// The frames of a live screen, until a key or a signal ends them.
fn frames(
  terminal: &mut DefaultTerminal,
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
  stop: &AtomicBool,
) -> io::Result<()> {
  let interval = Duration::from_secs(options.interval_s);
  let mut before: Option<Swarm> = None;
  loop {
    let now = next(options, hosts, connect, before.as_ref());
    let table = swarm::table(&now, options.shape);
    draw(terminal, &table)?;
    let until = Instant::now() + interval;
    loop {
      if stop.load(Ordering::SeqCst) {
        return Ok(());
      }
      let left = until.saturating_duration_since(Instant::now());
      if left.is_zero() {
        break;
      }
      if event::poll(left.min(POLL_STEP))? {
        match event::read()? {
          Event::Key(key) if quits(&key) => return Ok(()),
          Event::Resize(..) => draw(terminal, &table)?,
          _ => {}
        }
      }
    }
    before = Some(now);
  }
}

/// Draws one frame: the table's text, cut to the terminal's height.
fn draw(terminal: &mut DefaultTerminal, table: &Table) -> io::Result<()> {
  terminal.draw(|frame| {
    let area = frame.area();
    let lines = fitted(table, usize::from(area.height));
    frame.render_widget(Paragraph::new(lines.join("\n")), area);
  })?;
  Ok(())
}

/// Whether a key ends the live screen: `q`, or Ctrl-C, which raw mode gives
/// as a key and not as a signal.
pub fn quits(key: &KeyEvent) -> bool {
  let control = key.modifiers.contains(KeyModifiers::CONTROL);
  key.kind == KeyEventKind::Press
    && (key.code == KeyCode::Char('q') || (control && key.code == KeyCode::Char('c')))
}

/// The lines of a table's text that fit `height` lines: its header lines
/// and its columns' line, then the rows that fit. When the rows do not fit,
/// the last line says "shown X of Y rows", where a note under a row is a row
/// of the frame too.
pub fn fitted(table: &Table, height: usize) -> Vec<String> {
  let text = swarm::text(table);
  let lines: Vec<String> = text.lines().map(str::to_owned).collect();
  if lines.len() <= height {
    return lines;
  }
  let fixed = table.header.len() + 1;
  let room = height.saturating_sub(fixed + 1);
  let total = swarm::quantity(lines.len() - fixed, "row");
  let mut shown: Vec<String> = lines.into_iter().take(fixed + room).collect();
  shown.push(format!("shown {room} of {total}"));
  shown.truncate(height);
  shown
}

#[cfg(test)]
mod tests;
