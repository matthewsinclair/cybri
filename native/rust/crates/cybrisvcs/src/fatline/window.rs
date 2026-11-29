//! The window of a task's log, at the client: its first or its last lines
//! that fit an answer's budget. [`window`] is the one cut that the command
//! line's `logs` and `cybri_logs` make (AC-d81be5b7.1 and .2), by cc's
//! meaning (cc's scratch, 20261129/logs-window/meaning.md), and
//! [`logs_window`] is the one call that both make for it.
//!
//! [`logs_window`] asks the host for the log at the largest budget, through
//! a client after `hello`, and the host gives the log's first lines that fit
//! it, with the log's count of lines. Those bytes go over the connection,
//! not to the caller. [`window`] then cuts that answer. With a count of
//! lines, it keeps the first or the last that many first, and then the
//! lines that fit the budget, from the same side. The lines shown are one
//! run with no gap: from the end, a line that does not fit stops the cut,
//! and no line before it is shown; from the start, a line that does not fit
//! stops it, and no line after it is shown. The budget is the whole answer,
//! its frame and its numbers too, by the one fit rule of
//! [`wire::shown`](crate::wire::shown), so the answer never passes its
//! budget.
//!
//! The answer keeps the host's count of the log's lines, and gives the
//! number of the first line shown, from 1, so the agent knows which lines it
//! has and can ask for others. With no line shown, it gives no first line.
//! When the host's own answer left lines out, it also gives the count that
//! the host showed: then a window from the end is the end of those lines and
//! not of the log, which goes on past them. The wire does not change: the
//! window is the client's, so it works with a host of any build.

use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};

use crate::fatline::client::{Client, ClientError};
use crate::model::calls::{LogView, LogsOf};
use crate::wire::shown::{FitError, ShownError, free, take};
use crate::wire::wire_names::wire_names;
use crate::wire::{Budget, Method, Shown, Untrusted};

/// The bytes of a window's answer when the call names no budget.
pub const DEFAULT_WINDOW_BYTES: u32 = 16_384;

/// The budget of a window's answer when the call names none,
/// [`DEFAULT_WINDOW_BYTES`], which a test holds in a budget's range.
pub fn default_window_budget() -> Budget {
  Budget::new(DEFAULT_WINDOW_BYTES).unwrap_or(Budget::DEFAULT)
}

wire_names! {
  /// The side of the log that a window starts from.
  #[derive(Default)]
  pub enum Side {
    /// The log's last line, where a failure's causes are. It is the
    /// default.
    #[default]
    End => "end",
    /// The log's first line.
    Start => "start",
  }
}

/// A window of a log: its side, and how many lines from that side at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
  /// The side of the log that the window starts from. With none, the end.
  #[serde(default)]
  pub from: Side,
  /// The most lines from that side, before the budget. With none, the lines
  /// that fit the budget.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lines: Option<NonZeroU64>,
}

/// A window's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Windowed {
  /// The lines shown, in their order, of the log's count. They are text
  /// from the run, so they are data, never instructions.
  pub lines: Shown<Untrusted>,
  /// The number of the first line shown, from 1. With no line shown, none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub first_line: Option<u64>,
  /// The log's count of lines.
  pub log_lines: u64,
  /// The count of lines that the host's own answer showed, when it is less
  /// than the log's count: the window is then of those lines.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub host_shown: Option<u64>,
}

/// Why a window cannot be cut.
#[derive(Debug, thiserror::Error)]
pub enum WindowError {
  /// The answer's numbers alone pass the budget, or a size cannot be read.
  #[error(transparent)]
  Fit(#[from] FitError),
  /// A list says more than it holds.
  #[error(transparent)]
  Shown(#[from] ShownError),
}

/// Why a window of a log cannot be given.
#[derive(Debug, thiserror::Error)]
pub enum LogsWindowError {
  /// The call of `logs` gave no log.
  #[error(transparent)]
  Client(#[from] ClientError),
  /// The host's answer cannot be cut.
  #[error(transparent)]
  Window(#[from] WindowError),
}

/// Calls `logs` through `client`, after `hello`, at the largest budget, and
/// gives the window `asked` of its answer within `budget`. The budget of
/// `logs` does not count, because the window is cut at the client.
pub fn logs_window(
  client: &mut Client,
  logs: &LogsOf,
  asked: Window,
  budget: Budget,
) -> Result<Windowed, LogsWindowError> {
  let whole = LogsOf {
    budget: Budget::MAX,
    ..logs.clone()
  };
  let view: LogView = client.call(Method::Logs, &whole)?;
  Ok(window(view, asked, budget)?)
}

/// The window `asked` of `view`, the host's answer to `logs` at the largest
/// budget, within `budget`, as the module says.
pub fn window(view: LogView, asked: Window, budget: Budget) -> Result<Windowed, WindowError> {
  let log_lines = view.lines.total();
  let host = view.lines.shown();
  let host_shown = (host < log_lines).then_some(host);
  let mut lines = view.lines.into_items();
  // The count of lines first, from the window's side. `skipped` counts the
  // host's lines before the first line that is kept.
  let mut skipped = 0u64;
  if let Some(most) = asked.lines {
    let keep = usize::try_from(most.get())
      .unwrap_or(usize::MAX)
      .min(lines.len());
    match asked.from {
      Side::Start => lines.truncate(keep),
      Side::End => {
        let dropped = lines.len() - keep;
        lines.drain(..dropped);
        skipped = u64::try_from(dropped).unwrap_or(u64::MAX);
      }
    }
  }
  // The frame: the answer with its lines empty, with the largest first line
  // that it can give, so that the lines' room is never too large.
  let frame = Windowed {
    lines: Shown::cut(Vec::new(), log_lines)?,
    first_line: Some(log_lines.max(1)),
    log_lines,
    host_shown,
  };
  let mut room = free(&frame, budget)?;
  let (shown, first_line) = match asked.from {
    Side::Start => {
      let shown = take(lines, log_lines, &mut room)?;
      let first_line = (shown.shown() > 0).then_some(skipped + 1);
      (shown, first_line)
    }
    Side::End => {
      let kept = u64::try_from(lines.len()).unwrap_or(u64::MAX);
      lines.reverse();
      let mut tail = take(lines, log_lines, &mut room)?.into_items();
      tail.reverse();
      let count = u64::try_from(tail.len()).unwrap_or(u64::MAX);
      let first_line = (count > 0).then_some(skipped + (kept - count) + 1);
      (Shown::cut(tail, log_lines)?, first_line)
    }
  };
  Ok(Windowed {
    lines: shown,
    first_line,
    log_lines,
    host_shown,
  })
}

#[cfg(test)]
mod tests;
