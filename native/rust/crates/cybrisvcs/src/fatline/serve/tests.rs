//! The acceptance test AT-662b7cae.1, for AC-662b7cae.1: serve takes hello
//! first on each connection, and then one request line and one response
//! line at a time. It refuses a call before hello, a line over the limit,
//! and a connection over the cap, each with its error object. A typed
//! refusal from the trait reaches the wire as the error object.
//!
//! Each test serves a fake of [`Answer`] on a thread of its own, and gives
//! it connections made with [`UnixStream::pair`]. At its end each test
//! closes its connections, and serve then returns, so no thread of serve
//! outlives the test. A client waits at most [`REPLY_WAIT`] for a line.

use std::collections::BTreeMap;
use std::net::Shutdown;
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use serde_json::json;

use super::*;
use crate::fatline::lines::write_message;
use crate::model::LensName;
use crate::model::calls::{JobNow, Until};
use crate::model::event::{Stream, Timestamp, WorkDigest};
use crate::model::ids::{HostName, JobId, RepoName, RequestId, Rev, Sha256, TaskPath, VerbName};
use crate::model::refusal;
use crate::model::result::{Inputs, Times};
use crate::model::state::JobState;
use crate::model::verdict::Tally;
use crate::model::work::{Does, OnFail, Run, Seconds, Step, Work, Workspace};
use crate::wire::Budget;
use crate::wire::envelope::ResultError;
use crate::wire::hello::HelloOk;
use crate::wire::line::MAX_LINE_BYTES;
use crate::wire::shown::Shown;
use crate::wire::untrusted::Untrusted;
use crate::wire::version::ProtoVersion;

fn client_peer() -> Peer {
  Peer {
    name: "cybri".to_owned(),
    version: "0.1.0".to_owned(),
  }
}

fn host_peer() -> Peer {
  Peer {
    name: "cybrid".to_owned(),
    version: "0.1.0".to_owned(),
  }
}

fn agent(name: &str) -> IdentityName {
  IdentityName::parse(name).unwrap()
}

fn job() -> JobId {
  JobId::parse("j1").unwrap()
}

fn host_name() -> HostName {
  HostName::parse("host-1").unwrap()
}

fn work() -> Work {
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

/// Params that fit each method that serve answers after hello.
fn params_of(method: Method) -> Option<Value> {
  let view = JobView {
    job: job(),
    budget: Budget::DEFAULT,
  };
  let params = match method {
    Method::Facts => return None,
    Method::Submit => serde_json::to_value(Submit {
      request: RequestId::parse("r1").unwrap(),
      work: work(),
    }),
    Method::Wait => serde_json::to_value(Wait {
      jobs: vec![job()],
      until: Until::All,
      bound: Seconds(1),
    }),
    Method::Status | Method::Result => serde_json::to_value(view),
    Method::Logs => serde_json::to_value(LogsOf {
      job: job(),
      task: TaskPath::Step { step: 0 },
      stream: Stream::Stderr,
      lens: Some(LensName::Tap),
      budget: Budget::DEFAULT,
    }),
    Method::Cancel => serde_json::to_value(JobRef { job: job() }),
    other => panic!("the test has no params for {}", other.as_str()),
  };
  Some(params.unwrap())
}

/// The methods that serve answers after hello.
fn calls() -> Vec<Method> {
  served()
    .into_iter()
    .filter(|method| *method != Method::Hello)
    .collect()
}

/// One call that the fake took: the method, the caller that serve gave it,
/// the params as they came, and the result that it gave, if it gave one.
#[derive(Debug, Clone, PartialEq)]
struct Call {
  method: Method,
  caller: Caller,
  params: Value,
  result: Option<Value>,
}

/// A fake of the facade. It records each call that serve makes, and gives
/// a fixed result, or the refusal that the test sets.
#[derive(Default)]
struct Fake {
  calls: Mutex<Vec<Call>>,
  /// The refusal that each function but `admit` gives, while it is set.
  refusal: Mutex<Option<Refusal>>,
  /// An identity that `admit` refuses.
  stranger: Option<IdentityName>,
}

impl Fake {
  fn refusing(stranger: &str) -> Fake {
    Fake {
      stranger: Some(agent(stranger)),
      ..Fake::default()
    }
  }

  fn refuse(&self, refusal: Option<Refusal>) {
    *self.refusal.lock().unwrap() = refusal;
  }

  fn calls(&self) -> Vec<Call> {
    self.calls.lock().unwrap().clone()
  }

  fn methods(&self) -> Vec<Method> {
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
  fn admit(&self, caller: &Caller) -> Result<(), Refusal> {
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
      _ => Ok(()),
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
      cybrid: "0.1.0".to_owned(),
    };
    self.answer(Method::Facts, caller, &Value::Null, facts)
  }

  fn submit(&self, caller: &Caller, submit: Submit) -> Result<Submitted, Refusal> {
    self.answer(Method::Submit, caller, &submit, Submitted { job: job() })
  }

  fn wait(&self, caller: &Caller, wait: Wait) -> Result<Waited, Refusal> {
    let waited = Waited {
      jobs: vec![JobNow {
        job: job(),
        state: JobState::Ended,
      }],
      bound_passed: false,
    };
    self.answer(Method::Wait, caller, &wait, waited)
  }

  fn status(&self, caller: &Caller, view: JobView) -> Result<JobStatus, Refusal> {
    let status = JobStatus {
      job: job(),
      state: JobState::Queued,
      tasks: Shown::default(),
    };
    self.answer(Method::Status, caller, &view, status)
  }

  fn result(&self, caller: &Caller, view: JobView) -> Result<JobResult, Refusal> {
    let result = JobResult {
      job: job(),
      state: JobState::Queued,
      verdict: None,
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
      },
      times: Times {
        accepted: Timestamp { unix_ms: 0 },
        started: None,
        ended: None,
      },
    };
    self.answer(Method::Result, caller, &view, result)
  }

  fn logs(&self, caller: &Caller, logs: LogsOf) -> Result<LogView, Refusal> {
    let view = LogView {
      lines: Shown::all(vec![Untrusted::from_text("ok 1 - lints the tree")]),
    };
    self.answer(Method::Logs, caller, &logs, view)
  }

  fn cancel(&self, caller: &Caller, cancel: JobRef) -> Result<Cancelled, Refusal> {
    let cancelled = Cancelled {
      state: JobState::Ended,
    };
    self.answer(Method::Cancel, caller, &cancel, cancelled)
  }
}

/// The longest time that a client waits for a line from the host. A serve
/// that sends no line fails its test, and does not hang the suite.
const REPLY_WAIT: Duration = Duration::from_secs(30);

/// The client's end of one connection.
struct Client {
  stream: UnixStream,
  reader: BufReader<UnixStream>,
  /// The id of the last request that `call` sent.
  id: u64,
}

impl Client {
  fn new(stream: UnixStream) -> Client {
    stream.set_read_timeout(Some(REPLY_WAIT)).unwrap();
    let reader = BufReader::new(stream.try_clone().unwrap());
    Client {
      stream,
      reader,
      id: 0,
    }
  }

  /// Sends a line that the test makes, and its newline.
  fn send_line(&mut self, body: &[u8]) {
    let mut line = body.to_vec();
    line.push(b'\n');
    write_line(&mut self.stream, &line).unwrap();
  }

  /// The next read from the host.
  fn receive(&mut self) -> Received {
    read_message(&mut self.reader).unwrap()
  }

  /// The next message from the host, which must be a response.
  fn response(&mut self) -> Response {
    match self.receive() {
      Received::Message(Message::Response(response)) => response,
      other => panic!("a response was due, and the host sent {other:?}"),
    }
  }

  /// Calls a method, and gives the answer, which must have the call's id.
  fn call(&mut self, method: Method, params: Option<Value>) -> Response {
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
  fn hello(&mut self, identity: Option<&str>) -> Response {
    let greeting = Hello {
      proto: CURRENT,
      peer: client_peer(),
      identity: identity.map(str::to_owned),
    };
    self.call(Method::Hello, Some(serde_json::to_value(greeting).unwrap()))
  }
}

/// The result of a response, which must not be an error.
fn ok(response: Response) -> Value {
  response.into_result::<Value>().unwrap()
}

/// The error of a response, which must be an error.
fn refused(response: Response) -> ErrorObject {
  match response.into_result::<Value>() {
    Err(ResultError::Remote(error)) => error,
    other => panic!("an error was due, and the host sent {other:?}"),
  }
}

/// Gives connections to serve.
struct Connector {
  sender: Sender<io::Result<UnixStream>>,
}

impl Connector {
  /// A new connection, which serve takes.
  fn connect(&self) -> Client {
    let (ours, theirs) = UnixStream::pair().unwrap();
    self.sender.send(Ok(theirs)).unwrap();
    Client::new(ours)
  }

  /// Gives serve an error in the place of a connection, as a listener that
  /// failed would.
  fn fail(&self, error: io::Error) {
    self.sender.send(Err(error)).unwrap();
  }
}

/// What a test's serve did: what it returned, and each failure that it
/// reported.
struct Served {
  ended: io::Result<()>,
  reports: Vec<String>,
}

impl Served {
  /// serve returned when its connections ended, and reported no failure.
  fn assert_clean(self) {
    assert!(self.ended.is_ok(), "serve returned {:?}", self.ended);
    assert!(self.reports.is_empty(), "serve reported {:?}", self.reports);
  }
}

/// Runs serve with `fake` and a cap of `max_connections`, and gives the test
/// a connector. When the test returns, its clients and the connector are
/// gone, so serve's connections end, and then serve returns.
fn serving(fake: &Fake, max_connections: usize, test: impl FnOnce(&Connector)) -> Served {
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

#[test]
fn a_call_before_hello_is_refused_and_hello_then_names_the_methods_served() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let early = refused(client.call(Method::Facts, None));
    assert_eq!(early.kind(), ErrorKind::HelloRequired);
    let greeted: HelloOk = serde_json::from_value(ok(client.hello(None))).unwrap();
    let names: Vec<&str> = served().into_iter().map(Method::as_str).collect();
    assert_eq!(greeted.methods, names);
    assert_eq!(greeted.peer, host_peer());
    assert_eq!(greeted.proto, CURRENT);
    ok(client.call(Method::Facts, None));
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello, Method::Facts],
    "a call before hello reached the trait"
  );
}

#[test]
fn hello_fixes_the_caller_from_its_identity_and_a_second_hello_changes_nothing() {
  let fake = Fake::default();
  serving(&fake, 2, |connector| {
    let mut local = connector.connect();
    ok(local.hello(None));
    ok(local.call(Method::Facts, None));
    let mut remote = connector.connect();
    ok(remote.hello(Some("agent-1")));
    let again = refused(remote.hello(Some("agent-2")));
    assert_eq!(again.kind(), ErrorKind::InvalidRequest);
    ok(remote.call(Method::Facts, None));
  })
  .assert_clean();
  let one = Caller::Agent(agent("agent-1"));
  let callers: Vec<(Method, Caller)> = fake
    .calls()
    .into_iter()
    .map(|call| (call.method, call.caller))
    .collect();
  assert_eq!(
    callers,
    [
      (Method::Hello, Caller::Local),
      (Method::Facts, Caller::Local),
      (Method::Hello, one.clone()),
      (Method::Facts, one),
    ]
  );
}

#[test]
fn a_caller_that_admit_refuses_is_still_before_hello() {
  let fake = Fake::refusing("stranger");
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let want = Refusal::IdentityUnknown {
      identity: agent("stranger"),
    };
    let error = refused(client.hello(Some("stranger")));
    assert_eq!(error.kind(), want.kind());
    assert_eq!(error.detail(), Some(&serde_json::to_value(want).unwrap()));
    let early = refused(client.call(Method::Facts, None));
    assert_eq!(early.kind(), ErrorKind::HelloRequired);
    ok(client.hello(None));
    ok(client.call(Method::Facts, None));
  })
  .assert_clean();
}

#[test]
fn a_hello_in_a_version_that_cannot_talk_gets_proto_version_and_fixes_no_caller() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let newer = Hello {
      proto: ProtoVersion {
        major: CURRENT.major + 1,
        minor: 0,
      },
      peer: client_peer(),
      identity: None,
    };
    let params = serde_json::to_value(newer).unwrap();
    let error = refused(client.call(Method::Hello, Some(params)));
    assert_eq!(error.kind(), ErrorKind::ProtoVersion);
    let early = refused(client.call(Method::Facts, None));
    assert_eq!(early.kind(), ErrorKind::HelloRequired);
  })
  .assert_clean();
  assert!(
    fake.calls().is_empty(),
    "a hello that cannot talk reached the trait"
  );
}

#[test]
fn an_identity_that_is_not_a_name_gets_invalid_params_and_fixes_no_caller() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let error = refused(client.hello(Some("../agent")));
    assert_eq!(error.kind(), ErrorKind::InvalidParams);
    let early = refused(client.call(Method::Facts, None));
    assert_eq!(early.kind(), ErrorKind::HelloRequired);
  })
  .assert_clean();
  assert!(
    fake.calls().is_empty(),
    "an identity that is not a name reached the trait"
  );
}

#[test]
fn each_method_that_hello_names_reaches_its_own_function_and_its_result_reaches_the_wire() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    for method in calls() {
      let params = params_of(method);
      let result = ok(client.call(method, params.clone()));
      let last = fake.calls().pop().unwrap();
      let name = method.as_str();
      assert_eq!(last.method, method, "{name} reached another function");
      assert_eq!(last.caller, Caller::Local, "{name} had another caller");
      assert_eq!(
        last.params,
        params.unwrap_or(Value::Null),
        "the params of {name} changed on the way"
      );
      assert_eq!(
        last.result,
        Some(result),
        "the result of {name} changed on the way"
      );
    }
  })
  .assert_clean();
}

#[test]
fn a_method_that_hello_does_not_name_gets_method_not_found_and_reaches_no_function() {
  let fake = Fake::default();
  let served = served();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    for method in Method::ALL.into_iter().filter(|m| !served.contains(m)) {
      let error = refused(client.call(method, Some(json!({}))));
      assert_eq!(
        error.kind(),
        ErrorKind::MethodNotFound,
        "{}",
        method.as_str()
      );
    }
    client.send_line(br#"{"jsonrpc":"2.0","id":"x","method":"shell","params":{}}"#);
    let unknown = client.response();
    assert_eq!(unknown.id(), Some(&Id::Str("x".to_owned())));
    assert_eq!(refused(unknown).kind(), ErrorKind::MethodNotFound);
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello],
    "a method not served reached the trait"
  );
}

#[test]
fn params_that_do_not_fit_their_method_get_invalid_params_so_no_params_carry_an_identity() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    for method in calls() {
      let mut params = params_of(method).unwrap_or_else(|| json!({}));
      if let Some(object) = params.as_object_mut() {
        object.insert("identity".to_owned(), json!("agent-1"));
      }
      let error = refused(client.call(method, Some(params)));
      assert_eq!(
        error.kind(),
        ErrorKind::InvalidParams,
        "{} took an identity in its params",
        method.as_str()
      );
    }
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello],
    "params that do not fit reached the trait"
  );
}

#[test]
fn a_wait_that_names_no_job_gets_invalid_params_and_reaches_no_function() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    let mut params = params_of(Method::Wait).unwrap();
    params["jobs"] = json!([]);
    let error = refused(client.call(Method::Wait, Some(params)));
    assert_eq!(error.kind(), ErrorKind::InvalidParams);
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello],
    "a wait for no job reached the trait"
  );
}

#[test]
fn each_typed_refusal_reaches_the_wire_as_the_error_object_of_its_kind() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    for want in refusal::one_of_each() {
      fake.refuse(Some(want.clone()));
      let error = refused(client.call(Method::Submit, params_of(Method::Submit)));
      assert_eq!(error.kind(), want.kind(), "{want:?}");
      assert_eq!(error.code(), want.kind().code(), "{want:?}");
      assert_eq!(error.message(), want.to_string(), "{want:?}");
      assert_eq!(error.next(), want.next(), "{want:?}");
      let detail = serde_json::to_value(&want).unwrap();
      assert_eq!(error.detail(), Some(&detail), "{want:?}");
    }
  })
  .assert_clean();
}

#[test]
fn a_refusal_from_each_function_of_the_trait_reaches_the_wire() {
  let fake = Fake::default();
  let want = Refusal::JobUnknown { job: job() };
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    fake.refuse(Some(want.clone()));
    for method in calls() {
      let error = refused(client.call(method, params_of(method)));
      assert_eq!(error.kind(), want.kind(), "{}", method.as_str());
    }
  })
  .assert_clean();
}

#[test]
fn each_request_line_gets_one_response_line_in_the_order_of_the_requests() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    let ids = [Id::Str("first".to_owned()), Id::Str("second".to_owned())];
    for id in &ids {
      let request = Request::bare(id.clone(), Method::Facts);
      write_message(&mut client.stream, &Message::Request(request)).unwrap();
    }
    for id in &ids {
      let response = client.response();
      assert_eq!(response.id(), Some(id));
      ok(response);
    }
  })
  .assert_clean();
}

#[test]
fn a_line_over_the_limit_gets_line_too_long_with_no_id_and_the_next_line_is_read() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    // A call padded with spaces to the longest line, its newline included.
    let id = Id::Str("longest".to_owned());
    let framed = encode_line(&Message::Request(Request::bare(id.clone(), Method::Facts))).unwrap();
    let mut longest = framed[..framed.len() - 1].to_vec();
    longest.resize(MAX_LINE_BYTES - 1, b' ');
    client.send_line(&longest);
    let answer = client.response();
    assert_eq!(answer.id(), Some(&id));
    ok(answer);
    // One byte more, and the line is over the limit.
    longest.push(b' ');
    client.send_line(&longest);
    let over = client.response();
    assert_eq!(over.id(), None);
    assert_eq!(refused(over).kind(), ErrorKind::LineTooLong);
    ok(client.call(Method::Facts, None));
  })
  .assert_clean();
}

#[test]
fn a_line_that_is_not_a_request_gets_its_error_with_no_id_and_the_connection_goes_on() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let lines = [
      ("{", ErrorKind::ParseError),
      ("[1]", ErrorKind::InvalidRequest),
      (
        r#"{"jsonrpc":"2.0","id":1,"result":{}}"#,
        ErrorKind::InvalidRequest,
      ),
    ];
    for (line, kind) in lines {
      client.send_line(line.as_bytes());
      let answer = client.response();
      assert_eq!(answer.id(), None, "{line}");
      assert_eq!(refused(answer).kind(), kind, "{line}");
    }
    ok(client.hello(None));
  })
  .assert_clean();
}

#[test]
fn a_notification_gets_no_answer_and_reaches_no_function() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    client.send_line(br#"{"jsonrpc":"2.0","method":"facts"}"#);
    // call checks that the next answer has the call's id.
    ok(client.call(Method::Facts, None));
  })
  .assert_clean();
  assert_eq!(fake.methods(), [Method::Hello, Method::Facts]);
}

#[test]
fn a_connection_over_the_cap_gets_busy_with_no_id_and_a_place_that_is_free_takes_a_new_one() {
  const CAP: usize = 2;
  let fake = Fake::default();
  serving(&fake, CAP, |connector| {
    let mut open: Vec<Client> = (0..CAP).map(|_| connector.connect()).collect();
    for client in &mut open {
      ok(client.hello(None));
    }
    let mut over = connector.connect();
    let busy = over.response();
    assert_eq!(busy.id(), None);
    assert_eq!(refused(busy).kind(), ErrorKind::Busy);
    assert!(
      matches!(over.receive(), Received::End),
      "the connection over the cap stayed open"
    );
    // When a client sees serve close its stream, its place is free.
    let mut first = open.remove(0);
    first.stream.shutdown(Shutdown::Write).unwrap();
    assert!(matches!(first.receive(), Received::End));
    let mut next = connector.connect();
    ok(next.hello(None));
  })
  .assert_clean();
}

#[test]
fn serve_returns_the_error_of_its_listener_after_each_connection_has_closed() {
  let fake = Fake::default();
  let served = serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    connector.fail(io::Error::other("the listener failed"));
    // serve still serves the connection that it has.
    ok(client.call(Method::Facts, None));
  });
  let error = served.ended.unwrap_err();
  assert_eq!(error.to_string(), "the listener failed");
  assert!(
    served.reports.is_empty(),
    "serve reported {:?}",
    served.reports
  );
}
