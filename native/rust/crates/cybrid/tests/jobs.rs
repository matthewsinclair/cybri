//! The method jobs on a host (STaeb93a7): which jobs a caller sees, in which
//! order, what a live job's row says it uses, and the budget's cut. The
//! helpers that the host's tests share are in `support`.

use cybrisvcs::facade::Facade;
use cybrisvcs::fatline::serve::Answer;
use cybrisvcs::host::launch::Session;
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::model::calls::Caller;
use cybrisvcs::model::ids::{IdentityName, JobId};
use cybrisvcs::model::jobs::{JobRow, Jobs, JobsOf, ProcUse};
use cybrisvcs::model::state::{JobState, TaskState};
use cybrisvcs::wire::budget::Budget;
use testkit::dir::TestDir;

use crate::support::{
  AGENT, CYBRID, Empty, Fallible, Gate, Job, each_ended, facade, holding, submit_of, wait_all,
};

/// The jobs that `caller` sees, with at most `ended` ended jobs, CPU when
/// `cpu` is true, and `budget`.
fn jobs(facade: &Facade, caller: &Caller, ended: u32, cpu: bool, budget: Budget) -> Fallible<Jobs> {
  let asked = JobsOf { ended, cpu, budget };
  Ok(facade.jobs(caller, asked)?)
}

/// The ids of the rows, in their order.
fn ids(jobs: &Jobs) -> Vec<JobId> {
  jobs
    .jobs
    .items()
    .iter()
    .map(|row| row.job.clone())
    .collect()
}

/// Submits the job as `caller` with the request id `request`, and gives
/// its id.
fn submit(facade: &Facade, caller: &Caller, request: &str, job: &Job) -> Fallible<JobId> {
  Ok(facade.submit(caller, submit_of(request, job)?)?.job)
}

/// Waits as `caller` until each of the jobs has ended.
fn ended(facade: &Facade, caller: &Caller, jobs: &[JobId]) -> Fallible<()> {
  each_ended(&facade.wait(caller, wait_all(jobs))?);
  Ok(())
}

/// Checks that the row of an ended job gives no use and no task.
fn assert_bare(row: &JobRow) {
  assert_eq!(row.state, JobState::Ended, "{row:?}");
  assert_eq!((&row.usage, &row.own), (&None, &None), "{row:?}");
  assert!(row.tasks.is_empty(), "{row:?}");
}

// AT-0.56 (STaeb93a7, AC-0.4): jobs gives the jobs that status lets the
// caller see: the host's own user each job, and an agent only its own. The
// live jobs come first, in the order of their ids, then at most the asked
// count of the newest ended jobs. A row names who submitted it, null for
// the host's own user, and an ended job's row gives no use and no task.
#[test]
fn jobs_gives_the_jobs_that_status_lets_the_caller_see_live_first_then_the_newest_ended() {
  let dir = TestDir::new("jobs-reach");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let agent = Caller::Agent(IdentityName::parse(AGENT).unwrap());
  let plain = Job::plain().unwrap();
  let local = submit(&facade, &Caller::Local, "r1", &plain).unwrap();
  let first = submit(&facade, &agent, "r1", &plain).unwrap();
  let second = submit(&facade, &agent, "r2", &plain).unwrap();
  ended(
    &facade,
    &Caller::Local,
    &[local.clone(), first.clone(), second.clone()],
  )
  .unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let live = submit(&facade, &Caller::Local, "r2", &Job::held(&gate).unwrap()).unwrap();
  holding(&state, &live).unwrap();

  let all = u32::MAX;
  let seen = jobs(&facade, &Caller::Local, all, false, Budget::MAX).unwrap();
  let newest_first = [second.clone(), first.clone(), local.clone()];
  assert_eq!(
    ids(&seen),
    [&[live.clone()][..], &newest_first[..]].concat()
  );
  assert!(seen.jobs.is_whole(), "{seen:?}");
  let rows = seen.jobs.items();
  assert_eq!(rows[0].state, JobState::Running);
  for row in &rows[1..] {
    assert_bare(row);
  }
  let identity = |row: &JobRow| row.identity.clone().map(Caller::Agent);
  assert_eq!(identity(&rows[1]), Some(agent.clone()));
  assert_eq!(identity(&rows[3]), None, "the host's own user");

  let own = jobs(&facade, &agent, all, false, Budget::MAX).unwrap();
  assert_eq!(ids(&own), [second.clone(), first.clone()]);
  let one = jobs(&facade, &Caller::Local, 1, false, Budget::MAX).unwrap();
  assert_eq!(ids(&one), [live.clone(), second.clone()]);
  let none = jobs(&facade, &Caller::Local, 0, false, Budget::MAX).unwrap();
  assert_eq!(ids(&none), std::slice::from_ref(&live));

  gate.open();
  ended(&facade, &Caller::Local, &[live]).unwrap();
}

// AT-0.57 (STaeb93a7, AC-0.9): while a job runs, its row gives each task as
// status does, the use of each running task's process group, and its
// cymgr's own use, one process. A job with no cgroup sums its rows: its
// memory, and with CPU its CPU time, equal the sum of `own`'s and each
// running task's, from the same samples, and it says the sum is of its
// groups alone. A job whose lane has no limit gives none.
#[test]
fn a_running_job_s_row_gives_its_tasks_its_cymgr_and_the_sum_of_their_use() {
  let dir = TestDir::new("jobs-use");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let held = Job::held(&gate).unwrap();
  let id = submit(&facade, &Caller::Local, "r1", &held).unwrap();
  holding(&state, &id).unwrap();

  for cpu in [false, true] {
    let seen = jobs(&facade, &Caller::Local, 0, cpu, Budget::MAX).unwrap();
    let row = &seen.jobs.items()[0];
    assert_eq!(row.tasks.len(), held.steps.len(), "{row:?}");
    let states: Vec<TaskState> = row.tasks.iter().map(|task| task.state).collect();
    assert_eq!(states, [TaskState::Running, TaskState::Planned], "{row:?}");
    let task = row.tasks[0].usage.as_ref().unwrap();
    assert!(
      row.tasks[1].usage.is_none(),
      "a planned task has no use: {row:?}"
    );
    let own = row.own.as_ref().unwrap();
    assert_eq!(own.processes, Some(1), "{own:?}");
    for part in [own, task] {
      assert!(part.memory_bytes.is_some_and(|bytes| bytes > 0), "{part:?}");
      assert_eq!(part.cpu_ns.is_some(), cpu, "{part:?}");
    }

    let whole = row.usage.as_ref().unwrap();
    assert!(whole.groups_only, "{whole:?}");
    assert_eq!(whole.charged_bytes, None);
    assert_eq!(whole.limit_bytes, None);
    let sum = |value: fn(&ProcUse) -> Option<u64>| value(own).zip(value(task)).map(|(a, b)| a + b);
    assert_eq!(whole.memory_bytes, sum(|part| part.memory_bytes));
    assert_eq!(whole.cpu_ns, sum(|part| part.cpu_ns));
    assert_eq!(seen.cybrid.processes, Some(1));
    assert_eq!(seen.host.cpu.is_some(), cpu);
  }

  gate.open();
  ended(&facade, &Caller::Local, &[id]).unwrap();
}

// AT-0.58 (STaeb93a7, AC-0.4): the answer fits its budget, and a row goes
// whole or not at all: the answer cuts the rows that do not fit, and says
// how many rows there are. The count of jobs comes from the size of one
// ended row, so that their rows pass the smallest budget.
#[test]
fn jobs_cuts_whole_rows_to_its_budget_and_says_how_many_there_are() {
  let dir = TestDir::new("jobs-budget");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let plain = Job::plain().unwrap();
  let first = submit(&facade, &Caller::Local, "r0", &plain).unwrap();
  ended(&facade, &Caller::Local, &[first]).unwrap();
  let all = u32::MAX;
  let one = jobs(&facade, &Caller::Local, all, false, Budget::MAX).unwrap();
  let row = serde_json::to_vec(&one.jobs.items()[0]).unwrap().len();
  let count = Budget::MIN.room() / row + 1;
  let mut submitted = Vec::new();
  for n in 1..count {
    submitted.push(submit(&facade, &Caller::Local, &format!("r{n}"), &plain).unwrap());
  }
  ended(&facade, &Caller::Local, &submitted).unwrap();

  let cut = jobs(&facade, &Caller::Local, all, false, Budget::MIN).unwrap();
  assert_eq!(cut.jobs.total(), u64::try_from(count).unwrap());
  assert!(cut.jobs.shown() < cut.jobs.total(), "{cut:?}");
  assert!(serde_json::to_vec(&cut).unwrap().len() <= Budget::MIN.room());
  let whole = jobs(&facade, &Caller::Local, all, false, Budget::MAX).unwrap();
  let shown = usize::try_from(cut.jobs.shown()).unwrap();
  assert_eq!(cut.jobs.items(), &whole.jobs.items()[..shown]);
}
