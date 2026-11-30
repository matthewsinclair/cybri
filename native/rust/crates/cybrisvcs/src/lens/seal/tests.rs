//! The seal lens's tests. Each seal line is the one that devbin's page on
//! the seal line gives as its form (devbin's lib/pages/test.md at 5dda4aa,
//! devbin issue Ia5810c1), with the job's revision in its commits, or that
//! line with one field changed.

use serde_json::{Value, json};

use super::*;
use crate::model::seal::SealField;

/// The job's revision in the tests.
fn rev() -> Rev {
  Rev::parse(&"a".repeat(40)).unwrap()
}

/// Another commit than the job's.
fn other() -> String {
  "b".repeat(40)
}

/// The fields of devbin's own form of a green SHELL gate's line, with the
/// job's revision at the open and at the close.
fn fields() -> Value {
  json!({
    "verdict": "green",
    "exit": 0,
    "grammar": "shell",
    "gate": "SHELL",
    "counts": {"passed": 41, "failed": 0, "skipped": 1},
    "examined": null,
    "commit": rev().as_str(),
    "commit_at_close": rev().as_str(),
    "log": "tmp/test/20261129-1528.SHELL.out",
    "errors": "tmp/test/20261129-1528.SHELL.errors"
  })
}

/// A seal line of `fields`, with its LF.
fn line(fields: &Value) -> String {
  format!("{PREFIX}{VERSION} {fields}\n")
}

/// `fields` with the field at `key` set to `value`.
fn with(key: &str, value: Value) -> Value {
  let mut changed = fields();
  changed[key] = value;
  changed
}

/// What the lens reads of `text`, for a job at the test's revision.
fn read(text: &str) -> SealRead {
  let mut seal = Seal::new(&rev());
  seal.feed(text.as_bytes());
  seal.finish();
  seal.read()
}

/// The causes of the unread lines that `text` holds, and their count.
fn unread(text: &str) -> (u64, Vec<UnreadCause>) {
  read(text).unread.map_or((0, Vec::new()), |unread| {
    (unread.lines, unread.causes.into_iter().collect())
  })
}

// AT-81f8306a.34: the lens takes a seal line only when its commits at the
// open and at the close are the job's revision. It ignores a line that it
// can read whose commit at the open is another commit or unknown. Each other
// line with the prefix is unread, by one cause: bound, json, set, version,
// or close. A field that the lens does not know changes nothing, and a line
// with no prefix is no seal line (C8).
#[test]
fn a_line_is_taken_ignored_or_unread_by_its_commits_and_its_form() {
  let taken = read(&line(&fields()));
  assert_eq!(taken.unread, None);
  assert_eq!(taken.row.ignored, 0);
  assert_eq!(
    taken.row.gates,
    [SealGate {
      gate: GateName::parse("SHELL"),
      verdict: SealVerdict::Green,
      exit: Some(0),
      counts: Some(SealCounts {
        passed: Some(41),
        failed: Some(0),
        skipped: Some(1),
      }),
      errors_file: None,
    }]
  );

  for open in [json!(other()), json!("unknown")] {
    let ignored = read(&line(&with("commit", open)));
    assert_eq!(ignored.row.ignored, 1);
    assert!(ignored.row.gates.is_empty());
    assert_eq!(ignored.unread, None);
  }

  let long = with("log", json!("x".repeat(LINE_MAX)));
  for (text, cause) in [
    (
      line(&with("commit_at_close", json!(other()))),
      UnreadCause::Close,
    ),
    (
      line(&with("commit_at_close", json!("unknown"))),
      UnreadCause::Close,
    ),
    (line(&long), UnreadCause::Bound),
    (
      format!("{PREFIX}devbin-seal/x {}\n", fields()),
      UnreadCause::Json,
    ),
    (
      format!("{PREFIX}{VERSION} {{\"verdict\":\n"),
      UnreadCause::Json,
    ),
    (format!("{PREFIX}{VERSION} [1, 2]\n"), UnreadCause::Json),
    (
      format!("{PREFIX}devbin-seal/2 {}\n", fields()),
      UnreadCause::Version,
    ),
    (line(&with("verdict", json!("blue"))), UnreadCause::Set),
    (line(&with("gate", json!("shell"))), UnreadCause::Set),
    (line(&with("exit", json!("0"))), UnreadCause::Set),
    (
      line(&with(
        "counts",
        json!({"passed": -1, "failed": 0, "skipped": 0}),
      )),
      UnreadCause::Set,
    ),
    (
      line(&with("counts", json!({"passed": 1, "failed": 0}))),
      UnreadCause::Set,
    ),
    (line(&with("commit", json!("abc"))), UnreadCause::Set),
    (
      line(&with("commit", json!(format!("{} +clean", rev().as_str())))),
      UnreadCause::Set,
    ),
  ] {
    assert_eq!(unread(&text), (1, vec![cause]), "{text}");
    assert!(read(&text).row.gates.is_empty(), "{text}");
  }

  let mut known = fields();
  known["examined_by"] = json!("a field that devbin adds later");
  assert_eq!(read(&line(&known)).row.gates, taken.row.gates);
  let mut no_gate = fields();
  no_gate.as_object_mut().unwrap().remove("gate");
  assert_eq!(read(&line(&no_gate)).row.gates[0].gate, None);
  assert_eq!(
    read(&format!(
      "devbin| test: {}\n{}",
      fields(),
      "ok 1 - a line\n"
    )),
    SealRead::default(),
    "a line with no prefix is no seal line"
  );
}

// AT-81f8306a.34
#[test]
fn the_marks_the_versions_the_bound_of_gates_and_the_line_bound_keep_their_rules() {
  let dirty = format!("{} +dirty", rev().as_str());
  let unreadable = format!("{} +unreadable", rev().as_str());
  let mut marked = with("commit", json!(dirty));
  marked["commit_at_close"] = json!(unreadable);
  let read_marked = read(&line(&marked));
  assert_eq!(
    read_marked.row.marks,
    BTreeSet::from([SealMark::Dirty, SealMark::Unreadable])
  );
  assert_eq!(read_marked.row.gates.len(), 1, "a mark changes no verdict");

  let tokens = [
    "devbin-seal/2",
    "devbin-seal/3",
    "devbin-seal/2",
    "devbin-seal/4",
    "devbin-seal/5",
    "devbin-seal/6",
  ];
  let text: String = tokens
    .iter()
    .map(|token| format!("{PREFIX}{token} {}\n", fields()))
    .collect();
  let versions = read(&text).unread.unwrap().versions;
  assert_eq!(
    versions,
    [
      "devbin-seal/2",
      "devbin-seal/3",
      "devbin-seal/4",
      "devbin-seal/5"
    ]
  );
  assert_eq!(versions.len(), VERSIONS_MAX);

  let flood: String = (0..=GATES_MAX).map(|_| line(&fields())).collect();
  let flooded = read(&flood);
  assert_eq!(flooded.row.gates.len(), GATES_MAX);
  assert_eq!(unread(&flood), (1, vec![UnreadCause::Bound]));

  let mut at_bound = fields();
  let room = LINE_MAX - line(&fields()).len();
  at_bound["log"] = json!(format!(
    "{}{}",
    fields()["log"].as_str().unwrap(),
    "x".repeat(room)
  ));
  assert_eq!(line(&at_bound).len(), LINE_MAX);
  assert_eq!(
    read(&line(&at_bound)).row.gates.len(),
    1,
    "a line of 512 bytes with its LF is read"
  );
  at_bound["log"] = json!(format!("{}x", at_bound["log"].as_str().unwrap()));
  assert_eq!(unread(&line(&at_bound)), (1, vec![UnreadCause::Bound]));
}

// AT-81f8306a.34
#[test]
fn a_line_split_across_chunks_and_a_last_line_with_no_lf_read_as_one_line() {
  let text = line(&fields());
  let whole = read(&text);
  for at in [1, PREFIX.len(), text.len() / 2, text.len() - 1] {
    let mut seal = Seal::new(&rev());
    let (first, second) = text.as_bytes().split_at(at);
    seal.feed(first);
    seal.feed(second);
    seal.finish();
    assert_eq!(seal.read(), whole, "split at {at}");
  }
  assert_eq!(read(text.trim_end_matches('\n')), whole);
}

// AT-81f8306a.34: the task's tests are the sum of the counts of each gate
// that the lens took whose counts are whole, and a gate with null counts or
// a null field adds none (C7).
#[test]
fn the_tests_are_the_sum_of_the_whole_counts_of_the_taken_gates() {
  let mut rust = with("gate", json!("RUST"));
  rust["counts"] = json!({"passed": 600, "failed": 2, "skipped": 0});
  let mut partial = with("gate", json!("APP"));
  partial["counts"] = json!({"passed": 3, "failed": 0, "skipped": null});
  let none = with("counts", Value::Null);
  let text = [line(&fields()), line(&rust), line(&partial), line(&none)].concat();
  let mut seal = Seal::new(&rev());
  seal.feed(text.as_bytes());
  seal.finish();
  assert_eq!(seal.read().row.gates.len(), 4);
  let counts = seal.counts().unwrap();
  assert_eq!((counts.ok, counts.not_ok, counts.skipped), (641, 2, 1));
  assert_eq!(counts.planned, Some(644));
  assert_eq!(
    seal.read().row.gates[2].counts.unwrap().null_fields(),
    BTreeSet::from([SealField::Skipped])
  );

  let big = json!({"passed": 1_000_000_000_000_000_u64, "failed": 0, "skipped": 0});
  let wide = read(&line(&with("counts", big)));
  assert_eq!(
    wide.row.gates[0].counts.unwrap().passed,
    None,
    "a count of more than 15 digits is a null field"
  );
}

// AT-81f8306a.92: the lens keeps the .errors file that each taken line
// names, in the order of the gates, and none for a line that names none. A
// value that is not text is outside the set, so the line is unread (C10).
#[test]
fn the_lens_keeps_the_errors_file_that_each_taken_line_names() {
  let named = fields()["errors"].as_str().unwrap().to_owned();
  let mut none = fields();
  none.as_object_mut().unwrap().remove("errors");
  let text = [
    line(&fields()),
    line(&none),
    line(&with("errors", Value::Null)),
  ]
  .concat();
  let mut seal = Seal::new(&rev());
  seal.feed(text.as_bytes());
  seal.finish();
  assert_eq!(seal.errors(), [Some(named), None, None]);
  assert!(
    seal
      .read()
      .row
      .gates
      .iter()
      .all(|gate| gate.errors_file.is_none())
  );

  assert_eq!(
    unread(&line(&with("errors", json!(7)))),
    (1, vec![UnreadCause::Set])
  );
}

// AT-81f8306a.200: a CR before the LF of a seal line is not a part of the
// line, by the one rule of a line (Ib244042). A line of LINE_MAX bytes with
// its LF reads the same with a CR before its LF, and the lens holds the
// same line for a view.
#[test]
fn a_cr_before_the_lf_of_a_seal_line_is_not_a_part_of_it() {
  let mut at_bound = fields();
  let room = LINE_MAX - line(&fields()).len();
  at_bound["log"] = json!(format!(
    "{}{}",
    fields()["log"].as_str().unwrap(),
    "x".repeat(room)
  ));
  let lf = line(&at_bound);
  assert_eq!(lf.len(), LINE_MAX);
  let crlf = lf.replace('\n', "\r\n");
  let lens = |text: &str| {
    let mut seal = Seal::new(&rev());
    seal.feed(text.as_bytes());
    seal.finish();
    seal
  };
  let (plain, with_cr) = (lens(&lf), lens(&crlf));
  assert_eq!(plain.read().row.gates.len(), 1);
  assert_eq!(with_cr.read(), plain.read());
  assert_eq!(with_cr.held(), plain.held());
}
