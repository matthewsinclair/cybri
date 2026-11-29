//! The acceptance test AT-d81be5b7.3, for AC-d81be5b7.1 and .2: the one pure
//! cut of a log's window, by cc's meaning (cc's scratch,
//! 20261129/logs-window/meaning.md) and cc's four points. A window from the
//! end gives the last lines that fit, in order, and one from the start the
//! first; a count of lines comes before the budget; the cut keeps each line
//! that fits; the lines shown are one run, so a line that does not fit stops
//! the cut; the answer gives the first line's number, which it leaves out
//! when it shows no line, the log's count, and the host's count when the
//! host left lines out; and the answer never passes its budget. Each budget
//! and each log's length comes from the sizes of the answer's parts.

use std::num::NonZeroU64;

use serde_json::json;

use super::*;
use crate::wire::shown::size;

/// A log with as many lines as the smallest budget has bytes. Each line
/// takes more than a byte, so the smallest budget cuts it, and a budget a
/// few times larger holds it whole.
const LONG: u64 = Budget::MIN.bytes() as u64;

/// Line `n` of a log of [`view`].
fn line(n: u64) -> Untrusted {
  Untrusted::from_text(&format!("line {n}"))
}

/// A log of `count` lines, of which the host showed the first `shown`.
fn view(count: u64, shown: u64) -> LogView {
  LogView {
    lines: Shown::cut((1..=shown).map(line).collect(), count).unwrap(),
    first_line: None,
    bytes_before: None,
  }
}

/// Lines `from` to `to` of a log of [`view`].
fn lines_of(from: u64, to: u64) -> Vec<Untrusted> {
  (from..=to).map(line).collect()
}

/// A window from `side`, of at most `most` lines when there is a most.
fn from(side: Side, most: Option<u64>) -> Window {
  Window {
    from: side,
    lines: most.map(|n| NonZeroU64::new(n).unwrap()),
  }
}

/// A line longer than the smallest budget, so no answer within it holds the
/// line.
fn too_long() -> Untrusted {
  Untrusted::from_text(&"x".repeat(usize::try_from(Budget::MIN.bytes()).unwrap()))
}

#[test]
fn a_window_from_the_end_gives_the_last_lines_that_fit_in_order() {
  let cut = window(view(LONG, LONG), Window::default(), Budget::MIN).unwrap();
  let shown = cut.lines.shown();
  assert!(shown > 0 && shown < LONG, "{shown} of {LONG}");
  assert_eq!(cut.lines.items(), lines_of(LONG - shown + 1, LONG));
  assert_eq!(cut.first_line, Some(LONG - shown + 1));
  assert_eq!(cut.lines.total(), LONG);
  assert_eq!(cut.log_lines, LONG);
  assert_eq!(cut.host_shown, None);
}

#[test]
fn a_window_from_the_start_gives_the_first_lines_that_fit() {
  let cut = window(view(LONG, LONG), from(Side::Start, None), Budget::MIN).unwrap();
  let shown = cut.lines.shown();
  assert!(shown > 0 && shown < LONG, "{shown} of {LONG}");
  assert_eq!(cut.lines.items(), lines_of(1, shown));
  assert_eq!(cut.first_line, Some(1));
  assert_eq!(cut.log_lines, LONG);
}

#[test]
fn a_count_of_lines_comes_before_the_budget_from_each_side() {
  let count = 5;
  for (side, want, first) in [
    (
      Side::End,
      lines_of(LONG - count + 1, LONG),
      LONG - count + 1,
    ),
    (Side::Start, lines_of(1, count), 1),
  ] {
    let cut = window(view(LONG, LONG), from(side, Some(count)), Budget::MAX).unwrap();
    assert_eq!(cut.lines.items(), want, "{side:?}");
    assert_eq!(cut.first_line, Some(first), "{side:?}");
    assert_eq!(cut.log_lines, LONG, "{side:?}");
  }
}

#[test]
fn a_count_larger_than_the_log_keeps_the_whole_log() {
  let log = 7;
  for side in Side::ALL {
    let cut = window(view(log, log), from(side, Some(log * 3)), Budget::MAX).unwrap();
    assert_eq!(cut.lines.items(), lines_of(1, log), "{side:?}");
    assert_eq!(cut.first_line, Some(1), "{side:?}");
  }
}

#[test]
fn the_cut_keeps_each_line_that_fits_so_the_next_line_s_bytes_show_that_line_too() {
  for side in Side::ALL {
    let cut = window(view(LONG, LONG), from(side, None), Budget::MIN).unwrap();
    let shown = cut.lines.items();
    let first = cut.first_line.unwrap();
    // The line next to the run, on the side where the cut stopped, and the
    // line of the run beside it.
    let (next, beside) = match side {
      Side::End => (line(first - 1), shown.first().unwrap().clone()),
      Side::Start => (
        line(first + cut.lines.shown()),
        shown.last().unwrap().clone(),
      ),
    };
    let added = size(&[next.clone(), beside.clone()]).unwrap() - size(&[beside]).unwrap();
    let more = Budget::new(Budget::MIN.bytes() + u32::try_from(added).unwrap()).unwrap();
    let wider = window(view(LONG, LONG), from(side, None), more).unwrap();
    assert!(wider.lines.shown() > cut.lines.shown(), "{side:?}");
    assert!(wider.lines.items().contains(&next), "{side:?}");
  }
}

#[test]
fn a_line_that_does_not_fit_stops_the_cut_so_the_lines_shown_have_no_gap() {
  // The line at `at` is longer than the budget, between short lines.
  let at = 3;
  let count = 5;
  let mut items = lines_of(1, at - 1);
  items.push(too_long());
  items.extend(lines_of(at + 1, count));
  let log = LogView {
    lines: Shown::all(items),
    first_line: None,
    bytes_before: None,
  };
  let end = window(log.clone(), Window::default(), Budget::MIN).unwrap();
  assert_eq!(end.lines.items(), lines_of(at + 1, count));
  assert_eq!(end.first_line, Some(at + 1));
  let start = window(log, from(Side::Start, None), Budget::MIN).unwrap();
  assert_eq!(start.lines.items(), lines_of(1, at - 1));
  assert_eq!(start.first_line, Some(1));
}

#[test]
fn a_window_that_shows_no_line_gives_no_first_line_and_still_the_log_s_count() {
  // The log's last line is longer than the budget, so from the end no line
  // fits, and the shorter lines before it are not shown either.
  let mut items = lines_of(1, 2);
  items.push(too_long());
  let count = u64::try_from(items.len()).unwrap();
  let log = LogView {
    lines: Shown::all(items),
    first_line: None,
    bytes_before: None,
  };
  let cut = window(log, Window::default(), Budget::MIN).unwrap();
  assert_eq!(cut.lines.shown(), 0);
  assert_eq!(cut.first_line, None);
  assert_eq!(cut.log_lines, count);
  let json = serde_json::to_value(&cut).unwrap();
  assert!(json.get("first_line").is_none(), "{json}");
}

#[test]
fn the_host_s_count_is_there_when_the_host_left_lines_out_and_the_window_is_of_its_lines() {
  let host = LONG / 2;
  let count = 4;
  let cut = window(view(LONG, host), from(Side::End, Some(count)), Budget::MAX).unwrap();
  assert_eq!(cut.host_shown, Some(host));
  assert_eq!(cut.log_lines, LONG);
  assert_eq!(cut.lines.items(), lines_of(host - count + 1, host));
  assert_eq!(cut.first_line, Some(host - count + 1));
  let whole = window(view(LONG, LONG), Window::default(), Budget::MAX).unwrap();
  assert_eq!(whole.host_shown, None);
  let json = serde_json::to_value(&whole).unwrap();
  assert!(json.get("host_shown").is_none(), "{json}");
}

#[test]
fn the_answer_never_passes_its_budget_and_a_larger_budget_never_shows_fewer_lines() {
  for side in Side::ALL {
    let mut before = 0;
    let mut bytes = Budget::MIN.bytes();
    loop {
      let budget = Budget::new(bytes).unwrap();
      let cut = window(view(LONG, LONG), from(side, None), budget).unwrap();
      let taken = size(&cut).unwrap();
      assert!(
        taken <= usize::try_from(bytes).unwrap(),
        "{taken} bytes for a budget of {bytes}, {side:?}"
      );
      assert!(
        cut.lines.shown() >= before,
        "{bytes} bytes showed fewer lines, {side:?}"
      );
      if cut.lines.is_whole() {
        break;
      }
      before = cut.lines.shown();
      bytes += Budget::MIN.bytes();
    }
  }
}

#[test]
fn a_window_starts_from_the_end_by_default_and_its_default_budget_is_in_range() {
  assert_eq!(Window::default(), from(Side::End, None));
  assert_eq!(
    serde_json::from_value::<Window>(json!({})).unwrap(),
    Window::default()
  );
  assert_eq!(
    serde_json::from_value::<Window>(json!({ "from": "start", "lines": 2 })).unwrap(),
    from(Side::Start, Some(2))
  );
  for refused in [
    json!({ "lines": 0 }),
    json!({ "from": "middle" }),
    json!({ "side": "end" }),
  ] {
    assert!(
      serde_json::from_value::<Window>(refused.clone()).is_err(),
      "{refused} was taken"
    );
  }
  assert_eq!(default_window_budget().bytes(), DEFAULT_WINDOW_BYTES);
}
