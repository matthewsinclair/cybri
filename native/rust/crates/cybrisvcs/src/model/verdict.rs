//! Verdicts: the rules that make one judgement from how the tasks ended.
//!
//! The rules are pure, and they live here beside their types. cymgr runs
//! them in its fold when a job ends, and a cybrid in manager mode will run
//! the same rules over other hosts' jobs. The rules read only facts: each
//! task's end, and the counts of its test lens. They never read a count that
//! the work gives.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::TestCounts;
use crate::model::ids::TaskPath;
use crate::model::state::{HostFault, NotRun, TaskEnd};
use crate::model::work::PlannedTask;

/// The judgement on a task or a job. It answers one question: does this run
/// prove that the work is good?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
  /// Yes. Every planned task ran and exited with 0. Each test lens saw its
  /// runner's whole plan pass, with no test skipped and none marked todo.
  Pass,
  /// No. The work ran and said no: an exit code that is not 0, a signal, a
  /// test that is not ok, or a bail out.
  Fail,
  /// The run is not a proof. Nothing said no, but some of the evidence for a
  /// pass is missing.
  Incomplete,
  /// The work could not run. The host failed, or the human refused it.
  Error,
}

impl Verdict {
  /// The rank of a verdict in a fold. The verdict of a set of tasks is the
  /// one of highest rank among them. A fail has the highest rank, because a
  /// test that says no is evidence, whatever else went wrong.
  fn rank(self) -> u8 {
    match self {
      Self::Pass => 0,
      Self::Incomplete => 1,
      Self::Error => 2,
      Self::Fail => 3,
    }
  }
}

/// One fact that stops a pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reason {
  /// The task that the fact is about.
  pub task: TaskPath,
  /// The fact.
  pub why: Why,
}

/// The facts that stop a pass. Each one gives one verdict: see
/// [`Why::verdict`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
  /// The process exited with a code that is not 0. A fail.
  Exit {
    /// The exit code.
    code: i32,
  },
  /// A signal that the host did not send stopped the process. A fail.
  Signal {
    /// The signal's number.
    signal: i32,
  },
  /// The lens counted tests that are not ok. A fail.
  NotOk {
    /// How many.
    count: u64,
  },
  /// The runner bailed out. A fail.
  BailOut,
  /// The host could not run the task. An error.
  HostFault {
    /// What the host could not do.
    fault: HostFault,
  },
  /// The host recorded an end for a task that the work does not plan. An
  /// error.
  Unplanned,
  /// The lens counted skipped tests. A skip is never a pass. Incomplete.
  Skipped {
    /// How many.
    count: u64,
  },
  /// The lens counted tests marked todo. Incomplete.
  Todo {
    /// How many.
    count: u64,
  },
  /// The task has a test lens, and the lens gave no counts. Incomplete.
  NoCounts,
  /// The runner gave no plan, so nothing says how many tests to expect.
  /// Incomplete.
  NoPlan,
  /// The runner planned no tests, eg because a filter matched none.
  /// Incomplete.
  NothingPlanned,
  /// The runner's plan and the tests that the lens saw are not the same.
  /// Incomplete.
  PlanMismatch {
    /// The tests in the runner's plan.
    planned: u64,
    /// The tests that the lens saw.
    seen: u64,
  },
  /// Test numbers are missing or repeated. Incomplete.
  Numbering {
    /// Numbers in the plan that the lens did not see.
    missing: u64,
    /// Numbers that the lens saw more than once.
    repeated: u64,
  },
  /// The host stopped the task at a bound. Incomplete.
  Bound,
  /// The host stopped the task at its lane's limit of memory. Incomplete,
  /// as at a bound: the run did not finish, and it did not fail by itself.
  MemoryLimit,
  /// The host stopped the task for a cancel. Incomplete.
  Cancelled,
  /// The task is gone with no exit status, or a planned task has no end.
  /// Incomplete.
  Lost,
  /// The task did not start. Incomplete.
  NotRun {
    /// Why it did not start.
    why: NotRun,
  },
}

impl Why {
  /// The verdict that this fact gives when it is the only one.
  pub fn verdict(&self) -> Verdict {
    match self {
      Self::Exit { .. } | Self::Signal { .. } | Self::NotOk { .. } | Self::BailOut => Verdict::Fail,
      Self::HostFault { .. } | Self::Unplanned => Verdict::Error,
      Self::Skipped { .. }
      | Self::Todo { .. }
      | Self::NoCounts
      | Self::NoPlan
      | Self::NothingPlanned
      | Self::PlanMismatch { .. }
      | Self::Numbering { .. }
      | Self::Bound
      | Self::MemoryLimit
      | Self::Cancelled
      | Self::Lost
      | Self::NotRun { .. } => Verdict::Incomplete,
    }
  }
}

/// The verdict of a set of reasons: [`Verdict::Pass`] when there are none,
/// and otherwise the verdict of highest rank among them.
pub fn classify(reasons: &[Reason]) -> Verdict {
  reasons
    .iter()
    .map(|reason| reason.why.verdict())
    .max_by_key(|verdict| verdict.rank())
    .unwrap_or(Verdict::Pass)
}

/// How one task ended, as its cymgr recorded it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
  /// How the task ended.
  pub end: TaskEnd,
  /// The counts of the task's test lens, if it has one.
  pub counts: Option<TestCounts>,
}

/// The facts about one planned task that stop a pass, from the ends of the
/// job's tasks. An empty list means that the task passed. A planned task
/// with no end is lost.
///
/// It is the one rule for a planned task: the fold of a job and the close
/// of each step both call it.
pub fn planned_reasons(task: &PlannedTask<'_>, ends: &BTreeMap<TaskPath, Outcome>) -> Vec<Reason> {
  match ends.get(&task.path) {
    Some(outcome) => task_reasons(task.path, outcome, task.counts_tests()),
    None => vec![Reason {
      task: task.path,
      why: Why::Lost,
    }],
  }
}

/// The facts about one task that stop a pass, from its end. An empty list
/// means that the task passed.
///
/// The counts are read only for a task whose process ran to its end, by an
/// exit or a signal. A task that the host stopped already has its reason.
fn task_reasons(task: TaskPath, outcome: &Outcome, test_lens: bool) -> Vec<Reason> {
  let mut found = Vec::new();
  let ran = match &outcome.end {
    TaskEnd::Exited { code: 0 } => true,
    TaskEnd::Exited { code } => {
      found.push(Why::Exit { code: *code });
      true
    }
    TaskEnd::Signalled { signal } => {
      found.push(Why::Signal { signal: *signal });
      true
    }
    TaskEnd::Bound => {
      found.push(Why::Bound);
      false
    }
    TaskEnd::MemoryLimit => {
      found.push(Why::MemoryLimit);
      false
    }
    TaskEnd::Cancelled => {
      found.push(Why::Cancelled);
      false
    }
    TaskEnd::Lost => {
      found.push(Why::Lost);
      false
    }
    TaskEnd::NotRun { why } => {
      found.push(Why::NotRun { why: *why });
      false
    }
    TaskEnd::HostFault { fault, .. } => {
      found.push(Why::HostFault { fault: *fault });
      false
    }
  };
  if ran && test_lens {
    match &outcome.counts {
      Some(counts) => found.extend(count_reasons(counts)),
      None => found.push(Why::NoCounts),
    }
  }
  found.into_iter().map(|why| Reason { task, why }).collect()
}

/// The facts in a test lens's counts that stop a pass.
fn count_reasons(counts: &TestCounts) -> Vec<Why> {
  let mut found = Vec::new();
  if counts.not_ok > 0 {
    found.push(Why::NotOk {
      count: counts.not_ok,
    });
  }
  if counts.bailed {
    found.push(Why::BailOut);
  }
  match counts.planned {
    None => found.push(Why::NoPlan),
    Some(0) => found.push(Why::NothingPlanned),
    Some(planned) if planned != counts.seen() => found.push(Why::PlanMismatch {
      planned,
      seen: counts.seen(),
    }),
    Some(_) => {}
  }
  if counts.skipped > 0 {
    found.push(Why::Skipped {
      count: counts.skipped,
    });
  }
  if counts.todo > 0 {
    found.push(Why::Todo { count: counts.todo });
  }
  if counts.missing > 0 || counts.repeated > 0 {
    found.push(Why::Numbering {
      missing: counts.missing,
      repeated: counts.repeated,
    });
  }
  found
}

/// The planned tasks of a job, counted by their own verdicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tally {
  /// Every planned task.
  pub planned: u64,
  /// The tasks that passed.
  pub pass: u64,
  /// The tasks that failed.
  pub fail: u64,
  /// The tasks that are not a proof.
  pub incomplete: u64,
  /// The tasks that could not run.
  pub error: u64,
}

impl Tally {
  fn count(&mut self, verdict: Verdict) {
    self.planned += 1;
    match verdict {
      Verdict::Pass => self.pass += 1,
      Verdict::Fail => self.fail += 1,
      Verdict::Incomplete => self.incomplete += 1,
      Verdict::Error => self.error += 1,
    }
  }
}

/// A job's verdict, and what it rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folded {
  /// The verdict.
  pub verdict: Verdict,
  /// The planned tasks, counted by their own verdicts.
  pub tally: Tally,
  /// The sum of the counts of the tasks that have counts.
  pub tests: Option<TestCounts>,
  /// Every reason, in the order of the work. A result shows the first ones
  /// that fit its budget, and says how many it left out.
  pub reasons: Vec<Reason>,
}

/// Folds the ends of a job's tasks into one verdict.
///
/// Call it when the job has ended. The work's plan says which tasks must
/// have an end. So a planned task with no end is lost, and an end for a task
/// that the work does not plan is an error. So a job that ran one task of
/// seven cannot pass.
pub fn fold(planned: &[PlannedTask<'_>], ends: &BTreeMap<TaskPath, Outcome>) -> Folded {
  let mut tally = Tally::default();
  let mut reasons = Vec::new();
  let mut tests: Option<TestCounts> = None;
  for task in planned {
    if let Some(counts) = ends.get(&task.path).and_then(|outcome| outcome.counts) {
      tests = Some(tests.map_or(counts, |sum| sum + counts));
    }
    let found = planned_reasons(task, ends);
    tally.count(classify(&found));
    reasons.extend(found);
  }
  let paths: BTreeSet<TaskPath> = planned.iter().map(|task| task.path).collect();
  reasons.extend(
    ends
      .keys()
      .filter(|path| !paths.contains(path))
      .map(|&task| Reason {
        task,
        why: Why::Unplanned,
      }),
  );
  Folded {
    verdict: classify(&reasons),
    tally,
    tests,
    reasons,
  }
}

#[cfg(test)]
mod tests {
  use std::assert_matches;

  use super::*;
  use crate::model::LensName;
  use crate::model::ids::{RepoName, Rev, VerbName};
  use crate::model::work::{Does, Each, ITEM, OnFail, Run, Step, Work, Workspace};
  use crate::wire::{Shown, Untrusted};

  /// A work that runs `test bats` once for each file, through the TAP lens.
  fn bats_over(files: &[&str]) -> Work {
    Work {
      workspace: Workspace {
        repo: RepoName::parse("devbin").unwrap(),
        rev: Rev::parse(&"a".repeat(40)).unwrap(),
      },
      lane: None,
      bound: None,
      steps: vec![Step {
        does: Does::Each(Each {
          items: files.iter().map(|f| (*f).to_owned()).collect(),
          at_once: 8,
          run: Run {
            verb: VerbName::parse("test bats").unwrap(),
            args: vec![ITEM.to_owned()],
            bound: None,
            lens: Some(LensName::Tap),
          },
        }),
        on_fail: OnFail::Go,
      }],
    }
  }

  /// The counts of a runner that planned `planned` tests and saw each of
  /// them, with `not_ok`, `skipped`, and `todo` of them marked so and the
  /// rest ok.
  fn counts(planned: u64, not_ok: u64, skipped: u64, todo: u64) -> TestCounts {
    TestCounts {
      planned: Some(planned),
      ok: planned - not_ok - skipped - todo,
      not_ok,
      skipped,
      todo,
      ..TestCounts::default()
    }
  }

  fn exited(code: i32, counts: TestCounts) -> Outcome {
    Outcome {
      end: TaskEnd::Exited { code },
      counts: Some(counts),
    }
  }

  /// Folds a work of one bats file whose one task ended with `outcome`.
  fn one(outcome: Outcome) -> Folded {
    let work = bats_over(&["tests/unit/a.bats"]);
    let plan = work.plan().unwrap();
    let ends = plan.iter().map(|t| (t.path, outcome.clone())).collect();
    fold(&plan, &ends)
  }

  /// The reasons of a fold, without their task paths.
  fn whys(folded: &Folded) -> Vec<Why> {
    folded.reasons.iter().map(|r| r.why.clone()).collect()
  }

  #[test]
  fn a_green_run_passes() {
    let folded = one(exited(0, counts(44, 0, 0, 0)));
    assert_eq!(folded.verdict, Verdict::Pass);
    assert_eq!(folded.reasons, []);
    assert_eq!(folded.tally.pass, folded.tally.planned);
  }

  #[test]
  fn a_task_with_no_test_lens_rests_on_its_exit_alone() {
    let lint = Run {
      verb: VerbName::parse("lint").unwrap(),
      args: vec![],
      bound: None,
      lens: None,
    };
    let mut work = bats_over(&["tests/unit/a.bats"]);
    work.steps = vec![Step {
      does: Does::Run(lint),
      on_fail: OnFail::Stop,
    }];
    let plan = work.plan().unwrap();
    let ends: BTreeMap<_, _> = plan
      .iter()
      .map(|t| {
        let outcome = Outcome {
          end: TaskEnd::Exited { code: 0 },
          counts: None,
        };
        (t.path, outcome)
      })
      .collect();
    assert_eq!(fold(&plan, &ends).verdict, Verdict::Pass);
  }

  // Known failure 4: a skipped test was counted as a pass.
  #[test]
  fn a_skip_is_never_a_pass() {
    let c = counts(44, 0, 1, 0);
    let folded = one(exited(0, c));
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(whys(&folded), [Why::Skipped { count: c.skipped }]);
  }

  #[test]
  fn a_todo_is_never_a_pass() {
    let c = counts(44, 0, 0, 1);
    let folded = one(exited(0, c));
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(whys(&folded), [Why::Todo { count: c.todo }]);
  }

  #[test]
  fn a_test_that_is_not_ok_fails_even_when_the_exit_is_0() {
    let c = counts(3, 1, 0, 0);
    let folded = one(exited(0, c));
    assert_eq!(folded.verdict, Verdict::Fail);
    assert_eq!(whys(&folded), [Why::NotOk { count: c.not_ok }]);
  }

  // Today's red howto run: vendoredmd, exit 1, 2 ok and 1 not ok of 3.
  #[test]
  fn the_red_howto_run_fails_on_its_exit_and_its_count() {
    let c = counts(3, 1, 0, 0);
    let code = 1;
    let folded = one(exited(code, c));
    assert_eq!(folded.verdict, Verdict::Fail);
    assert_eq!(
      whys(&folded),
      [Why::Exit { code }, Why::NotOk { count: c.not_ok }]
    );
  }

  #[test]
  fn an_exit_that_is_not_0_fails_even_when_every_test_is_ok() {
    let code = 1;
    let folded = one(exited(code, counts(3, 0, 0, 0)));
    assert_eq!(folded.verdict, Verdict::Fail);
    assert_eq!(whys(&folded), [Why::Exit { code }]);
  }

  #[test]
  fn a_signal_fails() {
    let signal = 11;
    let outcome = Outcome {
      end: TaskEnd::Signalled { signal },
      counts: Some(counts(3, 0, 0, 0)),
    };
    let folded = one(outcome);
    assert_eq!(folded.verdict, Verdict::Fail);
    assert_eq!(whys(&folded), [Why::Signal { signal }]);
  }

  #[test]
  fn a_plan_of_no_tests_is_not_a_pass() {
    let folded = one(exited(0, counts(0, 0, 0, 0)));
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(whys(&folded), [Why::NothingPlanned]);
  }

  #[test]
  fn no_plan_from_the_runner_is_not_a_pass() {
    let c = TestCounts {
      planned: None,
      ..counts(3, 0, 0, 0)
    };
    let folded = one(exited(0, c));
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(whys(&folded), [Why::NoPlan]);
  }

  #[test]
  fn fewer_tests_than_the_runner_planned_is_not_a_pass() {
    let planned = 7;
    let c = TestCounts {
      planned: Some(planned),
      ..counts(1, 0, 0, 0)
    };
    let folded = one(exited(0, c));
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(
      whys(&folded),
      [Why::PlanMismatch {
        planned,
        seen: c.seen()
      }]
    );
  }

  #[test]
  fn a_test_lens_with_no_counts_is_not_a_pass() {
    let outcome = Outcome {
      end: TaskEnd::Exited { code: 0 },
      counts: None,
    };
    let folded = one(outcome);
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(whys(&folded), [Why::NoCounts]);
  }

  // Known failure 1: a runner died with no exit status, and its run read as
  // still going.
  #[test]
  fn a_lost_task_is_not_a_pass() {
    let outcome = Outcome {
      end: TaskEnd::Lost,
      counts: None,
    };
    let folded = one(outcome);
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(whys(&folded), [Why::Lost]);
  }

  // Known failure 5: a runner ran one file of seven and looked green.
  #[test]
  fn a_job_that_ran_one_task_of_seven_is_not_a_pass() {
    let files = ["a", "b", "c", "d", "e", "f", "g"].map(|f| format!("tests/unit/{f}.bats"));
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let work = bats_over(&names);
    let plan = work.plan().unwrap();
    let ran = &plan[..1];
    let ends: BTreeMap<_, _> = ran
      .iter()
      .map(|t| (t.path, exited(0, counts(3, 0, 0, 0))))
      .collect();

    let folded = fold(&plan, &ends);
    let missing = plan.len() - ran.len();
    assert_eq!(folded.verdict, Verdict::Incomplete);
    assert_eq!(folded.reasons.len(), missing);
    assert!(folded.reasons.iter().all(|r| r.why == Why::Lost));
    assert_eq!(folded.tally.pass, u64::try_from(ran.len()).unwrap());
    assert_eq!(folded.tally.incomplete, u64::try_from(missing).unwrap());
  }

  // Known failure 2: a cache could fill the disk.
  #[test]
  fn a_full_disk_is_an_error() {
    let outcome = Outcome {
      end: TaskEnd::HostFault {
        fault: HostFault::Disk,
        detail: Untrusted::from_text("free space is below the policy's floor"),
      },
      counts: None,
    };
    let folded = one(outcome);
    assert_eq!(folded.verdict, Verdict::Error);
    assert_matches!(
      whys(&folded).as_slice(),
      [Why::HostFault {
        fault: HostFault::Disk
      }]
    );
  }

  // Known failure 6: a decision was made on a search result that was cut
  // with no notice.
  #[test]
  fn a_cut_list_of_reasons_says_what_it_left_out_and_the_verdict_reads_them_all() {
    let files: Vec<String> = (0..41).map(|i| format!("tests/unit/t{i}.bats")).collect();
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let work = bats_over(&names);
    let plan = work.plan().unwrap();
    let ends: BTreeMap<_, _> = plan
      .iter()
      .map(|t| (t.path, exited(1, counts(1, 1, 0, 0))))
      .collect();
    let folded = fold(&plan, &ends);
    let every = folded.reasons.len();
    let shown = 3;

    let cut = Shown::cut(
      folded.reasons[..shown].to_vec(),
      u64::try_from(every).unwrap(),
    )
    .unwrap();
    assert_eq!(folded.verdict, Verdict::Fail);
    assert_eq!(folded.tally.fail, u64::try_from(plan.len()).unwrap());
    assert_eq!(cut.total(), u64::try_from(every).unwrap());
    assert_eq!(cut.omitted(), u64::try_from(every - shown).unwrap());
  }

  #[test]
  fn a_fail_outranks_an_error_and_an_incomplete() {
    let labelled = [
      (Verdict::Fail, exited(1, counts(3, 1, 0, 0))),
      (
        Verdict::Error,
        Outcome {
          end: TaskEnd::HostFault {
            fault: HostFault::Workspace,
            detail: Untrusted::from_text(""),
          },
          counts: None,
        },
      ),
      (Verdict::Incomplete, exited(0, counts(3, 0, 1, 0))),
    ];
    let work = bats_over(&["a.bats", "b.bats", "c.bats"]);
    let plan = work.plan().unwrap();
    let ends: BTreeMap<_, _> = plan
      .iter()
      .zip(&labelled)
      .map(|(t, (_, o))| (t.path, o.clone()))
      .collect();

    let folded = fold(&plan, &ends);
    let labels = || labelled.iter().map(|(v, _)| *v);
    let of = |verdict: Verdict| u64::try_from(labels().filter(|v| *v == verdict).count()).unwrap();
    assert_eq!(folded.verdict, Verdict::Fail);
    assert_eq!(
      folded.tally,
      Tally {
        planned: u64::try_from(labelled.len()).unwrap(),
        pass: of(Verdict::Pass),
        fail: of(Verdict::Fail),
        incomplete: of(Verdict::Incomplete),
        error: of(Verdict::Error),
      }
    );
  }

  #[test]
  fn an_end_for_a_task_that_the_work_does_not_plan_is_an_error() {
    let work = bats_over(&["a.bats"]);
    let plan = work.plan().unwrap();
    let stray = TaskPath::Item { step: 9, item: 0 };
    let mut ends: BTreeMap<_, _> = plan
      .iter()
      .map(|t| (t.path, exited(0, counts(3, 0, 0, 0))))
      .collect();
    ends.insert(stray, exited(0, counts(3, 0, 0, 0)));

    let folded = fold(&plan, &ends);
    assert_eq!(folded.verdict, Verdict::Error);
    assert_eq!(
      folded.reasons,
      [Reason {
        task: stray,
        why: Why::Unplanned
      }]
    );
  }

  #[test]
  fn the_counts_of_the_tasks_add_up() {
    let work = bats_over(&["a.bats", "b.bats"]);
    let plan = work.plan().unwrap();
    let each = [counts(44, 0, 0, 0), counts(13, 1, 0, 0)];
    let ends: BTreeMap<_, _> = plan
      .iter()
      .zip(each)
      .map(|(t, c)| (t.path, exited(0, c)))
      .collect();

    let tests = fold(&plan, &ends).tests.unwrap();
    assert_eq!(
      tests.planned,
      each[0].planned.zip(each[1].planned).map(|(a, b)| a + b)
    );
    assert_eq!(tests.ok, each[0].ok + each[1].ok);
    assert_eq!(tests.not_ok, each[0].not_ok + each[1].not_ok);
  }
}
