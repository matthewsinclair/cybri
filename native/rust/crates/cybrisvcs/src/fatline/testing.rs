//! What the tests of fatline and of its callers share: a fake of the facade,
//! and serve on a thread of its own, with a connector that gives it
//! connections.
//!
//! cybrisvcs's own tests have this module. Another crate's tests have it
//! through the feature `testing`, which only a dev-dependency turns on, so
//! no binary links it.

// The fake and the scripted host fail as a test does, by unwrap and panic. So
// this module alone allows the lints that the crate denies.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, BufReader, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::fatline::client::Ssh;
use crate::fatline::lines::{
  LineRead, Received, read_line, read_message, write_line, write_message,
};
use crate::fatline::serve::{Answer, Config, Mirror, ServeError, serve, served};
use crate::model::calls::{
  ApprovalGrant, Approvals, Caller, Cancelled, JobNow, JobRef, JobView, LogView, LogsOf, ParkedJob,
  ParkedTask, Submit, Submitted, Surface, Wait, Waited,
};
use crate::model::config;
use crate::model::event::{Timestamp, WorkDigest};
use crate::model::facts::Facts;
use crate::model::grant::{Ceiling, EffectClass};
use crate::model::ids::{
  HostName, IdentityName, JobId, LaneName, RepoName, RequestId, Rev, Sha256, TaskPath, VerbName,
};
use crate::model::jobs::{HostMemory, HostUse, JobRow, Jobs, JobsOf, ProcUse, UsedSource};
use crate::model::lens::LensName;
use crate::model::refusal::Refusal;
use crate::model::result::{Failure, Inputs, JobResult, JobStatus, Times};
use crate::model::state::{JobState, TaskEnd};
use crate::model::tree::{Held, Receipt, TreeHave, TreePut};
use crate::model::verbs::ArgsShape;
use crate::model::verdict::{Reason, Tally, Verdict, Why};
use crate::model::work::{Does, OnFail, Run, Step, Work, Workspace};
use crate::wire::budget::Budget;
use crate::wire::envelope::{Id, Message, Request, Response, ResultError};
use crate::wire::error::ErrorObject;
use crate::wire::hello::{Hello, HelloOk};
use crate::wire::line::{decode_line, encode_line};
use crate::wire::method::Method;
use crate::wire::shown::{self, Shown};
use crate::wire::untrusted::Untrusted;
use crate::wire::version::CURRENT;

// The peers of a test come from the wire's own test helpers, so the tests
// of the wire need nothing of fatline.
pub use crate::wire::testing::{client_peer, host_peer};

/// The longest time that a test's client waits for a line from the host. A
/// host that sends no line fails its test, and does not hang the suite.
pub const REPLY_WAIT: Duration = Duration::from_secs(30);

/// A writer that keeps what it gets, for a test to read, eg the lines that
/// the bridge writes, or a trace. Its clones keep to the same place.
#[derive(Clone, Default)]
pub struct Kept(Arc<Mutex<Vec<u8>>>);

impl Kept {
  /// Each byte that the writer got, in order.
  pub fn bytes(&self) -> Vec<u8> {
    self.0.lock().unwrap().clone()
  }
}

impl Write for Kept {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    self.0.lock().unwrap().extend_from_slice(bytes);
    Ok(bytes.len())
  }

  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// The identity of this name.
pub fn agent(name: &str) -> IdentityName {
  IdentityName::parse(name).unwrap()
}

/// The one job that the fake has.
pub fn job() -> JobId {
  JobId::parse("j1").unwrap()
}

/// The host that the fake's answers name.
fn host_name() -> HostName {
  HostName::parse("host-1").unwrap()
}

/// A work of one step, which runs one verb once.
pub fn work() -> Work {
  Work {
    workspace: Workspace {
      repo: RepoName::parse("devbin").unwrap(),
      rev: Rev::parse(&"a".repeat(40)).unwrap(),
    },
    lane: None,
    bound: None,
    steps: vec![Step {
      does: Does::Run(Run {
        verb: VerbName::parse("lint").unwrap(),
        args: Vec::new(),
        bound: None,
        lens: None,
      }),
      on_fail: OnFail::Stop,
    }],
  }
}

/// A work as a client may send it: its JSON, with the lens key of each run,
/// and null for a run with no lens. serde writes no lens key for a run with
/// no lens, and `Work::read_sent` takes a run that leaves the key out as a
/// run with no lens, as a host does, so a client need not send the key. The
/// tests that send this work show that the edge of a request also takes a
/// run whose lens is null, as an agent may write it.
pub fn sent(work: &Work) -> Value {
  let mut value = serde_json::to_value(work).unwrap();
  for step in value["steps"].as_array_mut().unwrap() {
    let does = &mut step["does"];
    let run = if does.get("run").is_some() {
      &mut does["run"]
    } else {
      &mut does["each"]["run"]
    };
    if run.get("lens").is_none() {
      run["lens"] = Value::Null;
    }
  }
  value
}

/// One call that the fake took: the method, the caller that serve gave it,
/// the params as they came, and the result that it gave, if it gave one.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
  /// The method.
  pub method: Method,
  /// The caller that serve gave the call.
  pub caller: Caller,
  /// The params, in JSON, as the fake read them. `hello`, `facts`, and
  /// `config` have none, which is null.
  pub params: Value,
  /// The result, in JSON, or none when the fake refused the call.
  pub result: Option<Value>,
}

/// A fake of the facade. It records each call that serve makes, and gives
/// a fixed result, or the refusal that the test sets. A test can also set
/// the verdict of the job's result, and whether a wait's bound passes. A
/// fake made by [`Fake::mirrored`] has a mirror too, which answers the tree
/// methods. A fake made by [`Fake::filling`] fills a lens in each run that
/// names none, as a host does. A fake made by [`Fake::approving`] admits an
/// identity as the policy's approver, and one made by
/// [`Fake::approving_local`] the local caller. [`Fake::parking`] makes each
/// submit park its job, and [`Fake::numbering`] gives each submit a job of
/// its own.
#[derive(Default)]
pub struct Fake {
  calls: Mutex<Vec<Call>>,
  /// The refusal that each function but `admit` gives, while it is set.
  refusal: Mutex<Option<Refusal>>,
  /// An identity that `admit` refuses.
  stranger: Option<IdentityName>,
  /// The verdict of the job's result. With none, the job has not ended.
  verdict: Mutex<Option<Verdict>>,
  /// Whether a wait's bound passes before its jobs end.
  bound_passes: Mutex<bool>,
  /// Whether the fake has a mirror.
  mirror: bool,
  /// Each chunk that reached the mirror, as serve read it.
  chunks: Mutex<Vec<TreePut>>,
  /// A revision whose submit the fake refuses with this refusal, while the
  /// submits of the other revisions go on.
  refused_rev: Mutex<Option<(Rev, Refusal)>>,
  /// The lines that `logs` gives, with the log's count, whatever its
  /// window or budget. With none, one line of a test that passed. Each
  /// answer says that the first line shown is line 7, with 40 bytes before
  /// it, numbers that no client can make from the lines.
  log: Mutex<Option<Shown<Untrusted>>>,
  /// The lens that `submit` fills in each run that names none, as a host
  /// fills the lens of the run's verb. With none, each run keeps its own.
  fills: Option<LensName>,
  /// The identity that `admit` admits as the policy's approver.
  approver: Option<IdentityName>,
  /// Whether each submit parks its job, as a host does for a run that waits
  /// for the human's grant.
  parks: bool,
  /// Whether each submit gets a job of its own: `j1`, `j2`, and on.
  numbers: bool,
  /// Whether `admit` admits the local caller as the policy's approver.
  approves_local: bool,
  /// The jobs that `approvals.list` shows.
  parked: Mutex<Vec<ParkedJob>>,
  /// The lines of the one failure of the job's result, on its first task.
  /// With none, the result has no failure.
  failure: Mutex<Option<Vec<Untrusted>>>,
}

impl Fake {
  /// A fake whose `admit` refuses the identity of this name.
  pub fn refusing(stranger: &str) -> Fake {
    Fake {
      stranger: Some(agent(stranger)),
      ..Fake::default()
    }
  }

  /// A fake whose `admit` admits the identity of this name as the policy's
  /// approver, as a host does.
  pub fn approving(approver: &str) -> Fake {
    Fake {
      approver: Some(agent(approver)),
      ..Fake::default()
    }
  }

  /// A fake whose `submit` fills `lens` in each run that names no lens, so
  /// its answer's lenses and its count of the tasks on an exit code alone
  /// differ from those of the work as sent.
  pub fn filling(lens: LensName) -> Fake {
    Fake {
      fills: Some(lens),
      ..Fake::default()
    }
  }

  /// A fake whose `admit` admits the local caller as the policy's approver,
  /// so that a client's test reaches the approvals over a socket, where only
  /// cybrid's bridge names a caller at hello.
  pub fn approving_local() -> Fake {
    Fake {
      approves_local: true,
      ..Fake::default()
    }
  }

  /// Sets more lines than a window of the tests asks for: five of a log of
  /// nine.
  pub fn give_five_lines(&self) {
    let lines = (1..=5)
      .map(|n| Untrusted::from_text(&format!("line {n}")))
      .collect();
    self.give_log(lines, 9);
  }

  /// Sets the jobs that `approvals.list` shows.
  pub fn give_parked(&self, jobs: Vec<ParkedJob>) {
    *self.parked.lock().unwrap() = jobs;
  }

  /// This fake, whose submits park their jobs.
  pub fn parking(mut self) -> Fake {
    self.parks = true;
    self
  }

  /// This fake, whose submits each get a job of their own, in their order.
  pub fn numbering(mut self) -> Fake {
    self.numbers = true;
    self
  }

  /// A fake with a mirror. The mirror holds the revision of [`work`], and
  /// takes each chunk that comes.
  pub fn mirrored() -> Fake {
    Fake {
      mirror: true,
      ..Fake::default()
    }
  }

  /// Each chunk that reached the mirror, in order, with its data as serve
  /// decoded it.
  pub fn chunks(&self) -> Vec<TreePut> {
    self.chunks.lock().unwrap().clone()
  }

  /// Sets the refusal that each function but `admit` gives. None ends it.
  pub fn refuse(&self, refusal: Option<Refusal>) {
    *self.refusal.lock().unwrap() = refusal;
  }

  /// Sets the refusal of each submit whose work is at `rev`, while the
  /// submits at other revisions get their job.
  pub fn refuse_rev(&self, rev: Rev, refusal: Refusal) {
    *self.refused_rev.lock().unwrap() = Some((rev, refusal));
  }

  /// Sets the lines that `logs` gives: the first `lines` of a log of
  /// `total`, as a host gives the lines that fit its budget.
  pub fn give_log(&self, lines: Vec<Untrusted>, total: u64) {
    *self.log.lock().unwrap() = Some(Shown::cut(lines, total).unwrap());
  }

  /// Sets the verdict of the job's result. With none, the job has not
  /// ended, and its result has no verdict.
  pub fn give_verdict(&self, verdict: Option<Verdict>) {
    *self.verdict.lock().unwrap() = verdict;
  }

  /// Sets one failure of the job's result, on its first task, with these
  /// lines and one reason. `result` gives them cut to the asked budget by
  /// [`cut_result`], as a host cuts a result.
  pub fn give_failure(&self, lines: Vec<Untrusted>) {
    *self.failure.lock().unwrap() = Some(lines);
  }

  /// Sets whether a wait's bound passes before its jobs end.
  pub fn pass_bound(&self, passes: bool) {
    *self.bound_passes.lock().unwrap() = passes;
  }

  /// Each call that the fake took, in order.
  pub fn calls(&self) -> Vec<Call> {
    self.calls.lock().unwrap().clone()
  }

  /// The method of each call that the fake took, in order.
  pub fn methods(&self) -> Vec<Method> {
    self.calls().into_iter().map(|call| call.method).collect()
  }

  /// Records a call, and gives the refusal if the test set one, or else the
  /// result.
  fn answer<P: Serialize, R: Serialize>(
    &self,
    method: Method,
    caller: &Caller,
    params: &P,
    result: R,
  ) -> Result<R, Refusal> {
    let refusal = self.refusal.lock().unwrap().clone();
    self.calls.lock().unwrap().push(Call {
      method,
      caller: caller.clone(),
      params: serde_json::to_value(params).unwrap(),
      result: refusal
        .is_none()
        .then(|| serde_json::to_value(&result).unwrap()),
    });
    match refusal {
      Some(refusal) => Err(refusal),
      None => Ok(result),
    }
  }
}

impl Answer for Fake {
  fn admit(&self, caller: &Caller) -> Result<Caller, Refusal> {
    self.calls.lock().unwrap().push(Call {
      method: Method::Hello,
      caller: caller.clone(),
      params: Value::Null,
      result: None,
    });
    match caller {
      Caller::Agent(identity) if Some(identity) == self.stranger.as_ref() => {
        Err(Refusal::IdentityUnknown {
          identity: identity.clone(),
        })
      }
      Caller::Agent(identity) if Some(identity) == self.approver.as_ref() => {
        Ok(Caller::Approver(identity.clone()))
      }
      Caller::Local if self.approves_local => Ok(Caller::Approver(agent("hv"))),
      _ => Ok(caller.clone()),
    }
  }

  fn facts(&self, caller: &Caller) -> Result<Facts, Refusal> {
    let facts = Facts {
      host: host_name(),
      at: Timestamp { unix_ms: 0 },
      os: "linux".to_owned(),
      arch: "aarch64".to_owned(),
      cores: 1,
      memory_bytes: 1 << 30,
      load: [0.0; 3],
      disks: Vec::new(),
      lanes: Vec::new(),
      tools: BTreeMap::new(),
      lenses: Vec::new(),
      cybrid: "0.1.0".to_owned(),
      soe: None,
    };
    self.answer(Method::Facts, caller, &Value::Null, facts)
  }

  /// The fake's config: the caller's identity, a ceiling of build, no
  /// secret, the lane bats, and the project devbin, whose one verb, test
  /// bats, is of the class build on the tap lens.
  fn config(&self, caller: &Caller) -> Result<config::Config, Refusal> {
    let identity = caller.identity().cloned();
    let lane = LaneName::parse("bats").unwrap();
    let verb = config::VerbConfig {
      verb: VerbName::parse("test bats").unwrap(),
      class: EffectClass::Build,
      waits: false,
      lens: Some(LensName::Tap),
      secrets: BTreeSet::new(),
      args: ArgsShape {
        options: BTreeMap::new(),
        values: None,
      },
    };
    let project = config::ProjectConfig {
      lane: lane.clone(),
      seal_lens: false,
      verbs: vec![verb],
    };
    let view = config::Config {
      host: host_name(),
      identity,
      ceiling: Ceiling::Build,
      secrets: BTreeSet::new(),
      lanes: vec![lane],
      projects: BTreeMap::from([(RepoName::parse("devbin").unwrap(), project)]),
    };
    self.answer(Method::Config, caller, &Value::Null, view)
  }

  fn approvals_list(&self, caller: &Caller) -> Result<Approvals, Refusal> {
    let approvals = Approvals {
      jobs: Shown::all(self.parked.lock().unwrap().clone()),
    };
    self.answer(Method::ApprovalsList, caller, &Value::Null, approvals)
  }

  fn approvals_grant(&self, caller: &Caller, grant: ApprovalGrant) -> Result<JobNow, Refusal> {
    let now = JobNow {
      job: grant.job.clone(),
      state: JobState::Queued,
    };
    self.answer(Method::ApprovalsGrant, caller, &grant, now)
  }

  fn submit(&self, caller: &Caller, submit: Submit) -> Result<Submitted, Refusal> {
    let refused = self.refused_rev.lock().unwrap().clone();
    if let Some((_, refusal)) = refused.filter(|(rev, _)| *rev == submit.work.workspace.rev) {
      self.calls.lock().unwrap().push(Call {
        method: Method::Submit,
        caller: caller.clone(),
        params: serde_json::to_value(&submit).unwrap(),
        result: None,
      });
      return Err(refusal);
    }
    let mut filled = submit.work.clone();
    for step in &mut filled.steps {
      let run = step.does.run_mut();
      run.lens = run.lens.or(self.fills);
    }
    let job = if self.numbers {
      let before = self.calls.lock().unwrap();
      let submits = before.iter().filter(|call| call.method == Method::Submit);
      JobId::parse(&format!("j{}", submits.count() + 1)).unwrap()
    } else {
      job()
    };
    let submitted = Submitted {
      job,
      lenses: filled.lenses(),
      exit_only_tasks: filled
        .exit_only_tasks()
        .map_err(|why| Refusal::WorkRefused { why })?,
      parked: self.parks,
    };
    self.answer(Method::Submit, caller, &submit, submitted)
  }

  fn wait(&self, caller: &Caller, wait: Wait) -> Result<Waited, Refusal> {
    let bound_passed = *self.bound_passes.lock().unwrap();
    let state = if bound_passed {
      JobState::Queued
    } else {
      JobState::Ended
    };
    let waited = Waited {
      jobs: vec![JobNow { job: job(), state }],
      bound_passed,
    };
    self.answer(Method::Wait, caller, &wait, waited)
  }

  fn status(&self, caller: &Caller, view: JobView) -> Result<JobStatus, Refusal> {
    let status = JobStatus {
      job: job(),
      state: JobState::Queued,
      lenses: Shown::default(),
      tasks: Shown::default(),
    };
    self.answer(Method::Status, caller, &view, status)
  }

  fn result(&self, caller: &Caller, view: JobView) -> Result<JobResult, Refusal> {
    let verdict = *self.verdict.lock().unwrap();
    let state = if verdict.is_some() {
      JobState::Ended
    } else {
      JobState::Queued
    };
    let result = JobResult {
      job: job(),
      state,
      verdict,
      tally: Tally::default(),
      tests: None,
      reasons: Shown::default(),
      failures: Shown::default(),
      inputs: Inputs {
        host: host_name(),
        repo: RepoName::parse("devbin").unwrap(),
        rev: Rev::parse(&"a".repeat(40)).unwrap(),
        work: WorkDigest(Sha256::of(b"work")),
        cybrid: "0.1.0".to_owned(),
        tools: BTreeMap::new(),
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
    let result = match self.failure.lock().unwrap().clone() {
      Some(lines) => cut_result(&with_failure(result, lines), view.budget),
      None => result,
    };
    self.answer(Method::Result, caller, &view, result)
  }

  fn logs(&self, caller: &Caller, logs: LogsOf) -> Result<LogView, Refusal> {
    let lines = self
      .log
      .lock()
      .unwrap()
      .clone()
      .unwrap_or_else(|| Shown::all(vec![Untrusted::from_text("ok 1 - lints the tree")]));
    let view = LogView {
      lines,
      first_line: Some(7),
      bytes_before: Some(40),
    };
    self.answer(Method::Logs, caller, &logs, view)
  }

  fn cancel(&self, caller: &Caller, cancel: JobRef) -> Result<Cancelled, Refusal> {
    let cancelled = Cancelled {
      state: JobState::Ended,
    };
    self.answer(Method::Cancel, caller, &cancel, cancelled)
  }

  fn jobs(&self, caller: &Caller, asked: JobsOf) -> Result<Jobs, Refusal> {
    let usage = ProcUse {
      at_ns: 0,
      cpu_ns: None,
      memory_bytes: Some(0),
      processes: Some(1),
      unread: None,
    };
    let jobs = Jobs {
      at: Timestamp { unix_ms: 0 },
      host: HostUse {
        at_ns: 0,
        memory: HostMemory {
          total_bytes: Some(0),
          used_bytes: Some(0),
          used_source: Some(UsedSource::LinuxMeminfo),
          unread: None,
        },
        cpu: None,
      },
      cybrid: usage,
      jobs: Shown::all(vec![JobRow {
        job: job(),
        state: JobState::Queued,
        identity: None,
        request: RequestId::parse("r1").unwrap(),
        repo: RepoName::parse("devbin").unwrap(),
        accepted: Timestamp { unix_ms: 0 },
        usage: None,
        own: None,
        tasks: Vec::new(),
      }]),
    };
    self.answer(Method::Jobs, caller, &asked, jobs)
  }

  fn mirror(&self) -> Option<&dyn Mirror> {
    self.mirror.then_some(self as &dyn Mirror)
  }
}

impl Mirror for Fake {
  fn have(&self, caller: &Caller, have: TreeHave) -> Result<Held, Refusal> {
    let rev = work().workspace.rev;
    let mut held = have.revs.clone();
    held.retain(|asked| *asked == rev);
    self.answer(Method::TreeHave, caller, &have, Held { held })
  }

  fn put(&self, caller: &Caller, put: TreePut) -> Result<Receipt, Refusal> {
    let received = put.offset + u64::try_from(put.data.len()).unwrap();
    let receipt = Receipt {
      received,
      whole: received == put.size,
    };
    self.chunks.lock().unwrap().push(put.clone());
    self.answer(Method::TreePut, caller, &put, receipt)
  }
}

/// Gives connections to serve.
pub struct Connector {
  sender: Sender<io::Result<UnixStream>>,
}

impl Connector {
  /// A new connection, which serve takes. It gives the client's end, whose
  /// reads wait at most [`REPLY_WAIT`].
  pub fn stream(&self) -> UnixStream {
    let (ours, theirs) = UnixStream::pair().unwrap();
    ours.set_read_timeout(Some(REPLY_WAIT)).unwrap();
    self.sender.send(Ok(theirs)).unwrap();
    ours
  }

  /// A new connection, which serve takes, with a client's end that
  /// [`close_unread`] closes.
  pub fn resetting(&self) -> TcpStream {
    let (theirs, ours) = resetting();
    self.sender.send(Ok(theirs)).unwrap();
    ours
  }

  /// Gives serve an error in the place of a connection, as a listener that
  /// failed would.
  pub fn fail(&self, error: io::Error) {
    self.sender.send(Err(error)).unwrap();
  }
}

/// What a test's serve did: what it returned, and each failure that it
/// reported.
pub struct Served {
  /// What serve returned.
  pub ended: io::Result<()>,
  /// Each failure that serve reported, as text.
  pub reports: Vec<String>,
}

impl Served {
  /// serve returned when its connections ended, and reported no failure.
  pub fn assert_clean(self) {
    assert!(self.ended.is_ok(), "serve returned {:?}", self.ended);
    assert!(self.reports.is_empty(), "serve reported {:?}", self.reports);
  }
}

/// Runs serve with `fake` and a cap of `max_connections`, and gives the test
/// a connector. When the test returns, its clients and the connector are
/// gone, so serve's connections end, and then serve returns.
pub fn serving(fake: &Fake, max_connections: usize, test: impl FnOnce(&Connector)) -> Served {
  let (sender, receiver) = mpsc::channel();
  let config = Config {
    host: host_peer(),
    max_connections,
  };
  let reports = Mutex::new(Vec::new());
  let report = |error: ServeError| reports.lock().unwrap().push(error.to_string());
  let ended = thread::scope(|scope| {
    let server = scope.spawn(|| serve(receiver, fake, &config, &report));
    test(&Connector { sender });
    server.join().unwrap()
  });
  Served {
    ended,
    reports: reports.into_inner().unwrap(),
  }
}

/// Runs serve with `fake` on a socket at `path`, as cybrid does, for
/// exactly `connections` connections, and gives the test the path. The
/// test makes that many connections, and serve returns when each of them
/// has closed. A test that fails before it makes each of them would leave
/// serve waiting on accept, so serving_at then ends that wait, and the
/// test's failure goes on.
pub fn serving_at(
  fake: &Fake,
  path: &Path,
  connections: usize,
  test: impl FnOnce(&Path),
) -> Served {
  let listener = UnixListener::bind(path).unwrap();
  let config = Config {
    host: host_peer(),
    max_connections: connections,
  };
  let reports = Mutex::new(Vec::new());
  let report = |error: ServeError| reports.lock().unwrap().push(error.to_string());
  let ended = thread::scope(|scope| {
    let incoming = listener.incoming().take(connections);
    let server = scope.spawn(|| serve(incoming, fake, &config, &report));
    if let Err(failure) = panic::catch_unwind(AssertUnwindSafe(|| test(path))) {
      end_the_wait(path, connections);
      panic::resume_unwind(failure);
    }
    server.join().unwrap()
  });
  Served {
    ended,
    reports: reports.into_inner().unwrap(),
  }
}

/// Ends serve's wait on accept after a test of [`serving_at`] failed, maybe
/// before it made each of its `connections`. Each connection that this
/// makes closes at once. One that serve does not take stays in the
/// listener's backlog until the listener closes.
fn end_the_wait(path: &Path, connections: usize) {
  for _ in 0..connections {
    if let Err(error) = UnixStream::connect(path) {
      eprintln!(
        "serving_at: cannot end serve's wait at {}: {error}",
        path.display()
      );
    }
  }
}

/// An ssh endpoint whose program is a fake ssh in `dir`: a script for
/// `/bin/sh`, with `body` as its lines, which stands for ssh and its peer.
/// The key and the known hosts file are paths in `dir`.
pub fn fake_ssh(dir: &Path, body: &str) -> Ssh {
  let program = dir.join("ssh");
  fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
  fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
  Ssh {
    program,
    destination: "agent@host".to_owned(),
    key: dir.join("agent.key"),
    known_hosts: dir.join("known_hosts"),
    asks_passphrase: false,
  }
}

/// The parked job of `work` as an honest host shows it, with the fake's job.
pub fn parked_job(work: Work) -> ParkedJob {
  let tasks = work
    .plan()
    .unwrap()
    .iter()
    .map(|task| ParkedTask::of(task, EffectClass::Build))
    .collect();
  ParkedJob {
    job: job(),
    identity: None,
    repo: work.workspace.repo.clone(),
    rev: work.workspace.rev.clone(),
    digest: WorkDigest::of(&work).unwrap(),
    lane: LaneName::parse("bats").unwrap(),
    parked_at: Timestamp { unix_ms: 0 },
    surface: Surface {
      path: PathBuf::from("bin/devbin"),
      args: Vec::new(),
    },
    tasks,
    work,
  }
}

/// `result` with one failure, on the first task of [`work`], with these
/// lines, and its reason: the whole result that the fake holds.
fn with_failure(result: JobResult, lines: Vec<Untrusted>) -> JobResult {
  let task = TaskPath::Step { step: 0 };
  JobResult {
    reasons: Shown::all(vec![Reason {
      task,
      why: Why::Exit { code: 1 },
    }]),
    failures: Shown::all(vec![Failure {
      task,
      verb: VerbName::parse("lint").unwrap(),
      args: Vec::new(),
      end: TaskEnd::Exited { code: 1 },
      lines: Shown::all(lines),
    }]),
    ..result
  }
}

/// `whole` cut to `budget` as a host cuts a result, for the tests: its
/// reasons first, then its failures, then the lines of each failure shown,
/// each list with the bytes that are left. It keeps the last lines of each
/// failure, as a host keeps the last lines of a stream. The host's own rule,
/// for each stream of a failure, is host::view's.
pub fn cut_result(whole: &JobResult, budget: Budget) -> JobResult {
  let mut cut = JobResult {
    reasons: Shown::cut(Vec::new(), whole.reasons.total()).unwrap(),
    failures: Shown::cut(Vec::new(), whole.failures.total()).unwrap(),
    ..whole.clone()
  };
  let mut free = shown::free(&cut, budget).unwrap();
  let reasons = whole.reasons.items().to_vec();
  cut.reasons = shown::take(reasons, whole.reasons.total(), &mut free).unwrap();
  let framed = whole
    .failures
    .items()
    .iter()
    .map(|failure| Failure {
      lines: Shown::cut(Vec::new(), failure.lines.total()).unwrap(),
      ..failure.clone()
    })
    .collect();
  let mut failures = shown::take(framed, whole.failures.total(), &mut free)
    .unwrap()
    .into_items();
  for (failure, held) in failures.iter_mut().zip(whole.failures.items()) {
    let last = held.lines.items().iter().rev().cloned().collect();
    let mut kept = shown::take(last, held.lines.total(), &mut free)
      .unwrap()
      .into_items();
    kept.reverse();
    failure.lines = Shown::cut(kept, held.lines.total()).unwrap();
  }
  cut.failures = Shown::cut(failures, whole.failures.total()).unwrap();
  cut
}

/// A new ed25519 key at `key` with no passphrase, which ssh-keygen makes for
/// one test, and the line of its public key file.
pub fn make_key(key: &Path) -> String {
  let made = Command::new("ssh-keygen")
    .args(["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f"])
    .arg(key)
    .stdin(Stdio::null())
    .status()
    .unwrap();
  assert!(made.success(), "ssh-keygen made no key");
  let mut public = key.as_os_str().to_owned();
  public.push(".pub");
  fs::read_to_string(public).unwrap().trim_end().to_owned()
}

/// Whether ssh-keygen verifies `signature` of `text` in `namespace` against
/// the public key of `line`, as [`make_key`] gives it. Its two files go in
/// `dir`.
///
/// It is the tests' own check, and not a second home of the host's check,
/// host::approval::check: a check that a test owns is its expected value, so
/// a fault in the host's check cannot hide in it. The end-to-end tests
/// AT-81f8306a.122 and .123 reach the host's check itself.
pub fn verifies(dir: &Path, line: &str, namespace: &str, text: &[u8], signature: &str) -> bool {
  let allowed = dir.join("allowed_signers");
  fs::write(&allowed, format!("signer {line}\n")).unwrap();
  let file = dir.join("signature");
  fs::write(&file, signature).unwrap();
  let mut child = Command::new("ssh-keygen")
    .args(["-Y", "verify", "-I", "signer", "-n", namespace, "-f"])
    .arg(&allowed)
    .arg("-s")
    .arg(&file)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .unwrap();
  child.stdin.take().unwrap().write_all(text).unwrap();
  child.wait().unwrap().success()
}

/// One turn of a scripted host: a test's host that speaks lines on a
/// stream by a script, with no serve and no facade.
pub enum Turn {
  /// Read the client's next line, then write this line.
  Answer(Vec<u8>),
  /// Write this line, and read nothing.
  Say(Vec<u8>),
  /// Read the client's next line, then close the stream.
  ReadThenClose,
  /// Read the client's next line, wait this long, then write this line.
  AnswerAfter(Duration, Vec<u8>),
  /// Read the client's next line, then give no answer and keep the stream
  /// open for this long, and take each other line that comes in that time.
  ReadThenListen(Duration),
}

/// A host that runs the script on a thread of its own, and then closes its
/// stream. It gives the client's end of the stream, and a handle whose join
/// gives each line that the host read.
pub fn scripted(script: Vec<Turn>) -> (UnixStream, thread::JoinHandle<Vec<Vec<u8>>>) {
  let (ours, theirs) = UnixStream::pair().unwrap();
  ours.set_read_timeout(Some(REPLY_WAIT)).unwrap();
  theirs.set_read_timeout(Some(REPLY_WAIT)).unwrap();
  let host = thread::spawn(move || {
    let mut reader = BufReader::new(theirs.try_clone().unwrap());
    let mut writer = theirs;
    let mut read = Vec::new();
    for step in script {
      match step {
        Turn::Say(line) => write_line(&mut writer, &line).unwrap(),
        Turn::Answer(line) => match read_line(&mut reader).unwrap() {
          LineRead::Line(got) => {
            read.push(got);
            write_line(&mut writer, &line).unwrap();
          }
          other => panic!("the host read {other:?}, and a line was due"),
        },
        Turn::ReadThenClose => {
          if let LineRead::Line(got) = read_line(&mut reader).unwrap() {
            read.push(got);
          }
          break;
        }
        Turn::AnswerAfter(delay, line) => match read_line(&mut reader).unwrap() {
          LineRead::Line(got) => {
            read.push(got);
            thread::sleep(delay);
            write_line(&mut writer, &line).unwrap();
          }
          other => panic!("the host read {other:?}, and a line was due"),
        },
        Turn::ReadThenListen(listen) => {
          if let LineRead::Line(got) = read_line(&mut reader).unwrap() {
            read.push(got);
          }
          // The read ends with an error when the listen passes.
          reader.get_ref().set_read_timeout(Some(listen)).unwrap();
          while let Ok(LineRead::Line(got)) = read_line(&mut reader) {
            read.push(got);
          }
          break;
        }
      }
    }
    read
  });
  (ours, host)
}

/// A response on one line.
pub fn response_line(response: Response) -> Vec<u8> {
  encode_line(&Message::Response(response)).unwrap()
}

/// One response line with `result`, for the request of `id`.
pub fn answer_line<T: Serialize>(id: u64, result: &T) -> Vec<u8> {
  response_line(Response::ok(Id::Num(id), result).unwrap())
}

/// The host's answer to hello, as serve gives it on a host with no mirror.
pub fn hello_ok() -> Vec<u8> {
  let ok = HelloOk {
    proto: CURRENT,
    peer: host_peer(),
    methods: served(&Fake::default(), &Caller::Local)
      .into_iter()
      .map(|method| method.as_str().to_owned())
      .collect(),
  };
  answer_line(1, &ok)
}

/// Each request that a scripted host read, in order.
pub fn requests(lines: &[Vec<u8>]) -> Vec<Request> {
  lines
    .iter()
    .map(|line| match decode_line(line).unwrap() {
      Message::Request(request) => request,
      other => panic!("the host read {other:?}, and a request was due"),
    })
    .collect()
}

/// The method of each request that a scripted host read, in order.
pub fn methods_of(lines: &[Vec<u8>]) -> Vec<String> {
  requests(lines)
    .iter()
    .map(|request| request.method().to_owned())
    .collect()
}

/// A test's raw client of one connection: it sends the lines that a test
/// makes, and requests with counted ids, and reads each message that comes,
/// with none of the checks of fatline's own client. The tests of serve and
/// of the bridge drive their host through it.
pub struct RawClient {
  /// The client's end of the connection, for a test that writes to it.
  pub stream: UnixStream,
  reader: BufReader<UnixStream>,
  /// The id of the last request that `call` sent.
  id: u64,
}

impl RawClient {
  /// A raw client on `stream`.
  pub fn new(stream: UnixStream) -> RawClient {
    let reader = BufReader::new(stream.try_clone().unwrap());
    RawClient {
      stream,
      reader,
      id: 0,
    }
  }

  /// Sends a line that the test makes, and its newline.
  pub fn send_line(&mut self, body: &[u8]) {
    let mut line = body.to_vec();
    line.push(b'\n');
    write_line(&mut self.stream, &line).unwrap();
  }

  /// The next read from the peer.
  pub fn receive(&mut self) -> Received {
    read_message(&mut self.reader).unwrap()
  }

  /// The next message from the peer, which must be a response.
  pub fn response(&mut self) -> Response {
    match self.receive() {
      Received::Message(Message::Response(response)) => response,
      other => panic!("a response was due, and the peer sent {other:?}"),
    }
  }

  /// Calls a method, and gives the answer, which must have the call's id.
  pub fn call(&mut self, method: Method, params: Option<Value>) -> Response {
    self.id += 1;
    let id = Id::Num(self.id);
    let request = match params {
      Some(params) => Request::new(id.clone(), method, &params).unwrap(),
      None => Request::bare(id.clone(), method),
    };
    write_message(&mut self.stream, &Message::Request(request)).unwrap();
    let response = self.response();
    assert_eq!(
      response.id(),
      Some(&id),
      "the answer to {} has another id",
      method.as_str()
    );
    response
  }

  /// Says hello in this build's version, as the identity if one is named.
  pub fn hello(&mut self, identity: Option<&str>) -> Response {
    let greeting = Hello {
      proto: CURRENT,
      peer: client_peer(),
      identity: identity.map(str::to_owned),
    };
    self.call(Method::Hello, Some(serde_json::to_value(greeting).unwrap()))
  }
}

/// The result of a response, which must not be an error.
pub fn ok(response: Response) -> Value {
  response.into_result::<Value>().unwrap()
}

/// The error of a response, which must be an error.
pub fn refused(response: Response) -> ErrorObject {
  match response.into_result::<Value>() {
    Err(ResultError::Remote(error)) => error,
    other => panic!("an error was due, and the peer sent {other:?}"),
  }
}

/// The two ends of a connection, of which the second can close with bytes
/// unread, by [`close_unread`]. A read of the first then gives the bytes that
/// came, and then a reset. Linux does so on a Unix stream, and macOS does
/// not, so both ends are a TCP connection on the loopback, which does so on
/// both. The first has the type that fatline takes. A read of either end
/// waits at most [`REPLY_WAIT`].
pub fn resetting() -> (UnixStream, TcpStream) {
  let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
  let ours = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
  let (theirs, _) = listener.accept().unwrap();
  for end in [&ours, &theirs] {
    end.set_read_timeout(Some(REPLY_WAIT)).unwrap();
  }
  (UnixStream::from(OwnedFd::from(ours)), theirs)
}

/// Waits for bytes on the stream, and closes it with them unread.
pub fn close_unread(stream: TcpStream) {
  stream.peek(&mut [0]).unwrap();
  drop(stream);
}

/// If53a1f6: closes `peer`, the other end of `ours`, so that `ours` is in
/// the state that a peer's close gives it. `peer` shuts its writes, `ours`
/// shuts its own, and `peer` goes. A read of `ours` then gives what `peer`
/// wrote and then the end, a write to `ours` fails, and macOS refuses to set
/// the wait of a read on `ours`. A drop of `peer` alone does not make that
/// state certain: a child that another test forks holds a copy of each
/// descriptor until its exec, and the socket stays open while a copy does.
/// A shutdown acts on the socket, and not on one descriptor of it.
pub fn close_peer(peer: UnixStream, ours: &UnixStream) {
  peer.shutdown(Shutdown::Write).unwrap();
  ours.shutdown(Shutdown::Write).unwrap();
  drop(peer);
}
