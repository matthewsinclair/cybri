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
use crate::wire::shown::{ListBytes, size};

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
  /// The bytes that the held lines take on the wire.
  list: ListBytes,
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
      list: ListBytes::default(),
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
        let wide = self.list.with(size) > self.room;
        if wide || u64::try_from(self.held.len()).is_ok_and(|held| held >= self.most) {
          self.full = true;
          return;
        }
        self.hold(Held { line, size, before });
      }
      Window::Tail => {
        self.hold(Held { line, size, before });
        while self.list.bytes() > self.room
          || u64::try_from(self.held.len()).is_ok_and(|held| held > self.most)
        {
          let Some(first) = self.held.pop_front() else {
            break;
          };
          self.list.pop(first.size);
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
        self.list = ListBytes::default();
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
    self.list.push(line.size);
    self.held.push_back(line);
  }
}

/// One line that a [`Splitter`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split<'a> {
  /// The line's first bytes, at most the splitter's cap, with no CR at its
  /// end and no LF.
  pub kept: &'a [u8],
  /// The bytes of the whole line, with no CR at its end and no LF. A line
  /// that is longer than `kept` was cut at the cap.
  pub len: u64,
  /// The bytes that the line takes in the log, its CR and its LF with it.
  pub raw: u64,
}

impl Split<'_> {
  /// True when the line has bytes after the cap, so `kept` is not all of
  /// it.
  pub fn is_cut(&self) -> bool {
    u64::try_from(self.kept.len()).is_ok_and(|kept| kept < self.len)
  }
}

/// Splits a log into lines, a chunk at a time, by the one rule of a line of
/// a log: a line ends at a LF, a last line with no LF is a line too, and a
/// CR at the end of a line is not a part of it. Each reader of a log's
/// lines takes its lines from it: the seal of a log, the host's view of a
/// log, and each lens.
#[derive(Debug, Clone)]
pub struct Splitter {
  /// The most bytes of a line that it keeps.
  cap: usize,
  /// The line that waits for its LF, cut one byte past the cap, so that a
  /// CR in that byte is still seen.
  kept: Vec<u8>,
  /// The bytes of that line so far.
  len: u64,
  /// The last byte of that line so far.
  last: Option<u8>,
}

impl Splitter {
  /// A splitter that has read nothing, and that keeps at most `cap` bytes
  /// of each line.
  pub fn new(cap: usize) -> Splitter {
    Splitter {
      cap,
      kept: Vec::new(),
      len: 0,
      last: None,
    }
  }

  /// Reads a chunk of the log, and gives `each` each line that it ends. A
  /// line that the chunk does not end waits for the next chunk, or for
  /// [`Splitter::finish`].
  pub fn feed(&mut self, chunk: &[u8], mut each: impl FnMut(Split<'_>)) {
    for piece in chunk.split_inclusive(|&byte| byte == b'\n') {
      match piece.strip_suffix(b"\n") {
        Some(end) => {
          self.hold(end);
          self.end(1, &mut each);
        }
        None => self.hold(piece),
      }
    }
  }

  /// Gives `each` the last line, when the log does not end with a LF.
  pub fn finish(&mut self, mut each: impl FnMut(Split<'_>)) {
    if self.len > 0 {
      self.end(0, &mut each);
    }
  }

  fn hold(&mut self, bytes: &[u8]) {
    self.len = self
      .len
      .saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    if let Some(&byte) = bytes.last() {
      self.last = Some(byte);
    }
    let room = self.cap.saturating_add(1).saturating_sub(self.kept.len());
    self
      .kept
      .extend_from_slice(bytes.get(..room).unwrap_or(bytes));
  }

  /// Ends the line that waits, whose LF takes `lf` bytes.
  fn end(&mut self, lf: u64, each: &mut impl FnMut(Split<'_>)) {
    let mut kept = std::mem::take(&mut self.kept);
    let raw = std::mem::take(&mut self.len);
    let cr = std::mem::take(&mut self.last) == Some(b'\r');
    // The CR is the line's last byte, so `kept` holds it only when it holds
    // the whole line.
    if cr && u64::try_from(kept.len()).is_ok_and(|held| held == raw) {
      kept.pop();
    }
    kept.truncate(self.cap);
    each(Split {
      kept: &kept,
      len: raw.saturating_sub(u64::from(cr)),
      raw: raw.saturating_add(lf),
    });
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Each line that a splitter of `cap` gives of `log`, in chunks of
  /// `size`: what it kept, as text, its length, and its bytes in the log.
  fn split(log: &str, cap: usize, size: usize) -> Vec<(String, u64, u64)> {
    let mut lines = Vec::new();
    let mut splitter = Splitter::new(cap);
    let mut each = |line: Split<'_>| {
      lines.push((
        String::from_utf8_lossy(line.kept).into_owned(),
        line.len,
        line.raw,
      ));
    };
    for chunk in log.as_bytes().chunks(size) {
      splitter.feed(chunk, &mut each);
    }
    splitter.finish(&mut each);
    lines
  }

  // AT-81f8306a.174: one rule splits a log into lines (Ib244042): a line
  // ends at a LF, a last line with no LF is a line too, and a CR at the end
  // of a line is not a part of it, also when the line is cut at the cap.
  // Each chunk size gives the same lines. A line is cut only when its bytes
  // with no CR are more than the cap.
  #[test]
  fn a_line_ends_at_a_lf_and_a_cr_at_its_end_is_not_a_part_of_it() {
    let log = "ab\r\ncd\n\r\nefgh\r\nlast\r";
    let want = vec![
      ("ab".to_owned(), 2, 4),
      ("cd".to_owned(), 2, 3),
      (String::new(), 0, 2),
      ("efg".to_owned(), 4, 6),
      ("las".to_owned(), 4, 5),
    ];
    for size in 1..=log.len() {
      assert_eq!(split(log, 3, size), want, "chunks of {size}");
    }
    assert_eq!(split("", 3, 1), Vec::new());
    assert_eq!(split("a\n", 3, 1), vec![("a".to_owned(), 1, 2)]);

    let mut splitter = Splitter::new(3);
    let mut cuts = Vec::new();
    splitter.feed(b"abc\r\nabcd\n", |line| cuts.push(line.is_cut()));
    assert_eq!(cuts, [false, true], "a CR past the cap is no cut");
  }
}
