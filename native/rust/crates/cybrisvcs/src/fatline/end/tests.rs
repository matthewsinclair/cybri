//! The tests of the client's end of a wait, with no host: the shape of an
//! end, the order in which it spends its budget, and cc's rule for the jobs
//! of one wait. A part of the acceptance test AT-9a3c7dc3.1, for
//! AC-9a3c7dc3.1. Where the end needs the host's cut of a job, the tests
//! take it from fatline's fake, which cuts as a host does. One test drives
//! wait_end through serve and the fake, for its second call of result. The
//! tests of the calls that wait_end makes, through the MCP server and the
//! command line, are cybri's, with the fake of the facade.
//!
//! Each budget here comes from the sizes of the answer itself, so no test
//! rests on a count of bytes written by hand.

use std::collections::BTreeMap;

use super::*;
use crate::fatline::testing::{Fake, client_peer, cut_result, serving};
use crate::host::view;
use crate::job::testdir::{TestDir, about, exited, job_ended, record, started, step_path};
use crate::model::calls::{JobNow, Side, Until};
use crate::model::event::{Timestamp, WorkDigest};
use crate::model::ids::{HostName, RepoName, Rev, Sha256, VerbName};
use crate::model::lens::LensName;
use crate::model::lines::Lines;
use crate::model::result::{Inputs, Times};
use crate::model::state::TaskState;
use crate::model::verdict::Why;
use crate::model::work::Seconds;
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
        soe: None,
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

/// The end of these ended jobs within `budget`, as wait_end makes it, which
/// the test checks the answer never passes.
fn end_of(jobs: &[&Job], budget: Budget) -> WaitEnd {
  let reads: Vec<Read> = jobs.iter().map(|each| each.read()).collect();
  let answer = end(
    ended(jobs),
    &reads,
    &cuts(&ended(jobs), &reads, budget),
    budget,
  )
  .unwrap();
  let bytes = usize::try_from(budget.bytes()).unwrap();
  assert!(
    size(&answer) <= bytes,
    "{} bytes over a budget of {bytes}",
    size(&answer)
  );
  answer
}

/// The host's result of each job that rereads names, at the budget that it
/// names, as fatline's fake cuts a result.
fn cuts(waited: &Waited, reads: &[Read], budget: Budget) -> Vec<JobResult> {
  rereads(waited, reads, budget)
    .unwrap()
    .iter()
    .map(|view| cut_result(&read_of(reads, &view.job).unwrap().result, view.budget))
    .collect()
}

/// The bytes of a budget.
fn bytes_of(budget: Budget) -> usize {
  usize::try_from(budget.bytes()).unwrap()
}

/// The result with its reasons and its failures empty, as the host measures
/// it before it puts them in.
fn emptied(result: &JobResult) -> JobResult {
  JobResult {
    reasons: cut(Vec::new(), result.reasons.total()),
    failures: cut(Vec::new(), result.failures.total()),
    ..result.clone()
  }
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
  let answer = end(waited, &[], &[], Budget::DEFAULT).unwrap();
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
  let refused = end(ended(&[&failed]), &[], &[], Budget::MAX);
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
  let refused = end(ended(&[&failed]), &[read], &[], Budget::MAX);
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
  let answer = end(ended(&[&failed]), &[read.clone()], &[], Budget::MAX).unwrap();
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
  let refused = end(ended(&all), &reads, &[], Budget::MIN);
  assert!(
    matches!(refused, Err(EndError::NoRoom { frame: said, budget }) if said == frame && budget == small),
    "{refused:?}"
  );
  let answer = end_of(&all, default_budget(all.len()));
  assert!(answer.jobs.iter().all(|each| each.end.is_some()));
}

#[test]
fn the_failures_of_two_jobs_that_need_more_than_their_share_get_equal_shares() {
  let one = Job::failed("j1", 2, &[120]);
  let two = Job::failed("j2", 2, &[120]);
  let whole = end_of(&[&one, &two], Budget::MAX);
  let tight = budget(size(&whole) - part_two(end_at(&whole, 0)));
  let reads = [one.read(), two.read()];
  let asked: Vec<JobId> = rereads(&ended(&[&one, &two]), &reads, tight)
    .unwrap()
    .into_iter()
    .map(|view| view.job)
    .collect();
  assert_eq!(asked, [job("j1"), job("j2")]);
  let answer = end_of(&[&one, &two], tight);
  let (first, second) = (end_at(&answer, 0), end_at(&answer, 1));
  assert_eq!(lines_shown(first), lines_shown(second));
  assert!(lines_shown(first)[0] > 0, "{:?}", lines_shown(first));
  assert!(!first.failures.items()[0].lines.is_whole());
}

#[test]
fn a_job_that_needs_less_than_its_share_leaves_the_rest_to_the_others() {
  let big = Job::failed("j2", 2, &[120]);
  let even = end_of(&[&Job::failed("j1", 2, &[120]), &big], Budget::MAX);
  let tight = budget(size(&even) - part_two(end_at(&even, 0)));
  let beside_big = end_of(&[&Job::failed("j1", 2, &[120]), &big], tight);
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

/// A budget at which the part 2 of `failed`'s end needs more than its share:
/// the bytes of its whole end at the largest budget, less its rows and half
/// of its lines.
fn short_of(failed: &Job) -> Budget {
  let whole = end_of(&[failed], Budget::MAX);
  let all = end_at(&whole, 0);
  budget(size(&whole) - items_bytes(&all.tasks) - lines_bytes(all) / 2)
}

/// The acceptance test AT-81f8306a.135, for I8793d68: a job whose part 2
/// needs more than its share is read again at the budget that leaves the
/// host exactly that share, and a job whose part fits its share is not.
#[test]
fn a_job_whose_failures_need_more_than_their_share_is_read_again_at_the_budget_that_leaves_the_host_its_share()
 {
  let failed = Job::failed("j1", 4, &[200]);
  let read = failed.read();
  let short = short_of(&failed);
  let views = rereads(&ended(&[&failed]), std::slice::from_ref(&read), short).unwrap();
  let frame = size(&never_cut(&end_of(&[&failed], Budget::MAX)));
  let share = bytes_of(short) - frame;
  let at = budget(size(&emptied(&read.result)) + share);
  assert_eq!(
    views,
    [JobView {
      job: job("j1"),
      budget: at
    }]
  );
  let none = rereads(&ended(&[&failed]), &[read], Budget::MAX).unwrap();
  assert!(none.is_empty(), "{none:?}");
}

/// The acceptance test AT-81f8306a.136, for I8793d68: the end of a job that
/// the host cut to its share shows the host's reasons and failures whole, so
/// the last line that the host kept of a failure stays.
#[test]
fn the_end_of_a_job_that_the_host_cut_to_its_share_shows_what_the_host_kept() {
  let failed = Job::failed("j1", 4, &[200]);
  let read = failed.read();
  let short = short_of(&failed);
  let views = rereads(&ended(&[&failed]), std::slice::from_ref(&read), short).unwrap();
  let host = cut_result(&read.result, views[0].budget);
  let answer = end(
    ended(&[&failed]),
    std::slice::from_ref(&read),
    std::slice::from_ref(&host),
    short,
  )
  .unwrap();
  assert!(size(&answer) <= bytes_of(short), "{} bytes", size(&answer));
  let end = end_at(&answer, 0);
  assert_eq!(
    (&end.reasons, &end.failures),
    (&host.reasons, &host.failures)
  );
  let lines = &end.failures.items()[0].lines;
  assert!(lines.shown() > 0 && !lines.is_whole(), "{lines:?}");
  let last = read.result.failures.items()[0].lines.items().last();
  assert_eq!(lines.items().last(), last);
}

/// The acceptance test AT-81f8306a.137, for I8793d68: a failure with no lens
/// and two streams, each with more lines than the share holds, through the
/// host's own cut. The end shows the lines of the host's result at the
/// budget that rereads names, and the last line of each stream stays.
#[test]
fn the_end_of_a_failure_with_two_streams_shows_the_host_s_cut_with_the_last_line_of_each() {
  let dir = TestDir::new("end-two-streams");
  let kinds = vec![started(0), exited(0, 1), job_ended(Verdict::Fail)];
  let job = record(&dir, 1, kinds);
  let stream = |name: &str| Lines {
    held: (0..200)
      .map(|at| Untrusted::from_text(&format!("{name} line {at}")))
      .collect(),
    total: 200,
    side: Side::End,
    ..Lines::default()
  };
  let parts = vec![stream("stderr"), stream("stdout")];
  let lines = BTreeMap::from([(step_path(0), parts.clone())]);
  let host =
    |budget: Budget| view::result(&job, JobState::Ended, &about(), lines.clone(), budget).unwrap();
  let read = Read {
    status: view::status(&job, JobState::Ended, Budget::MAX).unwrap(),
    result: host(Budget::MAX),
  };
  let waited = Waited {
    jobs: vec![JobNow {
      job: job.id.clone(),
      state: JobState::Ended,
    }],
    bound_passed: false,
  };
  // Twice the smallest budget, so that the share of the job leaves the host
  // a budget.
  let within = budget(2 * bytes_of(Budget::MIN));
  let views = rereads(&waited, std::slice::from_ref(&read), within).unwrap();
  let cut = host(views[0].budget);
  let answer = end(
    waited,
    std::slice::from_ref(&read),
    std::slice::from_ref(&cut),
    within,
  )
  .unwrap();
  let shown = &end_at(&answer, 0).failures.items()[0].lines;
  assert_eq!(shown, &cut.failures.items()[0].lines);
  assert!(!shown.is_whole(), "{shown:?}");
  let lasts: Vec<&Untrusted> = parts.iter().filter_map(|part| part.held.last()).collect();
  assert!(
    lasts.iter().all(|last| shown.items().contains(last)),
    "{shown:?}"
  );
}

/// The acceptance test AT-81f8306a.138, for I8793d68: when the budget that
/// leaves the host a job's share is under the smallest budget, the end asks
/// the host for nothing more. It cuts the reasons and the failures as the
/// host does, and shows each failure's lines empty, with their total.
#[test]
fn a_share_that_no_budget_leaves_the_host_shows_each_failure_with_its_lines_empty() {
  let ids = ["j1", "j2", "j3", "j4"];
  let jobs: Vec<Job> = ids
    .into_iter()
    .map(|id| Job::failed(id, 2, &[60]))
    .collect();
  let all: Vec<&Job> = jobs.iter().collect();
  let reads: Vec<Read> = all.iter().map(|each| each.read()).collect();
  let whole = end_of(&all, Budget::MAX);
  let under = bytes_of(Budget::MIN) - size(&emptied(&reads[0].result)) - 1;
  assert!(
    part_two(end_at(&whole, 0)) > under,
    "a job's part fits a share of {under} bytes"
  );
  let short = budget(size(&never_cut(&whole)) + under * all.len());
  let views = rereads(&ended(&all), &reads, short).unwrap();
  assert!(views.is_empty(), "{views:?}");
  let answer = end(ended(&all), &reads, &[], short).unwrap();
  assert!(size(&answer) <= bytes_of(short), "{} bytes", size(&answer));
  let shown: Vec<Framed<'_>> = answer
    .jobs
    .iter()
    .filter_map(|each| each.end.as_ref())
    .map(|end| (&end.reasons, counts_of_lines(&end.failures)))
    .collect();
  let held: Vec<Framed<'_>> = reads
    .iter()
    .map(|read| {
      let lines: Vec<(u64, u64)> = read
        .result
        .failures
        .items()
        .iter()
        .map(|failure| (0, failure.lines.total()))
        .collect();
      (&read.result.reasons, lines)
    })
    .collect();
  assert_eq!(shown, held);
}

/// The reasons of an end, and the count shown and the total of the lines of
/// each of its failures.
type Framed<'a> = (&'a Shown<Reason>, Vec<(u64, u64)>);

/// The count shown and the total of the lines of each failure of a list.
fn counts_of_lines(failures: &Shown<Failure>) -> Vec<(u64, u64)> {
  failures
    .items()
    .iter()
    .map(|failure| (failure.lines.shown(), failure.lines.total()))
    .collect()
}

/// The acceptance test AT-81f8306a.139, for I8793d68: a job whose part fits
/// its share keeps each line that the host kept of a list that the host
/// cut, also when the list's total has more digits than its count shown.
#[test]
fn a_job_that_fits_its_share_keeps_each_line_that_the_host_kept_of_a_list_that_it_cut() {
  let failed = Job::failed("j1", 2, &[9]);
  let mut read = failed.read();
  let mut failures = read.result.failures.items().to_vec();
  // A total with one digit more than the count of the lines shown.
  let total = failures[0].lines.total() * 10;
  failures[0].lines = cut(failures[0].lines.items().to_vec(), total);
  read.result.failures = cut(failures, read.result.failures.total());
  let answer = end(ended(&[&failed]), &[read.clone()], &[], Budget::MAX).unwrap();
  assert_eq!(end_at(&answer, 0).failures, read.result.failures);
}

/// The acceptance test AT-81f8306a.140, for I8793d68: wait_end reads the
/// result of a job whose failure needs more than its share once more, at
/// the budget that rereads names, and the end shows what the host gave at
/// that budget, with the last line of the failure.
#[test]
fn a_wait_reads_the_result_again_at_the_share_of_a_job_whose_failure_needs_more() {
  let fake = Fake::default();
  fake.give_verdict(Some(Verdict::Fail));
  let lines: Vec<Untrusted> = (0..200)
    .map(|at| Untrusted::from_text(&format!("line {at} of the log of a run that failed")))
    .collect();
  fake.give_failure(lines.clone());
  let wait = Wait {
    jobs: vec![job("j1")],
    until: Until::All,
    bound: Seconds(60),
  };
  // Twice the smallest budget, so that the share of the job leaves the host
  // a budget.
  let within = budget(2 * bytes_of(Budget::MIN));
  let mut answer = None;
  serving(&fake, 1, |connector| {
    let mut client = Client::over(connector.stream(), &client_peer()).unwrap();
    answer = Some(wait_end(&mut client, &wait, within).unwrap());
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [
      Method::Hello,
      Method::Wait,
      Method::Status,
      Method::Result,
      Method::Result
    ]
  );
  let again = fake.calls().pop().unwrap();
  let view: JobView = serde_json::from_value(again.params).unwrap();
  let host: JobResult = serde_json::from_value(again.result.unwrap()).unwrap();
  assert!(view.budget < Budget::MAX, "{view:?}");
  let answer = answer.unwrap();
  let end = end_at(&answer, 0);
  assert_eq!(end.failures, host.failures);
  let shown = &end.failures.items()[0].lines;
  assert!(!shown.is_whole(), "{shown:?}");
  assert_eq!(shown.items().last(), lines.last());
}

/// The acceptance test AT-81f8306a.141, for I8793d68: an end that needs the
/// host's result of a job at its share, and has none, is an error that
/// names the job.
#[test]
fn an_end_with_no_cut_of_a_job_that_needs_one_is_an_error() {
  let failed = Job::failed("j1", 4, &[200]);
  let refused = end(ended(&[&failed]), &[failed.read()], &[], short_of(&failed));
  assert!(
    matches!(&refused, Err(EndError::Uncut { job: named }) if *named == job("j1")),
    "{refused:?}"
  );
}

/// The acceptance test AT-81f8306a.142, for I8793d68: a result of the host at
/// a share that takes more than the share is an error, so the end never
/// passes its budget.
#[test]
fn a_cut_that_takes_more_than_its_share_is_an_error() {
  let failed = Job::failed("j1", 4, &[200]);
  let read = failed.read();
  let refused = end(
    ended(&[&failed]),
    std::slice::from_ref(&read),
    std::slice::from_ref(&read.result),
    short_of(&failed),
  );
  assert!(
    matches!(&refused, Err(EndError::OverRoom { job: named, .. }) if *named == job("j1")),
    "{refused:?}"
  );
}

/// The acceptance test AT-81f8306a.147, for I008b712: each column of a task
/// row is the name of a field of the task's status or of its test counts, as
/// serde writes them, and the row's value in that column is that field's.
#[test]
fn each_task_column_is_a_field_of_a_task_s_status_or_counts_as_serde_writes_it() {
  let status = TaskStatus {
    task: TaskPath::Item { step: 1, item: 3 },
    state: TaskState::Ended,
    end: Some(TaskEnd::Exited { code: 1 }),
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
  let fields = serde_json::to_value(&status).unwrap();
  let counts = serde_json::to_value(status.tests).unwrap();
  let model: Vec<serde_json::Value> = TASK_COLUMNS
    .iter()
    .map(|column| {
      fields
        .get(*column)
        .or_else(|| counts.get(*column))
        .cloned()
        .unwrap_or_else(|| panic!("{column} is a field of neither the status nor its counts"))
    })
    .collect();
  let row = serde_json::to_value(TaskRow::of(&status)).unwrap();
  assert_eq!(row, serde_json::Value::Array(model));
}

/// The acceptance test AT-0d4c4793.2, for AC-0d4c4793.1 (Id5e5e97):
/// a task row's schema is the list that is on the wire. It has
/// one value for each name of TASK_COLUMNS, in its order, each titled by its
/// name and described by the doc of its field, so the words of a tool on a
/// row come from those docs.
#[test]
fn a_row_s_schema_is_its_list_on_the_wire_with_each_value_titled_by_its_column() {
  let schema = crate::wire::schema::schema_of::<TaskRow>();
  assert_eq!(schema["type"], serde_json::json!("array"), "{schema}");
  let values = schema["prefixItems"].as_array().unwrap();
  let titles: Vec<&str> = values
    .iter()
    .map(|value| value["title"].as_str().unwrap())
    .collect();
  assert_eq!(titles, TASK_COLUMNS);
  for value in values {
    let doc = value["description"].as_str().unwrap_or_default();
    assert!(!doc.is_empty(), "{value} has no description");
  }
  assert_eq!(schema["minItems"], serde_json::json!(TASK_COLUMNS.len()));
  assert_eq!(schema["maxItems"], serde_json::json!(TASK_COLUMNS.len()));
  assert!(schema.get("properties").is_none(), "{schema}");
}

/// The acceptance test AT-0d4c4793.3, for AC-0d4c4793.1 (Id5e5e97):
/// the schema of the task columns gives the names that the wire
/// gives.
#[test]
fn the_columns_schema_gives_the_names_on_the_wire() {
  let schema = crate::wire::schema::schema_of::<TaskColumns>();
  assert_eq!(schema["const"], serde_json::to_value(TaskColumns).unwrap());
}
