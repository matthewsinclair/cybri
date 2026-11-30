//! Names and ids. Each kind has one meaning, and one rule for what the host
//! accepts.
//!
//! Each kind goes on the wire as a string, and is checked when it is read.
//! Each `parse` checks a value and refuses it with an [`IdError`]. It never
//! changes a value to make it fit.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};

/// Why the host refuses a name or an id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdError {
  /// The value is empty.
  #[error("the value is empty")]
  Empty,
  /// The value is longer than its kind allows.
  #[error("the value is longer than {max} bytes")]
  TooLong {
    /// The most bytes that this kind of value can have.
    max: usize,
  },
  /// A byte is not allowed at its place in this kind of value.
  #[error("the byte at index {at} is not allowed there")]
  BadByte {
    /// The index of the first byte that is not allowed.
    at: usize,
  },
  /// A revision is not a full object id of [`Rev::SHA1_HEX`] or
  /// [`Rev::SHA256_HEX`] lowercase hex digits.
  #[error(
    "a revision must be a full object id of {sha1} or {sha256} lowercase hex digits",
    sha1 = Rev::SHA1_HEX,
    sha256 = Rev::SHA256_HEX
  )]
  NotFullRev,
  /// A verb has too many words, or a space that is not between two words.
  #[error(
    "a verb is 1 to {} words, with one space between two words",
    VerbName::MAX_WORDS
  )]
  BadVerb,
  /// A task path is not a step index, or a step index and an item index.
  #[error("a task path is a step index, or a step index and an item index joined by a dot")]
  BadTaskPath,
  /// A digest is not 64 lowercase hex digits.
  #[error("a SHA-256 digest is 64 lowercase hex digits")]
  NotSha256,
}

/// Checks a name: 1 to `max` bytes, an ASCII letter or digit first, then
/// ASCII letters, digits, `-`, `_`, or `.`.
///
/// The rule keeps out paths, spaces, and each byte that a shell gives a
/// meaning to. So a name is safe in a path, in a log line, and as an argument.
pub fn check_name(s: &str, max: usize) -> Result<(), IdError> {
  let bytes = s.as_bytes();
  let Some(first) = bytes.first() else {
    return Err(IdError::Empty);
  };
  if bytes.len() > max {
    return Err(IdError::TooLong { max });
  }
  if !first.is_ascii_alphanumeric() {
    return Err(IdError::BadByte { at: 0 });
  }
  match bytes
    .iter()
    .position(|b| !(b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.')))
  {
    Some(at) => Err(IdError::BadByte { at }),
    None => Ok(()),
  }
}

/// Makes a name type that [`check_name`] checks, and that goes on the wire as
/// a string. Its values order by their text, unless it says `order = own`:
/// then it gives its own order ([`JobId`]).
macro_rules! name_type {
  (@with [$($order:ident),*] $(#[$doc:meta])* $ty:ident, max = $max:expr) => {
    $(#[$doc])*
    #[derive(
      Debug, Clone, PartialEq, Eq, $($order,)* Hash, Serialize, Deserialize, JsonSchema,
    )]
    #[serde(try_from = "String", into = "String")]
    pub struct $ty(String);

    impl $ty {
      /// The most bytes that this kind of name can have.
      pub const MAX: usize = $max;

      /// Checks `s` with [`check_name`] and makes the value.
      pub fn parse(s: &str) -> Result<Self, IdError> {
        check_name(s, Self::MAX)?;
        Ok(Self(s.to_owned()))
      }

      /// The value as text.
      pub fn as_str(&self) -> &str {
        &self.0
      }
    }

    impl TryFrom<String> for $ty {
      type Error = IdError;

      fn try_from(s: String) -> Result<Self, Self::Error> {
        check_name(&s, Self::MAX)?;
        Ok(Self(s))
      }
    }

    impl From<$ty> for String {
      fn from(value: $ty) -> String {
        value.0
      }
    }

    impl fmt::Display for $ty {
      fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
      }
    }
  };
  ($(#[$doc:meta])* $ty:ident, max = $max:expr) => {
    name_type!(@with [PartialOrd, Ord] $(#[$doc])* $ty, max = $max);
  };
  ($(#[$doc:meta])* $ty:ident, max = $max:expr, order = own) => {
    name_type!(@with [] $(#[$doc])* $ty, max = $max);
  };
}

name_type!(
  /// A project's name, as the host's policy knows it, eg `devbin`.
  ///
  /// The host maps the name to its own store of the project's objects. A
  /// client never sends a path on the host.
  RepoName,
  max = 64
);

name_type!(
  /// An agent identity on a host. The host binds it to one key, and the
  /// host's policy gives each identity its grants.
  IdentityName,
  max = 64
);

name_type!(
  /// A lane on a host: a kind of work that the host admits only so many of
  /// at one time, eg `bats`.
  LaneName,
  max = 32
);

name_type!(
  /// The name of a secret. Only names cross the protocol. A secret's value
  /// never does: not in a request, a result, a log, an event, or an error.
  SecretName,
  max = 64
);

name_type!(
  /// A host's name, as the host gives it in its facts.
  HostName,
  max = 64
);

name_type!(
  /// The client's own id for one submit.
  ///
  /// The host keeps one job for each identity and request id. A submit that
  /// gives the same request id and the same work again gets that job. A
  /// submit that gives the same request id with other work is refused. So a
  /// client can safely send a submit again, eg after a lost connection.
  RequestId,
  max = 64
);

name_type!(
  /// The host's id for a job. It is unique on the host, and the host never
  /// gives it to another job. Ids order as the host took them, by the
  /// milliseconds of their submit and then their count, and not by their
  /// text ([`JobId::name_at`]).
  JobId,
  max = 64,
  order = own
);

impl JobId {
  /// The text between the milliseconds and the count of an id that the
  /// host takes.
  const BETWEEN: char = '-';

  /// The name of the id that the host takes at `ms` milliseconds with
  /// `count`: the one form that the order of ids reads.
  pub fn name_at(ms: u64, count: u64) -> String {
    format!("{ms}{}{count}", Self::BETWEEN)
  }

  /// The place of the id in the order in which the host took the ids: its
  /// milliseconds, then its count. An id of another form comes after them,
  /// by its text.
  fn place(&self) -> (u64, u64, &str) {
    let text = self.as_str();
    let (ms, count) = text
      .split_once(Self::BETWEEN)
      .and_then(|(ms, count)| Some((ms.parse().ok()?, count.parse().ok()?)))
      .unwrap_or((u64::MAX, u64::MAX));
    (ms, count, text)
  }
}

impl PartialOrd for JobId {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl Ord for JobId {
  fn cmp(&self, other: &Self) -> Ordering {
    self.place().cmp(&other.place())
  }
}

/// True if each byte of `s` is a lowercase hex digit.
fn is_lower_hex(s: &str) -> bool {
  s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A full git object id of a commit: [`Rev::SHA1_HEX`] lowercase hex digits
/// for SHA-1, or [`Rev::SHA256_HEX`] for SHA-256.
///
/// A short id, a branch, and a tag are refused, because each one can name a
/// different commit later. A proof of a run records the full id.
#[derive(
  Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct Rev(String);

impl Rev {
  /// The hex digits of a full SHA-1 object id.
  pub const SHA1_HEX: usize = 40;

  /// The hex digits of a full SHA-256 object id.
  pub const SHA256_HEX: usize = 64;

  /// Checks `s` and makes the revision.
  pub fn parse(s: &str) -> Result<Self, IdError> {
    Self::try_from(s.to_owned())
  }

  /// The revision as text.
  pub fn as_str(&self) -> &str {
    &self.0
  }
}

impl TryFrom<String> for Rev {
  type Error = IdError;

  fn try_from(s: String) -> Result<Self, Self::Error> {
    if matches!(s.len(), Self::SHA1_HEX | Self::SHA256_HEX) && is_lower_hex(&s) {
      Ok(Self(s))
    } else {
      Err(IdError::NotFullRev)
    }
  }
}

impl From<Rev> for String {
  fn from(rev: Rev) -> String {
    rev.0
  }
}

impl fmt::Display for Rev {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

/// A SHA-256 digest. It goes on the wire as 64 lowercase hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sha256(pub [u8; 32]);

impl TryFrom<String> for Sha256 {
  type Error = IdError;

  fn try_from(s: String) -> Result<Self, Self::Error> {
    if s.len() != 64 {
      return Err(IdError::NotSha256);
    }
    let mut bytes = [0u8; 32];
    let (pairs, _) = s.as_bytes().as_chunks::<2>();
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
      *byte = (hex_digit(*high)? << 4) | hex_digit(*low)?;
    }
    Ok(Self(bytes))
  }
}

/// The value of one lowercase hex digit.
fn hex_digit(b: u8) -> Result<u8, IdError> {
  match b {
    b'0'..=b'9' => Ok(b - b'0'),
    b'a'..=b'f' => Ok(b - b'a' + 10),
    _ => Err(IdError::NotSha256),
  }
}

impl From<Sha256> for String {
  fn from(digest: Sha256) -> String {
    digest.to_string()
  }
}

impl fmt::Display for Sha256 {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
  }
}

impl Sha256 {
  /// The SHA-256 of these bytes. This module is the one home of SHA-256:
  /// each digest that Cybri makes comes from here or from [`Sha256Hasher`].
  pub fn of(bytes: &[u8]) -> Sha256 {
    let mut hasher = Sha256Hasher::default();
    hasher.update(bytes);
    hasher.finish()
  }
}

/// A SHA-256 made from bytes that come a part at a time, eg a log read in
/// chunks. Where the parts split the bytes does not change the digest.
#[derive(Default)]
pub struct Sha256Hasher(sha2::Sha256);

impl Sha256Hasher {
  /// Takes the next bytes.
  pub fn update(&mut self, bytes: &[u8]) {
    sha2::Digest::update(&mut self.0, bytes);
  }

  /// The SHA-256 of every byte given.
  pub fn finish(self) -> Sha256 {
    Sha256(sha2::Digest::finalize(self.0).into())
  }
}

/// The words of a project verb, eg `test bats`.
///
/// A verb is defined in its project, where a person reviews it once. The host
/// runs it through the project's verb surface, eg `bin/devbin` in a devbin
/// project. A verb is never a command line, and no shell reads its words. On
/// the wire it is one string, with one space between two words.
#[derive(
  Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct VerbName(Vec<String>);

impl VerbName {
  /// The most words in a verb.
  pub const MAX_WORDS: usize = 4;
  /// The most bytes in one word.
  pub const MAX_WORD: usize = 32;
  /// The text between two words: one space.
  const BETWEEN: &str = " ";

  /// Checks `s` and makes the verb.
  ///
  /// A verb is 1 to [`Self::MAX_WORDS`] words, with one space between two
  /// words. A word starts with a lowercase ASCII letter, then has lowercase
  /// ASCII letters, digits, or `-`. So a word cannot be an option, eg `-rf`.
  pub fn parse(s: &str) -> Result<Self, IdError> {
    if s.is_empty() {
      return Err(IdError::Empty);
    }
    let words: Vec<&str> = s.split(Self::BETWEEN).collect();
    if words.len() > Self::MAX_WORDS {
      return Err(IdError::BadVerb);
    }
    let mut owned = Vec::with_capacity(words.len());
    let mut at = 0;
    for word in words {
      check_word(word, at)?;
      owned.push(word.to_owned());
      at += word.len() + Self::BETWEEN.len();
    }
    Ok(Self(owned))
  }

  /// The words, in order.
  pub fn words(&self) -> &[String] {
    &self.0
  }
}

impl TryFrom<String> for VerbName {
  type Error = IdError;

  fn try_from(s: String) -> Result<Self, Self::Error> {
    Self::parse(&s)
  }
}

impl From<VerbName> for String {
  fn from(verb: VerbName) -> String {
    verb.to_string()
  }
}

impl fmt::Display for VerbName {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0.join(Self::BETWEEN))
  }
}

/// Checks one word of a verb. `at` is the index of the word's first byte in
/// the whole verb.
fn check_word(word: &str, at: usize) -> Result<(), IdError> {
  let bytes = word.as_bytes();
  let Some(first) = bytes.first() else {
    return Err(IdError::BadVerb);
  };
  if bytes.len() > VerbName::MAX_WORD {
    return Err(IdError::TooLong {
      max: VerbName::MAX_WORD,
    });
  }
  if !first.is_ascii_lowercase() {
    return Err(IdError::BadByte { at });
  }
  match bytes
    .iter()
    .position(|b| !(b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-'))
  {
    Some(index) => Err(IdError::BadByte { at: at + index }),
    None => Ok(()),
  }
}

/// The place of a task in its job's work.
///
/// The same work always gives the same paths, so a client can name a task
/// before its job starts. Paths sort in the order of the work: by step, then
/// by item. On the wire a path is a string: `2` for a step, and `1.3` for an
/// item of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum TaskPath {
  /// The one task of a step that runs its verb once.
  Step {
    /// The index of the step in the work.
    step: u32,
  },
  /// The task for one item of a step that runs its verb once for each item.
  Item {
    /// The index of the step in the work.
    step: u32,
    /// The index of the item in the step's list.
    item: u32,
  },
}

impl TaskPath {
  /// The index of the task's step.
  pub fn step(self) -> u32 {
    match self {
      Self::Step { step } | Self::Item { step, .. } => step,
    }
  }

  /// Checks `s` and makes the path. Each index is a decimal number with no
  /// sign and no leading 0, so each path has one text form.
  pub fn parse(s: &str) -> Result<Self, IdError> {
    let mut parts = s.split('.');
    let step = parts.next().map(index).ok_or(IdError::BadTaskPath)??;
    let item = parts.next().map(index).transpose()?;
    if parts.next().is_some() {
      return Err(IdError::BadTaskPath);
    }
    Ok(match item {
      Some(item) => Self::Item { step, item },
      None => Self::Step { step },
    })
  }

  /// The key that puts paths in the order of the work. A step runs its verb
  /// once or once for each item, never both, so no two paths share a key.
  fn key(self) -> (u32, Option<u32>) {
    match self {
      Self::Step { step } => (step, None),
      Self::Item { step, item } => (step, Some(item)),
    }
  }
}

/// One index of a task path, in the one form of a whole number.
fn index(s: &str) -> Result<u32, IdError> {
  crate::wire::decimal::parse_u32(s).map_err(|_| IdError::BadTaskPath)
}

impl Ord for TaskPath {
  fn cmp(&self, other: &Self) -> Ordering {
    self.key().cmp(&other.key())
  }
}

impl PartialOrd for TaskPath {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

// On the wire a task's path is a string, as its serde says, so its schema
// is a string's.
impl JsonSchema for TaskPath {
  fn schema_name() -> Cow<'static, str> {
    Cow::Borrowed("TaskPath")
  }

  fn json_schema(generator: &mut SchemaGenerator) -> Schema {
    String::json_schema(generator)
  }
}

impl TryFrom<String> for TaskPath {
  type Error = IdError;

  fn try_from(s: String) -> Result<Self, Self::Error> {
    Self::parse(&s)
  }
}

impl From<TaskPath> for String {
  fn from(path: TaskPath) -> String {
    path.to_string()
  }
}

impl fmt::Display for TaskPath {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Step { step } => write!(f, "{step}"),
      Self::Item { step, item } => write!(f, "{step}.{item}"),
    }
  }
}

#[cfg(test)]
mod tests {
  use std::assert_matches;

  use super::*;

  #[test]
  fn a_full_rev_is_accepted() {
    let sha1 = "b75db8b480db2deab4d8ed1cb0cfbcdf156c1d77";
    let sha256 = "a".repeat(64);
    assert_eq!(Rev::parse(sha1).map(|r| r.to_string()), Ok(sha1.to_owned()));
    assert!(Rev::parse(&sha256).is_ok());
  }

  #[test]
  fn a_short_id_a_branch_and_upper_case_hex_are_refused() {
    let upper = "b75db8b480db2deab4d8ed1cb0cfbcdf156c1d77".to_uppercase();
    for s in ["b75db8b4", "main", "refs/heads/main", "", upper.as_str()] {
      assert_eq!(Rev::parse(s), Err(IdError::NotFullRev), "{s}");
    }
  }

  #[test]
  fn a_name_refuses_paths_spaces_and_shell_bytes() {
    for s in [
      "../devbin",
      "/tmp",
      "dev bin",
      "dev;bin",
      "$(id)",
      ".hidden",
      "-x",
    ] {
      assert_matches!(RepoName::parse(s), Err(IdError::BadByte { .. }), "{s}");
    }
    assert_eq!(RepoName::parse(""), Err(IdError::Empty));
    assert!(RepoName::parse("devbin").is_ok());
  }

  #[test]
  fn a_name_longer_than_its_max_is_refused() {
    let at_max = "a".repeat(RepoName::MAX);
    let over = "a".repeat(RepoName::MAX + 1);
    assert!(RepoName::parse(&at_max).is_ok());
    assert_eq!(
      RepoName::parse(&over),
      Err(IdError::TooLong { max: RepoName::MAX })
    );
  }

  #[test]
  fn a_verb_is_words_with_one_space_between_two_words() {
    let verb = VerbName::parse("test bats").unwrap();
    assert_eq!(verb.words(), ["test", "bats"]);
    assert_eq!(verb.to_string(), "test bats");
  }

  #[test]
  fn a_verb_refuses_options_and_bad_spaces() {
    assert_matches!(VerbName::parse("rm -rf"), Err(IdError::BadByte { .. }));
    assert_eq!(VerbName::parse("test  bats"), Err(IdError::BadVerb));
    assert_eq!(VerbName::parse(" test"), Err(IdError::BadVerb));
    assert_eq!(VerbName::parse("test "), Err(IdError::BadVerb));
    assert_eq!(VerbName::parse(""), Err(IdError::Empty));
    let too_many = ["a"; VerbName::MAX_WORDS + 1].join(" ");
    assert_eq!(VerbName::parse(&too_many), Err(IdError::BadVerb));
  }

  #[test]
  fn task_paths_sort_in_the_order_of_the_work() {
    let want = [
      TaskPath::Step { step: 0 },
      TaskPath::Item { step: 1, item: 0 },
      TaskPath::Item { step: 1, item: 1 },
      TaskPath::Step { step: 2 },
    ];
    let mut paths = want.to_vec();
    paths.reverse();
    paths.sort();
    assert_eq!(paths, want);
  }

  #[test]
  fn a_task_path_has_one_text_form() {
    for path in [
      TaskPath::Step { step: 0 },
      TaskPath::Step { step: 12 },
      TaskPath::Item { step: 1, item: 30 },
    ] {
      assert_eq!(TaskPath::parse(&path.to_string()), Ok(path));
    }
    for bad in ["", "1.", ".1", "01", "1.02", "1.2.3", "-1", "+1", "a"] {
      assert_eq!(TaskPath::parse(bad), Err(IdError::BadTaskPath), "{bad}");
    }
  }

  #[test]
  fn a_sha256_goes_on_the_wire_as_hex_and_comes_back() {
    let digest = Sha256(std::array::from_fn(|i| u8::try_from(i).unwrap()));
    let json = serde_json::to_string(&digest).unwrap();
    assert_eq!(serde_json::from_str::<Sha256>(&json).unwrap(), digest);
    let upper = format!("\"{}\"", digest.to_string().to_uppercase());
    assert!(serde_json::from_str::<Sha256>(&upper).is_err());
  }

  #[test]
  fn the_sha256_of_abc_is_the_standard_s_answer() {
    // FIPS 180-2, appendix B.1.
    let want = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(Sha256::of(b"abc").to_string(), want);
  }

  #[test]
  fn a_sha256_made_in_parts_is_the_sha256_of_the_whole() {
    let bytes = b"one\ntwo\n";
    let (head, tail) = bytes.split_at(bytes.len() / 2);
    let mut hasher = Sha256Hasher::default();
    hasher.update(head);
    hasher.update(tail);
    assert_eq!(hasher.finish(), Sha256::of(bytes));
  }

  #[test]
  fn a_name_from_the_wire_is_checked() {
    assert!(serde_json::from_str::<RepoName>("\"devbin\"").is_ok());
    assert!(serde_json::from_str::<RepoName>("\"../devbin\"").is_err());
    assert!(serde_json::from_str::<Rev>("\"b75db8b4\"").is_err());
    assert!(serde_json::from_str::<VerbName>("\"rm -rf\"").is_err());
  }

  // AT-81f8306a.205: job ids order as the host took them, by their
  // milliseconds and then their count, and not by their text, so the tenth
  // job of one millisecond comes after the second, and an id of more digits
  // after one of fewer. An id of another form comes after them (Id449bd5).
  #[test]
  fn job_ids_order_as_the_host_took_them() {
    let id = |ms, count| JobId::parse(&JobId::name_at(ms, count)).unwrap();
    let other = JobId::parse("another").unwrap();
    let mut ids = vec![other.clone(), id(5, 10), id(1000, 1), id(5, 2), id(999, 1)];
    ids.sort();
    assert_eq!(ids, [id(5, 2), id(5, 10), id(999, 1), id(1000, 1), other]);
  }
}
