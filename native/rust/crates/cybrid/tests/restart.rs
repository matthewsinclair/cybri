//! AT-d0b96f83.1: a restart of cybrid loses no job and no exit status.
//!
//! Each test drops the host, as a cybrid that stops does, and opens a new
//! host on the same state directory. The new host finds each job where it
//! stands, and takes it to its end. Each test drops the host at the point
//! that it tests. The helpers that the host's tests share are in
//! `support`.

use std::slice;

use cybrisvcs::host::launch::{Session, runs};
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::model::event::EventKind;
use cybrisvcs::model::ids::{JobId, LaneName, TaskPath};
use cybrisvcs::model::state::TaskEnd;
use cybrisvcs::model::verdict::Verdict;
use testkit::dir::TestDir;

use crate::support::{
  AtLimit, CYBRID, Empty, Fallible, Gate, HeldMake, HeldStart, Hold, Job, LANE, ended, holding,
  kinds, open, submit, until,
};

#[test]
fn a_job_whose_cymgr_runs_across_a_restart_is_watched_to_its_end() {
  let dir = TestDir::new("restart-watch");
  let state = StateDir::new(dir.path().join("state"));
  let gate = Gate::new(dir.path()).unwrap();
  let job = Job::held(&gate).unwrap();
  let first = open(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  holding(&state, &id).unwrap();

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();
  assert!(
    runs(&state.job(&id)).unwrap(),
    "no cymgr runs the job: {:?}",
    kinds(&state, &id).unwrap()
  );
  gate.open();

  ended(&second, slice::from_ref(&id)).unwrap();
  assert_ran(&state, &id, &job).unwrap();
}

// AT-0d4c4793.54: a job whose cymgr runs across a restart, and whose unit
// then ends at its limit of memory, ends each started task at the limit, as
// after a start, and not as lost. The verdict is incomplete (Ic9bb1eb).
#[test]
fn a_job_that_reaches_its_limit_of_memory_after_a_restart_ends_at_the_limit() {
  let dir = TestDir::new("restart-limit");
  let state = StateDir::new(dir.path().join("state"));
  let gate = Gate::new(dir.path()).unwrap();
  let job = Job::held(&gate).unwrap();
  let first = open(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  holding(&state, &id).unwrap();

  drop(first);
  let second = open(&state, Empty, AtLimit).unwrap();
  ended(&second, slice::from_ref(&id)).unwrap();

  let kinds = kinds(&state, &id).unwrap();
  let first_task = TaskPath::Step { step: 0 };
  assert_eq!(
    task_ends(&kinds),
    [(first_task, TaskEnd::MemoryLimit)],
    "{kinds:?}"
  );
  assert_eq!(verdicts(&kinds), [Verdict::Incomplete], "{kinds:?}");
}

#[test]
fn a_job_that_ends_while_no_host_runs_keeps_its_end_and_each_exit_status() {
  let dir = TestDir::new("restart-down");
  let state = StateDir::new(dir.path().join("state"));
  let gate = Gate::new(dir.path()).unwrap();
  let job = Job::held(&gate).unwrap();
  let first = open(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  holding(&state, &id).unwrap();

  drop(first);
  gate.open();
  until(&state, &id, |kind| {
    matches!(kind, EventKind::JobEnded { .. })
  })
  .unwrap();
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();

  ended(&second, slice::from_ref(&id)).unwrap();
  assert_ran(&state, &id, &job).unwrap();
}

#[test]
fn a_job_that_waits_for_its_lane_across_a_restart_runs_on_the_new_host() {
  let dir = TestDir::new("restart-queue");
  let state = StateDir::new(dir.path().join("state"));
  let gate = Gate::new(dir.path()).unwrap();
  let ahead = Job::held(&gate).unwrap();
  let behind = Job::plain().unwrap();
  let first = open(&state, Empty, Session::new(CYBRID)).unwrap();
  let running = submit(&first, "r1", &ahead).unwrap();
  let queued = submit(&first, "r2", &behind).unwrap();
  holding(&state, &running).unwrap();
  let before = kinds(&state, &queued).unwrap();
  assert!(
    !before
      .iter()
      .any(|kind| matches!(kind, EventKind::Admitted { .. })),
    "the lane admitted a second job: {before:?}"
  );

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();
  gate.open();

  ended(&second, &[running.clone(), queued.clone()]).unwrap();
  assert_ran(&state, &running, &ahead).unwrap();
  assert_ran(&state, &queued, &behind).unwrap();
}

#[test]
fn a_job_whose_workspace_was_being_made_at_a_restart_gets_it_made_and_runs() {
  let dir = TestDir::new("restart-prepare");
  let state = StateDir::new(dir.path().join("state"));
  let job = Job::plain().unwrap();
  let (hold, ends) = Hold::new();
  let first = open(&state, HeldMake(hold), Session::new(CYBRID)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  ends.came().unwrap();

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();

  ended(&second, slice::from_ref(&id)).unwrap();
  drop(ends);
  assert_ran(&state, &id, &job).unwrap();
}

#[test]
fn a_job_whose_cymgr_was_being_started_at_a_restart_is_started_by_the_new_host() {
  let dir = TestDir::new("restart-launch");
  let state = StateDir::new(dir.path().join("state"));
  let job = Job::plain().unwrap();
  let (hold, ends) = Hold::new();
  let first = open(&state, Empty, HeldStart(hold)).unwrap();
  let id = submit(&first, "r1", &job).unwrap();
  ends.came().unwrap();

  drop(first);
  let second = open(&state, Empty, Session::new(CYBRID)).unwrap();

  ended(&second, slice::from_ref(&id)).unwrap();
  drop(ends);
  assert_ran(&state, &id, &job).unwrap();
}

/// Checks the job's comlog. Its lane admitted it once, and its workspace
/// was ready once. Each task started once, and ended with its exit code.
/// The job ended once, with its verdict.
fn assert_ran(state: &StateDir, id: &JobId, job: &Job) -> Fallible<()> {
  let kinds = kinds(state, id)?;
  let lane = LaneName::parse(LANE)?;
  let tasks: Vec<TaskPath> = (0..)
    .zip(&job.codes)
    .map(|(step, _)| TaskPath::Step { step })
    .collect();

  let admitted: Vec<&LaneName> = kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::Admitted { lane } => Some(lane),
      _ => None,
    })
    .collect();
  assert_eq!(admitted, [&lane], "{kinds:?}");
  let ready = kinds
    .iter()
    .filter(|kind| matches!(kind, EventKind::WorkspaceReady { .. }))
    .count();
  assert_eq!(ready, admitted.len(), "{kinds:?}");

  let started: Vec<TaskPath> = kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::TaskStarted { task } => Some(*task),
      _ => None,
    })
    .collect();
  assert_eq!(started, tasks, "{kinds:?}");

  let want: Vec<(TaskPath, TaskEnd)> = tasks
    .iter()
    .zip(&job.codes)
    .map(|(task, &code)| (*task, TaskEnd::Exited { code }))
    .collect();
  assert_eq!(task_ends(&kinds), want, "{kinds:?}");
  assert_eq!(verdicts(&kinds), [job.verdict], "{kinds:?}");
  Ok(())
}

/// Each task's end in the comlog's events `kinds`, in their order.
fn task_ends(kinds: &[EventKind]) -> Vec<(TaskPath, TaskEnd)> {
  kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::TaskEnded { task, end, .. } => Some((*task, end.clone())),
      _ => None,
    })
    .collect()
}

/// Each verdict in the comlog's events `kinds`, in their order.
fn verdicts(kinds: &[EventKind]) -> Vec<Verdict> {
  kinds
    .iter()
    .filter_map(|kind| match kind {
      EventKind::JobEnded { verdict } => Some(*verdict),
      _ => None,
    })
    .collect()
}
