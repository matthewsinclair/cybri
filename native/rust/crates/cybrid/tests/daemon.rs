//! AT-7d44a91a.2: a client over the socket of a cybrid that the binary
//! started in its daemon mode reaches each call of the protocol.
//!
//! Each test starts this crate's binary as `cybrid serve <policy file>`, on
//! a state directory and a socket of its own, and calls it through
//! fatline's client. Its project is a git repository that the test makes,
//! with the verb surface `bin/surface` in it. The socket has the mode
//! SOCKET_MODE, and its directory has the mode SOCKET_DIR_MODE. When the
//! binary stops and starts again on the same state directory, a client finds
//! each job and its end.

use std::env;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::slice;
use std::thread;
use std::time::Instant;

use cybrisvcs::fatline::client::{Client, ClientError, Endpoint};
use cybrisvcs::model::calls::{
  Cancelled, JobRef, JobView, LogView, LogsOf, Submit, Submitted, Wait, Waited,
};
use cybrisvcs::model::event::Stream;
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::ids::{JobId, RepoName, RequestId, Rev, TaskPath};
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::result::{JobResult, JobStatus};
use cybrisvcs::model::state::{JobState, TaskState};
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::model::work::Work;
use cybrisvcs::wire::budget::Budget;
use cybrisvcs::wire::error::ErrorKind;
use cybrisvcs::wire::hello::Peer;
use cybrisvcs::wire::method::Method;
use cybrisvcs::wire::socket::{SOCKET_DIR_MODE, SOCKET_MODE, socket_path};
use testkit::dir::TestDir;

use crate::support::{
  CYBRID, Fallible, Gate, HELD, HOST, LANE, PATIENCE, POLL, REPO, git, seen_by, wait_all,
};

/// The verb surface of the test project. Each verb is one word: `pass` and
/// `fail` print TAP, and `hold` reads a FIFO until the test opens it.
const SURFACE: &str = "#!/bin/sh
case \"$1\" in
  pass) printf '1..1\\nok 1 - it passes\\n' ;;
  fail) printf '1..1\\nnot ok 1 - it fails\\n# why it fails\\n' ;;
  hold) exec 3<\"$2\"; echo held; exec cat <&3 ;;
  *) echo \"no verb $1\" >&2; exit 2 ;;
esac
";

/// The lines that the TAP lens gives of the failure of `fail`.
const FAILURE: [&str; 2] = ["not ok 1 - it fails", "# why it fails"];

/// A cybrid's home: its policy file, its state directory, its socket, and
/// the project's repository at its one commit.
struct Home {
  dir: TestDir,
  policy: PathBuf,
  state_dir: PathBuf,
  xdg: PathBuf,
  socket: PathBuf,
  rev: Rev,
}

impl Home {
  /// A home in a test directory of its own.
  fn new(name: &str) -> Fallible<Self> {
    let dir = TestDir::new(name);
    let repo = dir.path().join("repo");
    fs::create_dir_all(repo.join("bin"))?;
    let surface = repo.join("bin").join("surface");
    fs::write(&surface, SURFACE)?;
    fs::set_permissions(&surface, fs::Permissions::from_mode(0o755))?;
    git(&repo, &["init", "-q"])?;
    git(&repo, &["add", "bin/surface"])?;
    git(&repo, &["commit", "-q", "-m", "the surface"])?;
    let rev = Rev::parse(&git(&repo, &["rev-parse", "HEAD"])?)?;

    let state_dir = dir.path().join("state");
    let xdg = dir.path().join("x");
    let socket = socket_path(Some(xdg.as_os_str()), None)?;
    let policy = dir.path().join("policy.json");
    let text = format!(
      r#"{{
  "host": "{HOST}",
  "state_dir": "{state}",
  "max_connections": 4,
  "lanes": {{"{LANE}": {{"jobs_at_once": 1}}}},
  "launcher": {{"path": "/usr/bin/env", "args": ["-i"]}},
  "rules": {{"job_bound_s": 60, "tasks_at_once": 2, "grace_ms": 2000}},
  "tools": {{"sh": "1"}},
  "projects": {{
    "{REPO}": {{
      "repository": "{repo}",
      "surface": {{"path": "bin/surface"}},
      "verbs": ["fail", "hold", "pass"],
      "lane": "{LANE}",
      "env": {{"PATH": "/usr/bin:/bin"}}
    }}
  }}
}}"#,
      state = state_dir.display(),
      repo = repo.display(),
    );
    fs::write(&policy, text)?;
    Ok(Self {
      dir,
      policy,
      state_dir,
      xdg,
      socket,
      rev,
    })
  }

  /// The work of a job of the project at its commit.
  fn work(&self, steps: &[(&str, &[&str], Option<LensName>)]) -> Fallible<Work> {
    Ok(Work {
      workspace: cybrisvcs::model::work::Workspace {
        repo: RepoName::parse(REPO)?,
        rev: self.rev.clone(),
      },
      lane: None,
      bound: None,
      steps: steps
        .iter()
        .map(|(verb, args, lens)| seen_by(verb, args, *lens))
        .collect::<Result<_, _>>()?,
    })
  }

  /// The command that starts the cybrid of this home, with an environment
  /// of the test's own: its home, its state home, and the test's PATH, so
  /// that cybrid finds git.
  fn command(&self) -> Command {
    let mut command = Command::new(CYBRID);
    command
      .arg("serve")
      .arg(&self.policy)
      .env_clear()
      .env("HOME", self.dir.path())
      .env("XDG_STATE_HOME", &self.xdg)
      .env("PATH", env::var_os("PATH").unwrap_or_default())
      .stdin(Stdio::null());
    command
  }
}

/// A cybrid in its daemon mode, which the test stops when it is dropped.
struct Daemon {
  child: Child,
  log: PathBuf,
}

impl Daemon {
  /// Starts the cybrid of the home, and waits until its socket takes a
  /// connection.
  fn start(home: &Home, log: &str) -> Fallible<Self> {
    let log = home.dir.path().join(log);
    let out = File::create(&log)?;
    let child = home
      .command()
      .stdout(out.try_clone()?)
      .stderr(out)
      .spawn()?;
    let mut daemon = Self { child, log };
    let deadline = Instant::now() + PATIENCE;
    while UnixStream::connect(&home.socket).is_err() {
      if let Some(status) = daemon.child.try_wait()? {
        return Err(format!("cybrid exited with {status}: {}", daemon.said()?).into());
      }
      if Instant::now() > deadline {
        return Err(format!("cybrid did not listen: {}", daemon.said()?).into());
      }
      thread::sleep(POLL);
    }
    Ok(daemon)
  }

  /// What cybrid wrote to its stdout and stderr.
  fn said(&self) -> Fallible<String> {
    Ok(fs::read_to_string(&self.log)?)
  }

  /// Stops cybrid, as a signal that it does not catch stops it.
  fn stop(&mut self) -> Fallible<()> {
    if self.child.try_wait()?.is_none() {
      self.child.kill()?;
    }
    self.child.wait()?;
    Ok(())
  }
}

impl Drop for Daemon {
  fn drop(&mut self) {
    if let Err(error) = self.stop() {
      eprintln!("cannot stop the test's cybrid: {error}");
    }
  }
}

/// A client of the home's cybrid.
fn client(home: &Home) -> Result<Client, ClientError> {
  let peer = Peer {
    name: "cybrid-tests".to_owned(),
    version: "0".to_owned(),
  };
  Client::connect(&Endpoint::Socket(home.socket.clone()), &peer)
}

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
