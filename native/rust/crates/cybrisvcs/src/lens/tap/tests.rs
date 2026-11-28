//! The TAP lens's tests. The last group reads devbin 0.1.36's howto run from
//! the fixtures. That group is the acceptance test AT-0ad18fac.1, for
//! AC-0ad18fac.1. The test before it checks step 1's task list against the
//! same fixtures. Each expected count comes from the input it counts: a
//! made-up run's own table, a fixture's own plan, a plain count of its lines,
//! or its runner's own exit.

use std::fs;
use std::ops::Add;
use std::path::{Path, PathBuf};

use crate::wire::line::canonical;

use super::*;

/// Reads a whole output in one chunk.
fn read_all(output: &[u8]) -> Tap {
  let mut tap = Tap::new();
  tap.feed(output);
  tap.finish();
  tap
}

fn shown_text(view: &Shown<Untrusted>) -> Vec<&str> {
  view.items().iter().map(Untrusted::as_str).collect()
}

fn test_line(ok: bool, number: Option<u64>, directive: Option<Directive>) -> Line {
  Line::Test(TestLine {
    ok,
    number,
    directive,
  })
}

#[test]
fn each_kind_of_line_is_told_apart() {
  let cases = [
    ("1..3", Line::Plan(3)),
    ("1..0 # skip: no tests here", Line::Plan(0)),
    ("ok", test_line(true, None, None)),
    ("ok 1 parses a plan", test_line(true, Some(1), None)),
    (
      "not ok 2 - counts the skips",
      test_line(false, Some(2), None),
    ),
    (
      "ok 3 a slow test # skip on this host",
      test_line(true, Some(3), Some(Directive::Skip)),
    ),
    (
      "not ok 4 not done # TODO next",
      test_line(false, Some(4), Some(Directive::Todo)),
    ),
    (
      "ok 5 a \\# in the name # SKIPPED",
      test_line(true, Some(5), Some(Directive::Skip)),
    ),
    (
      "ok 6 a # that is no directive",
      test_line(true, Some(6), None),
    ),
    ("ok 7a has no number", test_line(true, None, None)),
    ("Bail out! the disk is full", Line::BailOut),
    ("# (in test file tests/unit/a.bats, line 3)", Line::Comment),
    ("okay", Line::Other),
    ("1..x", Line::Other),
    ("1..3 and more", Line::Other),
    ("  ok 1 a subtest", Line::Other),
    ("verdict: /work/devbin/tmp/test/a.bats.errors", Line::Other),
    ("", Line::Other),
  ];
  for (text, want) in cases {
    assert_eq!(Line::parse(text), want, "{text:?}");
  }
}

/// How a test line of a made-up run should count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
  Pass,
  Fail,
  Skip,
  Todo,
}

#[test]
fn the_counts_follow_the_marks_and_the_numbers() {
  // A made-up run: each test's number and mark, in the order it ran. One
  // number comes twice, some numbers of the plan never come, and one test
  // runs beyond the plan.
  let tests = [
    (1_u64, Mark::Pass),
    (2, Mark::Fail),
    (3, Mark::Skip),
    (4, Mark::Todo),
    (4, Mark::Pass),
    (9, Mark::Pass),
  ];
  let planned: u64 = 6;
  let mut output = format!("1..{planned}\n");
  for (number, mark) in tests {
    let line = match mark {
      Mark::Pass => format!("ok {number} passes"),
      Mark::Fail => format!("not ok {number} fails"),
      Mark::Skip => format!("ok {number} is skipped # skip"),
      Mark::Todo => format!("not ok {number} is not done # todo"),
    };
    output.push_str(&line);
    output.push('\n');
  }
  let counts = read_all(output.as_bytes()).counts();

  let count = |mark: Mark| tests.iter().filter(|(_, m)| *m == mark).count() as u64;
  let numbers: BTreeSet<u64> = tests.iter().map(|(number, _)| *number).collect();
  assert_eq!(counts.planned, Some(planned));
  assert_eq!(counts.ok, count(Mark::Pass));
  assert_eq!(counts.not_ok, count(Mark::Fail));
  assert_eq!(counts.skipped, count(Mark::Skip));
  assert_eq!(counts.todo, count(Mark::Todo));
  assert_eq!(counts.repeated, (tests.len() - numbers.len()) as u64);
  let missing = (1..=planned).filter(|n| !numbers.contains(n)).count();
  assert_eq!(counts.missing, missing as u64);
  assert!(!counts.bailed);
}

#[test]
fn a_test_line_with_no_number_takes_the_next_one() {
  let counts = read_all(b"1..3\nok\nok\nok 3\n").counts();
  assert_eq!(counts.repeated, 0, "a number came twice");
  assert_eq!(counts.missing, 0, "a number of the plan did not come");
  assert_eq!(Some(counts.ok), counts.planned);
}

#[test]
fn an_output_with_no_plan_says_so() {
  let counts = read_all(b"ok 1 a\nok 2 b\n").counts();
  assert_eq!(counts.planned, None);
  assert_eq!(counts.missing, 0, "a test went missing from no plan");
}

#[test]
fn a_bail_out_is_counted_and_shown() {
  let bail = "Bail out! the disk is full";
  let tap = read_all(format!("1..3\nok 1 a\n{bail}\n").as_bytes());
  let counts = tap.counts();
  assert!(counts.bailed);
  let planned = counts.planned.unwrap();
  assert_eq!(counts.missing, planned - counts.seen());
  assert_eq!(shown_text(&tap.lines(Budget::DEFAULT).unwrap()), [bail]);
}

#[test]
fn a_failure_keeps_the_comments_right_after_it_and_no_others() {
  let failure = [
    "not ok 1 parses a plan",
    "# (in test file tests/unit/plan.bats, line 3)",
    "#   `[ \"$n\" = 2 ]' failed",
  ];
  let mut output = vec!["1..4"];
  output.extend(failure);
  output.extend([
    "a line that is not TAP",
    "# a comment after it",
    "ok 2 a pass",
    "# a comment after a pass",
    "not ok 3 not done # todo",
    "# a comment after a todo",
    "ok 4 # skip",
    "verdict: /work/devbin/tmp/test/a.bats.errors",
  ]);
  let view = read_all(output.join("\n").as_bytes())
    .lines(Budget::DEFAULT)
    .unwrap();
  assert_eq!(shown_text(&view), failure);
  assert!(view.is_whole());
}

#[test]
fn chunks_of_any_size_give_the_same_reading() {
  // Carriage returns, and no newline at the end.
  let output = "1..3\r\nok 1 a\r\nnot ok 2 b\r\n# why\r\nok 3 c";
  let whole = read_all(output.as_bytes());
  let counts = whole.counts();
  assert_eq!(
    Some(counts.seen()),
    counts.planned,
    "the last line was lost"
  );
  for size in 1..=output.len() {
    let mut tap = Tap::new();
    for chunk in output.as_bytes().chunks(size) {
      tap.feed(chunk);
    }
    tap.finish();
    assert_eq!(tap.counts(), counts, "chunks of {size}");
    assert_eq!(
      tap.lines(Budget::DEFAULT).unwrap(),
      whole.lines(Budget::DEFAULT).unwrap(),
      "chunks of {size}"
    );
  }
}

#[test]
fn a_line_longer_than_the_read_limit_still_counts() {
  let long = format!("not ok 1 {}", "x".repeat(READ_LIMIT));
  let tap = read_all(format!("1..1\n{long}\n").as_bytes());
  let counts = tap.counts();
  assert_eq!(Some(counts.not_ok), counts.planned);
  let view = tap.lines(Budget::MAX).unwrap();
  let line = view.items().first().expect("the failure line is shown");
  assert_eq!(line.as_str().len(), READ_LIMIT);
}

#[test]
fn a_failure_longer_than_the_largest_budget_is_counted_and_not_all_kept() {
  let comment = format!("# {}", "y".repeat(READ_LIMIT / 2));
  let max = Budget::MAX.bytes() as usize;
  // More comment bytes than the largest budget can show.
  let comments = max / comment.len() + 2;
  let mut output = String::from("1..1\nnot ok 1 fails\n");
  for _ in 0..comments {
    output.push_str(&comment);
    output.push('\n');
  }
  let view = read_all(output.as_bytes()).lines(Budget::MAX).unwrap();
  // The failure's lines: its not ok line and each comment.
  assert_eq!(view.total(), comments as u64 + 1);
  assert!(canonical(&view).unwrap().len() <= max);
  assert!(!view.is_whole());
}

// Step 1's task list (ST1d6c2e2/5b9d): fixtures/devbin-0.1.36/TASKS.tsv holds
// one row for each call of the two runs. A row that disagrees with its TAP
// file fails here, and not in step 1.

/// The place of a column in the task list's header.
fn column(header: &[&str], name: &str) -> usize {
  header
    .iter()
    .position(|heading| *heading == name)
    .unwrap_or_else(|| panic!("the task list has no column {name}"))
}

#[test]
fn each_row_of_the_task_list_agrees_with_its_fixture() {
  let fixtures = fixtures();
  let list = fs::read_to_string(fixtures.join("TASKS.tsv")).unwrap();
  let mut lines = list.lines();
  let header: Vec<&str> = lines
    .next()
    .expect("the task list has a header")
    .split('\t')
    .collect();
  let mut named = BTreeSet::new();
  for line in lines {
    let values: Vec<&str> = line.split('\t').collect();
    assert_eq!(values.len(), header.len(), "{line}");
    let field = |name: &str| values[column(&header, name)];
    let number = |name: &str| -> u64 {
      field(name)
        .parse()
        .unwrap_or_else(|_| panic!("{name} is not a number: {line}"))
    };
    // The row's run, kind, and test file give the name of its TAP file.
    let stem = field("bats_file")
      .strip_prefix("tests/unit/")
      .and_then(|file| file.strip_suffix(".bats"))
      .unwrap_or_else(|| panic!("not a file of tests/unit: {line}"));
    let fixture = format!("{}/{}-{stem}.tap", field("run"), field("kind"));
    assert_eq!(field("fixture"), fixture, "{line}");
    let path = fixtures.join(&fixture);
    let output = fs::read_to_string(&path).unwrap();
    let counts = read_all(output.as_bytes()).counts();
    assert_eq!(counts.planned, Some(number("plan")), "{fixture}");
    assert_eq!(
      (counts.ok, counts.not_ok, counts.skipped),
      (number("ok"), number("not_ok"), number("skipped")),
      "{fixture}"
    );
    let failed = number("exit") != 0;
    assert_eq!(failed, runner_said_it_failed(&output), "{fixture}");
    assert!(named.insert(path), "{fixture} has two rows");
  }
  // Each TAP file of the two runs has its row.
  let mut files = BTreeSet::new();
  for (run, _) in runs() {
    files.extend(tap_files(&run));
  }
  assert_eq!(named, files, "a TAP file has no row");
}

// devbin 0.1.36's howto run: the acceptance test AT-0ad18fac.1, for
// AC-0ad18fac.1.

/// The fixtures, found above this crate and within its repository, so that
/// the tests do not depend on where the crate sits in the tree. The search
/// stops at the repository's root, which holds `.git`.
fn fixtures() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR"))
    .ancestors()
    .find_map(|dir| {
      let fixtures = dir.join("fixtures").join("devbin-0.1.36");
      if fixtures.is_dir() {
        Some(Some(fixtures))
      } else if dir.join(".git").exists() {
        Some(None)
      } else {
        None
      }
    })
    .flatten()
    .expect("the fixtures are in this repository, above this crate")
}

/// The red run and the green rerun, as the fixtures' README names them.
fn runs() -> [(PathBuf, bool); 2] {
  let fixtures = fixtures();
  [
    (fixtures.join("howto-run1"), true),
    (fixtures.join("howto-run2"), false),
  ]
}

/// Each TAP file of a run, in name order.
fn tap_files(run: &Path) -> Vec<PathBuf> {
  let mut files: Vec<PathBuf> = fs::read_dir(run)
    .unwrap()
    .map(|entry| entry.unwrap().path())
    .filter(|path| path.extension().is_some_and(|ext| ext == "tap"))
    .collect();
  files.sort();
  assert!(!files.is_empty(), "{} holds no TAP file", run.display());
  files
}

/// The runner's own word: devbin's trailer names the exit of a run whose
/// tests failed, and a run that passed has no trailer.
fn runner_said_it_failed(output: &str) -> bool {
  output
    .lines()
    .filter_map(|line| line.strip_prefix("-> full log: "))
    .any(|line| !line.ends_with("(exit 0)"))
}

#[test]
fn each_file_of_both_runs_gives_the_counts_of_its_own_plan() {
  for (run, _) in runs() {
    for file in tap_files(&run) {
      let name = file.display();
      let counts = read_all(&fs::read(&file).unwrap()).counts();
      let planned = counts
        .planned
        .unwrap_or_else(|| panic!("{name} has no plan"));
      assert_eq!(counts.seen(), planned, "{name}");
      assert_eq!(counts.missing, 0, "{name}: a test of the plan is missing");
      assert_eq!(counts.repeated, 0, "{name}: a test number came twice");
      assert!(!counts.bailed, "{name}");
    }
  }
}

#[test]
fn a_plain_count_of_the_test_lines_agrees_with_the_lens() {
  for (run, _) in runs() {
    for file in tap_files(&run) {
      let name = file.display();
      let output = fs::read_to_string(&file).unwrap();
      let passed = output.lines().filter(|l| l.starts_with("ok ")).count() as u64;
      let failed = output.lines().filter(|l| l.starts_with("not ok ")).count() as u64;
      let counts = read_all(output.as_bytes()).counts();
      // These runs mark no test skip or todo, so each test line is a pass
      // or a failure.
      assert_eq!(counts.skipped + counts.todo, 0, "{name}");
      assert_eq!((counts.ok, counts.not_ok), (passed, failed), "{name}");
    }
  }
}

#[test]
fn the_lens_finds_a_failure_where_the_runner_said_so_and_nowhere_else() {
  for (run, red) in runs() {
    let mut failed = false;
    for file in tap_files(&run) {
      let output = fs::read_to_string(&file).unwrap();
      let counts = read_all(output.as_bytes()).counts();
      let lens_says = counts.not_ok > 0 || counts.bailed || counts.missing > 0;
      assert_eq!(
        lens_says,
        runner_said_it_failed(&output),
        "{}",
        file.display()
      );
      failed |= lens_says;
    }
    assert_eq!(
      failed,
      red,
      "{}: the red run must fail, and the green rerun must not",
      run.display()
    );
  }
}

#[test]
fn the_counts_of_each_run_add_up_to_its_plans() {
  for (run, red) in runs() {
    let total = tap_files(&run)
      .iter()
      .map(|file| read_all(&fs::read(file).unwrap()).counts())
      .reduce(TestCounts::add)
      .unwrap();
    let planned = total
      .planned
      .unwrap_or_else(|| panic!("{}: a file has no plan", run.display()));
    assert_eq!(total.seen(), planned, "{}", run.display());
    assert_eq!(total.not_ok > 0, red, "{}", run.display());
  }
}

#[test]
fn the_view_of_a_failure_stays_within_its_budget_and_says_what_it_left_out() {
  let mut outputs: Vec<(String, String)> = Vec::new();
  for (run, _) in runs() {
    for file in tap_files(&run) {
      outputs.push((
        file.display().to_string(),
        fs::read_to_string(&file).unwrap(),
      ));
    }
  }
  // Each failure of the fixtures fits the smallest budget, so this one has
  // more lines than that budget holds.
  let mut long = "1..1\nnot ok 1 - a failure with a long diagnostic\n".to_owned();
  while long.len() <= 2 * Budget::MIN.bytes() as usize {
    long.push_str("# one more line of the diagnostic\n");
  }
  outputs.push(("a long failure".to_owned(), long));

  let budgets = [Budget::MIN, Budget::DEFAULT, Budget::MAX];
  let mut cut = false;
  let mut whole = false;
  for (name, output) in &outputs {
    // The failure's lines, by a plain reading: each not ok line, and the
    // comment lines right after it.
    let mut want = Vec::new();
    let mut in_failure = false;
    for line in output.lines() {
      in_failure = line.starts_with("not ok ") || (in_failure && line.starts_with('#'));
      if in_failure {
        want.push(line);
      }
    }
    let tap = read_all(output.as_bytes());
    for budget in budgets {
      let view = tap.lines(budget).unwrap();
      let bytes = canonical(&view).unwrap().len();
      assert!(
        bytes <= budget.bytes() as usize,
        "{name}: {bytes} bytes went over a budget of {}",
        budget.bytes()
      );
      assert_eq!(view.total(), want.len() as u64, "{name}");
      let shown = shown_text(&view);
      assert_eq!(shown, want[..shown.len()], "{name}");
      if !want.is_empty() {
        cut |= !view.is_whole();
        whole |= view.is_whole();
      }
    }
  }
  assert!(
    cut,
    "no failure was cut by a budget, so the cut was not tried"
  );
  assert!(whole, "no failure was shown whole");
}
