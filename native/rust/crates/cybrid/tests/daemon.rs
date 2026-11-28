//! AT-7d44a91a.2: a client over the socket of a cybrid that the binary
//! started in its daemon mode reaches each call of the protocol.
//!
//! AT-025d49b7.3: on one host, a client of cybrid serve sends a revision
//! that the host lacks with tree.put, and a submit at that revision then
//! runs in a workspace at that revision. The client closes its connection,
//! the job goes on, and a client on a new connection finds the job and its
//! end.
//!
//! Each test starts this crate's binary as `cybrid serve <policy file>`, on
//! a state directory and a socket of its own, and calls it through
//! fatline's client. Its project is a git repository that the test makes,
//! with the verb surface `bin/surface` in it. The socket has the mode
//! SOCKET_MODE, and its directory has the mode SOCKET_DIR_MODE. When the
//! binary stops and starts again on the same state directory, a client finds
//! each job and its end. The home, the daemon, and the client are support's.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::slice;
use std::thread;
use std::time::Instant;

use cybrisvcs::fatline::client::{Client, ClientError};
use cybrisvcs::model::calls::{
  Cancelled, JobRef, JobView, LogView, LogsOf, Submit, Submitted, Wait, Waited,
};
use cybrisvcs::model::event::Stream;
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::ids::{JobId, RepoName, RequestId, Rev, Sha256, TaskPath};
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::result::{JobResult, JobStatus};
use cybrisvcs::model::state::{JobState, TaskState};
use cybrisvcs::model::tree::{Held, Receipt, TreeHave, TreePut};
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::model::work::Work;
use cybrisvcs::wire::budget::Budget;
use cybrisvcs::wire::error::ErrorKind;
use cybrisvcs::wire::method::Method;
use cybrisvcs::wire::socket::{SOCKET_DIR_MODE, SOCKET_MODE};

use crate::support::{
  Daemon, Fallible, Gate, HELD, HOST, Home, PATIENCE, POLL, REPO, client, git, wait_all,
};

/// The lines that the TAP lens gives of the failure of `fail`.
const FAILURE: [&str; 2] = ["not ok 1 - it fails", "# why it fails"];

/// Submits the work through the client, with the request id `request`.
fn submit(client: &mut Client, request: &str, work: Work) -> Fallible<JobId> {
  let submit = Submit {
    request: RequestId::parse(request)?,
    work,
  };
  let submitted: Submitted = client.call(Method::Submit, &submit)?;
  Ok(submitted.job)
}

/// Waits through the client until each of the jobs has ended.
fn ended(client: &mut Client, jobs: &[JobId]) -> Fallible<()> {
  let wait: Wait = wait_all(jobs);
  let waited: Waited = client.call(Method::Wait, &wait)?;
  assert!(!waited.bound_passed, "{waited:?}");
  Ok(())
}

/// The job's result through the client.
fn result(client: &mut Client, job: &JobId) -> Result<JobResult, ClientError> {
  let view = JobView {
    job: job.clone(),
    budget: Budget::DEFAULT,
  };
  client.call(Method::Result, &view)
}

/// The job's status through the client.
fn status(client: &mut Client, job: &JobId) -> Result<JobStatus, ClientError> {
  let view = JobView {
    job: job.clone(),
    budget: Budget::DEFAULT,
  };
  client.call(Method::Status, &view)
}

/// The mode of the file at `path`, without its type.
fn mode(path: &Path) -> Fallible<u32> {
  Ok(fs::metadata(path)?.permissions().mode() & 0o777)
}

/// Waits until the job's first task, a `hold`, holds its gate: its status
/// says that it runs, and its stdout, through the client's `logs`, says
/// [`HELD`].
fn holding(client: &mut Client, job: &JobId) -> Fallible<()> {
  let logs = LogsOf {
    job: job.clone(),
    task: TaskPath::Step { step: 0 },
    stream: Stream::Stdout,
    lens: None,
    budget: Budget::DEFAULT,
  };
  let deadline = Instant::now() + PATIENCE;
  loop {
    let now = status(client, job)?;
    let runs = now
      .tasks
      .items()
      .first()
      .is_some_and(|task| task.state == TaskState::Running);
    let view: LogView = client.call(Method::Logs, &logs)?;
    if runs && view.lines.items().iter().any(|line| line.as_str() == HELD) {
      return Ok(());
    }
    assert!(
      Instant::now() < deadline,
      "the job does not hold its gate: {now:?}"
    );
    thread::sleep(POLL);
  }
}

#[test]
fn a_client_over_the_socket_reaches_each_call_of_a_cybrid_in_its_daemon_mode() {
  let home = Home::new("dmn-calls").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  assert_eq!(mode(&home.socket).unwrap(), SOCKET_MODE);
  assert_eq!(
    mode(home.socket.parent().unwrap()).unwrap(),
    SOCKET_DIR_MODE
  );

  let mut client = client(&home).unwrap();
  for method in [
    Method::Facts,
    Method::Submit,
    Method::Wait,
    Method::Status,
    Method::Result,
    Method::Logs,
    Method::Cancel,
  ] {
    assert!(
      client
        .host()
        .methods
        .iter()
        .any(|name| name == method.as_str()),
      "hello does not name {}: {:?}",
      method.as_str(),
      client.host()
    );
  }
  let facts: Facts = client.call_bare(Method::Facts).unwrap();
  assert_eq!(facts.host.to_string(), HOST);

  let steps: &[(&str, &[&str], Option<LensName>)] = &[
    ("pass", &[], Some(LensName::Tap)),
    ("fail", &[], Some(LensName::Tap)),
  ];
  let work = home.work(steps).unwrap();
  let job = submit(&mut client, "r1", work).unwrap();
  ended(&mut client, slice::from_ref(&job)).unwrap();

  let status = status(&mut client, &job).unwrap();
  assert_eq!(status.state, JobState::Ended);
  assert_eq!(status.tasks.total(), u64::try_from(steps.len()).unwrap());
  let result = result(&mut client, &job).unwrap();
  assert_eq!(result.verdict, Some(Verdict::Fail));
  let [failure] = result.failures.items() else {
    panic!("one task fails: {:?}", result.failures);
  };
  let lines: Vec<&str> = failure.lines.items().iter().map(|l| l.as_str()).collect();
  assert_eq!(lines, FAILURE);
  assert_eq!(result.inputs.rev, home.rev);

  let logs = LogsOf {
    job: job.clone(),
    task: TaskPath::Step { step: 0 },
    stream: Stream::Stdout,
    lens: None,
    budget: Budget::DEFAULT,
  };
  let view: LogView = client.call(Method::Logs, &logs).unwrap();
  let lines: Vec<&str> = view.lines.items().iter().map(|l| l.as_str()).collect();
  assert_eq!(lines, ["1..1", "ok 1 - it passes"]);

  let cancelled: Cancelled = client
    .call(Method::Cancel, &JobRef { job: job.clone() })
    .unwrap();
  assert_eq!(cancelled.state, JobState::Ended);

  let mut lacking = home.work(&[("pass", &[], None)]).unwrap();
  lacking.workspace.rev = Rev::parse(&"b".repeat(40)).unwrap();
  match submit(&mut client, "r2", lacking) {
    Err(error) => match error.downcast_ref::<ClientError>() {
      Some(ClientError::Refused(object)) => assert_eq!(object.kind(), ErrorKind::RevMissing),
      other => panic!("not a refusal: {other:?}"),
    },
    Ok(job) => panic!("a revision that the host lacks gave job {job}"),
  }
}

#[test]
fn a_cybrid_that_stops_and_starts_again_on_its_state_directory_finds_each_job_and_its_end() {
  let home = Home::new("dmn-restart").unwrap();
  let gate = Gate::new(home.dir.path()).unwrap();
  let mut first = Daemon::start(&home, "first.log").unwrap();
  let mut client_a = client(&home).unwrap();
  let done = submit(
    &mut client_a,
    "r1",
    home.work(&[("pass", &[], Some(LensName::Tap))]).unwrap(),
  )
  .unwrap();
  ended(&mut client_a, slice::from_ref(&done)).unwrap();
  let held = submit(
    &mut client_a,
    "r2",
    home.work(&[("hold", &[gate.path()], None)]).unwrap(),
  )
  .unwrap();
  holding(&mut client_a, &held).unwrap();

  first.stop().unwrap();
  drop(client_a);
  let _second = Daemon::start(&home, "second.log").unwrap();
  let mut client_b = client(&home).unwrap();

  let found = result(&mut client_b, &done).unwrap();
  assert_eq!(found.state, JobState::Ended);
  assert_eq!(found.verdict, Some(Verdict::Pass));
  let on = status(&mut client_b, &held).unwrap();
  assert_eq!(on.state, JobState::Running, "{on:?}");

  gate.open();
  ended(&mut client_b, slice::from_ref(&held)).unwrap();
  let end = result(&mut client_b, &held).unwrap();
  assert_eq!(end.verdict, Some(Verdict::Pass), "{end:?}");
}

#[test]
fn a_second_cybrid_on_the_same_state_directory_is_refused() {
  let home = Home::new("dmn-second").unwrap();
  let _first = Daemon::start(&home, "first.log").unwrap();

  let second = home.command().output().unwrap();
  assert_eq!(
    second.status.code(),
    Some(i32::from(cybrid::FAILED)),
    "{second:?}"
  );
  let said = String::from_utf8_lossy(&second.stderr);
  assert!(
    said.contains("another cybrid holds the state directory"),
    "{said}"
  );
  assert!(home.state_dir.join(cybrid::STATE_LOCK).exists());
}

/// The line that `pass` prints at the client's new commit, in place of
/// `ok 1 - it passes`.
const MOVED: &str = "ok 1 - it passes at the new commit";

/// A clone of the home's repository, with a new commit that changes the
/// line that `pass` prints to [`MOVED`]. Gives the commit and a bundle of
/// it, as git makes it, with the home's commit as its base.
fn new_commit(home: &Home) -> Fallible<(Rev, Vec<u8>)> {
  let dir = home.dir.path();
  let repo = dir.join("repo").display().to_string();
  git(dir, &["clone", "-q", &repo, "clone"])?;
  let clone = dir.join("clone");
  let surface = clone.join("bin").join("surface");
  let text = fs::read_to_string(&surface)?.replace("ok 1 - it passes", MOVED);
  fs::write(&surface, text)?;
  git(&clone, &["commit", "-q", "-a", "-m", "a new line for pass"])?;
  let rev = Rev::parse(&git(&clone, &["rev-parse", "HEAD"])?)?;
  let bundle = dir.join("new.bundle").display().to_string();
  let range = format!("{}..HEAD", home.rev);
  git(&clone, &["bundle", "create", "-q", &bundle, &range])?;
  Ok((rev, fs::read(&bundle)?))
}

#[test]
fn a_revision_that_a_client_sends_with_tree_put_runs_and_its_job_goes_on_after_the_client_closes() {
  let home = Home::new("dmn-mirror").unwrap();
  let gate = Gate::new(home.dir.path()).unwrap();
  let (rev, bytes) = new_commit(&home).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let mut first = client(&home).unwrap();
  for method in [Method::TreeHave, Method::TreePut] {
    assert!(
      first
        .host()
        .methods
        .iter()
        .any(|name| name == method.as_str()),
      "hello does not name {}: {:?}",
      method.as_str(),
      first.host()
    );
  }

  let repo = RepoName::parse(REPO).unwrap();
  let have = TreeHave {
    repo: repo.clone(),
    revs: vec![rev.clone(), home.rev.clone()],
  };
  let held: Held = first.call(Method::TreeHave, &have).unwrap();
  assert_eq!(held.held, slice::from_ref(&home.rev));
  let bundle = Sha256::of(&bytes);
  let size = u64::try_from(bytes.len()).unwrap();
  let (front, back) = bytes.split_at(bytes.len() / 2);
  for (offset, data) in [(0, front), (front.len(), back)] {
    let put = TreePut {
      repo: repo.clone(),
      bundle,
      size,
      offset: u64::try_from(offset).unwrap(),
      data: data.to_vec(),
    };
    let receipt: Receipt = first.call(Method::TreePut, &put).unwrap();
    let received = u64::try_from(offset + data.len()).unwrap();
    assert_eq!(
      receipt,
      Receipt {
        received,
        whole: received == size,
      }
    );
  }
  let held: Held = first.call(Method::TreeHave, &have).unwrap();
  assert_eq!(held.held, [rev.clone(), home.rev.clone()]);

  let steps: &[(&str, &[&str], Option<LensName>)] = &[
    ("hold", &[gate.path()], None),
    ("pass", &[], Some(LensName::Tap)),
  ];
  let mut work = home.work(steps).unwrap();
  work.workspace.rev = rev.clone();
  let job = submit(&mut first, "r1", work).unwrap();
  holding(&mut first, &job).unwrap();
  drop(first);

  gate.open();
  let mut second = client(&home).unwrap();
  ended(&mut second, slice::from_ref(&job)).unwrap();
  let end = result(&mut second, &job).unwrap();
  assert_eq!(end.verdict, Some(Verdict::Pass), "{end:?}");
  assert_eq!(end.inputs.rev, rev);
  let logs = LogsOf {
    job: job.clone(),
    task: TaskPath::Step { step: 1 },
    stream: Stream::Stdout,
    lens: None,
    budget: Budget::DEFAULT,
  };
  let view: LogView = second.call(Method::Logs, &logs).unwrap();
  let lines: Vec<&str> = view.lines.items().iter().map(|l| l.as_str()).collect();
  assert_eq!(
    lines,
    ["1..1", MOVED],
    "the task ran at the client's commit"
  );
}
