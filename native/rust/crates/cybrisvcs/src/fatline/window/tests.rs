//! AT-d81be5b7.3, changed at cybri/0.2: the words of a log's window, and what
//! they ask the host for. The host cuts the window, so the tests of the cut
//! are the host's. The tests of cybri_logs and of the command line's logs
//! check the one call that both make, and the answer that they give.

use serde_json::json;

use super::*;

/// The acceptance test AT-81f8306a.59, for AC-81f8306a.11: the side that the
/// caller names is the side that the wire carries. The wire leaves out the
/// end, the side of a call that names none, and carries the start as
/// `"from": "start"`.
#[test]
fn the_side_that_the_caller_names_is_the_side_that_the_wire_carries() {
  let logs: LogsOf = serde_json::from_value(json!({ "job": "j1", "task": "0" })).unwrap();
  let call = |from| {
    let asked = Asked { from, lines: None };
    serde_json::to_value(logs_call(&logs, asked, Budget::DEFAULT)).unwrap()
  };
  assert_eq!(call(Side::End).get("from"), None);
  assert_eq!(call(Side::Start)["from"], json!("start"));
}

#[test]
fn a_window_starts_from_the_end_by_default_and_its_default_budget_is_in_range() {
  let asked = |from, lines| Asked { from, lines };
  assert_eq!(Asked::default(), asked(Side::End, None));
  assert_eq!(
    serde_json::from_value::<Asked>(json!({})).unwrap(),
    Asked::default()
  );
  assert_eq!(
    serde_json::from_value::<Asked>(json!({ "from": "start", "lines": 2 })).unwrap(),
    asked(Side::Start, NonZeroU64::new(2))
  );
  for refused in [
    json!({ "lines": 0 }),
    json!({ "from": "middle" }),
    json!({ "side": "end" }),
  ] {
    assert!(
      serde_json::from_value::<Asked>(refused.clone()).is_err(),
      "{refused} was taken"
    );
  }
  assert_eq!(default_window_budget().bytes(), DEFAULT_WINDOW_BYTES);
}
