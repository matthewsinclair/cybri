//! The counts a test lens takes from a task's output.
//!
//! The lens counts, and decides nothing. The verdict rests on these counts.
//! ic defines their shape, and cc signs them, because the verdict reads them.

use std::ops::Add;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The counts of a test lens for one task.
///
/// Each count comes from the runner's own output, read while the run goes.
/// No count comes from the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestCounts {
  /// The number of tests that the runner said it would run, eg from TAP's
  /// `1..N` line. An output with one TAP stream after another gives the sum
  /// of the plan of each stream. Each stream after the first begins with
  /// its plan, and a first stream with none takes the plan that comes after
  /// its tests. So it is `None` only if the output holds no plan at all. It
  /// is on the wire as null then, because no plan is a finding. A plan of 0
  /// is not a pass.
  pub planned: Option<u64>,
  /// Tests that passed, with no skip or todo mark.
  pub ok: u64,
  /// Tests that failed, with no skip or todo mark.
  pub not_ok: u64,
  /// Tests marked skip, whether they passed or not. A skip is never a pass.
  pub skipped: u64,
  /// Tests marked todo, whether they passed or not.
  pub todo: u64,
  /// True if the runner bailed out.
  pub bailed: bool,
  /// Test numbers from 1 to the plan that the lens did not see, in each
  /// stream, from 1 to that stream's plan.
  pub missing: u64,
  /// Test numbers that the lens saw more than once, in each stream.
  pub repeated: u64,
}

impl TestCounts {
  /// Every test that the lens saw.
  pub fn seen(&self) -> u64 {
    self
      .ok
      .saturating_add(self.not_ok)
      .saturating_add(self.skipped)
      .saturating_add(self.todo)
  }
}

impl Add for TestCounts {
  type Output = TestCounts;

  /// The counts of two tasks together. The sum has a plan only when both
  /// have one.
  fn add(self, other: TestCounts) -> TestCounts {
    TestCounts {
      planned: self
        .planned
        .zip(other.planned)
        .map(|(a, b)| a.saturating_add(b)),
      ok: self.ok.saturating_add(other.ok),
      not_ok: self.not_ok.saturating_add(other.not_ok),
      skipped: self.skipped.saturating_add(other.skipped),
      todo: self.todo.saturating_add(other.todo),
      bailed: self.bailed || other.bailed,
      missing: self.missing.saturating_add(other.missing),
      repeated: self.repeated.saturating_add(other.repeated),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::wire::Message;
  use crate::wire::envelope::{Id, Response};
  use crate::wire::line::{decode_line, encode_line};

  #[test]
  fn the_counts_make_the_result_counts_fixture_and_read_it_back() {
    let fixture = include_bytes!("../../fixtures/result.counts.jsonl");
    let counts = TestCounts {
      planned: Some(44),
      ok: 43,
      skipped: 1,
      ..TestCounts::default()
    };
    let response = Response::ok(Id::Num(7), &counts).unwrap();
    let line = encode_line(&Message::Response(response)).unwrap();
    assert_eq!(
      String::from_utf8(line).unwrap(),
      std::str::from_utf8(fixture).unwrap()
    );
    match decode_line(fixture).unwrap() {
      Message::Response(response) => {
        assert_eq!(response.into_result::<TestCounts>().unwrap(), counts)
      }
      other => panic!("result.counts decoded as {other:?}"),
    }
  }

  #[test]
  fn no_plan_is_on_the_wire_as_null() {
    let json = serde_json::to_value(TestCounts::default()).unwrap();
    assert_eq!(json.get("planned"), Some(&serde_json::Value::Null));
  }

  #[test]
  fn seen_adds_up_every_kind_of_test_line() {
    let counts = TestCounts {
      ok: 5,
      not_ok: 2,
      skipped: 1,
      todo: 3,
      ..TestCounts::default()
    };
    assert_eq!(
      counts.seen(),
      counts.ok + counts.not_ok + counts.skipped + counts.todo
    );
  }

  #[test]
  fn a_sum_has_a_plan_only_when_both_have_one() {
    let planned = TestCounts {
      planned: Some(3),
      ok: 3,
      ..TestCounts::default()
    };
    let unplanned = TestCounts {
      ok: 2,
      bailed: true,
      ..TestCounts::default()
    };
    assert_eq!((planned + planned).planned, planned.planned.map(|p| p + p));
    let mixed = planned + unplanned;
    assert_eq!(mixed.planned, None);
    assert_eq!(mixed.ok, planned.ok + unplanned.ok);
    assert!(mixed.bailed);
  }

  #[test]
  fn counts_with_a_field_they_do_not_know_are_refused() {
    let mut json = serde_json::to_value(TestCounts::default()).unwrap();
    json
      .as_object_mut()
      .expect("counts go on the wire as an object")
      .insert("passed".to_owned(), serde_json::Value::Bool(true));
    assert!(serde_json::from_value::<TestCounts>(json).is_err());
  }
}
