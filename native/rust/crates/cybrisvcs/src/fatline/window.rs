//! The window of a task's log, which the host cuts: its first or its last
//! lines that fit an answer's budget. [`logs_window`] is the one call that
//! the command line's `logs` and `cybri_logs` make for it. The client asks
//! the host for the window that its caller names, within the caller's
//! budget, and gives the host's answer as it came: the lines, with the
//! count of all the view's lines, the number of the first line shown, and,
//! with no lens, the bytes of the log before it.
//!
//! Before cybri/0.2 the client cut the host's largest answer itself
//! (AC-d81be5b7.1 and .2).

use std::num::NonZeroU64;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::fatline::client::{Client, ClientError};
use crate::model::calls::{LogView, LogsOf, Window};
use crate::wire::wire_names::wire_names;
use crate::wire::{Budget, Method};

/// The bytes of a window's answer when cybri's caller names no budget.
///
/// The client always sends a budget in `logs`, so the wire's default for a
/// call that names none, [`Budget::DEFAULT`] in [`LogsOf`], never applies to
/// cybri's calls. The two differ on purpose: the wire's default is the
/// smallest answer that any client of the wire gets, and this one is the
/// size of a window that cybri's caller reads, which holds more lines.
pub const DEFAULT_WINDOW_BYTES: u32 = 16_384;

/// The budget of a window's answer when the call names none,
/// [`DEFAULT_WINDOW_BYTES`], which a test holds in a budget's range.
pub fn default_window_budget() -> Budget {
  Budget::new(DEFAULT_WINDOW_BYTES).unwrap_or(Budget::DEFAULT)
}

wire_names! {
  /// The side of the log that a window starts from, as cybri's caller names
  /// it.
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

impl Side {
  /// The host's window from this side: its tail from the end, and its head
  /// from the start.
  pub fn window(self) -> Window {
    match self {
      Side::End => Window::Tail,
      Side::Start => Window::Head,
    }
  }
}

/// A window as cybri's caller asks for it: its side, and how many lines
/// from that side at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Asked {
  /// The side of the log that the window starts from. With none, the end.
  #[serde(default)]
  pub from: Side,
  /// The most lines from that side. With none, as many as the budget can
  /// show.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lines: Option<NonZeroU64>,
}

/// Calls `logs` through `client`, after `hello`, for the window `asked` of
/// the log that `logs` names, within `budget`, and gives the host's answer
/// as it came. The window, the count, and the budget that `logs` holds do
/// not count.
pub fn logs_window(
  client: &mut Client,
  logs: &LogsOf,
  asked: Asked,
  budget: Budget,
) -> Result<LogView, ClientError> {
  let call = LogsOf {
    window: asked.from.window(),
    lines: asked.lines,
    budget,
    ..logs.clone()
  };
  client.call(Method::Logs, &call)
}

#[cfg(test)]
mod tests;
