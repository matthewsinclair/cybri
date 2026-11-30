//! The acceptance test AT-662b7cae.1, for AC-662b7cae.1: serve takes hello
//! first on each connection, and then one request line and one response
//! line at a time. It refuses a call before hello, a line over the limit,
//! and a connection over the cap, each with its error object. A typed
//! refusal from the trait reaches the wire as the error object.
//!
//! The tests of the tree methods are the acceptance test AT-40783178.3, for
//! AC-40783178.3: a host with a mirror names `tree.have` and `tree.put` in
//! its hello, and a host with none names neither and answers neither. Each
//! tree call carries its params and the connection's identity to the
//! mirror, and the mirror's answer or refusal reaches the client. A tree
//! call whose params break a rule of their shape reaches no mirror.
//!
//! The tests of who reaches what are parts of the acceptance tests
//! AT-81f8306a.49 and .50, for AC-81f8306a.17. An approval from the local
//! socket or from an agent gets not_approver, and their hello names no
//! approval. The policy's approver gets approvals_only for each method but
//! hello and the approvals, and its hello names no other method.
//! AT-81f8306a.52 and .53: the approver's hello names hello and each
//! approval, and its approvals reach the trait with their params.
//!
//! Each test serves a fake of [`Answer`] on a thread of its own, and gives
//! it connections made with [`UnixStream::pair`]. At its end each test
//! closes its connections, and serve then returns, so no thread of serve
//! outlives the test. A client waits at most
//! [`REPLY_WAIT`](crate::fatline::testing::REPLY_WAIT) for a line, as each
//! connection of the connector does.

use std::net::Shutdown;

use serde_json::json;

use super::*;
use crate::fatline::lines::write_message;
use crate::fatline::testing::{
  Call, Connector, Fake, agent, client_peer, host_peer, job, serving, work,
};
use crate::model::LensName;
use crate::model::calls::{ApprovalGrant, Until};
use crate::model::event::{Stream, WorkDigest};
use crate::model::grant::{Widening, Widenings};
use crate::model::ids::{RequestId, Rev, Sha256, TaskPath};
use crate::model::refusal;
use crate::model::tree::{MAX_CHUNK_BYTES, one_of_each_why};
use crate::model::work::Seconds;
use crate::wire::Budget;
use crate::wire::envelope::ResultError;
use crate::wire::hello::HelloOk;
use crate::wire::line::MAX_LINE_BYTES;
use crate::wire::version::ProtoVersion;

/// Params that fit each method that serve answers after hello.
fn params_of(method: Method) -> Option<Value> {
  let view = JobView {
    job: job(),
    budget: Budget::DEFAULT,
  };
  let params = match method {
    Method::Facts | Method::Config => return None,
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
      window: Default::default(),
      lines: None,
      budget: Budget::DEFAULT,
    }),
    Method::Cancel => serde_json::to_value(JobRef { job: job() }),
    Method::TreeHave => serde_json::to_value(TreeHave {
      repo: work().workspace.repo,
      revs: vec![work().workspace.rev],
    }),
    Method::TreePut => serde_json::to_value(TreePut {
      repo: work().workspace.repo,
      bundle: Sha256::of(b"abcd"),
      size: 4,
      offset: 0,
      data: b"abcd".to_vec(),
    }),
    other => panic!("the test has no params for {}", other.as_str()),
  };
  Some(params.unwrap())
}

/// The methods that serve answers after hello, for the local caller on
/// this host.
fn calls(answer: &dyn Answer) -> Vec<Method> {
  served(answer, &Caller::Local)
    .into_iter()
    .filter(|method| *method != Method::Hello)
    .collect()
}

/// A host with no mirror, and a host with one.
fn hosts() -> [Fake; 2] {
  [Fake::default(), Fake::mirrored()]
}

/// The client's end of one connection.
struct Client {
  stream: UnixStream,
  reader: BufReader<UnixStream>,
  /// The id of the last request that `call` sent.
  id: u64,
}

impl Client {
  fn new(stream: UnixStream) -> Client {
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

impl Connector {
  /// A new connection, which serve takes, and the test's raw client on it.
  fn connect(&self) -> Client {
    Client::new(self.stream())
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
    let names: Vec<&str> = served(&fake, &Caller::Local)
      .into_iter()
      .map(Method::as_str)
      .collect();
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
  for fake in hosts() {
    serving(&fake, 1, |connector| {
      let mut client = connector.connect();
      ok(client.hello(None));
      for method in calls(&fake) {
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
}

/// Each method that hello does not name, of those that the caller reaches,
/// gets method_not_found. The approvals, which the local caller does not
/// reach, get not_approver, as the test of AT-81f8306a.49 checks.
#[test]
fn a_method_that_hello_does_not_name_gets_method_not_found_and_reaches_no_function() {
  let fake = Fake::default();
  let served = served(&fake, &Caller::Local);
  let unserved: Vec<Method> = Method::ALL
    .into_iter()
    .filter(|m| !served.contains(m) && m.reach() != Reach::Human)
    .collect();
  assert!(!unserved.is_empty(), "each method is served");
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    for method in unserved {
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
  for fake in hosts() {
    serving(&fake, 1, |connector| {
      let mut client = connector.connect();
      ok(client.hello(None));
      for method in calls(&fake) {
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
  let want = Refusal::JobUnknown { job: job() };
  for fake in hosts() {
    serving(&fake, 1, |connector| {
      let mut client = connector.connect();
      ok(client.hello(None));
      fake.refuse(Some(want.clone()));
      for method in calls(&fake) {
        let error = refused(client.call(method, params_of(method)));
        assert_eq!(error.kind(), want.kind(), "{}", method.as_str());
      }
    })
    .assert_clean();
  }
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

/// A chunk of one bundle on the wire, as a client writes it, with its data
/// as the client sends it.
fn chunk_on_the_wire(size: u64, offset: u64, data: &str) -> Value {
  json!({
    "repo": "devbin",
    "bundle": Sha256::of(b"bundle"),
    "size": size,
    "offset": offset,
    "data": data,
  })
}

#[test]
fn a_host_with_a_mirror_names_the_tree_methods_in_its_hello_and_answers_them() {
  let fake = Fake::mirrored();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let greeted: HelloOk = serde_json::from_value(ok(client.hello(None))).unwrap();
    for method in [Method::TreeHave, Method::TreePut] {
      let name = method.as_str();
      assert!(greeted.methods.iter().any(|named| named == name), "{name}");
      ok(client.call(method, params_of(method)));
    }
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello, Method::TreeHave, Method::TreePut]
  );
}

#[test]
fn a_host_with_no_mirror_names_neither_tree_method_and_a_call_to_either_gets_method_not_found() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let greeted: HelloOk = serde_json::from_value(ok(client.hello(None))).unwrap();
    for method in [Method::TreeHave, Method::TreePut] {
      let name = method.as_str();
      assert!(!greeted.methods.iter().any(|named| named == name), "{name}");
      let error = refused(client.call(method, params_of(method)));
      assert_eq!(error.kind(), ErrorKind::MethodNotFound, "{name}");
    }
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello],
    "a tree method reached a host with no mirror"
  );
}

#[test]
fn tree_have_carries_its_repo_and_its_revs_to_the_mirror_with_the_callers_identity() {
  let fake = Fake::mirrored();
  let held = work().workspace.rev;
  let other = Rev::parse(&"b".repeat(40)).unwrap();
  let have = TreeHave {
    repo: work().workspace.repo,
    revs: vec![held.clone(), other, held.clone()],
  };
  let params = serde_json::to_value(&have).unwrap();
  let mut answer = None;
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(Some("agent-1")));
    answer = Some(ok(client.call(Method::TreeHave, Some(params.clone()))));
  })
  .assert_clean();
  let call = fake.calls().pop().unwrap();
  assert_eq!(call.method, Method::TreeHave);
  assert_eq!(call.caller, Caller::Agent(agent("agent-1")));
  assert_eq!(call.params, params);
  assert_eq!(answer, call.result, "held is not as the mirror answered");
  assert_eq!(answer, Some(json!({ "held": [&held, &held] })));
}

#[test]
fn tree_put_carries_one_chunk_with_its_data_decoded_from_base64_and_gives_the_mirrors_receipt() {
  let fake = Fake::mirrored();
  // Bytes that are not text, in base64 on the wire.
  let chunks = [
    chunk_on_the_wire(8, 0, "+/8AAQ=="),
    chunk_on_the_wire(8, 4, "AQID/w=="),
  ];
  let mut receipts = Vec::new();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(Some("agent-1")));
    for chunk in chunks {
      receipts.push(ok(client.call(Method::TreePut, Some(chunk))));
    }
  })
  .assert_clean();
  let decoded: Vec<(u64, Vec<u8>)> = fake
    .chunks()
    .into_iter()
    .map(|put| (put.offset, put.data))
    .collect();
  assert_eq!(
    decoded,
    [
      (0, vec![0xfb, 0xff, 0x00, 0x01]),
      (4, vec![0x01, 0x02, 0x03, 0xff]),
    ]
  );
  assert_eq!(
    receipts,
    [
      json!({ "received": 4, "whole": false }),
      json!({ "received": 8, "whole": true }),
    ]
  );
  let one = Caller::Agent(agent("agent-1"));
  let seen: Vec<(Method, Caller, Option<Value>)> = fake
    .calls()
    .into_iter()
    .skip(1)
    .map(|call| (call.method, call.caller, call.result))
    .collect();
  let want: Vec<(Method, Caller, Option<Value>)> = receipts
    .into_iter()
    .map(|receipt| (Method::TreePut, one.clone(), Some(receipt)))
    .collect();
  assert_eq!(
    seen, want,
    "a chunk had another caller, or its receipt changed"
  );
}

#[test]
fn a_tree_call_that_breaks_a_rule_of_its_shape_gets_invalid_params_and_reaches_no_mirror() {
  let fake = Fake::mirrored();
  let most = u64::try_from(MAX_CHUNK_BYTES).unwrap();
  let too_long = serde_json::to_value(TreePut {
    repo: work().workspace.repo,
    bundle: Sha256::of(b"bundle"),
    size: most * 2,
    offset: 0,
    data: vec![0; MAX_CHUNK_BYTES + 1],
  })
  .unwrap();
  let mut have = params_of(Method::TreeHave).unwrap();
  have["identity"] = json!("agent-1");
  let mut put = params_of(Method::TreePut).unwrap();
  put["identity"] = json!("agent-1");
  let haves = [
    ("no revision", json!({ "repo": "devbin", "revs": [] })),
    ("an identity", have),
  ];
  let puts = [
    ("no byte", chunk_on_the_wire(1, 0, "")),
    ("more than 512 KiB", too_long),
    ("an end past the size", chunk_on_the_wire(4, 2, "YWJj")),
    ("no padding", chunk_on_the_wire(8, 0, "+/8")),
    ("the URL alphabet", chunk_on_the_wire(8, 0, "-_8=")),
    ("a line break", chunk_on_the_wire(8, 0, "+/8=\n+/8=")),
    ("an identity", put),
  ];
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    for (case, params) in haves {
      let error = refused(client.call(Method::TreeHave, Some(params)));
      assert_eq!(error.kind(), ErrorKind::InvalidParams, "tree.have: {case}");
    }
    for (case, params) in puts {
      let error = refused(client.call(Method::TreePut, Some(params)));
      assert_eq!(error.kind(), ErrorKind::InvalidParams, "tree.put: {case}");
    }
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello],
    "a call that breaks a rule reached the mirror"
  );
  assert!(fake.chunks().is_empty(), "a chunk reached the mirror");
}

#[test]
fn each_refusal_that_a_mirror_gives_reaches_the_client_by_its_kind_with_its_data_and_next_step() {
  let fake = Fake::mirrored();
  let bundle = Sha256::of(b"abcd");
  let mut refusals = vec![
    Refusal::NotAllowed {
      widenings: Widenings(vec![Widening::Repo]),
    },
    Refusal::DiskLow {
      free_bytes: 1 << 20,
      need_bytes: 1 << 30,
    },
    Refusal::ChunkOutOfOrder {
      bundle,
      received: 4,
    },
  ];
  refusals.extend(
    one_of_each_why()
      .into_iter()
      .map(|why| Refusal::BundleRefused { bundle, why }),
  );
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(None));
    for want in &refusals {
      fake.refuse(Some(want.clone()));
      let error = refused(client.call(Method::TreePut, params_of(Method::TreePut)));
      assert_eq!(error.kind(), want.kind(), "{want:?}");
      assert_eq!(error.code(), want.kind().code(), "{want:?}");
      assert_eq!(error.message(), want.to_string(), "{want:?}");
      assert_eq!(error.next(), want.next(), "{want:?}");
      let detail = serde_json::to_value(want).unwrap();
      assert_eq!(error.detail(), Some(&detail), "{want:?}");
    }
  })
  .assert_clean();
}

/// The params of an approval: none for approvals.list, and a job and a
/// digest for approvals.grant.
fn approval_params(method: Method) -> Option<Value> {
  (method == Method::ApprovalsGrant).then(|| {
    serde_json::to_value(ApprovalGrant {
      job: job(),
      digest: WorkDigest(Sha256::of(b"work")),
      signature: "a signature".to_owned(),
    })
    .unwrap()
  })
}

/// The approvals, which only the human reaches.
fn approvals() -> Vec<Method> {
  Method::ALL
    .into_iter()
    .filter(|method| method.reach() == Reach::Human)
    .collect()
}

/// The identities of the two callers that are not the approver: none for
/// the local socket, and an agent's.
const NOT_THE_APPROVER: [Option<&str>; 2] = [None, Some("agent-1")];

/// A part of the acceptance test AT-81f8306a.49, for AC-81f8306a.17: an
/// approval from the local socket or from an agent gets not_approver.
#[test]
fn an_approval_from_the_local_socket_or_an_agent_gets_not_approver() {
  let fake = Fake::default();
  serving(&fake, NOT_THE_APPROVER.len(), |connector| {
    for identity in NOT_THE_APPROVER {
      let mut client = connector.connect();
      ok(client.hello(identity));
      for method in approvals() {
        let error = refused(client.call(method, approval_params(method)));
        assert_eq!(
          error.kind(),
          ErrorKind::NotApprover,
          "{} from {identity:?}",
          method.as_str()
        );
      }
    }
  })
  .assert_clean();
}

/// A part of the acceptance test AT-81f8306a.49, for AC-81f8306a.17: the
/// hello of the local socket and of an agent names no approval.
#[test]
fn the_hello_of_the_local_socket_and_of_an_agent_names_no_approval() {
  let fake = Fake::default();
  serving(&fake, NOT_THE_APPROVER.len(), |connector| {
    for identity in NOT_THE_APPROVER {
      let mut client = connector.connect();
      let greeted: HelloOk = serde_json::from_value(ok(client.hello(identity))).unwrap();
      for approval in approvals() {
        assert!(
          !greeted.methods.iter().any(|name| name == approval.as_str()),
          "the hello of {identity:?} names {}",
          approval.as_str()
        );
      }
    }
  })
  .assert_clean();
}

/// The approver's identity in the tests of the approver.
const APPROVER: &str = "hv";

/// A part of the acceptance test AT-81f8306a.50, for AC-81f8306a.17: the
/// policy's approver gets approvals_only for each method but hello and the
/// approvals, and the refusal names the method.
#[test]
fn the_approver_gets_approvals_only_for_each_method_but_hello_and_the_approvals() {
  let fake = Fake::approving(APPROVER);
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(Some(APPROVER)));
    let others = Method::ALL
      .into_iter()
      .filter(|method| *method != Method::Hello && method.reach() != Reach::Human);
    for method in others {
      let error = refused(client.call(method, None));
      assert_eq!(
        error.kind(),
        ErrorKind::ApprovalsOnly,
        "{}",
        method.as_str()
      );
      assert_eq!(
        error.detail().and_then(|detail| detail.get("method")),
        Some(&json!(method.as_str())),
        "{}",
        method.as_str()
      );
    }
  })
  .assert_clean();
}

/// A part of the acceptance test AT-81f8306a.50, for AC-81f8306a.17: the
/// approver's hello names no method but hello and the approvals.
#[test]
fn the_approver_s_hello_names_no_method_but_hello_and_the_approvals() {
  let fake = Fake::approving(APPROVER);
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let greeted: HelloOk = serde_json::from_value(ok(client.hello(Some(APPROVER)))).unwrap();
    for name in &greeted.methods {
      let method = Method::parse(name).unwrap();
      assert!(
        method == Method::Hello || method.reach() == Reach::Human,
        "the approver's hello names {name}"
      );
    }
  })
  .assert_clean();
}

/// The acceptance test AT-81f8306a.52, for AC-81f8306a.17: the approver's
/// hello names hello and each approval.
#[test]
fn the_approver_s_hello_names_hello_and_each_approval() {
  let fake = Fake::approving(APPROVER);
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    let greeted: HelloOk = serde_json::from_value(ok(client.hello(Some(APPROVER)))).unwrap();
    for method in [Method::Hello].into_iter().chain(approvals()) {
      assert!(
        greeted.methods.iter().any(|name| name == method.as_str()),
        "the approver's hello does not name {}: {:?}",
        method.as_str(),
        greeted.methods
      );
    }
  })
  .assert_clean();
}

/// The acceptance test AT-81f8306a.53, for AC-81f8306a.17: the approver's
/// approvals reach the trait, from the approver and with their params, and
/// their results reach the approver.
#[test]
fn the_approver_s_approvals_reach_the_trait_with_their_params() {
  let fake = Fake::approving(APPROVER);
  let mut results = Vec::new();
  serving(&fake, 1, |connector| {
    let mut client = connector.connect();
    ok(client.hello(Some(APPROVER)));
    for method in approvals() {
      results.push(ok(client.call(method, approval_params(method))));
    }
  })
  .assert_clean();
  let want: Vec<Call> = approvals()
    .into_iter()
    .zip(results)
    .map(|(method, result)| Call {
      method,
      caller: Caller::Approver(agent(APPROVER)),
      params: approval_params(method).unwrap_or(Value::Null),
      result: Some(result),
    })
    .collect();
  let calls: Vec<Call> = fake
    .calls()
    .into_iter()
    .filter(|call| call.method != Method::Hello)
    .collect();
  assert_eq!(calls, want);
}
