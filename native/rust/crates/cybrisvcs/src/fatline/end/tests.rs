//! The tests of the client's end of a wait, with no host: the shape of an
//! end, the order in which it spends its budget, and cc's rule for the jobs
//! of one wait. A part of the acceptance test AT-9a3c7dc3.1, for
//! AC-9a3c7dc3.1. The tests of the calls that wait_end makes, through the
//! MCP server and the command line, are cybri's, with the fake of the
//! facade.
//!
//! Each budget here comes from the sizes of the answer itself, so no test
//! rests on a count of bytes written by hand.

use super::*;
use crate::model::calls::JobNow;
use crate::model::event::{Timestamp, WorkDigest};
use crate::model::ids::{HostName, RepoName, Rev, Sha256, VerbName};
use crate::model::lens::LensName;
use crate::model::result::{Inputs, Times};
use crate::model::state::TaskState;
use crate::model::verdict::Why;
use crate::wire::Untrusted;

/// The bytes that the value takes on the wire, as compact JSON.
fn size<T: Serialize>(value: &T) -> usize {
  serde_json::to_vec(value).unwrap().len()
}

/// The bytes that the items of a list take on the wire, beyond the list's
/// frame with no items.
fn items_bytes<T: Serialize>(list: &Shown<T>) -> usize {
  size(list) - size(&Shown::<()>::cut(Vec::new(), list.total()).unwrap())
}

/// A budget of these bytes.
fn budget(bytes: usize) -> Budget {
  Budget::new(u32::try_from(bytes).unwrap()).unwrap()
}

/// The first `items` of a list of `total`.
fn cut<T>(items: Vec<T>, total: u64) -> Shown<T> {
  Shown::cut(items, total).unwrap()
}

/// The job of this id.
fn job(id: &str) -> JobId {
  JobId::parse(id).unwrap()
}

/// The path of step `step`.
fn step(step: u32) -> TaskPath {
  TaskPath::Step { step }
}

/// TAP's counts of a task: its planned tests, and those that were ok, not
/// ok, and skipped.
fn counts(ok: u64, not_ok: u64, skipped: u64) -> TestCounts {
  TestCounts {
    planned: Some(ok + not_ok + skipped),
    ok,
    not_ok,
    skipped,
    ..TestCounts::default()
  }
}

/// A job as a test builds it: its tasks, and the failures of its first
/// tasks.
#[derive(Clone)]
struct Job {
  id: &'static str,
  /// The count of its tasks.
  tasks: u32,
  /// The lines of each failure: one failure for each item, on the first
  /// tasks.
  failures: Vec<usize>,
}

impl Job {
  /// A job of `tasks` tasks that each passed.
  fn passed(id: &'static str, tasks: u32) -> Job {
    Job {
      id,
      tasks,
      failures: Vec::new(),
    }
  }

  /// A job of `tasks` tasks whose first tasks failed, with these lines
  /// each.
  fn failed(id: &'static str, tasks: u32, failures: &[usize]) -> Job {
    Job {
      id,
      tasks,
      failures: failures.to_vec(),
    }
  }

  /// True if the task at `at` failed.
  fn fails(&self, at: u32) -> bool {
    usize::try_from(at).unwrap() < self.failures.len()
  }

  /// The host's read of the job, with each list whole.
  fn read(&self) -> Read {
    let rows: Vec<TaskStatus> = (0..self.tasks)
      .map(|at| TaskStatus {
        task: step(at),
        state: TaskState::Ended,
        end: Some(TaskEnd::Exited {
          code: i32::from(self.fails(at)),
        }),
        took: Some(Millis(u64::from(at) + 100)),
        tests: Some(if self.fails(at) {
          counts(2, 1, 0)
        } else {
          counts(3, 0, 0)
        }),
        seal: None,
      })
      .collect();
    let reasons: Vec<Reason> = (0..self.tasks)
      .filter(|at| self.fails(*at))
      .map(|at| Reason {
        task: step(at),
        why: Why::NotOk { count: 1 },
      })
      .collect();
    let failures: Vec<Failure> = self
      .failures
      .iter()
      .enumerate()
      .map(|(at, lines)| Failure {
        task: step(u32::try_from(at).unwrap()),
        verb: VerbName::parse("test bats").unwrap(),
        args: vec![format!("tests/t{at}.bats")],
        end: TaskEnd::Exited { code: 1 },
        lines: Shown::all(
          (0..*lines)
            .map(|line| {
              Untrusted::from_text(&format!("not ok {line} - a test of file {at} that fails"))
            })
            .collect(),
        ),
      })
      .collect();
    let fail = u64::try_from(self.failures.len()).unwrap();
    let planned = u64::from(self.tasks);
    let result = JobResult {
      job: job(self.id),
      state: JobState::Ended,
      verdict: Some(if fail > 0 {
        Verdict::Fail
      } else {
        Verdict::Pass
      }),
      tally: Tally {
        planned,
        pass: planned - fail,
        fail,
        ..Tally::default()
      },
      tests: Some(counts(3 * planned - fail, fail, 0)),
      reasons: Shown::all(reasons),
      failures: Shown::all(failures),
      inputs: Inputs {
        host: HostName::parse("host-1").unwrap(),
        repo: RepoName::parse("devbin").unwrap(),
        rev: Rev::parse(&"a".repeat(40)).unwrap(),
        work: WorkDigest(Sha256::of(b"work")),
        cybrid: "0.1.0".to_owned(),
        tools: std::collections::BTreeMap::new(),
      },
      times: Times {
        accepted: Timestamp { unix_ms: 0 },
        admitted: None,
        workspace_ready: None,
        started: None,
        ended: None,
      },
    };
    let status = JobStatus {
      job: job(self.id),
      state: JobState::Ended,
      lenses: Shown::all(vec![Some(LensName::Tap); rows.len()]),
      tasks: Shown::all(rows),
    };
    Read { status, result }
  }
}

/// The wait's own answer for these jobs, each ended.
fn ended(jobs: &[&Job]) -> Waited {
  Waited {
    jobs: jobs
      .iter()
      .map(|each| JobNow {
        job: job(each.id),
        state: JobState::Ended,
      })
      .collect(),
    bound_passed: false,
  }
}

/// The end of these ended jobs within `budget`, which the test checks the
/// answer never passes.
fn end_of(jobs: &[&Job], budget: Budget) -> WaitEnd {
  let reads: Vec<Read> = jobs.iter().map(|each| each.read()).collect();
  let answer = end(ended(jobs), &reads, budget).unwrap();
  let bytes = usize::try_from(budget.bytes()).unwrap();
  assert!(
    size(&answer) <= bytes,
    "{} bytes over a budget of {bytes}",
    size(&answer)
  );
  answer
}

/// The end of the job at `at` of an answer.
fn end_at(answer: &WaitEnd, at: usize) -> &End {
  answer.jobs[at].end.as_ref().unwrap()
}

/// The failures of an end, each with its lines left out.
fn framed_failures(end: &End) -> Shown<Failure> {
  let framed = end
    .failures
    .items()
    .iter()
    .map(|failure| Failure {
      lines: cut(Vec::new(), failure.lines.total()),
      ..failure.clone()
    })
    .collect();
  cut(framed, end.failures.total())
}

/// The bytes that the lines of each failure of an end take, beyond the
/// frames of their lists.
fn lines_bytes(end: &End) -> usize {
  end
    .failures
    .items()
    .iter()
    .map(|failure| items_bytes(&failure.lines))
    .sum()
}

/// The bytes that the reasons, the failures, and their lines of an end take
/// beyond their frames.
fn part_two(end: &End) -> usize {
  items_bytes(&end.reasons) + items_bytes(&end.failures)
}

/// The lines of each failure that an end shows.
fn lines_shown(end: &End) -> Vec<u64> {
  end
    .failures
    .items()
    .iter()
    .map(|failure| failure.lines.shown())
    .collect()
}

/// The answer with each list of each end empty: the part that is never cut.
fn never_cut(answer: &WaitEnd) -> WaitEnd {
  let mut frame = answer.clone();
  for end in frame.jobs.iter_mut().filter_map(|job| job.end.as_mut()) {
    end.reasons = cut(Vec::new(), end.reasons.total());
    end.failures = cut(Vec::new(), end.failures.total());
    end.tasks = cut(Vec::new(), end.tasks.total());
  }
  frame
}

#[test]
fn an_end_holds_what_the_host_gave_in_the_order_of_a_result_and_each_list_is_whole_when_it_fits() {
  let failed = Job::failed("j1", 4, &[3, 2]);
  let read = failed.read();
  let answer = end_of(&[&failed], Budget::MAX);
  assert_eq!(answer.task_columns, Some(TaskColumns));
  assert!(!answer.bound_passed);
  let one = &answer.jobs[0];
  assert_eq!((&one.job, one.state), (&job("j1"), JobState::Ended));
  let end = one.end.as_ref().unwrap();
  assert_eq!(Some(end.verdict), read.result.verdict);
  assert_eq!(end.tally, read.result.tally);
  assert_eq!(end.tests, read.result.tests);
  assert_eq!(end.reasons, read.result.reasons);
  assert_eq!(end.failures, read.result.failures);
  let rows: Vec<TaskRow> = read.status.tasks.items().iter().map(TaskRow::of).collect();
  assert_eq!(end.tasks, Shown::all(rows));
  let wire = serde_json::to_value(&answer).unwrap();
  let keys: Vec<&String> = wire["jobs"][0]["end"].as_object().unwrap().keys().collect();
  assert_eq!(
    keys,
    ["verdict", "tally", "tests", "reasons", "failures", "tasks"]
  );
}

#[test]
fn a_row_is_its_task_s_values_in_the_order_of_the_columns_with_null_for_counts_that_it_has_not() {
  let full = TaskStatus {
    task: TaskPath::Item { step: 1, item: 3 },
    state: TaskState::Ended,
    end: Some(TaskEnd::Exited { code: 0 }),
    took: Some(Millis(812)),
    tests: Some(TestCounts {
      planned: Some(9),
      ok: 6,
      not_ok: 1,
      skipped: 2,
      todo: 3,
      ..TestCounts::default()
    }),
    seal: None,
  };
  let wire = serde_json::to_value(TaskRow::of(&full)).unwrap();
  let values = wire.as_array().unwrap();
  assert_eq!(values.len(), TASK_COLUMNS.len());
  let named: Vec<(&str, &serde_json::Value)> = TASK_COLUMNS.iter().copied().zip(values).collect();
  assert_eq!(
    named,
    [
      ("task", &serde_json::json!("1.3")),
      ("end", &serde_json::json!({ "exited": { "code": 0 } })),
      ("took_ms", &serde_json::json!(812)),
      ("planned", &serde_json::json!(9)),
      ("ok", &serde_json::json!(6)),
      ("not_ok", &serde_json::json!(1)),
      ("skipped", &serde_json::json!(2)),
      ("todo", &serde_json::json!(3)),
    ]
  );
  let none = TaskStatus {
    tests: None,
    ..full.clone()
  };
  let wire = serde_json::to_value(TaskRow::of(&none)).unwrap();
  let counted = TASK_COLUMNS
    .iter()
    .position(|name| *name == "planned")
    .unwrap();
  assert!(
    wire.as_array().unwrap()[counted..]
      .iter()
      .all(serde_json::Value::is_null),
    "{wire}"
  );
  let no_plan = TaskStatus {
    tests: Some(TestCounts {
      planned: None,
      ..full.tests.unwrap()
    }),
    ..full
  };
  let wire = serde_json::to_value(TaskRow::of(&no_plan)).unwrap();
  let values = wire.as_array().unwrap();
  assert!(values[counted].is_null(), "{wire}");
  assert!(
    values[counted + 1..].iter().all(serde_json::Value::is_u64),
    "{wire}"
  );
}

#[test]
fn the_end_of_a_wait_reads_back_as_it_was_written_and_its_columns_only_as_they_are() {
  let failed = Job::failed("j1", 3, &[2]);
  let answer = end_of(&[&failed], Budget::MAX);
  let line = serde_json::to_string(&answer).unwrap();
  assert_eq!(serde_json::from_str::<WaitEnd>(&line).unwrap(), answer);
  let mut wire = serde_json::to_value(&answer).unwrap();
  wire["task_columns"][0] = serde_json::json!("path");
  assert!(
    serde_json::from_value::<WaitEnd>(wire).is_err(),
    "other columns were taken"
  );
}

#[test]
fn a_job_that_has_not_ended_has_no_end_and_needs_no_read() {
  let waited = Waited {
    jobs: vec![JobNow {
      job: job("j1"),
      state: JobState::Running,
    }],
    bound_passed: true,
  };
  let answer = end(waited, &[], Budget::DEFAULT).unwrap();
  assert_eq!(answer.jobs[0].end, None);
  assert_eq!(answer.task_columns, None);
  assert!(answer.bound_passed);
  let wire = serde_json::to_value(&answer).unwrap();
  assert_eq!(
    wire,
    serde_json::json!({ "jobs": [{ "job": "j1", "state": "running" }], "bound_passed": true })
  );
}

#[test]
fn an_ended_job_with_no_read_is_an_error() {
  let failed = Job::failed("j1", 2, &[1]);
  let refused = end(ended(&[&failed]), &[], Budget::MAX);
  assert!(
    matches!(refused, Err(EndError::Unread { .. })),
    "{refused:?}"
  );
}

#[test]
fn an_ended_job_whose_result_has_no_verdict_is_an_error() {
  let failed = Job::failed("j1", 2, &[1]);
  let mut read = failed.read();
  read.result.verdict = None;
  let refused = end(ended(&[&failed]), &[read], Budget::MAX);
  assert!(
    matches!(refused, Err(EndError::NoVerdict { .. })),
    "{refused:?}"
  );
}

#[test]
fn a_small_budget_cuts_the_rows_first_and_keeps_the_verdict_the_tally_and_each_failure() {
  let failed = Job::failed("j1", 80, &[2, 2]);
  let whole = end_of(&[&failed], Budget::MAX);
  let all = end_at(&whole, 0);
  let answer = end_of(
    &[&failed],
    budget(size(&whole) - items_bytes(&all.tasks) / 2),
  );
  let end = end_at(&answer, 0);
  assert_eq!(
    (end.verdict, end.tally, end.tests),
    (all.verdict, all.tally, all.tests)
  );
  assert_eq!(end.reasons, all.reasons);
  assert_eq!(end.failures, all.failures);
  assert!(!end.tasks.is_whole(), "{:?}", end.tasks);
  assert!(end.tasks.shown() > 0, "{:?}", end.tasks);
}

#[test]
fn the_lines_are_cut_after_the_rows_and_before_the_failures() {
  let failed = Job::failed("j1", 8, &[30, 30]);
  let whole = end_of(&[&failed], Budget::MAX);
  let all = end_at(&whole, 0);
  let bytes = size(&whole) - items_bytes(&all.tasks) - lines_bytes(all) / 2;
  let answer = end_of(&[&failed], budget(bytes));
  let end = end_at(&answer, 0);
  assert_eq!(end.reasons, all.reasons);
  assert_eq!(framed_failures(end), framed_failures(all));
  let shown: u64 = lines_shown(end).iter().sum();
  let total: u64 = lines_shown(all).iter().sum();
  assert!(shown > 0 && shown < total, "{shown} of {total} lines");
  assert!(!end.tasks.is_whole(), "{:?}", end.tasks);
}

#[test]
fn the_failures_are_cut_before_the_reasons() {
  let failed = Job::failed("j1", 30, &[1; 30]);
  let whole = end_of(&[&failed], Budget::MAX);
  let all = end_at(&whole, 0);
  let bytes = size(&whole)
    - items_bytes(&all.tasks)
    - lines_bytes(all)
    - items_bytes(&framed_failures(all)) / 2;
  let answer = end_of(&[&failed], budget(bytes));
  let end = end_at(&answer, 0);
  assert_eq!(end.reasons, all.reasons);
  assert!(
    end.failures.shown() > 0 && !end.failures.is_whole(),
    "{:?}",
    end.failures
  );
}

#[test]
fn an_end_keeps_the_host_s_total_of_a_list_that_the_host_cut() {
  let failed = Job::failed("j1", 5, &[4, 4]);
  let mut read = failed.read();
  let more = 3;
  read.result.reasons = cut(
    read.result.reasons.items()[..1].to_vec(),
    read.result.reasons.total() + more,
  );
  let mut failures = read.result.failures.items()[..1].to_vec();
  let lines_total = failures[0].lines.total() + more;
  failures[0].lines = cut(failures[0].lines.items()[..2].to_vec(), lines_total);
  read.result.failures = cut(failures, read.result.failures.total() + more);
  read.status.tasks = cut(
    read.status.tasks.items()[..2].to_vec(),
    read.status.tasks.total() + more,
  );
  let answer = end(ended(&[&failed]), &[read.clone()], Budget::MAX).unwrap();
  let end = end_at(&answer, 0);
  let host = &read.result;
  assert_eq!(
    (end.reasons.shown(), end.reasons.total()),
    (host.reasons.shown(), host.reasons.total())
  );
  assert_eq!(
    (end.failures.shown(), end.failures.total()),
    (host.failures.shown(), host.failures.total())
  );
  let (lines, held) = (
    &end.failures.items()[0].lines,
    &host.failures.items()[0].lines,
  );
  assert_eq!((lines.shown(), lines.total()), (held.shown(), held.total()));
  assert_eq!(
    (end.tasks.shown(), end.tasks.total()),
    (read.status.tasks.shown(), read.status.tasks.total())
  );
}

#[test]
fn a_budget_that_cannot_hold_each_verdict_and_tally_is_refused_and_the_default_for_the_jobs_holds_them()
 {
  let ids = ["j1", "j2", "j3", "j4", "j5", "j6", "j7", "j8", "j9"];
  let jobs: Vec<Job> = ids
    .into_iter()
    .map(|id| Job::failed(id, 20, &[5]))
    .collect();
  let all: Vec<&Job> = jobs.iter().collect();
  let frame = size(&never_cut(&end_of(&all, Budget::MAX)));
  let small = usize::try_from(Budget::MIN.bytes()).unwrap();
  assert!(
    frame > small,
    "the jobs' frame of {frame} bytes fits {small}"
  );
  let reads: Vec<Read> = all.iter().map(|each| each.read()).collect();
  let refused = end(ended(&all), &reads, Budget::MIN);
  assert!(
    matches!(refused, Err(EndError::NoRoom { frame: said, budget }) if said == frame && budget == small),
    "{refused:?}"
  );
  let answer = end_of(&all, default_budget(all.len()));
  assert!(answer.jobs.iter().all(|each| each.end.is_some()));
}

#[test]
fn the_failures_of_two_jobs_that_need_more_than_their_share_get_equal_shares() {
  let one = Job::failed("j1", 2, &[40]);
  let two = Job::failed("j2", 2, &[40]);
  let whole = end_of(&[&one, &two], Budget::MAX);
  let answer = end_of(
    &[&one, &two],
    budget(size(&whole) - part_two(end_at(&whole, 0))),
  );
  let (first, second) = (end_at(&answer, 0), end_at(&answer, 1));
  assert_eq!(lines_shown(first), lines_shown(second));
  assert!(lines_shown(first)[0] > 0, "{:?}", lines_shown(first));
  assert!(!first.failures.items()[0].lines.is_whole());
}

#[test]
fn a_job_that_needs_less_than_its_share_leaves_the_rest_to_the_others() {
  let big = Job::failed("j2", 2, &[40]);
  let even = end_of(&[&Job::failed("j1", 2, &[40]), &big], Budget::MAX);
  let tight = budget(size(&even) - part_two(end_at(&even, 0)));
  let beside_big = end_of(&[&Job::failed("j1", 2, &[40]), &big], tight);
  let small = Job::failed("j1", 2, &[1]);
  let beside_small = end_of(&[&small, &big], tight);
  assert!(
    end_at(&beside_small, 0).failures.items()[0]
      .lines
      .is_whole()
  );
  assert!(
    part_two(end_at(&beside_small, 1)) > part_two(end_at(&beside_big, 1)),
    "{:?} lines beside a small job, {:?} beside a big one",
    lines_shown(end_at(&beside_small, 1)),
    lines_shown(end_at(&beside_big, 1))
  );
}

#[test]
fn the_rows_of_the_jobs_take_the_bytes_that_are_left_in_the_order_of_the_wait() {
  let one = Job::passed("j1", 30);
  let two = Job::passed("j2", 30);
  let whole = end_of(&[&one, &two], Budget::MAX);
  let rows = items_bytes(&end_at(&whole, 1).tasks);
  let answer = end_of(&[&one, &two], budget(size(&whole) - rows / 2));
  assert!(
    end_at(&answer, 0).tasks.is_whole(),
    "{:?}",
    end_at(&answer, 0).tasks
  );
  let second = &end_at(&answer, 1).tasks;
  assert!(!second.is_whole() && second.shown() > 0, "{second:?}");
}

#[test]
fn a_wait_s_default_budget_is_the_default_for_each_job_and_at_most_the_largest() {
  let each = Budget::DEFAULT.bytes();
  assert_eq!(default_budget(1), Budget::DEFAULT);
  assert_eq!(default_budget(0), Budget::DEFAULT);
  let some = 3;
  assert_eq!(
    default_budget(usize::try_from(some).unwrap()).bytes(),
    some * each
  );
  let past = usize::try_from(Budget::MAX.bytes() / each + 1).unwrap();
  assert_eq!(default_budget(past), Budget::MAX);
  assert_eq!(default_budget(usize::MAX), Budget::MAX);
}
