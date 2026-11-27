//! The TAP lens: the counts of a TAP stream, and the lines that explain its
//! failures.
//!
//! TAP is the Test Anything Protocol, which bats writes. The lens reads a
//! task's output while the run goes, a chunk at a time, and keeps its counts
//! as it reads. It reads top-level TAP only: a plan, a test line, a bail
//! out, and a comment. Any other line, eg a runner's own verdict or the path
//! of a log, is not TAP, and the lens skips it. So does an indented line,
//! eg a subtest or a YAML block, which bats does not write.
//!
//! The lens counts, and decides nothing: the verdict rests on its counts.

use std::collections::BTreeSet;

use crate::model::TestCounts;
use crate::wire::Untrusted;
use crate::wire::budget::Budget;
use crate::wire::shown::{self, FitError, Shown};

/// The most bytes of one line that the lens reads. It skips the rest of a
/// longer line, because no TAP line is that long, and the line still counts.
pub const READ_LIMIT: usize = 64 * 1024;

/// Reads TAP, and keeps its counts and the lines of its failures.
#[derive(Debug, Default)]
pub struct Tap {
  planned: Option<u64>,
  ok: u64,
  not_ok: u64,
  skipped: u64,
  todo: u64,
  bailed: bool,
  /// Each test number that the lens saw.
  seen: BTreeSet<u64>,
  repeated: u64,
  /// The number of the last test line, for a test line with no number.
  last: u64,
  /// The start of a line whose newline has not come yet.
  partial: Vec<u8>,
  /// True while the lines that follow belong to a failure.
  in_failure: bool,
  /// The first lines of the failures, as many as the largest budget can show.
  kept: Vec<Untrusted>,
  kept_bytes: usize,
  /// True once a line did not fit in `kept`. No later line is kept, so that
  /// the kept lines stay the first ones.
  full: bool,
  /// Every line of the failures, kept or not.
  failure_lines: u64,
}

impl Tap {
  /// A lens that has read nothing.
  pub fn new() -> Tap {
    Tap::default()
  }

  /// Reads a chunk of a task's output. A line that the chunk does not end
  /// waits for the next chunk, or for [`Tap::finish`].
  pub fn feed(&mut self, chunk: &[u8]) {
    for piece in chunk.split_inclusive(|&b| b == b'\n') {
      match piece.strip_suffix(b"\n") {
        Some(end) => {
          self.hold(end);
          let line = std::mem::take(&mut self.partial);
          self.read_line(&line);
        }
        None => self.hold(piece),
      }
    }
  }

  /// Reads the last line, when the output does not end with a newline.
  pub fn finish(&mut self) {
    if !self.partial.is_empty() {
      let line = std::mem::take(&mut self.partial);
      self.read_line(&line);
    }
  }

  /// The counts so far.
  pub fn counts(&self) -> TestCounts {
    let missing = self.planned.map_or(0, |planned| {
      let seen = self
        .seen
        .iter()
        .filter(|&&number| (1..=planned).contains(&number))
        .count();
      planned.saturating_sub(u64::try_from(seen).unwrap_or(u64::MAX))
    });
    TestCounts {
      planned: self.planned,
      ok: self.ok,
      not_ok: self.not_ok,
      skipped: self.skipped,
      todo: self.todo,
      bailed: self.bailed,
      missing,
      repeated: self.repeated,
    }
  }

  /// The lines that explain the failures: each `not ok` line that has no
  /// skip or todo mark, with the comment lines right after it, and each bail
  /// out. They are cut to the budget, and the view says how many lines it
  /// left out.
  pub fn lines(&self, budget: Budget) -> Result<Shown<Untrusted>, FitError> {
    shown::fit_first(self.kept.clone(), self.failure_lines, budget)
  }

  /// Adds bytes to the line that waits for its newline, up to the limit.
  fn hold(&mut self, bytes: &[u8]) {
    let room = READ_LIMIT.saturating_sub(self.partial.len());
    self
      .partial
      .extend_from_slice(bytes.get(..room).unwrap_or(bytes));
  }

  fn read_line(&mut self, raw: &[u8]) {
    let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
    let text = String::from_utf8_lossy(raw);
    match Line::parse(&text) {
      Line::Plan(planned) => {
        // A second plan is not TAP, and the first one stands.
        if self.planned.is_none() {
          self.planned = Some(planned);
        }
        self.in_failure = false;
      }
      Line::Test(test) => self.test(test, raw),
      Line::BailOut => {
        self.bailed = true;
        self.in_failure = false;
        self.keep(raw);
      }
      Line::Comment => {
        if self.in_failure {
          self.keep(raw);
        }
      }
      Line::Other => self.in_failure = false,
    }
  }

  fn test(&mut self, test: TestLine, raw: &[u8]) {
    let number = test.number.unwrap_or_else(|| self.last.saturating_add(1));
    self.last = number;
    if !self.seen.insert(number) {
      self.repeated += 1;
    }
    match (test.directive, test.ok) {
      (Some(Directive::Skip), _) => self.skipped += 1,
      (Some(Directive::Todo), _) => self.todo += 1,
      (None, true) => self.ok += 1,
      (None, false) => self.not_ok += 1,
    }
    self.in_failure = !test.ok && test.directive.is_none();
    if self.in_failure {
      self.keep(raw);
    }
  }

  /// Counts a line of a failure, and keeps it while the largest budget
  /// could still show it.
  fn keep(&mut self, raw: &[u8]) {
    self.failure_lines += 1;
    if self.full {
      return;
    }
    let line = Untrusted::from_bytes(raw);
    let size = line.as_str().len();
    let limit = usize::try_from(Budget::MAX.bytes()).unwrap_or(usize::MAX);
    if self.kept_bytes.saturating_add(size) > limit {
      self.full = true;
      return;
    }
    self.kept_bytes += size;
    self.kept.push(line);
  }
}

/// What one line of output is to the lens.
#[derive(Debug, PartialEq, Eq)]
enum Line {
  /// `1..N`: the number of tests that the runner will run.
  Plan(u64),
  /// `ok` or `not ok`: one test.
  Test(TestLine),
  /// `Bail out!`: the runner stopped.
  BailOut,
  /// `#` and what follows it.
  Comment,
  /// Not TAP.
  Other,
}

/// One test line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TestLine {
  ok: bool,
  number: Option<u64>,
  directive: Option<Directive>,
}

/// The mark that takes a test out of the passes and the failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Directive {
  Skip,
  Todo,
}

impl Line {
  fn parse(text: &str) -> Line {
    if let Some(rest) = text.strip_prefix("not ok") {
      return Line::test(false, rest);
    }
    if let Some(rest) = text.strip_prefix("ok") {
      return Line::test(true, rest);
    }
    if let Some(rest) = text.strip_prefix("1..") {
      return Line::plan(rest);
    }
    if text.starts_with("Bail out!") {
      return Line::BailOut;
    }
    if text.starts_with('#') {
      return Line::Comment;
    }
    Line::Other
  }

  /// After `ok` or `not ok`: an optional number, a description, and an
  /// optional directive. `ok` must end the line or come before a space, so
  /// that eg `okay` is not a test.
  fn test(ok: bool, rest: &str) -> Line {
    if !(rest.is_empty() || rest.starts_with(' ')) {
      return Line::Other;
    }
    let rest = rest.trim_start();
    let (digits, after) = split_digits(rest);
    // A number is digits that end the line or come before a space.
    let number = if !digits.is_empty() && (after.is_empty() || after.starts_with(' ')) {
      digits.parse().ok()
    } else {
      None
    };
    let description = if number.is_some() { after } else { rest };
    Line::Test(TestLine {
      ok,
      number,
      directive: directive(description),
    })
  }

  /// After `1..`: the number of tests, then optionally a comment, eg
  /// `1..0 # skip`.
  fn plan(rest: &str) -> Line {
    let (digits, after) = split_digits(rest);
    let after = after.trim_start();
    if digits.is_empty() || !(after.is_empty() || after.starts_with('#')) {
      return Line::Other;
    }
    digits.parse().map_or(Line::Other, Line::Plan)
  }
}

/// The ASCII digits at the start of `text`, and the rest of it.
fn split_digits(text: &str) -> (&str, &str) {
  let len = text.bytes().take_while(u8::is_ascii_digit).count();
  (
    text.get(..len).unwrap_or_default(),
    text.get(len..).unwrap_or_default(),
  )
}

/// The directive of a test line: the text after its first `#` that no `\`
/// escapes, when that text starts with `skip` or `todo`, in any case.
fn directive(description: &str) -> Option<Directive> {
  let mut escaped = false;
  for (at, c) in description.char_indices() {
    match c {
      '\\' if !escaped => escaped = true,
      '#' if !escaped => {
        let word = description
          .get(at + 1..)
          .unwrap_or_default()
          .trim_start()
          .get(..4)
          .unwrap_or_default()
          .to_ascii_lowercase();
        return match word.as_str() {
          "skip" => Some(Directive::Skip),
          "todo" => Some(Directive::Todo),
          _ => None,
        };
      }
      _ => escaped = false,
    }
  }
  None
}

#[cfg(test)]
mod tests;
