//! The lines at one end of a view of lines, kept as they come.
//!
//! A view of a task's output is a list of lines: a raw log's lines, or the
//! lines that a lens gives. The host shows the first ones or the last ones of
//! a view, as many as a count and the bytes of a budget let it. A lens and
//! the host's read of a raw log both keep their lines here, so one rule cuts
//! both views.

use std::collections::VecDeque;
use std::num::NonZeroU64;

use crate::model::calls::Window;
use crate::wire::Untrusted;
use crate::wire::shown::size;

/// The lines that one end of a view holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lines {
  /// The lines, in the view's order.
  pub held: Vec<Untrusted>,
  /// For each held line of a raw log, the bytes of the log before it.
  pub before: Vec<u64>,
  /// The count of all the lines of the view.
  pub total: u64,
  /// The end of the view that is held.
  pub window: Window,
  /// The bytes of a raw log that the view read.
  pub length: u64,
}

/// One line that a window holds.
#[derive(Debug, Clone)]
struct Held {
  line: Untrusted,
  /// The bytes that it takes on the wire.
  size: usize,
  /// The bytes of the log before it.
  before: u64,
}

/// Keeps the lines of one end of a view as they come.
#[derive(Debug, Clone)]
pub struct Ends {
  window: Window,
  /// The most lines.
  most: u64,
  /// The most bytes that the held lines take on the wire, with the commas
  /// between them.
  room: usize,
  held: VecDeque<Held>,
  /// The bytes that the held lines take on the wire, with no comma.
  bytes: usize,
  /// True once a head window can hold no later line.
  full: bool,
  total: u64,
}

impl Ends {
  /// A window that has no line yet: the end `window`, at most `most` lines,
  /// or any count with none, and at most `room` bytes on the wire.
  pub fn new(window: Window, most: Option<NonZeroU64>, room: usize) -> Ends {
    Ends {
      window,
      most: most.map_or(u64::MAX, NonZeroU64::get),
      room,
      held: VecDeque::new(),
      bytes: 0,
      full: false,
      total: 0,
    }
  }

  /// Takes the view's next line, which `before` bytes of a raw log come
  /// before. A line that the room cannot take alone is one that no window can
  /// show ([`Ends::unshown`]).
  pub fn push(&mut self, line: Untrusted, before: u64) {
    if self.full {
      self.total = self.total.saturating_add(1);
      return;
    }
    // INVARIANT: an Untrusted is a string, and serde_json cannot fail to
    // write a string, so the size here is never the stand-in.
    let size = size(&line).unwrap_or(usize::MAX);
    if size > self.room {
      self.unshown();
      return;
    }
    self.total = self.total.saturating_add(1);
    match self.window {
      Window::Head => {
        let comma = usize::from(!self.held.is_empty());
        let wide = self.wire().saturating_add(comma).saturating_add(size) > self.room;
        if wide || u64::try_from(self.held.len()).is_ok_and(|held| held >= self.most) {
          self.full = true;
          return;
        }
        self.hold(Held { line, size, before });
      }
      Window::Tail => {
        self.hold(Held { line, size, before });
        while self.wire() > self.room
          || u64::try_from(self.held.len()).is_ok_and(|held| held > self.most)
        {
          let Some(first) = self.held.pop_front() else {
            break;
          };
          self.bytes = self.bytes.saturating_sub(first.size);
        }
      }
    }
  }

  /// Counts a line that no window can show, eg one too long to read whole. A
  /// head window holds no later line, and a tail window none before it, so
  /// that the lines that are held stay one run of the view.
  pub fn unshown(&mut self) {
    self.total = self.total.saturating_add(1);
    match self.window {
      Window::Head => self.full = true,
      Window::Tail => {
        self.held.clear();
        self.bytes = 0;
      }
    }
  }

  /// The lines that are held, of a raw log of `length` bytes, or 0 for a
  /// lens's lines.
  pub fn lines(&self, length: u64) -> Lines {
    Lines {
      held: self.held.iter().map(|held| held.line.clone()).collect(),
      before: self.held.iter().map(|held| held.before).collect(),
      total: self.total,
      window: self.window,
      length,
    }
  }

  fn hold(&mut self, line: Held) {
    self.bytes = self.bytes.saturating_add(line.size);
    self.held.push_back(line);
  }

  /// The bytes that the held lines take on the wire, with their commas.
  fn wire(&self) -> usize {
    self.bytes.saturating_add(self.held.len().saturating_sub(1))
  }
}
