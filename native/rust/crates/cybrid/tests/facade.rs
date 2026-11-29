//! AT-7d44a91a.1: the facade answers each call of the protocol over the
//! host.
//!
//! Each test calls the facade in process, as cybrid's server does, over a
//! host with cybrid's own launcher and the workspaces of the host's tests.
//! The facade answers facts, submit, wait, status, result, logs, and
//! cancel. Each refusal that a call gets has its kind. Each answer of
//! status, result, and logs fits its budget, and says what it left out. A
//! cancel ends the job at each point where it can stand: queued, its
//! workspace being made, its cymgr being started, and its cymgr running. A
//! wait then gives the job's end.
//!
//! AT-1c95694d.1: logs through a lens that the host has no reader for gets
//! lens_unknown, with the lens in its detail and a next step that names the
//! lenses of the host's facts. facts lists each lens that the host reads,
//! and one test holds that list and the host's readers together. A submit
//! whose task names a lens that the host does not read gets lens_unknown,
//! and the host makes no job.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cybrisvcs::fatline::serve::Answer;
use cybrisvcs::host::VERSION;
use cybrisvcs::host::launch::Session;
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::host::workspace::Repos;
use cybrisvcs::model::calls::{Caller, JobRef, JobView, LogsOf, Submit, Waited};
use cybrisvcs::model::event::{EventKind, Stream};
use cybrisvcs::model::facts::Lane;
use cybrisvcs::model::ids::{IdentityName, JobId, LaneName, RepoName, RequestId, Rev, TaskPath};
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::model::state::{JobState, NotRun, TaskEnd, TaskState};
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::wire::budget::Budget;
use cybrisvcs::wire::error::ErrorKind;
use cybrisvcs::wire::line::canonical;
use testkit::dir::TestDir;

use crate::support::{
  AGENT, CYBRID, Counted, Empty, Fallible, Gate, HeldMake, HeldSession, Hold, Job, LANE, REPO,
  about, facade, git, holding, kinds, seen_by, step, submit_of, wait_all, work,
};

/// TAP with one test that passes and one that fails, with a diagnostic.
const TAP: &str = "1..2\\nok 1 - a\\nnot ok 2 - b\\n# why b failed\\n";

/// The lines that the TAP lens gives of [`TAP`]'s failure.
const TAP_FAILURE: [&str; 2] = ["not ok 2 - b", "# why b failed"];

/// The task at a step of the work.
fn task(step: u32) -> TaskPath {
  TaskPath::Step { step }
}

/// The view of a job within a budget.
fn view(job: &JobId, budget: Budget) -> JobView {
  JobView {
    job: job.clone(),
    budget,
  }
}

/// The ask for one stream of a task's log, through a lens if one is named.
fn logs(job: &JobId, step: u32, stream: Stream, lens: Option<LensName>, budget: Budget) -> LogsOf {
  LogsOf {
    job: job.clone(),
    task: task(step),
    stream,
    lens,
    budget,
  }
}

/// The agent of the policy.
fn agent() -> Fallible<Caller> {
  Ok(Caller::Agent(IdentityName::parse(AGENT)?))
}

/// The kind of a call's refusal. A call that was answered has none.
fn kind<T>(answer: Result<T, Refusal>) -> Option<ErrorKind> {
  answer.err().as_ref().map(Refusal::kind)
}

/// Waits as the caller until each of the jobs has ended.
fn ended(facade: &dyn Answer, caller: &Caller, jobs: &[JobId]) -> Result<Waited, Refusal> {
  let waited = facade.wait(caller, wait_all(jobs))?;
  assert!(!waited.bound_passed, "{waited:?}");
  assert!(
    waited.jobs.iter().all(|now| now.state == JobState::Ended),
    "{waited:?}"
  );
  Ok(waited)
}

/// The text of each line that a view shows.
fn texts(lines: &cybrisvcs::wire::Shown<cybrisvcs::wire::Untrusted>) -> Vec<String> {
  lines
    .items()
    .iter()
    .map(|line| line.as_str().to_owned())
    .collect()
}

/// A state directory in the test's directory, made, as cybrid makes it.
fn state_in(dir: &TestDir) -> Fallible<StateDir> {
  let path = dir.path().join("state");
  fs::create_dir_all(&path)?;
  Ok(StateDir::new(path))
}

#[test]
fn facts_give_the_host_its_system_its_lanes_its_tools_and_cybrid_s_version() {
  let dir = TestDir::new("facade-facts");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let about = about().unwrap();

  let facts = facade.facts(&Caller::Local).unwrap();
  assert_eq!(facts.host, about.host);
  assert_eq!(facts.os, env::consts::OS);
  assert_eq!(facts.arch, env::consts::ARCH);
  assert!(facts.cores >= 1, "{facts:?}");
  assert!(facts.memory_bytes > 0, "{facts:?}");
  assert!(
    facts
      .load
      .iter()
      .all(|load| load.is_finite() && *load >= 0.0),
    "{facts:?}"
  );
  let [disk] = facts.disks.as_slice() else {
    panic!("one disk holds the state directory: {:?}", facts.disks);
  };
  assert!(
    disk.total_bytes > 0 && disk.free_bytes <= disk.total_bytes,
    "{disk:?}"
  );
  assert_eq!(
    facts.lanes,
    [Lane {
      lane: LaneName::parse(LANE).unwrap(),
      capacity: 1,
      memory_max_bytes: None,
      in_use: 0,
    }]
  );
  assert_eq!(facts.tools, about.tools);
  assert_eq!(facts.cybrid, VERSION);
}

#[test]
fn a_job_runs_to_its_end_and_status_and_result_give_it() {
  let dir = TestDir::new("facade-run");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let job = Job {
    steps: vec![
      seen_by("printf", &[TAP], Some(LensName::Tap)).unwrap(),
      step("false", &[]).unwrap(),
    ],
    codes: vec![0, 1],
    verdict: Verdict::Fail,
  };

  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  let again = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap();
  assert_eq!(
    again.job, id,
    "the same request and work gives the same job"
  );
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();

  let status = facade
    .status(&Caller::Local, view(&id, Budget::DEFAULT))
    .unwrap();
  assert_eq!(status.state, JobState::Ended);
  assert!(status.tasks.is_whole(), "{status:?}");
  let ends: Vec<(TaskPath, TaskState, Option<TaskEnd>)> = status
    .tasks
    .items()
    .iter()
    .map(|now| (now.task, now.state, now.end.clone()))
    .collect();
  let want: Vec<(TaskPath, TaskState, Option<TaskEnd>)> = (0..)
    .zip(&job.codes)
    .map(|(step, &code)| (task(step), TaskState::Ended, Some(TaskEnd::Exited { code })))
    .collect();
  assert_eq!(ends, want);

  let result = facade
    .result(&Caller::Local, view(&id, Budget::DEFAULT))
    .unwrap();
  assert_eq!(result.state, JobState::Ended);
  assert_eq!(result.verdict, Some(job.verdict));
  let tests = result.tests.unwrap();
  assert_eq!((tests.ok, tests.not_ok), (1, 1), "{tests:?}");
  let failures = result.failures.items();
  assert_eq!(
    failures
      .iter()
      .map(|failure| failure.task)
      .collect::<Vec<_>>(),
    [task(0), task(1)]
  );
  assert_eq!(texts(&failures[0].lines), TAP_FAILURE);
  assert_eq!(
    failures[1].lines.total(),
    0,
    "a task that names no lens shows no lines"
  );
  let about = about().unwrap();
  assert_eq!(result.inputs.host, about.host);
  assert_eq!(result.inputs.cybrid, VERSION);
  assert_eq!(result.inputs.tools, about.tools);
  assert!(result.times.ended.is_some(), "{:?}", result.times);
}

#[test]
fn each_refusal_of_a_submit_has_its_kind() {
  let dir = TestDir::new("facade-refuse");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let plain = Job::plain().unwrap();
  let submit = |work| Submit {
    request: RequestId::parse("r1").unwrap(),
    work,
  };

  let stranger = Caller::Agent(IdentityName::parse("stranger").unwrap());
  assert_eq!(
    kind(facade.admit(&stranger)),
    Some(ErrorKind::IdentityUnknown)
  );
  assert_eq!(
    kind(facade.submit(&stranger, submit_of("r1", &plain).unwrap())),
    Some(ErrorKind::IdentityUnknown)
  );

  let none = work(Vec::new()).unwrap();
  assert_eq!(
    kind(facade.submit(&Caller::Local, submit(none))),
    Some(ErrorKind::WorkRefused)
  );
  let mut elsewhere = work(plain.steps.clone()).unwrap();
  elsewhere.workspace.repo = RepoName::parse("nothere").unwrap();
  assert_eq!(
    kind(facade.submit(&Caller::Local, submit(elsewhere))),
    Some(ErrorKind::RepoUnknown)
  );
  let unlisted = work(vec![step("touch", &["x"]).unwrap()]).unwrap();
  assert_eq!(
    kind(facade.submit(&Caller::Local, submit(unlisted))),
    Some(ErrorKind::VerbUnknown),
    "a verb that the project does not list"
  );
  let mut wide = work(plain.steps.clone()).unwrap();
  wide.lane = Some(LaneName::parse("nolane").unwrap());
  assert_eq!(
    kind(facade.submit(&Caller::Local, submit(wide))),
    Some(ErrorKind::NotAllowed)
  );

  let first = facade
    .submit(&Caller::Local, submit_of("r1", &plain).unwrap())
    .unwrap();
  let other = Job::held(&Gate::new(dir.path()).unwrap()).unwrap();
  match facade.submit(&Caller::Local, submit_of("r1", &other).unwrap()) {
    Err(Refusal::RequestConflict { job, .. }) => assert_eq!(job, first.job),
    answer => panic!("the request was used for other work: {answer:?}"),
  }
  ended(&facade, &Caller::Local, &[first.job]).unwrap();
}

#[test]
fn the_host_s_repositories_refuse_a_project_they_do_not_hold_and_a_revision_they_lack() {
  let dir = TestDir::new("facade-repos");
  let repo = dir.path().join("repo");
  fs::create_dir(&repo).unwrap();
  git(&repo, &["init", "-q"]).unwrap();
  fs::write(repo.join("README"), "a file\n").unwrap();
  git(&repo, &["add", "README"]).unwrap();
  git(&repo, &["commit", "-q", "-m", "a commit"]).unwrap();
  let head = Rev::parse(&git(&repo, &["rev-parse", "HEAD"]).unwrap()).unwrap();
  let held = Repos::new(BTreeMap::from([(RepoName::parse(REPO).unwrap(), repo)]));
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, held, Session::new(CYBRID)).unwrap();
  let plain = Job::plain().unwrap();
  let at = |rev: &Rev| {
    let mut work = work(plain.steps.clone()).unwrap();
    work.workspace.rev = rev.clone();
    Submit {
      request: RequestId::parse(&format!("r-{}", &rev.to_string()[..8])).unwrap(),
      work,
    }
  };

  let lacking = Rev::parse(&"b".repeat(40)).unwrap();
  assert_eq!(
    kind(facade.submit(&Caller::Local, at(&lacking))),
    Some(ErrorKind::RevMissing)
  );
  let job = facade.submit(&Caller::Local, at(&head)).unwrap().job;
  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
  let result = facade
    .result(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  assert_eq!(result.verdict, Some(plain.verdict), "{result:?}");
  assert_eq!(result.inputs.rev, head);

  let empty = TestDir::new("facade-norepo");
  let state = state_in(&empty).unwrap();
  let none = Repos::new(BTreeMap::new());
  let facade = crate::support::facade(&state, none, Session::new(CYBRID)).unwrap();
  assert_eq!(
    kind(facade.submit(&Caller::Local, at(&head))),
    Some(ErrorKind::RepoUnknown),
    "a project of the policy that the host holds no repository for"
  );
}

#[test]
fn a_caller_has_only_its_own_jobs_and_the_host_s_own_user_has_each() {
  let dir = TestDir::new("facade-owner");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let plain = Job::plain().unwrap();
  let agent = agent().unwrap();
  let local = facade
    .submit(&Caller::Local, submit_of("r1", &plain).unwrap())
    .unwrap()
    .job;
  let own = facade
    .submit(&agent, submit_of("r1", &plain).unwrap())
    .unwrap()
    .job;
  assert_ne!(
    local, own,
    "the same request id of two callers gives two jobs"
  );
  ended(&facade, &Caller::Local, &[local.clone(), own.clone()]).unwrap();

  let unknown = JobId::parse("nosuchjob").unwrap();
  for job in [&local, &unknown] {
    assert_eq!(
      kind(facade.status(&agent, view(job, Budget::DEFAULT))),
      Some(ErrorKind::JobUnknown)
    );
    assert_eq!(
      kind(facade.result(&agent, view(job, Budget::DEFAULT))),
      Some(ErrorKind::JobUnknown)
    );
    assert_eq!(
      kind(facade.logs(&agent, logs(job, 0, Stream::Stdout, None, Budget::DEFAULT))),
      Some(ErrorKind::JobUnknown)
    );
    assert_eq!(
      kind(facade.wait(&agent, wait_all(slice::from_ref(job)))),
      Some(ErrorKind::JobUnknown)
    );
    assert_eq!(
      kind(facade.cancel(&agent, JobRef { job: job.clone() })),
      Some(ErrorKind::JobUnknown)
    );
  }
  ended(&facade, &agent, slice::from_ref(&own)).unwrap();
  assert!(
    facade
      .status(&Caller::Local, view(&own, Budget::DEFAULT))
      .is_ok(),
    "the host's own user has each job"
  );
}

#[test]
fn logs_give_one_stream_of_a_task_through_a_lens_within_the_budget() {
  let dir = TestDir::new("facade-logs");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let count = 5000_u64;
  let job = Job {
    steps: vec![
      step("seq", &["1", &count.to_string()]).unwrap(),
      step("ls", &["/no/such/path"]).unwrap(),
      seen_by("printf", &[TAP], Some(LensName::Tap)).unwrap(),
    ],
    codes: Vec::new(),
    verdict: Verdict::Fail,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();

  let small = facade
    .logs(
      &Caller::Local,
      logs(&id, 0, Stream::Stdout, None, Budget::MIN),
    )
    .unwrap();
  assert!(canonical(&small).unwrap().len() <= Budget::MIN.bytes() as usize);
  assert_eq!(small.lines.total(), count);
  assert!(
    small.lines.shown() >= 1 && !small.lines.is_whole(),
    "{:?}",
    small.lines
  );
  assert_eq!(texts(&small.lines)[0], "1");
  let large = facade
    .logs(
      &Caller::Local,
      logs(&id, 0, Stream::Stdout, None, Budget::MAX),
    )
    .unwrap();
  assert!(large.lines.is_whole(), "{:?}", large.lines.omitted());
  assert_eq!(
    texts(&large.lines).last().map(String::as_str),
    Some(count.to_string().as_str())
  );

  let stderr = facade
    .logs(
      &Caller::Local,
      logs(&id, 1, Stream::Stderr, None, Budget::DEFAULT),
    )
    .unwrap();
  assert_eq!(stderr.lines.total(), 1, "{:?}", stderr.lines);
  assert!(texts(&stderr.lines)[0].contains("/no/such/path"));

  let lens = facade
    .logs(
      &Caller::Local,
      logs(&id, 2, Stream::Stdout, Some(LensName::Tap), Budget::DEFAULT),
    )
    .unwrap();
  assert_eq!(texts(&lens.lines), TAP_FAILURE);

  assert_eq!(
    kind(facade.logs(
      &Caller::Local,
      logs(&id, 9, Stream::Stdout, None, Budget::DEFAULT)
    )),
    Some(ErrorKind::TaskUnknown)
  );
  assert_eq!(
    kind(facade.logs(
      &Caller::Local,
      logs(
        &id,
        0,
        Stream::Stdout,
        Some(LensName::CargoTest),
        Budget::DEFAULT
      ),
    )),
    Some(ErrorKind::LensUnknown),
    "a lens that this host has no reader for"
  );
}

#[test]
fn status_and_result_fit_the_smallest_budget_and_say_what_they_left_out() {
  let dir = TestDir::new("facade-budget");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let many = 60;
  let job = Job {
    steps: (0..many).map(|_| step("false", &[]).unwrap()).collect(),
    codes: Vec::new(),
    verdict: Verdict::Fail,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();

  let status = facade
    .status(&Caller::Local, view(&id, Budget::MIN))
    .unwrap();
  assert!(canonical(&status).unwrap().len() <= Budget::MIN.bytes() as usize);
  assert_eq!(status.tasks.total(), many);
  assert!(!status.tasks.is_whole(), "{:?}", status.tasks.shown());

  let result = facade
    .result(&Caller::Local, view(&id, Budget::MIN))
    .unwrap();
  assert!(canonical(&result).unwrap().len() <= Budget::MIN.bytes() as usize);
  assert_eq!(result.verdict, Some(Verdict::Fail));
  assert_eq!(result.tally.planned, many);
  assert_eq!(result.failures.total(), many);
  assert!(!result.failures.is_whole(), "{:?}", result.failures.shown());

  let whole = facade
    .status(&Caller::Local, view(&id, Budget::MAX))
    .unwrap();
  assert!(whole.tasks.is_whole());
}

/// The comlog names who asked for the job's cancel.
fn assert_cancel_asked(state: &StateDir, job: &JobId) -> Fallible<()> {
  let kinds = kinds(state, job)?;
  let local = IdentityName::parse("local")?;
  assert!(
    kinds
      .iter()
      .any(|kind| matches!(kind, EventKind::CancelAsked { by } if *by == local)),
    "{kinds:?}"
  );
  Ok(())
}

/// The end of each task of the job, by the status at its end.
fn task_ends(facade: &dyn Answer, job: &JobId) -> Result<Vec<Option<TaskEnd>>, Refusal> {
  let status = facade.status(&Caller::Local, view(job, Budget::MAX))?;
  assert_eq!(status.state, JobState::Ended);
  Ok(
    status
      .tasks
      .items()
      .iter()
      .map(|now| now.end.clone())
      .collect(),
  )
}

/// The end of a task that a cancel stopped before it started.
fn not_run() -> Option<TaskEnd> {
  Some(TaskEnd::NotRun {
    why: NotRun::JobCancelled,
  })
}

#[test]
fn a_cancel_of_a_queued_job_takes_it_from_its_lane_and_a_wait_gives_its_end() {
  let dir = TestDir::new("facade-cancel-queue");
  let state = state_in(&dir).unwrap();
  let starts = Arc::new(AtomicUsize::new(0));
  let facade = facade(&state, Empty, Counted(Arc::clone(&starts))).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let ahead = facade
    .submit(
      &Caller::Local,
      submit_of("r1", &Job::held(&gate).unwrap()).unwrap(),
    )
    .unwrap()
    .job;
  holding(&state, &ahead).unwrap();
  let behind = facade
    .submit(
      &Caller::Local,
      submit_of("r2", &Job::plain().unwrap()).unwrap(),
    )
    .unwrap()
    .job;
  let queued = facade
    .status(&Caller::Local, view(&behind, Budget::DEFAULT))
    .unwrap();
  assert_eq!(queued.state, JobState::Queued);

  let cancelled = facade
    .cancel(
      &Caller::Local,
      JobRef {
        job: behind.clone(),
      },
    )
    .unwrap();
  assert_eq!(cancelled.state, JobState::Ended);
  ended(&facade, &Caller::Local, slice::from_ref(&behind)).unwrap();
  assert_eq!(task_ends(&facade, &behind).unwrap(), [not_run(), not_run()]);
  assert_cancel_asked(&state, &behind).unwrap();
  let nothing = facade
    .logs(
      &Caller::Local,
      logs(&behind, 0, Stream::Stdout, None, Budget::DEFAULT),
    )
    .unwrap();
  assert_eq!(
    nothing.lines.total(),
    0,
    "a task that never ran has no lines"
  );

  gate.open();
  ended(&facade, &Caller::Local, slice::from_ref(&ahead)).unwrap();
  let launched = [&ahead];
  assert_eq!(
    starts.load(Ordering::SeqCst),
    launched.len(),
    "only the job ahead starts its cymgr"
  );
}

#[test]
fn a_cancel_while_the_workspace_is_made_ends_the_job_before_its_cymgr_starts() {
  let dir = TestDir::new("facade-cancel-make");
  let state = state_in(&dir).unwrap();
  let (hold, ends) = Hold::new();
  let starts = Arc::new(AtomicUsize::new(0));
  let facade = facade(&state, HeldMake(hold), Counted(Arc::clone(&starts))).unwrap();
  let job = facade
    .submit(
      &Caller::Local,
      submit_of("r1", &Job::plain().unwrap()).unwrap(),
    )
    .unwrap()
    .job;
  ends.came().unwrap();

  let cancelled = facade
    .cancel(&Caller::Local, JobRef { job: job.clone() })
    .unwrap();
  assert_eq!(cancelled.state, JobState::Preparing);
  drop(ends);

  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
  assert_eq!(task_ends(&facade, &job).unwrap(), [not_run(), not_run()]);
  assert_cancel_asked(&state, &job).unwrap();
  let kinds = kinds(&state, &job).unwrap();
  assert!(
    !kinds
      .iter()
      .any(|kind| matches!(kind, EventKind::TaskStarted { .. })),
    "{kinds:?}"
  );
  assert_eq!(starts.load(Ordering::SeqCst), 0, "the host started cymgr");
}

#[test]
fn a_cancel_while_cymgr_is_started_ends_the_job_through_its_cancel_file() {
  let dir = TestDir::new("facade-cancel-start");
  let state = state_in(&dir).unwrap();
  let (hold, ends) = Hold::new();
  let facade = facade(&state, Empty, HeldSession(hold)).unwrap();
  let job = facade
    .submit(
      &Caller::Local,
      submit_of("r1", &Job::plain().unwrap()).unwrap(),
    )
    .unwrap()
    .job;
  ends.came().unwrap();

  let cancelled = facade
    .cancel(&Caller::Local, JobRef { job: job.clone() })
    .unwrap();
  assert_ne!(cancelled.state, JobState::Ended, "the host holds the job");
  drop(ends);

  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
  assert_eq!(task_ends(&facade, &job).unwrap(), [not_run(), not_run()]);
  assert_cancel_asked(&state, &job).unwrap();
}

#[test]
fn a_cancel_of_a_running_job_stops_its_task_and_a_wait_gives_its_end() {
  let dir = TestDir::new("facade-cancel-run");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let job = facade
    .submit(
      &Caller::Local,
      submit_of("r1", &Job::held(&gate).unwrap()).unwrap(),
    )
    .unwrap()
    .job;
  holding(&state, &job).unwrap();

  let cancelled = facade
    .cancel(&Caller::Local, JobRef { job: job.clone() })
    .unwrap();
  assert_eq!(cancelled.state, JobState::Running);

  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
  assert_eq!(
    task_ends(&facade, &job).unwrap(),
    [Some(TaskEnd::Cancelled), not_run()]
  );
  assert_cancel_asked(&state, &job).unwrap();
  drop(gate);
}

#[test]
fn a_cancel_of_a_job_that_has_ended_changes_nothing() {
  let dir = TestDir::new("facade-cancel-end");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let plain = Job::plain().unwrap();
  let job = facade
    .submit(&Caller::Local, submit_of("r1", &plain).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
  let before = kinds(&state, &job).unwrap();

  let cancelled = facade
    .cancel(&Caller::Local, JobRef { job: job.clone() })
    .unwrap();
  assert_eq!(cancelled.state, JobState::Ended);
  assert_eq!(kinds(&state, &job).unwrap(), before);
  assert!(
    !state.job(&job).cancel().exists(),
    "no cancel file is written"
  );
}

/// A job of one task that prints [`TAP`] through the TAP lens, run to its
/// end on the facade.
fn tap_job(facade: &dyn Answer) -> Fallible<JobId> {
  let job = Job {
    steps: vec![seen_by("printf", &[TAP], Some(LensName::Tap))?],
    codes: Vec::new(),
    verdict: Verdict::Fail,
  };
  let id = facade.submit(&Caller::Local, submit_of("r1", &job)?)?.job;
  ended(facade, &Caller::Local, slice::from_ref(&id))?;
  Ok(id)
}

/// A lens that the host does not read, as its facts say.
fn unread(reads: &[LensName]) -> Option<LensName> {
  LensName::ALL.into_iter().find(|lens| !reads.contains(lens))
}

#[test]
fn logs_through_a_lens_that_the_host_does_not_read_gets_lens_unknown_with_the_lenses_that_it_reads()
{
  let dir = TestDir::new("facade-lens-logs");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = tap_job(&facade).unwrap();
  let reads = facade.facts(&Caller::Local).unwrap().lenses;
  let lens = unread(&reads).expect("a lens that the host does not read");

  let asked = logs(&id, 0, Stream::Stdout, Some(lens), Budget::DEFAULT);
  let refusal = facade.logs(&Caller::Local, asked).unwrap_err();
  assert_eq!(
    refusal,
    Refusal::LensUnknown {
      lens,
      lenses: reads.clone(),
    }
  );
  assert_eq!(refusal.kind(), ErrorKind::LensUnknown);
}

#[test]
fn the_next_step_of_lens_unknown_names_each_lens_that_facts_list() {
  let dir = TestDir::new("facade-lens-next");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let reads = facade.facts(&Caller::Local).unwrap().lenses;
  let lens = unread(&reads).expect("a lens that the host does not read");
  let next = Refusal::LensUnknown {
    lens,
    lenses: reads.clone(),
  }
  .next();
  assert!(
    !reads.is_empty() && reads.iter().all(|read| next.contains(read.as_str())),
    "the next step names each lens of facts: {next}"
  );
}

#[test]
fn facts_list_each_lens_that_the_host_reads_and_logs_read_through_those_lenses_alone() {
  let dir = TestDir::new("facade-lens-facts");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = tap_job(&facade).unwrap();
  let reads = facade.facts(&Caller::Local).unwrap().lenses;
  assert!(!reads.is_empty(), "the host reads at least one lens");

  let answered: Vec<(LensName, Option<ErrorKind>)> = LensName::ALL
    .into_iter()
    .map(|lens| {
      let asked = logs(&id, 0, Stream::Stdout, Some(lens), Budget::DEFAULT);
      (lens, kind(facade.logs(&Caller::Local, asked)))
    })
    .collect();
  let read: Vec<LensName> = answered
    .iter()
    .filter(|(_, refused)| refused.is_none())
    .map(|(lens, _)| *lens)
    .collect();
  assert_eq!(read, reads, "facts list the lenses that logs read through");
  let want: Vec<(LensName, Option<ErrorKind>)> = LensName::ALL
    .into_iter()
    .map(|lens| {
      let refused = (!reads.contains(&lens)).then_some(ErrorKind::LensUnknown);
      (lens, refused)
    })
    .collect();
  assert_eq!(answered, want);
}

#[test]
fn a_submit_whose_task_names_a_lens_that_the_host_does_not_read_gets_lens_unknown_and_no_job() {
  let dir = TestDir::new("facade-lens-submit");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let reads = facade.facts(&Caller::Local).unwrap().lenses;
  let lens = unread(&reads).expect("a lens that the host does not read");
  let job = Job {
    steps: vec![
      step("true", &[]).unwrap(),
      seen_by("printf", &[TAP], Some(lens)).unwrap(),
    ],
    codes: Vec::new(),
    verdict: Verdict::Fail,
  };

  match facade.submit(&Caller::Local, submit_of("r1", &job).unwrap()) {
    Err(refusal) => assert_eq!(
      refusal,
      Refusal::LensUnknown {
        lens,
        lenses: reads
      }
    ),
    Ok(made) => panic!("job {} for a lens that the host does not read", made.job),
  }
  assert_eq!(
    state.ids().unwrap(),
    Vec::<JobId>::new(),
    "the host makes no job"
  );

  let unknown_verb = Job {
    steps: vec![seen_by("nope", &[], Some(lens)).unwrap()],
    codes: Vec::new(),
    verdict: Verdict::Fail,
  };
  assert_eq!(
    kind(facade.submit(&Caller::Local, submit_of("r2", &unknown_verb).unwrap())),
    Some(ErrorKind::VerbUnknown),
    "the policy's checks come first"
  );
}
