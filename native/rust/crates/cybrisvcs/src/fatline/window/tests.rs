//! The tests of the words of a log's window: what they ask the host for. The
//! host cuts the window, so the tests of the cut are the host's. The tests
//! of cybri_logs and of the command line's logs check the one call that both
//! make, and the answer that they give.

use serde_json::json;

use super::*;

#[test]
fn a_window_from_the_end_is_the_host_s_tail_and_from_the_start_its_head() {
  assert_eq!(Side::End.window(), Window::Tail);
  assert_eq!(Side::Start.window(), Window::Head);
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
