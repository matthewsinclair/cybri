//! The protocol version, and the rule for when two versions can talk.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::wire::decimal::{self, DecimalError};

/// The name that starts every version string.
pub const PROTO_NAME: &str = "cybri";

/// A protocol version, written `cybri/<major>.<minor>`, eg `cybri/0.1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProtoVersion {
  /// Changes when the wire breaks.
  pub major: u32,
  /// Changes when the wire grows, with two exceptions in the spike. The
  /// error kind `host_stopping`, and a task's counts in a status answer,
  /// came in at 0.1. The spike's cybrid on kovacs is installed by hand, and
  /// a new minor would make it refuse each hello of a new client. The cost:
  /// a client from before an addition cannot read what it adds, a
  /// `host_stopping` error or a status of a task with counts, because those
  /// types take no name or field that they do not know.
  pub minor: u32,
}

/// The version this build speaks.
pub const CURRENT: ProtoVersion = ProtoVersion { major: 0, minor: 1 };

impl ProtoVersion {
  /// Whether two versions can talk. Their majors must match. While the
  /// major is 0, any minor can break the wire, so the minors must match too.
  pub fn compatible_with(self, other: ProtoVersion) -> bool {
    self.major == other.major && (self.major > 0 || self.minor == other.minor)
  }
}

impl fmt::Display for ProtoVersion {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{PROTO_NAME}/{}.{}", self.major, self.minor)
  }
}

/// Why a version string did not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VersionError {
  /// The string does not start with `cybri/`.
  #[error("{0:?} is not a {PROTO_NAME} version: it must start with \"{PROTO_NAME}/\"")]
  NotCybri(String),
  /// The part after `cybri/` is not `<major>.<minor>`, in whole numbers with
  /// no leading zero.
  #[error(
    "{0:?} is not a version: write it as {PROTO_NAME}/<major>.<minor>, with no leading zero, eg {CURRENT}"
  )]
  Malformed(String),
  /// A number in the version is larger than a version can hold.
  #[error("{0:?} has a number larger than {max}", max = u32::MAX)]
  TooLarge(String),
}

impl FromStr for ProtoVersion {
  type Err = VersionError;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    let rest = s
      .strip_prefix(PROTO_NAME)
      .and_then(|r| r.strip_prefix('/'))
      .ok_or_else(|| VersionError::NotCybri(s.to_owned()))?;
    let (major, minor) = rest
      .split_once('.')
      .ok_or_else(|| VersionError::Malformed(s.to_owned()))?;
    // Each version has one text, so each number is in its one form.
    let number = |part: &str| -> Result<u32, VersionError> {
      decimal::parse_u32(part).map_err(|error| match error {
        DecimalError::NotCanonical => VersionError::Malformed(s.to_owned()),
        DecimalError::TooLarge => VersionError::TooLarge(s.to_owned()),
      })
    };
    Ok(ProtoVersion {
      major: number(major)?,
      minor: number(minor)?,
    })
  }
}

impl Serialize for ProtoVersion {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(self)
  }
}

impl<'de> Deserialize<'de> for ProtoVersion {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let text = String::deserialize(deserializer)?;
    text.parse().map_err(serde::de::Error::custom)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn current_round_trips_through_its_string() {
    let text = CURRENT.to_string();
    assert_eq!(text.parse::<ProtoVersion>(), Ok(CURRENT));
  }

  #[test]
  fn below_one_the_minors_must_match() {
    let v01 = ProtoVersion { major: 0, minor: 1 };
    let v02 = ProtoVersion { major: 0, minor: 2 };
    assert!(v01.compatible_with(v01));
    assert!(!v01.compatible_with(v02));
    assert!(!v02.compatible_with(v01));
  }

  #[test]
  fn from_one_only_the_majors_must_match() {
    let v10 = ProtoVersion { major: 1, minor: 0 };
    let v13 = ProtoVersion { major: 1, minor: 3 };
    let v20 = ProtoVersion { major: 2, minor: 0 };
    assert!(v10.compatible_with(v13));
    assert!(v13.compatible_with(v10));
    assert!(!v10.compatible_with(v20));
  }

  #[test]
  fn malformed_strings_are_refused() {
    let bad = [
      "cybri/",
      "cybri/0",
      "cybri/0.",
      "cybri/.1",
      "cybri/a.b",
      "cybri/0.1.2",
      "cybri/+0.1",
      "cybri/0.-1",
      "cybri/00.1",
      "cybri/0.01",
      "cybri/01.1",
    ];
    for text in bad {
      assert!(
        matches!(
          text.parse::<ProtoVersion>(),
          Err(VersionError::Malformed(_))
        ),
        "{text:?} was not refused as malformed"
      );
    }
    let too_large = format!("{PROTO_NAME}/{}.1", u64::from(u32::MAX) + 1);
    assert!(
      matches!(
        too_large.parse::<ProtoVersion>(),
        Err(VersionError::TooLarge(_))
      ),
      "{too_large:?} was not refused as too large"
    );
    let largest = format!("{PROTO_NAME}/{}.0", u32::MAX);
    assert!(
      largest.parse::<ProtoVersion>().is_ok(),
      "{largest:?} was refused"
    );
    for text in ["other/0.1", " cybri/0.1", "cybri0.1"] {
      assert!(
        matches!(text.parse::<ProtoVersion>(), Err(VersionError::NotCybri(_))),
        "{text:?} was not refused as not cybri"
      );
    }
  }

  #[test]
  fn it_is_a_string_on_the_wire() {
    let json = serde_json::to_string(&CURRENT).unwrap();
    assert_eq!(json, format!("\"{CURRENT}\""));
    let back: ProtoVersion = serde_json::from_str(&json).unwrap();
    assert_eq!(back, CURRENT);
  }
}
