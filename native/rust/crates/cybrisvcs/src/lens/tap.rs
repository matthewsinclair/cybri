//! The TAP lens: the counts of a task's TAP, and the lines that explain its
//! failures.
//!
//! TAP is the Test Anything Protocol, which bats writes. The lens reads a
//! task's output while the run goes, a chunk at a time, and keeps its counts
//! as it reads. It reads top-level TAP only: a plan, a test line, a bail
//! out, and a comment. Any other line, eg a runner's own verdict or the path
//! of a log, is not TAP, and the lens skips it. So does an indented line,
//! eg a subtest or a YAML block, which bats does not write.
//!
//! An output can hold one TAP stream after another, eg from a runner that
//! runs its tests in two lanes, each with a plan of its own. A plan that
//! comes after the tests of a stream that has its plan begins the next
//! stream, with its own plan and its own test numbers, and the counts are
//! the sums of the streams. A plan can also come after the tests of a
//! stream that has none, and then it is that stream's plan. A second plan
//! before any test of its stream is not TAP, and the first one stands.
//!
//! The lens counts, and decides nothing: the verdict rests on its counts.

use std::collections::BTreeSet;

use crate::model::TestCounts;
use crate::model::calls::Window;
use crate::model::lines::{Ends, Lines};
use crate::wire::Untrusted;
use crate::wire::budget::Budget;
use crate::wire::shown::{self, FitError, Shown};

/// The most bytes of one line that the lens reads. It skips the rest of a
/// longer line, because no TAP line is that long, and the line still counts.
pub const READ_LIMIT: usize = 64 * 1024;

/// Reads TAP, and keeps its counts and the lines of its failures.
#[derive(Debug)]
pub struct Tap {
  /// The stream that the lens reads now.
  stream: Stream,
  /// The sum of the plans of the streams before it.
  earlier_planned: u64,
  /// The numbers of the plans of the streams before it that those streams
  /// did not show.
  earlier_missing: u64,
  ok: u64,
  not_ok: u64,
  skipped: u64,
  todo: u64,
  bailed: bool,
  /// The test numbers that a stream showed more than once.
  repeated: u64,
  /// The start of a line whose newline has not come yet.
  partial: Vec<u8>,
  /// True while the lines that follow belong to a failure.
  in_failure: bool,
  /// The lines of the failures that the lens's window holds, and the count of
  /// all of them.
  kept: Ends,
}

impl Default for Tap {
  fn default() -> Tap {
    Tap::new()
  }
}

impl Tap {
  /// A lens that has read nothing, and that keeps the first lines of the
  /// failures, as many as the largest budget can show.
  pub fn new() -> Tap {
    let most = usize::try_from(Budget::MAX.bytes()).unwrap_or(usize::MAX);
    Tap::keeping(Ends::new(Window::Head, None, most))
  }

  /// A lens that has read nothing, and that keeps the failures' lines in
  /// `kept`.
  pub fn keeping(kept: Ends) -> Tap {
    Tap {
      stream: Stream::default(),
      earlier_planned: 0,
      earlier_missing: 0,
      ok: 0,
      not_ok: 0,
      skipped: 0,
      todo: 0,
      bailed: false,
      repeated: 0,
      partial: Vec::new(),
      in_failure: false,
      kept,
    }
  }

  /// The lines of the failures that the window holds.
  pub fn held(&self) -> Lines {
    self.kept.lines(0)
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

  /// The counts so far: the sums of the streams. Each stream after the
  /// first begins with its plan, so the counts have a plan when the stream
  /// that the lens reads now has one.
  pub fn counts(&self) -> TestCounts {
    TestCounts {
      planned: self
        .stream
        .planned
        .map(|planned| self.earlier_planned.saturating_add(planned)),
      ok: self.ok,
      not_ok: self.not_ok,
      skipped: self.skipped,
      todo: self.todo,
      bailed: self.bailed,
      missing: self.earlier_missing.saturating_add(self.stream.missing()),
      repeated: self.repeated,
    }
  }

  /// The lines that explain the failures: each `not ok` line that has no
  /// skip or todo mark, with the comment lines right after it, and each bail
  /// out. They are cut to the budget, and the view says how many lines it
  /// left out.
  pub fn lines(&self, budget: Budget) -> Result<Shown<Untrusted>, FitError> {
    let held = self.held();
    shown::fit_first(held.held, held.total, budget)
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
        self.plan(planned);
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

  /// A plan line. A plan that comes after the tests of a stream that has
  /// its plan begins the next stream. A stream with no plan takes this one,
  /// before its tests or after them. A second plan before any test of its
  /// stream is not TAP, and the first one stands.
  fn plan(&mut self, planned: u64) {
    match self.stream.planned {
      None => self.stream.planned = Some(planned),
      Some(before) if !self.stream.seen.is_empty() => {
        self.earlier_planned = self.earlier_planned.saturating_add(before);
        self.earlier_missing = self.earlier_missing.saturating_add(self.stream.missing());
        self.stream = Stream::with_plan(planned);
      }
      Some(_) => {}
    }
  }

  fn test(&mut self, test: TestLine, raw: &[u8]) {
    let number = test
      .number
      .unwrap_or_else(|| self.stream.last.saturating_add(1));
    self.stream.last = number;
    if !self.stream.seen.insert(number) {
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

  /// Gives the window a line of a failure.
  fn keep(&mut self, raw: &[u8]) {
    self.kept.push(Untrusted::from_bytes(raw), 0);
  }
}

/// One TAP stream of an output: its plan, and the test numbers that it
/// showed.
#[derive(Debug, Default)]
struct Stream {
  planned: Option<u64>,
  /// Each test number that the stream showed.
  seen: BTreeSet<u64>,
  /// The number of the stream's last test line, for a test line with no
  /// number.
  last: u64,
}

impl Stream {
  /// A stream that begins with its plan.
  fn with_plan(planned: u64) -> Stream {
    Stream {
      planned: Some(planned),
      ..Stream::default()
    }
  }

  /// The numbers from 1 to the plan that the stream did not show.
  fn missing(&self) -> u64 {
    self.planned.map_or(0, |planned| {
      let seen = self
        .seen
        .iter()
        .filter(|&&number| (1..=planned).contains(&number))
        .count();
      planned.saturating_sub(u64::try_from(seen).unwrap_or(u64::MAX))
    })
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

/// The directive of a test line: at the first `#` that no `\` escapes and
/// that `skip` or `todo` follows, in any case, after optional blanks, with
/// no word character after it (TAP's own rule, and devbin's for a bats
/// skip). The search goes on past a `#` that starts no directive, because
/// bats prints a test's name as it is: a skipped test whose name holds a
/// `#` still reads as a skip, and a name that holds `#skipped` reads as no
/// directive (issue Id401266).
fn directive(description: &str) -> Option<Directive> {
  let mut escaped = false;
  for (at, c) in description.char_indices() {
    match c {
      '\\' if !escaped => escaped = true,
      '#' if !escaped => {
        if let Some(found) = directive_after(description.get(at + 1..).unwrap_or_default()) {
          return Some(found);
        }
      }
      _ => escaped = false,
    }
  }
  None
}

/// The directive that `after`, the text after a `#`, starts with: optional
/// blanks, then `skip` or `todo` in any case, then the end or a character
/// that is not a word character.
fn directive_after(after: &str) -> Option<Directive> {
  let word = after.trim_start();
  let found = match word.get(..4)?.to_ascii_lowercase().as_str() {
    "skip" => Directive::Skip,
    "todo" => Directive::Todo,
    _ => return None,
  };
  let next = word.get(4..)?.chars().next();
  next
    .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
    .then_some(found)
}

#[cfg(test)]
mod tests;
