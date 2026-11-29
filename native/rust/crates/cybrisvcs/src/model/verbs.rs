//! A project verb's entry in the host's policy: its effect class, its lens,
//! its secrets, and the shape of its arguments.
//!
//! The host's policy holds one entry for each verb of a project
//! (`host::policy`), and the answer of `config` shows each entry to the
//! caller. The meaning is cc's, and the shape is ic's.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::model::grant::EffectClass;
use crate::model::ids::SecretName;
use crate::model::lens::LensName;
use crate::wire::unique;
use crate::wire::untrusted::holds_hidden;

/// One verb's entry in the host's policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerbSpec {
  /// The verb's effect class. A publish verb, and each verb above the
  /// caller's ceiling, waits for the human's approval.
  pub class: EffectClass,
  /// The lens that the policy gives the verb, or null for none. At a
  /// revision whose manifest the policy accepts, the host gives the seal
  /// lens in its place.
  #[serde(deserialize_with = "unique::nullable")]
  pub lens: Option<LensName>,
  /// The secrets that each task of the verb gets, by their names.
  #[serde(deserialize_with = "unique::set")]
  pub secrets: BTreeSet<SecretName>,
  /// The shape of the verb's arguments.
  pub args: ArgsShape,
}

/// The shape of a verb's arguments: the options that it takes, and its
/// other arguments. No value starts with `-`, so the verb never reads a
/// value as an option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArgsShape {
  /// Each option that the verb takes, by its name.
  #[serde(deserialize_with = "unique::map")]
  pub options: BTreeMap<OptionName, OptionShape>,
  /// The arguments that are not options, or null when the verb takes none.
  #[serde(deserialize_with = "unique::nullable")]
  pub values: Option<ValuesShape>,
}

/// One option of a verb.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionShape {
  /// The type of the option's value, which is the next argument, or null
  /// when the option takes no value.
  #[serde(deserialize_with = "unique::nullable")]
  pub value: Option<ArgType>,
}

/// The arguments of a verb that are not options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValuesShape {
  /// The type of each one. On the wire it is `type`.
  #[serde(rename = "type")]
  pub kind: ArgType,
  /// The least count of them.
  pub min: u32,
  /// The most count of them.
  pub max: u32,
}

/// The type of one argument. On the wire it is an object with one key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgType {
  /// One of these values.
  Choice(#[serde(deserialize_with = "unique::set")] BTreeSet<String>),
  /// Text of 1 to this many bytes.
  Text(u32),
  /// A whole number from the first number to the second, with both in the
  /// range. It is decimal digits, with no sign and no leading zero.
  Count(u64, u64),
  /// A path of a file in the workspace: relative and not empty, with no `.`
  /// part, no `..` part, and no empty part. On the wire its value is null.
  File(()),
}

/// The most bytes in one value of a choice.
pub const CHOICE_MAX: usize = 256;

/// The name of an option of a verb, eg `--jobs` or `-v`: one or two `-`,
/// then an ASCII letter or digit, then ASCII letters, digits, or `-`. It has
/// at most [`OptionName::MAX`] bytes. So `--`, `--x=1`, and `---x` are not
/// names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct OptionName(String);

impl OptionName {
  /// The most bytes in an option's name.
  pub const MAX: usize = 64;

  /// Checks `s` and makes the name.
  pub fn parse(s: &str) -> Result<Self, ShapeError> {
    let bad = || ShapeError::OptionName {
      name: s.to_owned(),
      max: Self::MAX,
    };
    if s.len() > Self::MAX {
      return Err(bad());
    }
    let rest = s
      .strip_prefix("--")
      .or_else(|| s.strip_prefix('-'))
      .ok_or_else(bad)?;
    let mut bytes = rest.bytes();
    let first_ok = bytes.next().is_some_and(|b| b.is_ascii_alphanumeric());
    if first_ok && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-') {
      Ok(Self(s.to_owned()))
    } else {
      Err(bad())
    }
  }

  /// The name as text.
  pub fn as_str(&self) -> &str {
    &self.0
  }
}

impl TryFrom<String> for OptionName {
  type Error = ShapeError;

  fn try_from(s: String) -> Result<Self, Self::Error> {
    Self::parse(&s)
  }
}

impl From<OptionName> for String {
  fn from(name: OptionName) -> String {
    name.0
  }
}

impl fmt::Display for OptionName {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

/// A shape of a verb's arguments that no argument could fit.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShapeError {
  /// A name of an option breaks the rule of [`OptionName`].
  #[error(
    "an option's name is one or two -, then an ASCII letter or digit, then ASCII letters, digits, or -, in at most {max} bytes: {name:?} is not"
  )]
  OptionName {
    /// The name.
    name: String,
    /// The most bytes in a name.
    max: usize,
  },
  /// A choice holds no value.
  #[error("a choice holds no value")]
  ChoiceEmpty,
  /// A value of a choice is not one that an argument can hold.
  #[error(
    "the choice's value {value:?} is not 1 to {CHOICE_MAX} bytes with no hidden character and no - first"
  )]
  ChoiceValue {
    /// The value.
    value: String,
  },
  /// A text type allows no byte.
  #[error("a text type of 0 bytes allows no argument")]
  TextZero,
  /// A count's first number is above its second.
  #[error("a count's range {lo} to {hi} has its first number above its second")]
  CountRange {
    /// The first number.
    lo: u64,
    /// The second number.
    hi: u64,
  },
  /// The values' least count is above their most, or their most is 0.
  #[error(
    "the values' counts {min} to {max} are not a range with a most of 1 or more: a verb with no values takes null"
  )]
  ValuesRange {
    /// The least count.
    min: u32,
    /// The most count.
    max: u32,
  },
}

impl ArgsShape {
  /// Checks that each type of the shape allows at least one argument.
  pub fn check(&self) -> Result<(), ShapeError> {
    for option in self.options.values() {
      if let Some(kind) = &option.value {
        kind.check()?;
      }
    }
    if let Some(values) = &self.values {
      if values.max == 0 || values.min > values.max {
        return Err(ShapeError::ValuesRange {
          min: values.min,
          max: values.max,
        });
      }
      values.kind.check()?;
    }
    Ok(())
  }
}

impl ArgType {
  /// Checks that the type allows at least one argument.
  pub fn check(&self) -> Result<(), ShapeError> {
    match self {
      Self::Choice(values) => {
        if values.is_empty() {
          return Err(ShapeError::ChoiceEmpty);
        }
        match values.iter().find(|value| !is_value(value, CHOICE_MAX)) {
          Some(value) => Err(ShapeError::ChoiceValue {
            value: value.clone(),
          }),
          None => Ok(()),
        }
      }
      Self::Text(0) => Err(ShapeError::TextZero),
      Self::Count(lo, hi) if lo > hi => Err(ShapeError::CountRange { lo: *lo, hi: *hi }),
      Self::Text(_) | Self::Count(..) | Self::File(()) => Ok(()),
    }
  }
}

/// True for text that a value of an argument can be: 1 to `max` bytes, with
/// no control or hidden character (the rule of `wire::untrusted`), and with
/// no `-` first, so that a verb never reads it as an option.
pub fn is_value(text: &str, max: usize) -> bool {
  !text.is_empty() && text.len() <= max && !text.starts_with('-') && !holds_hidden(text)
}

/// The most bytes in a file's path as an argument: macOS's `PATH_MAX`, the
/// smaller one of the two systems that cybrid runs on.
pub const FILE_MAX: usize = 1024;

/// Why an argument does not fit its verb's shape. On the wire it is the
/// `why` of `args_refused`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgsWhy {
  /// An argument that starts with `-` is not exactly an option of the verb,
  /// eg `--x=1` or `--`.
  OptionUnknown,
  /// An option that takes a value is the last argument.
  ValueMissing,
  /// The value after an option starts with `-`.
  Dash,
  /// A value does not fit its type.
  ValueType,
  /// The verb takes no more values: it takes none, or it has its most.
  TooManyValues,
  /// The verb takes more values than came.
  TooFewValues,
}

/// The first argument that does not fit its verb's shape, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArgsMisfit {
  /// The argument's index in the task's arguments. For `value_missing` it is
  /// the option's own index, and for `too_few_values` it is the count of
  /// the arguments.
  pub at: usize,
  /// Why it does not fit.
  pub why: ArgsWhy,
}

impl ArgsShape {
  /// Checks a task's arguments against the shape, from left to right, and
  /// stops at the first that does not fit. An argument that starts with `-`
  /// is exactly one of the options, and an option can come more than once.
  /// The argument after an option that takes a value is its value, which
  /// does not start with `-` and fits the option's type. Each other
  /// argument is a value of the verb, up to the values' most, and fits
  /// their type. After the walk, the values are at least their least count.
  pub fn admit(&self, args: &[String]) -> Result<(), ArgsMisfit> {
    let misfit = |at, why| Err(ArgsMisfit { at, why });
    let mut values: u32 = 0;
    let mut at = 0;
    while let Some(arg) = args.get(at) {
      if arg.starts_with('-') {
        let option = OptionName::parse(arg)
          .ok()
          .and_then(|name| self.options.get(&name));
        let Some(option) = option else {
          return misfit(at, ArgsWhy::OptionUnknown);
        };
        let Some(kind) = &option.value else {
          at += 1;
          continue;
        };
        let Some(value) = args.get(at + 1) else {
          return misfit(at, ArgsWhy::ValueMissing);
        };
        if value.starts_with('-') {
          return misfit(at + 1, ArgsWhy::Dash);
        }
        if !kind.fits(value) {
          return misfit(at + 1, ArgsWhy::ValueType);
        }
        at += 2;
        continue;
      }
      let Some(shape) = self.values.as_ref().filter(|shape| values < shape.max) else {
        return misfit(at, ArgsWhy::TooManyValues);
      };
      if !shape.kind.fits(arg) {
        return misfit(at, ArgsWhy::ValueType);
      }
      values += 1;
      at += 1;
    }
    let least = self.values.as_ref().map_or(0, |shape| shape.min);
    if values < least {
      return misfit(args.len(), ArgsWhy::TooFewValues);
    }
    Ok(())
  }
}

impl ArgType {
  /// True when `arg` fits the type: one of a choice's values; text of 1 to
  /// its most bytes; a count in its range, in decimal digits with no sign
  /// and no leading zero; or a file's path in the workspace. Each fits
  /// [`is_value`] too.
  pub fn fits(&self, arg: &str) -> bool {
    match self {
      Self::Choice(values) => values.contains(arg),
      Self::Text(max) => is_value(arg, usize::try_from(*max).unwrap_or(usize::MAX)),
      Self::Count(lo, hi) => count_of(arg).is_some_and(|count| (*lo..=*hi).contains(&count)),
      Self::File(()) => is_file(arg),
    }
  }
}

/// The count that `arg` writes: decimal digits, with no sign and no
/// leading zero but for `0` itself, that fit in a `u64`.
fn count_of(arg: &str) -> Option<u64> {
  let digits = !arg.is_empty() && arg.bytes().all(|byte| byte.is_ascii_digit());
  let leading_zero = arg.len() > 1 && arg.starts_with('0');
  (digits && !leading_zero)
    .then(|| arg.parse().ok())
    .flatten()
}

/// True for a file's path in the workspace: a value of at most
/// [`FILE_MAX`] bytes, relative, with no `.` part, no `..` part, and no
/// empty part.
fn is_file(arg: &str) -> bool {
  is_value(arg, FILE_MAX)
    && !arg.starts_with('/')
    && arg
      .split('/')
      .all(|part| !part.is_empty() && part != "." && part != "..")
}

#[cfg(test)]
mod tests;
