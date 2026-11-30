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
//! AT-1c95694d.1: facts lists each lens that the host reads, and one test
//! holds that list and the host's readers together. At cybri/0.2 the host
//! has a reader for each lens name, so lens_unknown went: a lens name that
//! is not in the list is invalid params (the host bank's package 4).

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, Permissions};
use std::io::{self, Write};
use std::num::NonZeroU64;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use cybrisvcs::facade::Facade;
use cybrisvcs::fatline::serve::Answer;
use cybrisvcs::host::approval::{Approver, ApproverKey};
use cybrisvcs::host::launch::Session;
use cybrisvcs::host::policy::HostOs;
use cybrisvcs::host::registry::{StateDir, write_spec};
use cybrisvcs::host::workspace::Repos;
use cybrisvcs::host::{Config, Host, Secret, VERSION, devbin};
use cybrisvcs::job::files::Program;
use cybrisvcs::job::secrets;
use cybrisvcs::lens::seal;
use cybrisvcs::model::calls::{
  ApprovalGrant, Caller, GRANT_NAMESPACE, JobRef, JobView, LogsOf, Submit, Waited, Window,
  grant_text,
};
use cybrisvcs::model::event::{EventKind, Millis, Stream, WorkDigest};
use cybrisvcs::model::facts::Lane;
use cybrisvcs::model::grant::EffectClass;
use cybrisvcs::model::ids::{
  HostName, IdentityName, JobId, LaneName, RepoName, RequestId, Rev, SecretName, Sha256, TaskPath,
  VerbName,
};
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::model::seal::{ErrorsFile, GateName};
use cybrisvcs::model::state::{HostFault, JobState, NotRun, TaskEnd, TaskState};
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::model::work::{Seconds, Step, WorkError};
use cybrisvcs::wire::Shown;
use cybrisvcs::wire::budget::Budget;
use cybrisvcs::wire::error::ErrorKind;
use cybrisvcs::wire::line::canonical;
use testkit::dir::TestDir;

use crate::support::{
  AGENT, ARG_TEXT_MOST, ARGS_MOST, CYBRID, Counted, Empty, Fallible, Gate, HOST, HeldMake,
  HeldSession, Hold, Job, LANE, PATIENCE, REPO, TAP_VERB, about, facade, git, holding, kinds,
  policy, seen_by, step, submit_of, wait_all, work,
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
    window: Window::Head,
    lines: None,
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
  assert_eq!(facts.os, HostOs::this().as_str());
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
  let local = Caller::Local.comlog_name()?;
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

// AT-81f8306a.12: facts list each lens name, and logs read through each one
// with no refusal, because the host has a reader for each name (C4).
#[test]
fn facts_list_each_lens_name_and_logs_read_through_each_one() {
  let dir = TestDir::new("facade-lens-facts");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let id = tap_job(&facade).unwrap();
  let reads = facade.facts(&Caller::Local).unwrap().lenses;
  assert_eq!(reads, LensName::ALL.to_vec(), "facts list each lens name");

  for lens in LensName::ALL {
    let asked = logs(&id, 0, Stream::Stdout, Some(lens), Budget::DEFAULT);
    assert_eq!(
      kind(facade.logs(&Caller::Local, asked)),
      None,
      "logs read through {}",
      lens.as_str()
    );
  }
}

// AT-81f8306a.17: the host fills the lens of each run that names none with
// its verb's lens in the policy: TAP_VERB's runs take the TAP lens. The
// submit's answer names each step's lens and counts the tasks that end on
// their exit code alone. The job keeps the filled work, so its digest is
// the filled work's, and cymgr reads each task through its filled lens:
// TAP fails the task that exits with 0. The status names each step's lens
// (C2).
#[test]
fn the_host_fills_each_run_s_lens_and_the_answer_and_the_status_name_each_one() {
  let dir = TestDir::new("facade-lens-fill");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let job = Job {
    steps: vec![step(TAP_VERB, &[TAP]).unwrap(), step("true", &[]).unwrap()],
    codes: Vec::new(),
    verdict: Verdict::Fail,
  };

  let submitted = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap();
  let lenses = vec![Some(LensName::Tap), None];
  assert_eq!(submitted.lenses, lenses);
  assert_eq!(submitted.exit_only_tasks, 1);
  let id = submitted.job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();

  let record = state.read(&id).unwrap().unwrap();
  assert_eq!(record.spec.work.lenses(), lenses);
  let digest = WorkDigest::of(&record.spec.work).unwrap();
  assert!(
    kinds(&state, &id)
      .unwrap()
      .iter()
      .any(|kind| matches!(kind, EventKind::Accepted { work, .. } if *work == digest)),
    "the job's digest is the filled work's"
  );
  let result = facade
    .result(&Caller::Local, view(&id, Budget::DEFAULT))
    .unwrap();
  assert_eq!(result.verdict, Some(Verdict::Fail));
  assert_eq!(
    result.tests.map(|counts| (counts.ok, counts.not_ok)),
    Some((1, 1))
  );

  let status = facade
    .status(&Caller::Local, view(&id, Budget::DEFAULT))
    .unwrap();
  assert_eq!(status.lenses, Shown::all(lenses));
}

/// A devbin of one file: each run prints one green seal line, with the seal
/// lens's prefix and version, and with the workspace's revision, which its
/// detached HEAD holds.
fn sealing() -> String {
  format!(
    r#"#!/bin/sh
rev=$(cat .git/HEAD)
printf '{prefix}{version} {{"verdict":"green","exit":0,"gate":"TEST","counts":{{"passed":1,"failed":0,"skipped":0}},"commit":"%s","commit_at_close":"%s"}}\n' "$rev" "$rev"
"#,
    prefix = seal::PREFIX,
    version = seal::VERSION,
  )
}

/// Commits the whole work tree of the repository at `repo`.
fn commit_all(repo: &Path) -> Fallible<Rev> {
  git(repo, &["add", "--all"])?;
  git(repo, &["commit", "-q", "-m", "devbin"])?;
  Ok(Rev::parse(&git(repo, &["rev-parse", "HEAD"])?)?)
}

/// The facade over a host with `repo` as the test project's repository,
/// whose surface is devbin's and whose policy accepts `manifests`.
fn devbin_facade(state: &StateDir, repo: &Path, manifests: BTreeSet<Sha256>) -> Fallible<Facade> {
  let mut policy = policy()?;
  policy.devbin_manifests = manifests;
  for project in policy.projects.values_mut() {
    project.surface = Program {
      path: PathBuf::from("bin/devbin"),
      args: Vec::new(),
    };
  }
  let repos = Repos::new(BTreeMap::from([(RepoName::parse(REPO)?, repo.to_owned())]));
  let host = Host::open(Config {
    state: state.clone(),
    policy,
    launcher: Box::new(Session::new(CYBRID)),
    workspaces: Box::new(repos),
  })?;
  Ok(Facade::new(host, about()?))
}

// AT-81f8306a.39: on a host whose policy accepts the devbin of a revision, a
// submit fills each run's lens with devbin-seal, the job runs devbin, and
// the fold reads its seal line. A run that names another lens gets
// lens_mismatch, a revision whose devbin differs from the accepted manifest
// gets manifest_mismatch, and a policy that accepts no manifest keeps the
// verb's own lens (C9).
#[test]
fn a_revision_whose_devbin_the_policy_accepts_runs_through_the_seal_lens() {
  let dir = TestDir::new("facade-devbin");
  let repo = dir.path().join("repo");
  fs::create_dir_all(repo.join("bin/.devbin")).unwrap();
  git(&repo, &["init", "-q"]).unwrap();
  let entry = repo.join("bin/devbin");
  let sealing = sealing();
  fs::write(&entry, &sealing).unwrap();
  fs::set_permissions(&entry, Permissions::from_mode(0o755)).unwrap();
  let listed: [(&str, &[u8]); 1] = [("bin/devbin", sealing.as_bytes())];
  let lines: String = listed
    .iter()
    .map(|(path, bytes)| devbin::file_line(path, bytes))
    .collect();
  let manifest = format!("# devbin manifest\n{lines}");
  fs::write(repo.join(devbin::MANIFEST), &manifest).unwrap();
  let head = commit_all(&repo).unwrap();
  let state = state_in(&dir).unwrap();
  let accepted = BTreeSet::from([devbin::digest(manifest.as_bytes())]);
  let facade = devbin_facade(&state, &repo, accepted.clone()).unwrap();
  let at = |rev: &Rev, request: &str, steps: Vec<Step>| {
    let mut work = work(steps).unwrap();
    work.workspace.rev = rev.clone();
    Submit {
      request: RequestId::parse(request).unwrap(),
      work,
    }
  };
  let plain = || vec![step("true", &[]).unwrap()];

  let submitted = facade
    .submit(&Caller::Local, at(&head, "r1", plain()))
    .unwrap();
  assert_eq!(submitted.lenses, [Some(LensName::DevbinSeal)]);
  let job = submitted.job;
  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
  let result = facade
    .result(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  assert_eq!(result.verdict, Some(Verdict::Pass), "{result:?}");
  let status = facade
    .status(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  let gates: Vec<Option<GateName>> = status
    .tasks
    .items()
    .iter()
    .filter_map(|task| task.seal.as_ref())
    .flat_map(|row| row.gates.iter().map(|gate| gate.gate.clone()))
    .collect();
  assert_eq!(gates, [GateName::parse("TEST")]);

  let tapped = vec![seen_by("true", &[], Some(LensName::Tap)).unwrap()];
  match facade.submit(&Caller::Local, at(&head, "r2", tapped)) {
    Err(Refusal::LensMismatch { lens, .. }) => assert_eq!(lens, Some(LensName::DevbinSeal)),
    answer => panic!("the host gives the verb the seal lens: {answer:?}"),
  }

  fs::write(&entry, b"#!/bin/sh\nexit 0\n").unwrap();
  let changed = commit_all(&repo).unwrap();
  match facade.submit(&Caller::Local, at(&changed, "r3", plain())) {
    Err(Refusal::ManifestMismatch { file, files }) => {
      let differ = u64::try_from(listed.len()).unwrap();
      assert_eq!((file.as_str(), files), (listed[0].0, differ));
    }
    answer => panic!("devbin differs from its manifest: {answer:?}"),
  }

  let none = TestDir::new("facade-devbin-none");
  let state = state_in(&none).unwrap();
  let unpinned = devbin_facade(&state, &repo, BTreeSet::new()).unwrap();
  let submitted = unpinned
    .submit(&Caller::Local, at(&head, "r4", plain()))
    .unwrap();
  assert_eq!(submitted.lenses, [None]);
  ended(&unpinned, &Caller::Local, &[submitted.job]).unwrap();
}

/// A devbin whose run fails two gates and passes one: each red gate writes
/// its .errors file, the second with no newline at its end, and the green
/// gate names a file that is not there. Each seal line has the seal lens's
/// prefix and version.
fn failing() -> String {
  format!(
    r#"#!/bin/sh
rev=$(cat .git/HEAD)
mkdir -p tmp
printf 'not ok 2 - the second test\n# a diagnostic\n' > tmp/red.errors
printf 'not ok 1 - a test of the third gate' > tmp/third.errors
seal() {{
  printf '{prefix}{version} {{"verdict":"%s","exit":%s,"gate":"%s","counts":null,"commit":"%s","commit_at_close":"%s","errors":"%s"}}\n' "$1" "$2" "$3" "$rev" "$rev" "$4"
}}
seal red 1 SHELL tmp/red.errors
seal green 0 RUST tmp/none.errors
seal red 1 BATS tmp/third.errors
exit 1
"#,
    prefix = seal::PREFIX,
    version = seal::VERSION,
  )
}

// AT-81f8306a.91: a failed seal task keeps a copy of each .errors file that
// its lines name, its row says what became of each one, and its failure
// lines in the result are the lines of the copies of its gates that are not
// green, in their order (C10).
#[test]
fn a_failed_seal_task_shows_the_lines_of_its_kept_errors_files() {
  let dir = TestDir::new("facade-errors");
  let repo = dir.path().join("repo");
  fs::create_dir_all(repo.join("bin/.devbin")).unwrap();
  git(&repo, &["init", "-q"]).unwrap();
  let entry = repo.join("bin/devbin");
  let failing = failing();
  fs::write(&entry, &failing).unwrap();
  fs::set_permissions(&entry, Permissions::from_mode(0o755)).unwrap();
  let manifest = format!(
    "# devbin manifest\n{}",
    devbin::file_line("bin/devbin", failing.as_bytes())
  );
  fs::write(repo.join(devbin::MANIFEST), &manifest).unwrap();
  let head = commit_all(&repo).unwrap();
  let state = state_in(&dir).unwrap();
  let accepted = BTreeSet::from([devbin::digest(manifest.as_bytes())]);
  let facade = devbin_facade(&state, &repo, accepted).unwrap();
  let mut work = work(vec![step("true", &[]).unwrap()]).unwrap();
  work.workspace.rev = head;
  let request = RequestId::parse("r1").unwrap();

  let job = facade
    .submit(&Caller::Local, Submit { request, work })
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();

  let status = facade
    .status(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  let kept: Vec<Option<ErrorsFile>> = status
    .tasks
    .items()
    .iter()
    .filter_map(|task| task.seal.as_ref())
    .flat_map(|row| row.gates.iter().map(|gate| gate.errors_file))
    .collect();
  assert_eq!(
    kept,
    [
      Some(ErrorsFile::Kept),
      Some(ErrorsFile::Missing),
      Some(ErrorsFile::Kept)
    ]
  );
  let result = facade
    .result(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  assert_eq!(result.verdict, Some(Verdict::Fail), "{result:?}");
  let failures = result.failures.items();
  assert_eq!(
    texts(&failures[0].lines),
    [
      "not ok 2 - the second test",
      "# a diagnostic",
      "not ok 1 - a test of the third gate",
    ]
  );
}

/// The logs of the first task's stdout, at the default budget, with no window
/// named.
fn default_logs(job: &JobId, lens: Option<LensName>) -> LogsOf {
  LogsOf {
    window: Window::default(),
    ..logs(job, 0, Stream::Stdout, lens, Budget::DEFAULT)
  }
}

// AT-81f8306a.93: logs shows the last lines of the view by default, the first
// ones for a head window, and at most the lines that it asks for. It gives
// the place of the first line shown, and for a view with no lens the bytes of
// the raw log before it. Through a lens the window cuts the lens's lines, and
// there are no such bytes (C11).
#[test]
fn logs_shows_the_end_of_the_view_that_it_asks_for() {
  let dir = TestDir::new("facade-logs-window");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let all = ["1", "2", "3", "4", "5"];
  let last = all[all.len() - 1];
  let printed = "not ok 1 a\\nnot ok 2 b\\n1..2\\n";
  let job = Job {
    steps: vec![
      step("seq", &[all[0], last]).unwrap(),
      seen_by("printf", &[printed], Some(LensName::Tap)).unwrap(),
    ],
    codes: Vec::new(),
    verdict: Verdict::Fail,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();
  let view_of = |asked: LogsOf| facade.logs(&Caller::Local, asked).unwrap();

  let whole = view_of(default_logs(&id, None));
  assert_eq!(texts(&whole.lines), all);
  assert_eq!(whole.first_line, Some(1));
  assert_eq!(whole.bytes_before, Some(0));

  let few = 2;
  let most = NonZeroU64::new(u64::try_from(few).unwrap());
  let skipped = all.len() - few;
  let bytes = all[..skipped]
    .iter()
    .map(|line| line.len() + 1)
    .sum::<usize>();
  let tail = view_of(LogsOf {
    lines: most,
    ..default_logs(&id, None)
  });
  assert_eq!(texts(&tail.lines), all[skipped..]);
  assert_eq!(tail.lines.total(), u64::try_from(all.len()).unwrap());
  assert_eq!(tail.first_line, u64::try_from(skipped + 1).ok());
  assert_eq!(tail.bytes_before, u64::try_from(bytes).ok());

  let head = view_of(LogsOf {
    window: Window::Head,
    lines: most,
    ..default_logs(&id, None)
  });
  assert_eq!(texts(&head.lines), all[..few]);
  assert_eq!(head.first_line, Some(1));
  assert_eq!(head.bytes_before, Some(0));

  let failures = view_of(LogsOf {
    task: task(1),
    lines: NonZeroU64::new(1),
    ..default_logs(&id, Some(LensName::Tap))
  });
  assert_eq!(texts(&failures.lines), ["not ok 2 b"]);
  assert_eq!(failures.first_line, Some(failures.lines.total()));
  assert_eq!(failures.bytes_before, None);
}

// AT-81f8306a.94: a failure with no lens shows the last lines of each stream
// that is not empty, stderr first, each in its share of the budget, so a long
// stream never hides the other one (C11).
#[test]
fn a_failure_with_no_lens_shows_the_end_of_each_of_its_streams() {
  let dir = TestDir::new("facade-failure-tails");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let most = 10_000_u64;
  let script = format!("seq 1 {most}; echo boom >&2; exit 1");
  let job = Job {
    steps: vec![step("sh", &["-c", &script]).unwrap()],
    codes: vec![1],
    verdict: Verdict::Fail,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();

  let result = facade
    .result(&Caller::Local, view(&id, Budget::DEFAULT))
    .unwrap();
  let shown = texts(&result.failures.items()[0].lines);
  assert_eq!(shown[0], "boom", "{shown:?}");
  let numbers: Vec<u64> = shown[1..]
    .iter()
    .map(|line| line.parse().unwrap())
    .collect();
  assert!(numbers.len() > 1, "{shown:?}");
  let first = numbers[0];
  let want: Vec<u64> = (first..=most).collect();
  assert_eq!(numbers, want, "the last lines of stdout, in their order");
  assert_eq!(result.failures.items()[0].lines.total(), most + 1);
}

/// cywkr, beside the cybrid under test: cargo builds both for the
/// workspace's tests.
fn cywkr() -> PathBuf {
  Path::new(CYBRID).with_file_name("cywkr")
}

/// The facade over a host whose `sh` gets the secret `api` in
/// CYBRI_TEST_KEY, through cywkr, from a file of `mode` that holds `value`.
fn secret_facade(state: &StateDir, value: &str, mode: u32) -> Fallible<Facade> {
  let api = SecretName::parse("api")?;
  let mut policy = policy()?;
  let carried = Secret {
    env: "CYBRI_TEST_KEY".to_owned(),
  };
  policy.secrets.insert(api.clone(), carried);
  policy.local.secrets.insert(api.clone());
  let sh = VerbName::parse("sh")?;
  for project in policy.projects.values_mut() {
    if let Some(spec) = project.verbs.get_mut(&sh) {
      spec.secrets.insert(api.clone());
    }
  }
  policy.launcher = Program {
    path: cywkr(),
    args: Vec::new(),
  };
  fs::create_dir_all(state.secrets())?;
  let file = secrets::file_of(&state.secrets(), &api);
  fs::write(&file, format!("{value}\n"))?;
  fs::set_permissions(&file, Permissions::from_mode(mode))?;
  let host = Host::open(Config {
    state: state.clone(),
    policy,
    launcher: Box::new(Session::new(CYBRID)),
    workspaces: Box::new(Empty),
  })?;
  Ok(Facade::new(host, about()?))
}

// AT-81f8306a.97: a task of a verb that names a secret gets its value in the
// variable that the policy names, from the secret's own file, through
// cywkr's stdin, and no process's arguments hold it (C20).
#[test]
fn a_task_gets_its_secret_by_cywkr_s_stdin_and_no_argument_holds_it() {
  let dir = TestDir::new("facade-secret");
  let state = state_in(&dir).unwrap();
  let value = "a-long-test-secret-value";
  let facade = secret_facade(&state, value, 0o600).unwrap();
  let script = "printf '%s\\n' \"${#CYBRI_TEST_KEY}\"; \
    case \"$(ps -A -o args=)\" in *\"$CYBRI_TEST_KEY\"*) echo leaked;; *) echo clean;; esac";
  let job = Job {
    steps: vec![step("sh", &["-c", script]).unwrap()],
    codes: Vec::new(),
    verdict: Verdict::Pass,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();

  let view = facade
    .logs(&Caller::Local, default_logs(&id, None))
    .unwrap();
  assert_eq!(
    texts(&view.lines),
    [value.len().to_string(), "clean".to_owned()]
  );
}

// AT-81f8306a.98: a task whose secret's file another user can read does not
// start: it ends as a host fault whose detail names the secret and holds no
// value (C20).
#[test]
fn a_secret_that_other_users_can_read_stops_its_task_as_a_host_fault() {
  let dir = TestDir::new("facade-secret-open");
  let state = state_in(&dir).unwrap();
  let value = "a-long-test-secret-value";
  let facade = secret_facade(&state, value, 0o644).unwrap();
  let job = Job {
    steps: vec![step("sh", &["-c", "true"]).unwrap()],
    codes: Vec::new(),
    verdict: Verdict::Error,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();

  let status = facade
    .status(&Caller::Local, view(&id, Budget::DEFAULT))
    .unwrap();
  let end = status.tasks.items()[0].end.clone();
  match end {
    Some(TaskEnd::HostFault { fault, detail }) => {
      assert_eq!(fault, HostFault::Spawn);
      assert!(detail.as_str().contains("api"), "{}", detail.as_str());
      assert!(!detail.as_str().contains(value), "{}", detail.as_str());
    }
    other => panic!("the task did not start: {other:?}"),
  }
}

/// `value` in the standard base64, as the host's `base64` writes it.
fn in_base64(value: &str) -> Fallible<String> {
  let mut child = Command::new("base64")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()?;
  child
    .stdin
    .take()
    .ok_or_else(|| io::Error::other("base64 has no stdin"))?
    .write_all(value.as_bytes())?;
  let out = child.wait_with_output()?;
  Ok(
    String::from_utf8(out.stdout)?
      .trim()
      .trim_end_matches('=')
      .to_owned(),
  )
}

// AT-81f8306a.100: no answer of the host holds a secret's value: the task's
// logs are scrubbed before they are sealed, so the raw log on disk, logs, and
// result's failure lines show its mark alone, in each form (C21).
#[test]
fn a_secret_that_a_task_prints_reaches_no_log_and_no_answer() {
  let dir = TestDir::new("facade-scrub");
  let state = state_in(&dir).unwrap();
  let value = "a-long-test-secret-value";
  let facade = secret_facade(&state, value, 0o600).unwrap();
  let script = "printf '%s\\n' \"$CYBRI_TEST_KEY\"; \
    printf %s \"$CYBRI_TEST_KEY\" | base64; \
    printf 'failed with %s\\n' \"$CYBRI_TEST_KEY\" >&2; exit 1";
  let job = Job {
    steps: vec![step("sh", &["-c", script]).unwrap()],
    codes: vec![1],
    verdict: Verdict::Fail,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();
  let encoded = in_base64(value).unwrap();
  let held = |text: &str| text.contains(value) || text.contains(&encoded);

  let stdout = facade
    .logs(&Caller::Local, default_logs(&id, None))
    .unwrap();
  let shown = texts(&stdout.lines).join("\n");
  assert!(!held(&shown), "{shown}");
  assert_eq!(texts(&stdout.lines)[0], "[secret api]");
  let result = facade
    .result(&Caller::Local, view(&id, Budget::DEFAULT))
    .unwrap();
  let failure = texts(&result.failures.items()[0].lines).join("\n");
  assert!(failure.contains("failed with [secret api]"), "{failure}");
  assert!(!held(&failure), "{failure}");
  let files = state.job(&id).task(task(0));
  for stream in [Stream::Stdout, Stream::Stderr] {
    let raw = fs::read_to_string(files.log(stream)).unwrap();
    assert!(!held(&raw), "{stream:?}: {raw}");
  }
}

// AT-81f8306a.101: the logs of a task that still runs, which are not sealed
// yet, are scrubbed as they are read (C21).
#[test]
fn the_logs_of_a_running_task_with_a_secret_show_no_value() {
  let dir = TestDir::new("facade-scrub-live");
  let state = state_in(&dir).unwrap();
  let value = "a-long-test-secret-value";
  let facade = secret_facade(&state, value, 0o600).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  // The task holds the gate before it prints, so the test can let it go as
  // soon as the value shows.
  let script = "exec 3< \"$1\"; printf '%s\\n' \"$CYBRI_TEST_KEY\"; cat <&3";
  let job = Job {
    steps: vec![step("sh", &["-c", script, "sh", gate.path()]).unwrap()],
    codes: Vec::new(),
    verdict: Verdict::Pass,
  };
  let id = facade
    .submit(&Caller::Local, submit_of("r1", &job).unwrap())
    .unwrap()
    .job;
  let deadline = Instant::now() + PATIENCE;
  let shown = loop {
    let view = facade
      .logs(&Caller::Local, default_logs(&id, None))
      .unwrap();
    if view.lines.total() > 0 {
      break texts(&view.lines);
    }
    assert!(Instant::now() < deadline, "the task printed nothing");
    thread::sleep(Duration::from_millis(10));
  };
  assert_eq!(shown, ["[secret api]"]);
  gate.open();
  ended(&facade, &Caller::Local, slice::from_ref(&id)).unwrap();
}

/// The facade over a host whose `true` verb publishes, with `approver` to
/// grant its runs.
fn approving_facade(state: &StateDir, approver: Option<Approver>) -> Fallible<Facade> {
  let mut policy = policy()?;
  policy.approver = approver;
  let verb = VerbName::parse("true")?;
  for project in policy.projects.values_mut() {
    if let Some(spec) = project.verbs.get_mut(&verb) {
      spec.class = EffectClass::Publish;
    }
  }
  let host = Host::open(Config {
    state: state.clone(),
    policy,
    launcher: Box::new(Session::new(CYBRID)),
    workspaces: Box::new(Empty),
  })?;
  Ok(Facade::new(host, about()?))
}

/// The approver, as admission names it.
fn approver() -> Fallible<Caller> {
  Ok(Caller::Approver(IdentityName::parse("hv")?))
}

/// A job of one run of the publishing verb.
fn publishing() -> Fallible<Job> {
  Ok(Job {
    steps: vec![step("true", &[])?],
    codes: Vec::new(),
    verdict: Verdict::Incomplete,
  })
}

// AT-81f8306a.102: a job whose plan has a publish verb is parked: its submit
// says so, it takes no lane and starts no task, and its submitter's cancel
// ends it with each task not run (C15, C18).
#[test]
fn a_job_that_waits_for_a_grant_starts_no_task_until_a_cancel_ends_it() {
  let dir = TestDir::new("facade-park");
  let state = state_in(&dir).unwrap();
  let (_, hv) = approver_key(dir.path(), "hv").unwrap();
  let facade = approving_facade(&state, Some(hv)).unwrap();

  let submitted = facade
    .submit(
      &Caller::Local,
      submit_of("r1", &publishing().unwrap()).unwrap(),
    )
    .unwrap();
  assert!(submitted.parked);
  let job = submitted.job;
  let status = facade
    .status(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  assert_eq!(status.state, JobState::Parked);
  assert!(
    kinds(&state, &job)
      .unwrap()
      .iter()
      .all(|kind| matches!(kind, EventKind::Accepted { parked: true, .. })),
    "no lane and no task"
  );

  let cancelled = facade
    .cancel(&Caller::Local, JobRef { job: job.clone() })
    .unwrap();
  assert_eq!(cancelled.state, JobState::Ended);
  let status = facade
    .status(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  let ends: Vec<Option<TaskEnd>> = status
    .tasks
    .items()
    .iter()
    .map(|task| task.end.clone())
    .collect();
  let not_run = Some(TaskEnd::NotRun {
    why: NotRun::JobCancelled,
  });
  assert_eq!(ends, [not_run]);
  assert!(
    facade
      .approvals_list(&approver().unwrap())
      .unwrap()
      .jobs
      .is_empty()
  );
}

// AT-81f8306a.103: a parked job stays parked across a restart of cybrid
// (C18).
#[test]
fn a_parked_job_stays_parked_across_a_restart() {
  let dir = TestDir::new("facade-park-restart");
  let state = state_in(&dir).unwrap();
  let (_, hv) = approver_key(dir.path(), "hv").unwrap();
  let before = approving_facade(&state, Some(hv.clone())).unwrap();
  let job = before
    .submit(
      &Caller::Local,
      submit_of("r1", &publishing().unwrap()).unwrap(),
    )
    .unwrap()
    .job;
  drop(before);

  let after = approving_facade(&state, Some(hv)).unwrap();

  let status = after
    .status(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  assert_eq!(status.state, JobState::Parked);
  let listed = after.approvals_list(&approver().unwrap()).unwrap();
  let jobs: Vec<&JobId> = listed.jobs.items().iter().map(|row| &row.job).collect();
  assert_eq!(jobs, [&job]);
}

// AT-81f8306a.104: approvals.list shows each parked job, in the order in
// which it parked, with its identity, repo, revision, work digest, whole
// work, lane, surface, and each task's verb, class, and arguments. Only the
// approver can list them (C16, .32).
#[test]
fn approvals_list_shows_the_approver_each_parked_job_and_its_commands() {
  let dir = TestDir::new("facade-approvals");
  let state = state_in(&dir).unwrap();
  let (_, hv) = approver_key(dir.path(), "hv").unwrap();
  let facade = approving_facade(&state, Some(hv)).unwrap();
  let work = publishing().unwrap();
  let local = facade
    .submit(&Caller::Local, submit_of("r1", &work).unwrap())
    .unwrap()
    .job;
  let agent = agent().unwrap();
  let agents = facade
    .submit(&agent, submit_of("r1", &work).unwrap())
    .unwrap()
    .job;

  let listed = facade.approvals_list(&approver().unwrap()).unwrap();

  let rows = listed.jobs.items();
  let jobs: Vec<&JobId> = rows.iter().map(|row| &row.job).collect();
  assert_eq!(jobs, [&local, &agents]);
  let identities: Vec<Option<IdentityName>> = rows.iter().map(|row| row.identity.clone()).collect();
  assert_eq!(identities, [None, IdentityName::parse(AGENT).ok()]);
  let record = state.read(&local).unwrap().unwrap();
  let row = &rows[0];
  let digest = WorkDigest::of(&record.spec.work).unwrap();
  assert_eq!(row.digest, digest);
  assert_eq!(row.work, record.spec.work);
  assert_eq!(row.repo, record.spec.work.workspace.repo);
  assert_eq!(row.rev, record.spec.work.workspace.rev);
  assert_eq!(row.lane, LaneName::parse(LANE).unwrap());
  assert_eq!(row.surface.path, record.spec.surface.path);
  let tasks: Vec<(VerbName, EffectClass, Vec<String>)> = row
    .tasks
    .iter()
    .map(|task| (task.verb.clone(), task.class, task.args.clone()))
    .collect();
  let publish = VerbName::parse("true").unwrap();
  assert_eq!(tasks, [(publish, EffectClass::Publish, Vec::new())]);
  for caller in [Caller::Local, agent] {
    assert_eq!(
      kind(facade.approvals_list(&caller)),
      Some(ErrorKind::NotApprover)
    );
  }
}

/// A new ed25519 key pair `name` in `dir`: the private key's path, and the
/// approver `hv` whose public key the policy holds.
fn approver_key(dir: &Path, name: &str) -> Fallible<(PathBuf, Approver)> {
  let key = dir.join(name);
  let made = Command::new("/usr/bin/ssh-keygen")
    .args(["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f"])
    .arg(&key)
    .status()?;
  assert!(made.success(), "ssh-keygen: {made}");
  let public = fs::read_to_string(key.with_extension("pub"))?;
  let approver = Approver {
    identity: IdentityName::parse("hv")?,
    key: ApproverKey::parse(public.trim_end())?,
  };
  Ok((key, approver))
}

/// The signature of `text` by the private key at `key`, in `namespace`, as
/// `ssh-keygen -Y sign` writes it.
fn signed(key: &Path, namespace: &str, text: &str) -> Fallible<String> {
  let mut child = Command::new("/usr/bin/ssh-keygen")
    .args(["-q", "-Y", "sign", "-n", namespace, "-f"])
    .arg(key)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()?;
  child
    .stdin
    .take()
    .ok_or("ssh-keygen took no input")?
    .write_all(text.as_bytes())?;
  let output = child.wait_with_output()?;
  assert!(output.status.success(), "ssh-keygen -Y sign: {output:?}");
  Ok(String::from_utf8(output.stdout)?)
}

/// A grant of the job's digest, signed by `key` over the host named `host`.
fn grant_of(key: &Path, host: &str, job: &JobId, digest: WorkDigest) -> Fallible<ApprovalGrant> {
  let text = grant_text(&HostName::parse(host)?, job, &digest);
  Ok(ApprovalGrant {
    job: job.clone(),
    digest,
    signature: signed(key, GRANT_NAMESPACE, &text)?,
  })
}

/// The digest that approvals.list shows of the job, which is the digest of
/// the whole work that it shows.
fn listed_digest(facade: &Facade, job: &JobId) -> Fallible<WorkDigest> {
  let listed = facade.approvals_list(&approver()?)?;
  let row = listed
    .jobs
    .into_items()
    .into_iter()
    .find(|row| row.job == *job)
    .ok_or_else(|| format!("job {job} is not listed"))?;
  assert_eq!(WorkDigest::of(&row.work)?, row.digest);
  Ok(row.digest)
}

/// Submits the job as the host's own user.
fn local_job(facade: &Facade, request: &str, job: &Job) -> Fallible<JobId> {
  Ok(facade.submit(&Caller::Local, submit_of(request, job)?)?.job)
}

/// The job's state, as its submitter's status shows it.
fn state_of(facade: &Facade, job: &JobId) -> Fallible<JobState> {
  Ok(
    facade
      .status(&Caller::Local, view(job, Budget::DEFAULT))?
      .state,
  )
}

// AT-81f8306a.105: a grant with the approver key's signature over the host's
// name, the job, and the digest of the work that approvals.list showed lets
// a parked job run to its end, and the comlog holds the grant before the
// job takes its lane (.17, .31, .32).
#[test]
fn a_signed_grant_lets_a_parked_job_run_to_its_end() {
  let dir = TestDir::new("facade-grant");
  let state = state_in(&dir).unwrap();
  let (key, hv) = approver_key(dir.path(), "hv").unwrap();
  let facade = approving_facade(&state, Some(hv)).unwrap();
  let job = local_job(&facade, "r1", &publishing().unwrap()).unwrap();
  let digest = listed_digest(&facade, &job).unwrap();

  let grant = grant_of(&key, HOST, &job, digest).unwrap();
  let now = facade.approvals_grant(&approver().unwrap(), grant).unwrap();

  assert_eq!(now.job, job);
  assert_ne!(now.state, JobState::Parked);
  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
  let result = facade
    .result(&Caller::Local, view(&job, Budget::DEFAULT))
    .unwrap();
  assert_eq!(result.verdict, Some(Verdict::Pass));
  let kinds = kinds(&state, &job).unwrap();
  let hv = IdentityName::parse("hv").unwrap();
  let granted = kinds
    .iter()
    .position(|kind| matches!(kind, EventKind::Granted { by } if *by == hv));
  let admitted = kinds
    .iter()
    .position(|kind| matches!(kind, EventKind::Admitted { .. }));
  assert!(granted.is_some() && granted < admitted, "{kinds:?}");
}

// AT-81f8306a.106: a grant is refused with signature_refused, and the job
// stays parked, when its signature is not the approver key's over this
// host's name, this job, and its digest in the grant's namespace. The checks
// of the approver, the job, its state, and the digest come first (.17,
// .31).
#[test]
fn a_grant_without_a_good_signature_leaves_the_job_parked() {
  let dir = TestDir::new("facade-grant-refused");
  let state = state_in(&dir).unwrap();
  let (key, hv) = approver_key(dir.path(), "hv").unwrap();
  let (other_key, _) = approver_key(dir.path(), "other").unwrap();
  let facade = approving_facade(&state, Some(hv)).unwrap();
  let job = local_job(&facade, "r1", &publishing().unwrap()).unwrap();
  let second = local_job(&facade, "r2", &publishing().unwrap()).unwrap();
  let digest = listed_digest(&facade, &job).unwrap();
  let host = HostName::parse(HOST).unwrap();
  let text = grant_text(&host, &job, &digest);
  let good = grant_of(&key, HOST, &job, digest).unwrap();
  let with = |signature: String| ApprovalGrant {
    signature,
    ..good.clone()
  };
  let approver = approver().unwrap();

  let bad = [
    grant_of(&key, "otherhost", &job, digest).unwrap().signature,
    signed(&key, GRANT_NAMESPACE, &grant_text(&host, &second, &digest)).unwrap(),
    signed(&other_key, GRANT_NAMESPACE, &text).unwrap(),
    signed(&key, "file", &text).unwrap(),
    String::new(),
    "not a signature".to_owned(),
  ];
  for signature in bad {
    assert_eq!(
      kind(facade.approvals_grant(&approver, with(signature.clone()))),
      Some(ErrorKind::SignatureRefused),
      "{signature}"
    );
  }

  for caller in [Caller::Local, agent().unwrap()] {
    assert_eq!(
      kind(facade.approvals_grant(&caller, good.clone())),
      Some(ErrorKind::NotApprover)
    );
  }
  let unknown = ApprovalGrant {
    job: JobId::parse("j-unknown").unwrap(),
    ..with(String::new())
  };
  assert_eq!(
    kind(facade.approvals_grant(&approver, unknown)),
    Some(ErrorKind::JobUnknown)
  );
  let other_work = WorkDigest(Sha256::of(b"other work"));
  let other_digest = grant_of(&key, HOST, &job, other_work).unwrap();
  assert_eq!(
    kind(facade.approvals_grant(&approver, other_digest)),
    Some(ErrorKind::DigestMismatch)
  );
  assert_eq!(state_of(&facade, &job).unwrap(), JobState::Parked);

  facade.approvals_grant(&approver, good.clone()).unwrap();
  assert_eq!(
    kind(facade.approvals_grant(&approver, good)),
    Some(ErrorKind::NotParked)
  );
  facade
    .cancel(
      &Caller::Local,
      JobRef {
        job: second.clone(),
      },
    )
    .unwrap();
  let cancelled = grant_of(&key, HOST, &second, digest).unwrap();
  assert!(matches!(
    facade.approvals_grant(&approver, cancelled),
    Err(Refusal::NotParked {
      state: JobState::Ended,
      ..
    })
  ));
  ended(&facade, &Caller::Local, slice::from_ref(&job)).unwrap();
}

// AT-81f8306a.107: a granted job that waits for its lane is still granted
// after a restart: it is queued, not parked, and it runs when the lane frees
// (.17).
#[test]
fn a_granted_job_that_waits_for_its_lane_stays_granted_across_a_restart() {
  let dir = TestDir::new("facade-grant-restart");
  let state = state_in(&dir).unwrap();
  let (key, hv) = approver_key(dir.path(), "hv").unwrap();
  let before = approving_facade(&state, Some(hv.clone())).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let held = local_job(&before, "r1", &Job::held(&gate).unwrap()).unwrap();
  holding(&state, &held).unwrap();
  let job = local_job(&before, "r2", &publishing().unwrap()).unwrap();
  let digest = listed_digest(&before, &job).unwrap();
  let grant = grant_of(&key, HOST, &job, digest).unwrap();
  let now = before.approvals_grant(&approver().unwrap(), grant).unwrap();
  assert_eq!(now.state, JobState::Queued);
  drop(before);

  let after = approving_facade(&state, Some(hv)).unwrap();

  assert_eq!(state_of(&after, &job).unwrap(), JobState::Queued);
  assert!(
    after
      .approvals_list(&approver().unwrap())
      .unwrap()
      .jobs
      .is_empty()
  );
  gate.open();
  ended(&after, &Caller::Local, &[held, job]).unwrap();
}

/// A job of `steps` runs of the publishing verb, each with as many arguments
/// of as many bytes as the verb takes.
fn publishing_steps(steps: usize) -> Fallible<Job> {
  let text = "a".repeat(usize::try_from(ARG_TEXT_MOST)?);
  let args = vec![text.as_str(); usize::try_from(ARGS_MOST)?];
  Ok(Job {
    steps: vec![step("true", &args)?; steps],
    codes: Vec::new(),
    verdict: Verdict::Incomplete,
  })
}

// AT-81f8306a.108: a work that waits for a grant, and whose row in
// approvals.list, with its whole work, is larger than an answer, is refused
// at submit, so no job waits that no one can grant. A smaller one parks and
// is listed (.32).
#[test]
fn a_work_too_large_for_the_list_to_show_is_refused_at_submit() {
  let dir = TestDir::new("facade-park-large");
  let state = state_in(&dir).unwrap();
  let (_, hv) = approver_key(dir.path(), "hv").unwrap();
  let facade = approving_facade(&state, Some(hv)).unwrap();
  // A row holds each argument twice, in its work and in its tasks.
  let step_bytes = usize::try_from(ARG_TEXT_MOST * ARGS_MOST).unwrap();
  let half = usize::try_from(Budget::MAX.bytes()).unwrap() / step_bytes / 2;

  let too_large = submit_of("r1", &publishing_steps(half + 2).unwrap()).unwrap();
  let refused = facade.submit(&Caller::Local, too_large);
  assert!(
    matches!(
      refused,
      Err(Refusal::WorkRefused {
        why: WorkError::TooLargeToShow
      })
    ),
    "{refused:?}"
  );

  let job = local_job(&facade, "r1", &publishing_steps(half - 2).unwrap()).unwrap();
  listed_digest(&facade, &job).unwrap();
}

// AT-81f8306a.112: a parked job whose work on disk no longer digests to what
// the host accepted is not listed, and no grant runs it (.32).
#[test]
fn a_parked_job_whose_work_changed_on_disk_is_not_listed_or_granted() {
  let dir = TestDir::new("facade-grant-changed");
  let state = state_in(&dir).unwrap();
  let (key, hv) = approver_key(dir.path(), "hv").unwrap();
  let facade = approving_facade(&state, Some(hv)).unwrap();
  let job = local_job(&facade, "r1", &publishing().unwrap()).unwrap();
  let digest = listed_digest(&facade, &job).unwrap();
  let mut spec = state.read(&job).unwrap().unwrap().spec;
  spec.work.steps = vec![step("true", &["--other"]).unwrap()];
  write_spec(&state.job(&job), &spec).unwrap();

  assert!(
    facade
      .approvals_list(&approver().unwrap())
      .unwrap()
      .jobs
      .is_empty()
  );
  let grant = grant_of(&key, HOST, &job, digest).unwrap();
  assert_eq!(
    kind(facade.approvals_grant(&approver().unwrap(), grant)),
    Some(ErrorKind::Internal)
  );
  assert_eq!(state_of(&facade, &job).unwrap(), JobState::Parked);
}

// AT-81f8306a.166: the host gives a job the work's own bound when the work
// gives one that is shorter than the policy's, and the policy's bound when
// the work's is longer or the work gives none (Icdc8fd5).
#[test]
fn a_job_s_bound_is_its_work_s_own_bound_when_that_is_shorter_than_the_policy_s() {
  let dir = TestDir::new("facade-work-bound");
  let state = state_in(&dir).unwrap();
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let policy_bound = policy().unwrap().rules.job_bound;
  let short = Seconds(1);
  let long = Seconds(policy_bound.0 / 1000 + 1);
  let mut jobs = Vec::new();
  for (request, bound, want) in [
    ("r1", Some(short), Millis(short.0 * 1000)),
    ("r2", Some(long), policy_bound),
    ("r3", None, policy_bound),
  ] {
    let job = Job {
      steps: vec![step("true", &[]).unwrap()],
      codes: vec![0],
      verdict: Verdict::Pass,
    };
    let mut submit = submit_of(request, &job).unwrap();
    submit.work.bound = bound;
    let id = facade.submit(&Caller::Local, submit).unwrap().job;
    let spec = state.read(&id).unwrap().unwrap().spec;
    assert_eq!(spec.rules.job_bound, want, "{request}");
    jobs.push(id);
  }
  ended(&facade, &Caller::Local, &jobs).unwrap();
}

// AT-81f8306a.172: approvals.list and approvals.grant make one check of the
// caller, the policy's approver alone (I164a6f4): an approver whose
// identity is not the policy's gets not_approver from each of them.
#[test]
fn the_list_and_the_grant_refuse_an_approver_that_the_policy_does_not_name() {
  let dir = TestDir::new("facade-other-approver");
  let state = state_in(&dir).unwrap();
  let (_, hv) = approver_key(dir.path(), "hv").unwrap();
  let facade = approving_facade(&state, Some(hv)).unwrap();
  let other = Caller::Approver(IdentityName::parse("other").unwrap());

  assert_eq!(
    kind(facade.approvals_list(&other)),
    Some(ErrorKind::NotApprover)
  );
  let grant = ApprovalGrant {
    job: JobId::parse("j1").unwrap(),
    digest: WorkDigest(Sha256::of(b"work")),
    signature: String::new(),
  };
  assert_eq!(
    kind(facade.approvals_grant(&other, grant)),
    Some(ErrorKind::NotApprover)
  );
  assert!(facade.approvals_list(&approver().unwrap()).is_ok());
}
