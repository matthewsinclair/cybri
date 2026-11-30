//! The acceptance test AT-40783178.1, for AC-40783178.1, with the tests of
//! the ssh endpoint in fatline/client/tests.rs and the tests of the binary in
//! cybrid's tests. These tests check the bridge's arguments and its session,
//! and run its relay in process: against serve with the fake of the facade,
//! or against a host that the test plays. A client waits at most
//! [`REPLY_WAIT`] for a line, and a test that runs the bridge waits at most
//! as long for it to end.

use std::os::unix::net::UnixListener;
use std::sync::mpsc;
use std::thread::JoinHandle;

use serde_json::{Value, json};
use testkit::dir::TestDir;

use super::*;
use crate::fatline::lines::{Received, read_message, write_message};
use crate::fatline::testing::{Connector, Fake, Kept, REPLY_WAIT, agent, client_peer, serving};
use crate::model::calls::Caller;
use crate::model::ids::Sha256;
use crate::model::tree::TreePut;
use crate::wire::envelope::{Id, Response, ResultError};
use crate::wire::line::MAX_LINE_BYTES;
use crate::wire::version::CURRENT;

/// The arguments, as the process gives them.
fn words(words: &[&str]) -> Vec<OsString> {
  words.iter().map(OsString::from).collect()
}

/// Each line that the bridge wrote to `output`, read as a message.
fn messages(output: &Kept) -> Vec<Message> {
  output
    .bytes()
    .split_inclusive(|byte| *byte == b'\n')
    .map(|line| decode_line(line.strip_suffix(b"\n").unwrap()).unwrap())
    .collect()
}

/// Runs the bridge with no input on a thread of its own, and gives its
/// result. A bridge that took a refused session would wait on the test's
/// listener, which accepts nothing, so the test waits at most
/// [`REPLY_WAIT`]. After a time-out the thread waits until the listener
/// closes, and then it ends.
fn bounded_run(args: &[OsString], env: &Env, output: &Kept) -> Result<(), BridgeError> {
  let (sender, result) = mpsc::channel();
  let (args, env, output) = (args.to_vec(), env.clone(), output.clone());
  let _bridge = thread::spawn(move || sender.send(run(&args, &env, io::empty(), output)));
  match result.recv_timeout(REPLY_WAIT) {
    Ok(ended) => ended,
    Err(error) => panic!("the bridge did not end within {REPLY_WAIT:?}: {error}"),
  }
}

/// The error of a response, which must be an error.
fn refused(response: Response) -> ErrorObject {
  match response.into_result::<Value>() {
    Err(ResultError::Remote(error)) => error,
    other => panic!("an error was due, and the bridge sent {other:?}"),
  }
}

/// The client's side of one session through the bridge. The relay runs on
/// a thread of its own, with the host on the far side of `socket`.
struct Session {
  stream: UnixStream,
  reader: BufReader<UnixStream>,
  relay: JoinHandle<Result<(), BridgeError>>,
  /// The id of the last request that the session sent.
  id: u64,
}

impl Session {
  /// A session of the identity `name`, relayed to `socket`.
  fn open(name: &str, socket: UnixStream) -> Session {
    let (ours, theirs) = UnixStream::pair().unwrap();
    ours.set_read_timeout(Some(REPLY_WAIT)).unwrap();
    let identity = agent(name);
    let input = theirs.try_clone().unwrap();
    let relay = thread::spawn(move || relay(identity, input, theirs, socket));
    Session {
      reader: BufReader::new(ours.try_clone().unwrap()),
      stream: ours,
      relay,
      id: 0,
    }
  }

  /// A session of `name` through serve, on a connection that the connector
  /// gives.
  fn through(connector: &Connector, name: &str) -> Session {
    Session::open(name, connector.stream())
  }

  /// Sends a line that the test makes, and its newline.
  fn send_line(&mut self, body: &[u8]) {
    write_line(&mut self.stream, &whole(body.to_vec())).unwrap();
  }

  /// The next message from the bridge, which must be a response.
  fn response(&mut self) -> Response {
    match read_message(&mut self.reader).unwrap() {
      Received::Message(Message::Response(response)) => response,
      other => panic!("a response was due, and the bridge sent {other:?}"),
    }
  }

  /// Sends a request, and gives its answer, which must have its id.
  fn call(&mut self, method: Method, params: Option<Value>) -> Response {
    self.id += 1;
    let id = Id::Num(self.id);
    let request = match params {
      Some(params) => Request::new(id.clone(), method, &params).unwrap(),
      None => Request::bare(id.clone(), method),
    };
    write_message(&mut self.stream, &Message::Request(request)).unwrap();
    let response = self.response();
    assert_eq!(response.id(), Some(&id), "{}", method.as_str());
    response
  }

  /// Says hello in this build's version, naming `identity` if it is given.
  fn hello(&mut self, identity: Option<&str>) -> Response {
    let greeting = Hello {
      proto: CURRENT,
      peer: client_peer(),
      identity: identity.map(str::to_owned),
    };
    self.call(Method::Hello, Some(serde_json::to_value(greeting).unwrap()))
  }

  /// Ends the client's side, and gives the relay's result when the host's
  /// side has ended too.
  fn close(self) -> Result<(), BridgeError> {
    self.stream.shutdown(Shutdown::Write).unwrap();
    self.relay.join().unwrap()
  }
}

#[test]
fn the_bridge_takes_one_identity_and_nothing_else() {
  assert_eq!(
    identity_of(&words(&[IDENTITY, "agent-1"])),
    Ok(agent("agent-1"))
  );
  let refused: Vec<(&[&str], ArgsError)> = vec![
    (&[], ArgsError::NoIdentity),
    (&[IDENTITY], ArgsError::NoName),
    (&[IDENTITY, ""], ArgsError::NoName),
    (
      &[IDENTITY, "agent-1", IDENTITY, "agent-2"],
      ArgsError::Twice,
    ),
    (
      &[IDENTITY, "agent-1", "--shell"],
      ArgsError::Unknown("--shell".to_owned()),
    ),
    (&["agent-1"], ArgsError::Unknown("agent-1".to_owned())),
    (&[IDENTITY, LOCAL], ArgsError::Local),
  ];
  for (args, want) in refused {
    assert_eq!(identity_of(&words(args)), Err(want), "{args:?}");
  }
  for name in ["../agent", "agent 1", "-agent", "agent;id", "agent$(id)"] {
    assert!(
      matches!(
        identity_of(&words(&[IDENTITY, name])),
        Err(ArgsError::Name(_))
      ),
      "{name:?} was taken"
    );
  }
}

#[test]
fn the_bridge_takes_a_session_whose_remote_command_is_false_and_no_other() {
  assert_eq!(check_session(Some(OsStr::new(REMOTE_COMMAND))), Ok(()));
  let refused = [
    (None, SessionError::NotSet),
    (Some(""), SessionError::Empty),
    (Some("true"), SessionError::Other),
    (Some("false "), SessionError::Other),
    (Some("false; sh"), SessionError::Other),
    (Some("sh"), SessionError::Other),
  ];
  for (command, want) in refused {
    assert_eq!(
      check_session(command.map(OsStr::new)),
      Err(want),
      "{command:?}"
    );
  }
}

#[test]
fn a_refusal_says_why_on_one_line_with_no_id_and_the_bridge_connects_to_no_socket() {
  let dir = TestDir::new("bridge-refusal");
  let env = Env {
    original_command: Some(OsString::from(REMOTE_COMMAND)),
    xdg_state_home: Some(dir.path().as_os_str().to_owned()),
    home: None,
  };
  let path = socket_path(env.xdg_state_home.as_deref(), None).unwrap();
  std::fs::create_dir_all(path.parent().unwrap()).unwrap();
  let listener = UnixListener::bind(&path).unwrap();
  listener.set_nonblocking(true).unwrap();
  let cases = [
    (words(&[]), env.clone(), ErrorKind::Internal),
    (words(&[IDENTITY, LOCAL]), env.clone(), ErrorKind::Internal),
    (
      words(&[IDENTITY, "agent-1"]),
      Env {
        original_command: None,
        ..env.clone()
      },
      ErrorKind::InvalidRequest,
    ),
    (
      words(&[IDENTITY, "agent-1"]),
      Env {
        original_command: Some(OsString::from("sh")),
        ..env.clone()
      },
      ErrorKind::InvalidRequest,
    ),
  ];
  for (args, env, kind) in cases {
    let output = Kept::default();
    let ended = bounded_run(&args, &env, &output);
    let Err(BridgeError::Refused(object)) = ended else {
      panic!("{args:?} was not refused: {ended:?}");
    };
    let messages = messages(&output);
    assert_eq!(messages.len(), 1, "{args:?}: {messages:?}");
    let Message::Response(response) = messages[0].clone() else {
      panic!("{args:?}: the line is not a response");
    };
    assert_eq!(response.id(), None, "{args:?}");
    let error = refused(response);
    assert_eq!(error, object, "{args:?}");
    assert_eq!(error.kind(), kind, "{args:?}");
    assert!(!error.message().is_empty() && !error.next().is_empty());
    assert!(
      matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock),
      "{args:?}: the bridge connected to the socket"
    );
  }
}

#[test]
fn each_call_through_the_bridge_carries_its_identity_and_gets_the_host_s_answer() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut session = Session::through(connector, "agent-1");
    let hello = session.hello(None);
    assert!(hello.into_result::<Value>().is_ok());
    let facts = session.call(Method::Facts, None);
    let answer = facts.into_result::<Value>().unwrap();
    assert_eq!(Some(answer), fake.calls().pop().unwrap().result);
    session.close().unwrap();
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
    [(Method::Hello, one.clone()), (Method::Facts, one)]
  );
}

#[test]
fn a_hello_that_the_host_refuses_reaches_the_client_and_each_hello_names_the_identity() {
  let fake = Fake::refusing("agent-1");
  // A client can say hello again after the host refused one.
  let tries = 2;
  serving(&fake, 1, |connector| {
    let mut session = Session::through(connector, "agent-1");
    for _ in 0..tries {
      let error = refused(session.hello(None));
      assert_eq!(error.kind(), ErrorKind::IdentityUnknown);
    }
    session.close().unwrap();
  })
  .assert_clean();
  let one = Caller::Agent(agent("agent-1"));
  let callers: Vec<(Method, Caller)> = fake
    .calls()
    .into_iter()
    .map(|call| (call.method, call.caller))
    .collect();
  assert_eq!(callers, vec![(Method::Hello, one); tries]);
}

#[test]
fn a_hello_that_names_an_identity_gets_invalid_params_and_reaches_no_cybrid() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut session = Session::through(connector, "agent-1");
    let error = refused(session.hello(Some("agent-2")));
    assert_eq!(error.kind(), ErrorKind::InvalidParams);
    assert!(session.hello(None).into_result::<Value>().is_ok());
    session.close().unwrap();
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello],
    "a hello that names an identity reached the host"
  );
}

#[test]
fn a_line_from_the_client_that_the_bridge_cannot_pass_gets_its_error_with_no_id() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut session = Session::through(connector, "agent-1");
    let lines = vec![
      (vec![b' '; MAX_LINE_BYTES], ErrorKind::LineTooLong),
      (b"{".to_vec(), ErrorKind::ParseError),
      (b"[1]".to_vec(), ErrorKind::InvalidRequest),
    ];
    for (line, kind) in lines {
      session.send_line(&line);
      let answer = session.response();
      assert_eq!(answer.id(), None);
      assert_eq!(refused(answer).kind(), kind);
    }
    assert!(session.hello(None).into_result::<Value>().is_ok());
    session.close().unwrap();
  })
  .assert_clean();
  assert_eq!(fake.methods(), [Method::Hello]);
}

#[test]
fn a_line_from_the_host_that_the_bridge_cannot_pass_gets_an_internal_error_with_no_id() {
  let (host, socket) = UnixStream::pair().unwrap();
  host.set_read_timeout(Some(REPLY_WAIT)).unwrap();
  let mut session = Session::open("agent-1", socket);
  let mut to_client = &host;
  let bad = [whole(vec![b' '; MAX_LINE_BYTES]), b"{\n".to_vec()];
  for line in &bad {
    write_line(&mut to_client, line).unwrap();
  }
  for _ in &bad {
    let answer = session.response();
    assert_eq!(answer.id(), None);
    assert_eq!(refused(answer).kind(), ErrorKind::Internal);
  }
  // A whole line from the host goes on as it is.
  let ok = Response::ok(Id::Num(7), &json!({ "ok": true })).unwrap();
  write_message(&mut to_client, &Message::Response(ok.clone())).unwrap();
  assert_eq!(session.response(), ok);
  // The client's side ends first, so the bridge ends its writes to the
  // host, and then the host's side ends.
  session.stream.shutdown(Shutdown::Write).unwrap();
  let mut rest = Vec::new();
  (&host).read_to_end(&mut rest).unwrap();
  assert!(rest.is_empty(), "the bridge sent the host {rest:?}");
  drop(host);
  session.relay.join().unwrap().unwrap();
}

#[test]
fn lines_that_come_together_go_on_whole_and_in_their_order() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut session = Session::through(connector, "agent-1");
    assert!(session.hello(None).into_result::<Value>().is_ok());
    let ids = [Id::Str("first".to_owned()), Id::Str("second".to_owned())];
    let mut both = Vec::new();
    for id in &ids {
      let request = Message::Request(Request::bare(id.clone(), Method::Facts));
      both.extend(encode_line(&request).unwrap());
    }
    write_line(&mut session.stream, &both).unwrap();
    for id in &ids {
      let answer = session.response();
      assert_eq!(answer.id(), Some(id));
      assert!(answer.into_result::<Value>().is_ok());
    }
    session.close().unwrap();
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello, Method::Facts, Method::Facts]
  );
}

#[test]
fn a_tree_put_through_the_bridge_reaches_the_host_s_mirror_with_its_data_whole() {
  let fake = Fake::mirrored();
  let data = (0..=u8::MAX).collect::<Vec<u8>>();
  let put = TreePut {
    repo: crate::fatline::testing::work().workspace.repo,
    bundle: Sha256::of(&data),
    size: u64::try_from(data.len()).unwrap(),
    offset: 0,
    data: data.clone(),
  };
  serving(&fake, 1, |connector| {
    let mut session = Session::through(connector, "agent-1");
    assert!(session.hello(None).into_result::<Value>().is_ok());
    let params = serde_json::to_value(&put).unwrap();
    let receipt = session.call(Method::TreePut, Some(params));
    assert_eq!(
      receipt.into_result::<Value>().unwrap(),
      json!({ "received": put.size, "whole": true })
    );
    session.close().unwrap();
  })
  .assert_clean();
  let reached: Vec<Vec<u8>> = fake.chunks().into_iter().map(|put| put.data).collect();
  assert_eq!(reached, [data]);
}

#[test]
fn the_bridge_starts_no_process() {
  let source = include_str!("../bridge.rs");
  let code: Vec<&str> = source
    .lines()
    .map(|line| line.split("//").next().unwrap_or(""))
    .collect();
  let code = code.join("\n");
  for name in [
    "std::process",
    "process::",
    "Command",
    "fork",
    "exec",
    "spawn_",
  ] {
    assert!(!code.contains(name), "the bridge's code names {name}");
  }
}

/// The acceptance test AT-81f8306a.150, for I694c572: an internal error of
/// the bridge gives the next step of the host's own internal error, from
/// model::refusal, so an agent reads one step for both.
#[test]
fn an_internal_error_of_the_bridge_gives_the_host_s_next_step() {
  let gone = no_cybrid(&io::Error::from(io::ErrorKind::NotFound));
  assert_eq!(
    (gone.kind(), gone.next()),
    (ErrorKind::Internal, INTERNAL_NEXT)
  );
}
