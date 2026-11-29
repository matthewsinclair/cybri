use super::*;
use crate::host::{TOOL_TEXT_MAX, TOOLS_MAX};
use crate::job::comlog::Entry;
use crate::job::testdir::{TestDir, spec, step};
use crate::model::TestCounts;
use crate::model::event::{Millis, Timestamp, WorkDigest};
use crate::model::ids::{IdentityName, RepoName, RequestId, Rev, Sha256};
use crate::model::seal::{GateName, SealGate, SealMark, SealRead, SealRow, SealVerdict};
use crate::model::verdict::{Tally, Verdict};
use crate::wire::shown::size;

const AT: Timestamp = Timestamp {
  unix_ms: 1_764_259_200_000,
};

const TOOK: Millis = Millis(5);

fn path(step: u32) -> TaskPath {
  TaskPath::Step { step }
}

/// The record of a job with `steps` steps, whose comlog has its Accepted
/// entry and then `kinds`.
fn record(dir: &TestDir, steps: u32, kinds: Vec<EventKind>) -> Record {
  let steps = (0..steps).map(|_| step("true", &[], None)).collect();
  let spec = spec(dir, steps);
  let accepted = EventKind::Accepted {
    request: RequestId::parse("r1").unwrap(),
    identity: IdentityName::parse("core").unwrap(),
    work: WorkDigest(Sha256::of(b"work")),
    parked: false,
  };
  let entries = (1..)
    .zip(std::iter::once(accepted).chain(kinds))
    .map(|(seq, kind)| Entry { seq, at: AT, kind })
    .collect();
  Record {
    id: spec.job.clone(),
    spec,
    entries,
    torn: None,
  }
}

fn started(step: u32) -> EventKind {
  EventKind::TaskStarted { task: path(step) }
}

fn exited(step: u32, code: i32) -> EventKind {
  EventKind::TaskEnded {
    task: path(step),
    end: TaskEnd::Exited { code },
    took: TOOK,
    counts: None,
    seal: None,
  }
}

fn job_ended(verdict: Verdict) -> EventKind {
  EventKind::JobEnded { verdict }
}

/// The end of a task whose test lens gave `counts`.
fn counted(step: u32, counts: TestCounts) -> EventKind {
  EventKind::TaskEnded {
    task: path(step),
    end: TaskEnd::Exited { code: 1 },
    took: TOOK,
    counts: Some(counts),
    seal: None,
  }
}

fn about() -> About {
  About {
    host: HostName::parse("rhadamanth").unwrap(),
    cybrid: "0.1.0".to_owned(),
    tools: BTreeMap::new(),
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
    task: path(0),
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
  assert_eq!(failed, [path(0)]);
  let paths: Vec<TaskPath> = failures(&job)
    .unwrap()
    .into_iter()
    .map(|(task, _)| task)
    .collect();
  assert_eq!(paths, failed);
  assert_eq!(view.times.started, Some(AT));
  assert_eq!(view.times.ended, None);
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
    path(1),
    vec![Lines {
      held: first.clone(),
      total,
      window: Window::Head,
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
  assert_eq!(failure.task, path(1));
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
        path(step),
        vec![Lines {
          held: vec![line.clone()],
          total: 1,
          window: Window::Head,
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
    window: Window::Head,
    ..Lines::default()
  };
  let view = logs(lines, true, Budget::MIN).unwrap();

  assert!(size(&view).unwrap() <= bytes(Budget::MIN));
  assert_eq!(view.lines.total(), total);
  assert!(!view.lines.is_whole());
}

/// The largest frame of each answer that takes a budget: each id at its
/// MAX, each number at its largest, each list empty with the largest total,
/// and the tools at the policy's cap.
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
      rev: Rev::parse(&"a".repeat(64)).unwrap(),
      work: WorkDigest(Sha256::of(b"work")),
      cybrid: crate::host::VERSION.to_owned(),
      tools,
    },
    times: Times {
      accepted: AT,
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
    window: Window::Head,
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

// AT-81f8306a.93: a tail window keeps the end of the view as one run: a line
// too long to show drops the lines before it. Each line that it holds says
// how many bytes of the log come before it (C11).
#[test]
fn a_tail_window_holds_the_lines_after_the_last_one_too_long_to_show() {
  let long = "x".repeat(bytes(Budget::MIN) + 1);
  let lines = ["a", long.as_str(), "b", "c"];
  let log: String = lines.iter().map(|line| format!("{line}\n")).collect();
  let mut count = LineCount::windowed(Window::Tail, None, Budget::MIN);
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
