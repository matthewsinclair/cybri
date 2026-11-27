//! The names of the lenses a host can put on a task's output.
//!
//! A lens makes a view of a log and never changes it. A test lens also counts
//! the tests, and its counts are a part of the verdict.

use crate::wire::wire_names::wire_names;

wire_names! {
  /// A lens that a host can put on a task's output.
  pub enum LensName {
    /// TAP, the Test Anything Protocol, which bats writes.
    Tap => "tap",
    /// The output of `cargo test`.
    CargoTest => "cargo-test",
  }
}

impl LensName {
  /// True if the lens counts tests, so that its counts are a part of the
  /// verdict.
  pub const fn is_test(self) -> bool {
    match self {
      LensName::Tap | LensName::CargoTest => true,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_are_lower_case_words_joined_by_hyphens() {
    for lens in LensName::ALL {
      let name = lens.as_str();
      let kebab = name
        .split('-')
        .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()));
      assert!(kebab, "{name} is not lower case words joined by hyphens");
    }
  }
}
