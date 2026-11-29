//! The seal lens: it reads devbin's seal lines in a task's stdout, one for
//! each gate that devbin ran, as the host bank's package 5 says.
//!
//! A seal line is a line of stdout that starts with [`PREFIX`]. The token
//! after the prefix names the line's version, and the rest is one JSON
//! object: devbin's page on the seal line (devbin's `lib/pages/test.md`)
//! names its fields. The lens takes a line only when the commit at its open
//! and the commit at its close are the job's revision. It ignores a line
//! that it can read whose commit at the open is another commit or
//! `unknown`: a child gate, eg a devbin that a test runs in a fixture. Each
//! other line with the prefix is unread, with one cause ([`UnreadCause`]):
//!
//! - bound: the line with its LF is over [`LINE_MAX`] bytes, or the lens
//!   would take it past the [`GATES_MAX`] gates of a row;
//! - json: the token after the prefix is not `devbin-seal/<digits>`, or the
//!   rest is not one strict JSON object;
//! - set: a field is missing, or a value is outside its set;
//! - version: the token names another version;
//! - close: the commit at the open is the job's revision, and the commit
//!   at the close is not.
//!
//! The lens ignores a field that it does not know, because devbin can add
//! one within `devbin-seal/1`. It reads, and decides nothing: the fold makes
//! the task's reasons from what it read ([`crate::model::verdict`]). A seal
//! line is the project's own report (devbin-cc's F4): a tool that writes to
//! the same stdout can print a line with the prefix, so the host takes a
//! green line as the project's word only.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::model::TestCounts;
use crate::model::calls::Window;
use crate::model::ids::Rev;
use crate::model::lines::{Ends, Lines};
use crate::model::seal::{
  GATES_MAX, GateName, SealCounts, SealGate, SealMark, SealRead, SealRow, SealVerdict, Unread,
  UnreadCause, VERSIONS_MAX,
};
use crate::wire::Untrusted;
use crate::wire::budget::Budget;
use crate::wire::shown::{self, FitError, Shown};

/// The prefix of each seal line.
pub const PREFIX: &str = "devbin| seal: ";

/// The version of the seal line that the lens reads.
pub const VERSION: &str = "devbin-seal/1";

/// The most bytes of a seal line, with its LF: one write to a pipe, which
/// no other writer can split.
pub const LINE_MAX: usize = 512;

/// The most digits of a count or of an exit code.
pub const DIGITS_MAX: u32 = 15;

/// The seal lens over one task's stdout, fed a chunk at a time.
#[derive(Debug)]
pub struct Seal {
  /// The job's revision, as text.
  rev: String,
  /// The start of a line whose newline has not come yet, up to one byte
  /// more than [`LINE_MAX`].
  partial: Vec<u8>,
  /// The bytes of that line so far, all of them.
  partial_len: usize,
  row: SealRow,
  /// The `.errors` file that each gate of the row names, in their order.
  errors: Vec<Option<String>>,
  unread_lines: u64,
  versions: Vec<String>,
  causes: BTreeSet<UnreadCause>,
  /// The seal lines that the lens's window holds, and the count of all of
  /// them, for a view.
  shown: Ends,
}

/// What one line with the prefix is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
  /// The lens takes it, with the `.errors` file that it names.
  Taken(SealGate, BTreeSet<SealMark>, Option<String>),
  /// The lens can read it, and its commit at the open is another commit.
  Ignored,
  /// The lens cannot read it, for this cause, with its version token, if
  /// the token is of the form `devbin-seal/<digits>`.
  Unread(UnreadCause, Option<String>),
}

/// A commit as a seal line gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Commit {
  /// `unknown`.
  Unknown,
  /// A full commit id, with its mark, if any.
  Sha(String, Option<SealMark>),
}

impl Seal {
  /// A lens that has read nothing, for a job at `rev`.
  pub fn new(rev: &Rev) -> Seal {
    Seal {
      rev: rev.as_str().to_owned(),
      partial: Vec::new(),
      partial_len: 0,
      row: SealRow::default(),
      errors: Vec::new(),
      unread_lines: 0,
      versions: Vec::new(),
      causes: BTreeSet::new(),
      shown: Ends::new(
        Window::Head,
        None,
        usize::try_from(Budget::MAX.bytes()).unwrap_or(usize::MAX),
      ),
    }
  }

  /// The same lens, which keeps its seal lines for a view in `shown`.
  pub fn keeping(self, shown: Ends) -> Seal {
    Seal { shown, ..self }
  }

  /// The seal lines that the window holds.
  pub fn held(&self) -> Lines {
    self.shown.lines(0)
  }

  /// Reads a chunk of the stdout. A line that the chunk does not end waits
  /// for the next chunk, or for [`Seal::finish`].
  pub fn feed(&mut self, chunk: &[u8]) {
    for piece in chunk.split_inclusive(|&b| b == b'\n') {
      match piece.strip_suffix(b"\n") {
        Some(end) => {
          self.hold(end);
          self.end_line(1);
        }
        None => self.hold(piece),
      }
    }
  }

  /// Reads the last line, when the stdout does not end with a newline. It
  /// counts as a line with its LF.
  pub fn finish(&mut self) {
    if self.partial_len > 0 {
      self.end_line(1);
    }
  }

  /// What the lens read.
  pub fn read(&self) -> SealRead {
    let unread = (self.unread_lines > 0).then(|| Unread {
      lines: self.unread_lines,
      versions: self.versions.clone(),
      causes: self.causes.clone(),
    });
    SealRead {
      row: self.row.clone(),
      unread,
    }
  }

  /// The `.errors` file that each gate of the row names, as its line wrote
  /// it, in the gates' order: a path in the run's workspace, or `None`.
  pub fn errors(&self) -> &[Option<String>] {
    &self.errors
  }

  /// The task's tests: the sum of the counts of each gate that the lens
  /// took whose counts are whole, or `None` when no gate has them.
  pub fn counts(&self) -> Option<TestCounts> {
    self
      .row
      .gates
      .iter()
      .filter_map(SealGate::test_counts)
      .reduce(|sum, counts| sum + counts)
  }

  /// The seal lines of the stdout, as text from the run, cut to the budget.
  pub fn lines(&self, budget: Budget) -> Result<Shown<Untrusted>, FitError> {
    let held = self.held();
    shown::fit_first(held.held, held.total, budget)
  }

  /// Adds bytes to the line that waits for its newline, up to one byte past
  /// the bound, and counts each of them.
  fn hold(&mut self, bytes: &[u8]) {
    self.partial_len = self.partial_len.saturating_add(bytes.len());
    let room = (LINE_MAX + 1).saturating_sub(self.partial.len());
    self
      .partial
      .extend_from_slice(bytes.get(..room).unwrap_or(bytes));
  }

  /// Ends the line that waits, whose end takes `lf` bytes more.
  fn end_line(&mut self, lf: usize) {
    let raw = std::mem::take(&mut self.partial);
    let len = std::mem::take(&mut self.partial_len).saturating_add(lf);
    if !raw.starts_with(PREFIX.as_bytes()) {
      return;
    }
    let text = String::from_utf8_lossy(&raw);
    self.shown.push(Untrusted::from_text(&text), 0);
    match classify(&text, len, &self.rev) {
      Kind::Taken(gate, marks, errors) if self.row.gates.len() < GATES_MAX => {
        self.row.gates.push(gate);
        self.row.marks.extend(marks);
        self.errors.push(errors);
      }
      Kind::Taken(..) => self.unread(UnreadCause::Bound, Some(VERSION.to_owned())),
      Kind::Ignored => self.row.ignored = self.row.ignored.saturating_add(1),
      Kind::Unread(cause, version) => self.unread(cause, version),
    }
  }

  /// Counts one unread line, its cause, and its version token.
  fn unread(&mut self, cause: UnreadCause, version: Option<String>) {
    self.unread_lines = self.unread_lines.saturating_add(1);
    self.causes.insert(cause);
    if let Some(version) = version
      && !self.versions.contains(&version)
      && self.versions.len() < VERSIONS_MAX
    {
      self.versions.push(version);
    }
  }
}

/// What a line with the prefix is, for a job at `rev`: `len` is its length
/// with its LF. The checks go in the order of the module's list of causes,
/// and a line that the lens can read is ignored or taken by its commits.
fn classify(text: &str, len: usize, rev: &str) -> Kind {
  let rest = text.get(PREFIX.len()..).unwrap_or_default();
  let (token, json) = rest.split_once(' ').unwrap_or((rest, ""));
  let version = is_version(token).then(|| token.to_owned());
  if len > LINE_MAX {
    return Kind::Unread(UnreadCause::Bound, version);
  }
  if version.is_none() {
    return Kind::Unread(UnreadCause::Json, None);
  }
  if token != VERSION {
    return Kind::Unread(UnreadCause::Version, version);
  }
  let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(json) else {
    return Kind::Unread(UnreadCause::Json, version);
  };
  let Some((gate, open, close, errors)) = read_fields(&fields) else {
    return Kind::Unread(UnreadCause::Set, version);
  };
  match (open, close) {
    (Commit::Sha(open, _), _) if open != rev => Kind::Ignored,
    (Commit::Unknown, _) => Kind::Ignored,
    (Commit::Sha(_, open_mark), Commit::Sha(close, close_mark)) if close == rev => Kind::Taken(
      gate,
      open_mark.into_iter().chain(close_mark).collect(),
      errors,
    ),
    (Commit::Sha(..), _) => Kind::Unread(UnreadCause::Close, version),
  }
}

/// True for a version token: `devbin-seal/` and decimal digits.
fn is_version(token: &str) -> bool {
  token
    .strip_prefix("devbin-seal/")
    .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// The gate of a line, with its commits at the open and at the close and the
/// `.errors` file that it names, or `None` when a field is missing or a
/// value is outside its set.
fn read_fields(fields: &Map<String, Value>) -> Option<(SealGate, Commit, Commit, Option<String>)> {
  let verdict = match fields.get("verdict")?.as_str()? {
    "green" => SealVerdict::Green,
    "red" => SealVerdict::Red,
    "refused" => SealVerdict::Refused,
    _ => return None,
  };
  let exit = match fields.get("exit")? {
    Value::Null => None,
    value => Some(exit_code(value)?),
  };
  let gate = match fields.get("gate") {
    None | Some(Value::Null) => None,
    Some(value) => Some(GateName::parse(value.as_str()?)?),
  };
  let counts = match fields.get("counts")? {
    Value::Null => None,
    Value::Object(counts) => Some(SealCounts {
      passed: count(counts.get("passed")?)?,
      failed: count(counts.get("failed")?)?,
      skipped: count(counts.get("skipped")?)?,
    }),
    _ => return None,
  };
  let errors = match fields.get("errors") {
    None | Some(Value::Null) => None,
    Some(value) => Some(value.as_str()?.to_owned()),
  };
  let open = commit(fields.get("commit")?.as_str()?)?;
  let close = commit(fields.get("commit_at_close")?.as_str()?)?;
  let gate = SealGate {
    gate,
    verdict,
    exit,
    counts,
    errors_file: None,
  };
  Some((gate, open, close, errors))
}

/// The largest number of [`DIGITS_MAX`] digits.
const DIGITS_TOP: u64 = 10_u64.pow(DIGITS_MAX) - 1;

/// An exit code of at most [`DIGITS_MAX`] digits, or `None` for another
/// value.
fn exit_code(value: &Value) -> Option<i64> {
  let code = value.as_i64()?;
  (code.unsigned_abs() <= DIGITS_TOP).then_some(code)
}

/// A count: `Some(None)` for null, or for a number of more than
/// [`DIGITS_MAX`] digits, which is a field that devbin could not read, and
/// `Some(Some(n))` for a count. `None` for another value, eg a negative
/// number, a small fraction, or text. A whole number too large for a `u64`
/// reads as a float, so a float of more than the digits is such a count.
fn count(value: &Value) -> Option<Option<u64>> {
  match value {
    Value::Null => Some(None),
    Value::Number(number) => match number.as_u64() {
      Some(n) if n <= DIGITS_TOP => Some(Some(n)),
      Some(_) => Some(None),
      None => (number.as_f64()? > DIGITS_FLOAT).then_some(None),
    },
    _ => None,
  }
}

/// [`DIGITS_TOP`] as a float, for a count that JSON reads as one.
const DIGITS_FLOAT: f64 = 999_999_999_999_999.0;

/// A commit as a seal line gives it: `unknown`, or a full commit id with
/// ` +dirty` or ` +unreadable` after it, or none. `None` for another text.
fn commit(text: &str) -> Option<Commit> {
  if text == "unknown" {
    return Some(Commit::Unknown);
  }
  let (sha, mark) = match text.split_once(' ') {
    None => (text, None),
    Some((sha, "+dirty")) => (sha, Some(SealMark::Dirty)),
    Some((sha, "+unreadable")) => (sha, Some(SealMark::Unreadable)),
    Some(_) => return None,
  };
  let full = matches!(sha.len(), 40 | 64)
    && sha
      .bytes()
      .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
  full.then(|| Commit::Sha(sha.to_owned(), mark))
}

#[cfg(test)]
mod tests;
