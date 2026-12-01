use std::fs;

use super::*;
use crate::host::{TOOL_TEXT_MAX, TOOLS_MAX};
use crate::job::testdir::{
  AT, TOOK, TestDir, about, exited, job_ended, record, started, step_path,
};
use crate::lens::tap::READ_LIMIT;
use crate::lens::tap::tests::{read_all, runs, tap_files};
use crate::model::TestCounts;
use crate::model::event::{Millis, Timestamp, WorkDigest};
use crate::model::ids::{JobId, LaneName, RepoName, Rev, Sha256};
use crate::model::seal::{GateName, SealGate, SealMark, SealRead, SealRow, SealVerdict};
use crate::model::state::TaskEnd;
use crate::model::verdict::{Tally, Verdict};
use crate::wire::line::canonical;
use crate::wire::shown::size;

/// The end of a task whose test lens gave `counts`.
fn counted(step: u32, counts: TestCounts) -> EventKind {
  EventKind::TaskEnded {
    task: step_path(step),
    end: TaskEnd::Exited { code: 1 },
    took: TOOK,
    counts: Some(counts),
    seal: None,
  }
}

fn bytes(budget: Budget) -> usize {
  usize::try_from(budget.bytes()).unwrap()
}

#[test]
fn a_task_is_planned_then_runs_then_ends_and_is_lost_once_its_job_has_ended() {
  let dir = TestDir::new("view-tasks");
  let running = record(&dir, 2, vec![started(0)]);
  let states: Vec<TaskState> = tasks(&running)
    .unwrap()
    .into_iter()
    .map(|task| task.state)
    .collect();
  assert_eq!(states, [TaskState::Running, TaskState::Planned]);

  let ended = record(
    &dir,
    2,
    vec![started(0), exited(0, 0), job_ended(Verdict::Fail)],
  );
  let ends: Vec<(TaskState, Option<TaskEnd>, Option<Millis>)> = tasks(&ended)
    .unwrap()
    .into_iter()
    .map(|task| (task.state, task.end, task.took))
    .collect();
  assert_eq!(
    ends,
    [
      (
        TaskState::Ended,
        Some(TaskEnd::Exited { code: 0 }),
        Some(TOOK)
      ),
      (TaskState::Ended, Some(TaskEnd::Lost), None),
    ]
  );
}

#[test]
fn an_ended_task_shows_the_counts_of_its_end_and_a_task_with_no_end_shows_none() {
  let dir = TestDir::new("view-task-tests");
  let counts = TestCounts {
    planned: Some(3),
    ok: 2,
    not_ok: 1,
    ..TestCounts::default()
  };
  let running = record(&dir, 3, vec![started(0), counted(0, counts), started(1)]);
  let tests: Vec<Option<TestCounts>> = tasks(&running)
    .unwrap()
    .into_iter()
    .map(|task| task.tests)
    .collect();
  assert_eq!(tests, [Some(counts), None, None]);

  let ended = record(
    &dir,
    3,
    vec![
      started(0),
      counted(0, counts),
      started(1),
      exited(1, 0),
      job_ended(Verdict::Fail),
    ],
  );
  let tests: Vec<Option<TestCounts>> = tasks(&ended)
    .unwrap()
    .into_iter()
    .map(|task| task.tests)
    .collect();
  assert_eq!(tests, [Some(counts), None, None]);
}

// AT-81f8306a.36: an ended seal task's row shows what the seal lens read:
// its gates, the lines that it ignored, and its marks. A task whose lens is
// not the seal lens shows none (C7).
#[test]
fn an_ended_seal_task_shows_the_row_of_what_its_lens_read() {
  let dir = TestDir::new("view-task-seal");
  let row = SealRow {
    gates: vec![SealGate {
      gate: GateName::parse("RUST"),
      verdict: SealVerdict::Green,
      exit: Some(0),
      counts: None,
      errors_file: None,
    }],
    ignored: 2,
    marks: BTreeSet::from([SealMark::Dirty]),
  };
  let sealed = EventKind::TaskEnded {
    task: step_path(0),
    end: TaskEnd::Exited { code: 0 },
    took: TOOK,
    counts: None,
    seal: Some(SealRead {
      row: row.clone(),
      unread: None,
    }),
  };
  let record = record(&dir, 2, vec![started(0), sealed, started(1), exited(1, 0)]);
  let rows: Vec<Option<SealRow>> = tasks(&record)
    .unwrap()
    .into_iter()
    .map(|task| task.seal)
    .collect();
  assert_eq!(rows, [Some(row), None]);
}

#[test]
fn a_status_fits_its_budget_and_says_how_many_tasks_it_left_out() {
  let dir = TestDir::new("view-status");
  // Each task's JSON takes more than one byte, so this many tasks never fit
  // the smallest budget.
  let many = u32::try_from(bytes(Budget::MIN)).unwrap();
  let job = record(&dir, many, Vec::new());

  let view = status(&job, JobState::Queued, Budget::MIN).unwrap();

  assert!(size(&view).unwrap() <= bytes(Budget::MIN));
  assert_eq!(view.tasks.total(), u64::from(many));
  assert!(!view.tasks.is_whole());
  assert!(view.tasks.shown() > 0);
}

#[test]
fn a_result_before_the_job_s_end_has_no_verdict_and_folds_only_the_tasks_that_ended() {
  let dir = TestDir::new("view-result-early");
  let job = record(&dir, 3, vec![started(0), exited(0, 1), started(1)]);
  let lines = BTreeMap::new();

  let view = result(
    &job,
    JobState::Running,
    &about(),
    lines.clone(),
    Budget::DEFAULT,
  )
  .unwrap();

  assert_eq!(view.verdict, None);
  assert_eq!(
    view.tally.planned,
    u64::try_from(job.spec.work.steps.len()).unwrap()
  );
  assert_eq!(view.tally.fail, 1);
  assert_eq!(
    view.tally.pass + view.tally.incomplete + view.tally.error,
    0
  );
  let failed: Vec<TaskPath> = view
    .failures
    .items()
    .iter()
    .map(|failure| failure.task)
    .collect();
  assert_eq!(failed, [step_path(0)]);
  let paths: Vec<TaskPath> = failures(&job)
    .unwrap()
    .into_iter()
    .map(|(task, _)| task)
    .collect();
  assert_eq!(paths, failed);
  assert_eq!(view.times.started, Some(AT));
  assert_eq!(view.times.ended, None);
}

/// The time of the comlog entry `seq` in [`timed_job`]: each entry has a
/// time of its own, so each time names the entry that it came from.
fn entry_at(seq: u64) -> Timestamp {
  Timestamp {
    unix_ms: AT.unix_ms + i64::try_from(seq).unwrap(),
  }
}

/// The times of an ended job whose comlog takes Admitted and WorkspaceReady
/// entries in turn, two of each, and then its task. Each entry is at
/// [`entry_at`] its seq: Accepted at 1, Admitted at 2 and 4, WorkspaceReady
/// at 3 and 5, the task's start at 6, and the job's end at 8.
fn timed_job(dir: &TestDir) -> Times {
  let lane = LaneName::parse("bats").unwrap();
  let rev = Rev::parse(&"a".repeat(40)).unwrap();
  let mut job = record(
    dir,
    1,
    vec![
      EventKind::Admitted { lane: lane.clone() },
      EventKind::WorkspaceReady { rev: rev.clone() },
      EventKind::Admitted { lane },
      EventKind::WorkspaceReady { rev },
      started(0),
      exited(0, 0),
      job_ended(Verdict::Pass),
    ],
  );
  for entry in &mut job.entries {
    entry.at = entry_at(entry.seq);
  }
  let ended = result(
    &job,
    JobState::Ended,
    &about(),
    BTreeMap::new(),
    Budget::DEFAULT,
  )
  .unwrap();
  ended.times
}

/// A part of the acceptance test AT-81f8306a.44, for AC-81f8306a.14: a
/// result's admitted is the time of the job's first Admitted entry.
#[test]
fn a_result_s_admitted_is_the_time_of_the_first_admitted_entry() {
  let times = timed_job(&TestDir::new("view-times-admitted"));
  assert_eq!(times.admitted, Some(entry_at(2)));
}

/// A result's accepted, started, and ended are each the time of the job's
/// first comlog entry of its kind: its Accepted entry, its task's start,
/// and the job's end. The other tests give each entry one time, so only
/// this test tells those entries apart.
#[test]
fn a_result_s_other_times_are_each_the_time_of_the_first_entry_of_its_kind() {
  let times = timed_job(&TestDir::new("view-times-other"));
  assert_eq!(times.accepted, entry_at(1));
  assert_eq!(times.started, Some(entry_at(6)));
  assert_eq!(times.ended, Some(entry_at(8)));
}

/// A part of the acceptance test AT-81f8306a.44, for AC-81f8306a.14: a
/// result's workspace_ready is the time of the job's first WorkspaceReady
/// entry.
#[test]
fn a_result_s_workspace_ready_is_the_time_of_the_first_workspace_ready_entry() {
  let times = timed_job(&TestDir::new("view-times-ready"));
  assert_eq!(times.workspace_ready, Some(entry_at(3)));
}

/// The times of a queued job, whose comlog has its Accepted entry alone: no
/// lane has taken it, and it has no workspace.
fn queued_job(dir: &TestDir) -> Times {
  let queued = record(dir, 1, Vec::new());
  result(
    &queued,
    JobState::Queued,
    &about(),
    BTreeMap::new(),
    Budget::DEFAULT,
  )
  .unwrap()
  .times
}

/// A part of the acceptance test AT-81f8306a.44, for AC-81f8306a.14: before
/// its comlog has an Admitted entry, a result's admitted is null.
#[test]
fn a_result_s_admitted_is_null_before_its_entry() {
  let times = queued_job(&TestDir::new("view-times-admitted-null"));
  assert_eq!(times.admitted, None);
}

/// A part of the acceptance test AT-81f8306a.44, for AC-81f8306a.14: before
/// its comlog has a WorkspaceReady entry, a result's workspace_ready is
/// null.
#[test]
fn a_result_s_workspace_ready_is_null_before_its_entry() {
  let times = queued_job(&TestDir::new("view-times-ready-null"));
  assert_eq!(times.workspace_ready, None);
}

#[test]
fn a_result_after_the_job_s_end_has_its_verdict_its_failures_and_their_lines() {
  let dir = TestDir::new("view-result-end");
  let steps = 2;
  let job = record(
    &dir,
    steps,
    vec![
      started(0),
      exited(0, 0),
      started(1),
      exited(1, 1),
      job_ended(Verdict::Fail),
    ],
  );
  let first = vec![
    Untrusted::from_text("not ok 3 - parses a plan"),
    Untrusted::from_text("# expected 3"),
  ];
  let total = u64::try_from(first.len()).unwrap() + 1;
  let lines = BTreeMap::from([(
    step_path(1),
    vec![Lines {
      held: first.clone(),
      total,
      side: Side::Start,
      ..Lines::default()
    }],
  )]);

  let view = result(
    &job,
    JobState::Ended,
    &about(),
    lines.clone(),
    Budget::DEFAULT,
  )
  .unwrap();

  assert_eq!(view.verdict, Some(Verdict::Fail));
  assert_eq!(
    view.tally,
    Tally {
      planned: u64::from(steps),
      pass: 1,
      fail: 1,
      incomplete: 0,
      error: 0
    }
  );
  assert!(view.reasons.is_whole());
  let failure = &view.failures.items()[0];
  assert_eq!(failure.task, step_path(1));
  assert_eq!(failure.end, TaskEnd::Exited { code: 1 });
  assert_eq!(failure.lines.items(), first.as_slice());
  assert_eq!(failure.lines.total(), total);
  assert_eq!(view.inputs.rev, job.spec.work.workspace.rev);
  assert_eq!(view.times.ended, Some(AT));
}

#[test]
fn a_result_keeps_to_the_smallest_budget_and_says_what_it_left_out() {
  let dir = TestDir::new("view-result-small");
  let many = u32::try_from(bytes(Budget::MIN)).unwrap();
  let kinds = (0..many).flat_map(|step| [started(step), exited(step, 1)]);
  let job = record(
    &dir,
    many,
    kinds.chain([job_ended(Verdict::Fail)]).collect(),
  );
  let line = Untrusted::from_text(&"x".repeat(bytes(Budget::MIN)));
  let lines: BTreeMap<TaskPath, Vec<Lines>> = (0..many)
    .map(|step| {
      (
        step_path(step),
        vec![Lines {
          held: vec![line.clone()],
          total: 1,
          side: Side::Start,
          ..Lines::default()
        }],
      )
    })
    .collect();

  let view = result(&job, JobState::Ended, &about(), lines.clone(), Budget::MIN).unwrap();

  assert!(size(&view).unwrap() <= bytes(Budget::MIN));
  assert_eq!(view.failures.total(), u64::from(many));
  assert!(!view.reasons.is_whole());
  assert!(!view.failures.is_whole());
}

#[test]
fn a_log_view_fits_its_budget_and_counts_every_line() {
  let first: Vec<Untrusted> = (0..bytes(Budget::MIN))
    .map(|n| Untrusted::from_text(&format!("line {n}")))
    .collect();
  let total = u64::try_from(first.len()).unwrap() + 1;

  let lines = Lines {
    held: first,
    total,
    side: Side::Start,
    ..Lines::default()
  };
  let view = logs(lines, true, Budget::MIN).unwrap();

  assert!(size(&view).unwrap() <= bytes(Budget::MIN));
  assert_eq!(view.lines.total(), total);
  assert!(!view.lines.is_whole());
}

/// The largest frame of each answer that takes a budget: each id at its
/// MAX, each number at its largest, each list empty with the largest total,
/// each revision, the SOE version's too, at its longest form, and the
/// tools at the policy's cap.
fn largest_frames() -> [usize; 3] {
  let name = |len: usize| "a".repeat(len);
  let job = JobId::parse(&name(JobId::MAX)).unwrap();
  let status = JobStatus {
    job: job.clone(),
    state: JobState::Preparing,
    lenses: Shown::cut(Vec::new(), u64::MAX).unwrap(),
    tasks: Shown::cut(Vec::new(), u64::MAX).unwrap(),
  };
  // The largest tools that About::new takes. Each byte that it takes is
  // one byte on the wire, so its longest texts make the largest frame.
  let tools = About::new(
    HostName::parse(&name(HostName::MAX)).unwrap(),
    (0..TOOLS_MAX)
      .map(|n| (format!("{n:a>TOOL_TEXT_MAX$}"), name(TOOL_TEXT_MAX)))
      .collect(),
  )
  .unwrap()
  .tools;
  let counts = TestCounts {
    planned: Some(u64::MAX),
    ok: u64::MAX,
    not_ok: u64::MAX,
    skipped: u64::MAX,
    todo: u64::MAX,
    bailed: false,
    missing: u64::MAX,
    repeated: u64::MAX,
  };
  let result = JobResult {
    job,
    state: JobState::Preparing,
    verdict: Some(Verdict::Incomplete),
    tally: Tally {
      planned: u64::MAX,
      pass: u64::MAX,
      fail: u64::MAX,
      incomplete: u64::MAX,
      error: u64::MAX,
    },
    tests: Some(counts),
    reasons: Shown::cut(Vec::new(), u64::MAX).unwrap(),
    failures: Shown::cut(Vec::new(), u64::MAX).unwrap(),
    inputs: Inputs {
      host: HostName::parse(&name(HostName::MAX)).unwrap(),
      repo: RepoName::parse(&name(RepoName::MAX)).unwrap(),
      rev: Rev::parse(&name(Rev::SHA256_HEX)).unwrap(),
      work: WorkDigest(Sha256::of(b"work")),
      cybrid: crate::host::VERSION.to_owned(),
      tools,
      soe: Some(Rev::parse(&name(Rev::SHA256_HEX)).unwrap()),
    },
    times: Times {
      accepted: AT,
      admitted: Some(AT),
      workspace_ready: Some(AT),
      started: Some(AT),
      ended: Some(AT),
    },
  };
  let logs = LogView {
    lines: Shown::cut(Vec::new(), u64::MAX).unwrap(),
    first_line: Some(u64::MAX),
    bytes_before: Some(u64::MAX),
  };
  [
    size(&status).unwrap(),
    size(&result).unwrap(),
    size(&logs).unwrap(),
  ]
}

// AT-081d276e.52: the largest frame of each answer, with a result's
// inputs at their largest, its SOE version as SHA-256 included, fits the
// smallest budget, which is the power of two that holds it. So the SOE
// version in a result never makes a result at the smallest budget refused
// (ST9bc6d82/081d).
#[test]
fn the_smallest_budget_is_the_power_of_two_that_holds_the_largest_frame_of_each_answer() {
  let frames = largest_frames();
  let largest = frames.into_iter().max().unwrap();
  assert_eq!(
    bytes(Budget::MIN),
    largest.next_power_of_two(),
    "the largest frames of status, result, and logs: {frames:?}"
  );
}

#[test]
fn a_line_count_keeps_each_line_whole_across_chunks_and_counts_a_last_line_with_no_newline() {
  let mut count = LineCount::within(Budget::MIN);
  count.feed(b"one\r\ntw");
  count.feed(b"o\nthree\r");
  count.feed(b"\nfour");
  let lines = count.finish();
  let texts: Vec<&str> = lines.held.iter().map(Untrusted::as_str).collect();
  assert_eq!(texts, ["one", "two", "three", "four"]);
  assert_eq!(lines.total, u64::try_from(texts.len()).unwrap());
  let none = Lines {
    side: Side::Start,
    ..Lines::default()
  };
  assert_eq!(LineCount::within(Budget::MIN).finish(), none);
}

#[test]
fn a_line_longer_than_the_budget_is_counted_and_neither_it_nor_a_later_line_is_kept() {
  let long = "x".repeat(bytes(Budget::MIN) + 1);
  let log = format!("first\n{long}\nlast\n");
  let mut count = LineCount::within(Budget::MIN);
  count.feed(log.as_bytes());
  let lines = count.finish();
  let texts: Vec<&str> = lines.held.iter().map(Untrusted::as_str).collect();
  assert_eq!(texts, ["first"]);
  assert_eq!(lines.total, u64::try_from(log.lines().count()).unwrap());
}

// AT-81f8306a.93: a view from the end keeps the end of the view as one run: a line
// too long to show drops the lines before it. Each line that it holds says
// how many bytes of the log come before it (C11).
#[test]
fn a_tail_window_holds_the_lines_after_the_last_one_too_long_to_show() {
  let long = "x".repeat(bytes(Budget::MIN) + 1);
  let lines = ["a", long.as_str(), "b", "c"];
  let log: String = lines.iter().map(|line| format!("{line}\n")).collect();
  let mut count = LineCount::windowed(Side::End, None, Budget::MIN);
  count.feed(log.as_bytes());
  let held = count.finish();
  let texts: Vec<&str> = held.held.iter().map(Untrusted::as_str).collect();
  let after = 2;
  assert_eq!(texts, lines[after..]);
  assert_eq!(held.total, u64::try_from(lines.len()).unwrap());
  assert_eq!(held.length, u64::try_from(log.len()).unwrap());
  let before: Vec<u64> = (after..lines.len())
    .map(|at| lines[..at].iter().map(|line| line.len() + 1).sum::<usize>())
    .map(|bytes| u64::try_from(bytes).unwrap())
    .collect();
  assert_eq!(held.before, before);
}

/// The lines of a view held whole, from the side `side`.
fn part(texts: &[&str], side: Side) -> Lines {
  Lines {
    held: texts.iter().copied().map(Untrusted::from_text).collect(),
    before: Vec::new(),
    total: u64::try_from(texts.len()).unwrap(),
    side,
    length: 0,
  }
}

// AT-81f8306a.160: a failure's lines from two parts take the bytes of one
// list, each line and a comma between each two (I064ab33). Free bytes that
// hold all the lines, with no comma before the first, show each line, and
// none are left.
#[test]
fn two_parts_whose_lines_fill_the_free_bytes_exactly_show_each_line() {
  let texts = ["boom", "1", "2", "3"];
  let all: Vec<Untrusted> = texts.into_iter().map(Untrusted::from_text).collect();
  let total = u64::try_from(all.len()).unwrap();
  let empty = Shown::<Untrusted>::cut(Vec::new(), total).unwrap();
  let mut free = size(&Shown::all(all.clone())).unwrap() - size(&empty).unwrap();
  let parts = vec![part(&texts[..1], Side::End), part(&texts[1..], Side::End)];

  let shown = shared(parts, &mut free).unwrap();

  assert_eq!(shown.items(), all.as_slice());
  assert_eq!(free, 0);
}

// The view of the TAP lens's lines, which logs cuts to a budget. lens names
// no host (the shape's rule), so these tests of the view are here, on the
// lens's own reads of its fixtures.

/// The text of each line that a view shows.
fn shown_text(view: &Shown<Untrusted>) -> Vec<&str> {
  view.items().iter().map(Untrusted::as_str).collect()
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
  // The host's view of the lens's lines, as logs gives it.
  let view = logs(read_all(output.as_bytes()).held(), false, Budget::MAX).unwrap();
  // The failure's lines: its not ok line and each comment.
  assert_eq!(view.lines.total(), comments as u64 + 1);
  assert!(canonical(&view).unwrap().len() <= max);
  assert!(!view.lines.is_whole());
}

// AT-0ad18fac.1, for AC-0ad18fac.1: one of the five tests on devbin 0.1.36's
// howto run. The other four are in the howto group of lens/tap/tests.rs.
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
      let view = logs(tap.held(), false, budget).unwrap();
      let bytes = canonical(&view).unwrap().len();
      assert!(
        bytes <= budget.bytes() as usize,
        "{name}: {bytes} bytes went over a budget of {}",
        budget.bytes()
      );
      assert_eq!(view.lines.total(), want.len() as u64, "{name}");
      let shown = shown_text(&view.lines);
      assert_eq!(shown, want[..shown.len()], "{name}");
      if !want.is_empty() {
        cut |= !view.lines.is_whole();
        whole |= view.lines.is_whole();
      }
    }
  }
  assert!(
    cut,
    "no failure was cut by a budget, so the cut was not tried"
  );
  assert!(whole, "no failure was shown whole");
}
