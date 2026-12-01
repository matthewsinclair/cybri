//! What the seal lens reads of a task's stdout: devbin's seal lines, one for
//! each gate that devbin ran. A seal line is the lens's
//! [`PREFIX`](crate::lens::seal::PREFIX), a version token, and a JSON
//! object, and the lens reads the version
//! [`VERSION`](crate::lens::seal::VERSION).
//!
//! The reader is `lens::seal`. This module holds what it read: the comlog
//! keeps it with the task's end, the fold makes the task's reasons from it
//! ([`crate::model::verdict`]), and the task's row in a status shows its
//! gates. The meaning is cc's, and the shape is ic's.

use std::collections::BTreeSet;
use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::TestCounts;

/// What the seal lens read of a task's stdout: the row that the task's
/// status shows, and the lines that it could not read.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealRead {
  /// The gates that the host took, the lines that it ignored, and the marks.
  pub row: SealRow,
  /// The lines with the prefix of a seal line that the host could not
  /// read, or `None` when it read each one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unread: Option<Unread>,
}

/// The most gates that a row lists. devbin prints one line for each gate
/// that it runs at the top, and its largest verb runs about 14 of them.
/// Any tool that writes to the task's stdout can print a seal line with the
/// job's commit, so each line that the host would take past this count is
/// unread, by the cause bound, and a flood of lines never passes.
pub const GATES_MAX: usize = 32;

/// A task's seal lines, as its row in a status shows them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SealRow {
  /// Each gate whose line the host took, in the order of the lines, at
  /// most [`GATES_MAX`].
  pub gates: Vec<SealGate>,
  /// How many lines the host could read and did not take, because their
  /// commit at the open is another commit or `unknown`: a child gate, eg a
  /// devbin that a test runs in a fixture.
  pub ignored: u64,
  /// The marks of the commits of the lines that the host took, each at
  /// most once, in the order of [`SealMark`]. A mark is a fact of the row,
  /// and it changes no verdict.
  pub marks: BTreeSet<SealMark>,
}

/// One gate, by the seal line that the host took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SealGate {
  /// The gate's suffix, eg `SHELL`, or null when the line has none.
  pub gate: Option<GateName>,
  /// The gate's verdict.
  pub verdict: SealVerdict,
  /// The tool's own exit code, or null when a signal ended the run.
  pub exit: Option<i64>,
  /// The gate's counts, or null when its grammar has none or its tool
  /// printed no summary.
  pub counts: Option<SealCounts>,
  /// What became of the `.errors` file that the line names, or `None` when
  /// it names none, as a run with `--no-out` does. The field is left out
  /// then.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub errors_file: Option<ErrorsFile>,
}

/// What became of the `.errors` file that a seal line names. The host keeps
/// a copy of the file that it opens, because the workspace goes at the
/// job's end. No word here changes a verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorsFile {
  /// The host keeps a copy of it in the task's directory.
  Kept,
  /// The line names no plain relative path in the workspace.
  Outside,
  /// A part of the path is a symbolic link.
  Link,
  /// The path names no regular file, eg a directory or a pipe.
  NotFile,
  /// The file is over [`ERRORS_MAX`] bytes.
  TooLarge,
  /// The workspace holds nothing at the path.
  Missing,
  /// The host could not read the file, or could not write its copy.
  Unread,
}

/// The most bytes of a `.errors` file that the host keeps.
pub const ERRORS_MAX: u64 = 1024 * 1024;

impl SealGate {
  /// The gate's counts as a test lens's counts, when each of its fields is
  /// set: passed tests are ok, failed are not ok, skipped are skipped, and
  /// the plan is the tests that they saw ([`TestCounts::seen`]). So the
  /// fold's one rule of counts reads them.
  pub fn test_counts(&self) -> Option<TestCounts> {
    let counts = self.counts.as_ref()?;
    let mut tests = TestCounts {
      ok: counts.passed?,
      not_ok: counts.failed?,
      skipped: counts.skipped?,
      ..TestCounts::default()
    };
    tests.planned = Some(tests.seen());
    Some(tests)
  }
}

impl SealRow {
  /// The task's tests: the sum of the counts of each gate whose counts are
  /// whole ([`SealGate::test_counts`]), or `None` when no gate has them. It
  /// is the one sum: the seal lens gives it, cymgr records it with the
  /// task's end, and the fold's tests make a sealed task's counts with it.
  pub fn test_counts(&self) -> Option<TestCounts> {
    self
      .gates
      .iter()
      .filter_map(SealGate::test_counts)
      .reduce(|sum, counts| sum + counts)
  }
}

/// A gate's counts on its seal line: each one, or null when devbin could
/// not read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SealCounts {
  /// Tests that passed.
  pub passed: Option<u64>,
  /// Tests that failed.
  pub failed: Option<u64>,
  /// Tests that were skipped.
  pub skipped: Option<u64>,
}

impl SealCounts {
  /// The fields that are null, in the order of [`SealField`].
  pub fn null_fields(&self) -> BTreeSet<SealField> {
    [
      (self.passed, SealField::Passed),
      (self.failed, SealField::Failed),
      (self.skipped, SealField::Skipped),
    ]
    .into_iter()
    .filter(|(value, _)| value.is_none())
    .map(|(_, field)| field)
    .collect()
  }
}

/// A field of a gate's counts.
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SealField {
  /// `passed`.
  Passed,
  /// `failed`.
  Failed,
  /// `skipped`.
  Skipped,
}

/// A gate's verdict on its seal line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SealVerdict {
  /// The gate passed, after devbin's promotion of an empty run.
  Green,
  /// The gate failed.
  Red,
  /// devbin could not write the gate's seal green, so it refused a verdict.
  Refused,
}

/// A mark of a commit on a seal line.
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SealMark {
  /// ` +dirty`: the tree had changes that were not committed.
  Dirty,
  /// ` +unreadable`: devbin could not read the tree's state.
  Unreadable,
}

/// The lines with the prefix of a seal line that the host could not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unread {
  /// How many lines, at least 1.
  pub lines: u64,
  /// The version tokens, the stem of the lens's
  /// [`VERSION`](crate::lens::seal::VERSION) and digits, that those lines
  /// gave, in the order first seen, at most [`VERSIONS_MAX`]. No other text
  /// of an unread line reaches the answer.
  pub versions: Vec<String>,
  /// Why the host could not read them, in the order of [`UnreadCause`].
  pub causes: BTreeSet<UnreadCause>,
}

/// The most version tokens that [`Unread`] keeps.
pub const VERSIONS_MAX: usize = 4;

/// Why the host could not read a line with the prefix of a seal line.
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum UnreadCause {
  /// The line, with its LF, is over the lens's
  /// [`LINE_MAX`](crate::lens::seal::LINE_MAX) bytes, or the host would
  /// take it past the [`GATES_MAX`] gates of a row. A CR before the LF is
  /// not a part of the line ([`crate::model::lines::Splitter`]).
  Bound,
  /// The token after the prefix is not a version token, the stem of the
  /// lens's [`VERSION`](crate::lens::seal::VERSION) and digits, or the rest
  /// is not one strict JSON object.
  Json,
  /// A field is missing, or a value is outside its set.
  Set,
  /// The line names a version other than the lens's
  /// [`VERSION`](crate::lens::seal::VERSION).
  Version,
  /// The line's commit at the open is the job's revision, and its commit at
  /// the close is not.
  Close,
}

/// The name of a gate: devbin's suffix of the gate's files, eg `RUST` or
/// `SHELL`. It is 1 to [`GateName::MAX`] bytes of ASCII capitals, digits,
/// `_`, or `-`, so no other text of a task's output reaches the wire.
#[derive(
  Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct GateName(String);

impl GateName {
  /// The most bytes of a gate's name.
  pub const MAX: usize = 32;

  /// The name, if `text` is one.
  pub fn parse(text: &str) -> Option<GateName> {
    let fits = !text.is_empty()
      && text.len() <= Self::MAX
      && text.bytes().all(|byte| {
        byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
      });
    fits.then(|| GateName(text.to_owned()))
  }

  /// The name as text.
  pub fn as_str(&self) -> &str {
    &self.0
  }
}

impl TryFrom<String> for GateName {
  type Error = String;

  fn try_from(text: String) -> Result<Self, Self::Error> {
    GateName::parse(&text).ok_or_else(|| format!("{text:?} is not the name of a gate"))
  }
}

impl From<GateName> for String {
  fn from(name: GateName) -> String {
    name.0
  }
}

impl fmt::Display for GateName {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}
