//! The acceptance test AT-40783178.2, for AC-40783178.2: over the local
//! socket, the client says hello first, and then sends one request line and
//! reads its response, one call at a time. It reports each failure by its
//! kind: the host's refusal, a stream that closes, an answer for another id,
//! a version that cannot talk, a method that the host's hello did not name,
//! and a line over the limit.
//!
//! Some tests run the client against serve, with a fake of the facade. The
//! others run it against a scripted host: a thread that reads the lines that
//! the client sends, and answers with the lines that the test gives.
//!
//! The tests of the ssh endpoint are a part of the acceptance test
//! AT-40783178.1, for AC-40783178.1, with the bridge's tests. Each runs a
//! fake ssh, a script that stands for ssh and its peer: one that records its
//! arguments and only reads, one that ends before an answer to hello, one
//! that fails as ssh does, and one that gives the bridge's refusal. The test
//! of the session that ends before an answer to hello is the acceptance
//! test AT-4cfb96d5.3, for AC-4cfb96d5.3: its words say that no cybrid
//! bridge answered, with ssh's status, and both causes that the client
//! cannot tell apart.
//!
//! The acceptance test AT-f40ef29e.1, for AC-f40ef29e.1: the client's ssh
//! link stays live. The test of ssh's arguments holds its keepalive
//! options. Through a fake ssh whose bridge goes silent after hello, a wait
//! ends with no answer within the wait's bound and the client's margin. A
//! call whose answer comes after the margin, but within its bound and the
//! margin, takes it. After a call that got no answer, the scripted host
//! reads no other line, so the client sends no cancel and the job goes on.
//! The tests give the client a short margin in the place of
//! ANSWER_MARGIN, so that each one ends in seconds.

use std::fs;
use std::time::{Duration, Instant};

use serde_json::json;
use testkit::dir::TestDir;

use super::*;
use crate::fatline::end::{WaitEndError, wait_end};
use crate::fatline::lines::{LineRead, read_line, write_line};
use crate::fatline::serve::served;
use crate::fatline::testing::{
  Fake, Kept, REPLY_WAIT, Turn, client_peer, close_peer, close_unread, fake_ssh, hello_ok,
  host_peer, job, methods_of, requests, resetting, response_line, scripted, serving, work,
};
use crate::model::calls::{Caller, JobRef, Submit, Submitted, Until, Wait};
use crate::model::facts::Facts;
use crate::model::ids::RequestId;
use crate::model::refusal::Refusal;
use crate::model::work::Seconds;
use crate::wire::Budget;
use crate::wire::envelope::Response;
use crate::wire::line::{MAX_LINE_BYTES, decode_line, encode_line};
use crate::wire::version::ProtoVersion;

#[test]
fn the_client_says_hello_first_and_then_makes_one_call_at_a_time_through_serve() {
  let fake = Fake::default();
  serving(&fake, 1, |connector| {
    let mut client = Client::over(connector.stream(), &client_peer()).unwrap();
    let names: Vec<&str> = served(&fake, &Caller::Local)
      .into_iter()
      .map(Method::as_str)
      .collect();
    assert_eq!(client.host().methods, names);
    assert_eq!(client.host().peer, host_peer());
    let submit = Submit {
      request: RequestId::parse("r1").unwrap(),
      work: work(),
    };
    let submitted: Submitted = client.call(Method::Submit, &submit).unwrap();
    assert_eq!(submitted.job, job());
    let facts: Facts = client.call_bare(Method::Facts).unwrap();
    let last = fake.calls().pop().unwrap();
    assert_eq!(last.result, Some(serde_json::to_value(&facts).unwrap()));
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello, Method::Submit, Method::Facts]
  );
}

#[test]
fn a_traced_client_writes_each_line_of_its_session_to_the_trace_as_it_went_on_the_stream() {
  let facts = response_line(Response::ok(Id::Num(2), &json!({ "host": "h" })).unwrap());
  let answers = [hello_ok(), facts];
  let (stream, host) = scripted(answers.iter().cloned().map(Turn::Answer).collect());
  let kept = Kept::default();
  let trace = Some(Trace::to(kept.clone()));
  let mut client = Client::greet(stream, &client_peer(), None, trace).unwrap();
  client.call_bare::<Value>(Method::Facts).unwrap();
  drop(client);
  let read = host.join().unwrap();
  assert_eq!(read.len(), answers.len(), "the host read {read:?}");
  let mut want = Vec::new();
  for (sent, answer) in read.iter().zip(&answers) {
    want.extend_from_slice(SENT);
    want.extend_from_slice(sent);
    want.push(b'\n');
    want.extend_from_slice(READ);
    want.extend_from_slice(answer);
  }
  assert_eq!(
    String::from_utf8(kept.bytes()).unwrap(),
    String::from_utf8(want).unwrap()
  );
}

#[test]
fn a_refusal_reaches_the_client_with_its_kind_and_its_detail() {
  let fake = Fake::default();
  let want = Refusal::JobUnknown { job: job() };
  fake.refuse(Some(want.clone()));
  serving(&fake, 1, |connector| {
    let mut client = Client::over(connector.stream(), &client_peer()).unwrap();
    match client.call::<_, Value>(Method::Cancel, &JobRef { job: job() }) {
      Err(ClientError::Refused(error)) => {
        assert_eq!(error.kind(), want.kind());
        let detail = serde_json::to_value(&want).unwrap();
        assert_eq!(error.detail(), Some(&detail), "{want:?}");
      }
      other => panic!("a refusal was due, and the call gave {other:?}"),
    }
  })
  .assert_clean();
}

#[test]
fn a_method_that_the_hello_does_not_name_is_refused_and_not_sent() {
  let fake = Fake::default();
  let served = served(&fake, &Caller::Local);
  let unserved: Vec<Method> = Method::ALL
    .into_iter()
    .filter(|method| !served.contains(method))
    .collect();
  assert!(
    !unserved.is_empty(),
    "serve answers each method, so this test refuses none"
  );
  serving(&fake, 1, |connector| {
    let mut client = Client::over(connector.stream(), &client_peer()).unwrap();
    for method in unserved {
      assert!(
        matches!(
          client.call_bare::<Value>(method),
          Err(ClientError::NotServed(refused)) if refused == method
        ),
        "{} was not refused",
        method.as_str()
      );
    }
  })
  .assert_clean();
  assert_eq!(
    fake.methods(),
    [Method::Hello],
    "a method not served was sent"
  );
}

#[test]
fn a_host_that_speaks_another_version_is_a_version_error() {
  let newer = ProtoVersion {
    major: CURRENT.major + 1,
    minor: 0,
  };
  let error = ErrorObject::new(
    ErrorKind::ProtoVersion,
    format!("this host speaks {newer}"),
    format!("connect with a client that speaks {newer}"),
  );
  let reply = response_line(Response::error(Some(Id::Num(1)), error));
  let (stream, host) = scripted(vec![Turn::Answer(reply)]);
  assert!(matches!(
    Client::over(stream, &client_peer()),
    Err(ClientError::Version(object)) if object.kind() == ErrorKind::ProtoVersion
  ));
  assert_eq!(methods_of(&host.join().unwrap()), ["hello"]);
}

#[test]
fn a_stream_that_closes_before_the_answer_is_closed() {
  let (stream, host) = scripted(vec![Turn::Answer(hello_ok()), Turn::ReadThenClose]);
  let mut client = Client::over(stream, &client_peer()).unwrap();
  assert!(matches!(
    client.call_bare::<Value>(Method::Facts),
    Err(ClientError::Closed)
  ));
  assert_eq!(methods_of(&host.join().unwrap()), ["hello", "facts"]);
}

#[test]
fn an_answer_for_another_id_is_other_id() {
  let other = Id::Num(u64::MAX);
  let reply = response_line(Response::ok(other.clone(), &json!({})).unwrap());
  let (stream, host) = scripted(vec![Turn::Answer(hello_ok()), Turn::Answer(reply)]);
  let mut client = Client::over(stream, &client_peer()).unwrap();
  let outcome = client.call_bare::<Value>(Method::Facts);
  let read = requests(&host.join().unwrap());
  match outcome {
    Err(ClientError::OtherId { sent, got }) => {
      assert_eq!(got, Some(other));
      assert_eq!(read.last().map(Request::id), Some(&sent));
    }
    other => panic!("another id was due, and the call gave {other:?}"),
  }
}

#[test]
fn a_line_over_the_limit_from_the_host_is_unreadable_and_a_call_over_it_sends_nothing() {
  let mut over = vec![b' '; MAX_LINE_BYTES];
  over.push(b'\n');
  let (stream, host) = scripted(vec![Turn::Answer(hello_ok()), Turn::Answer(over)]);
  let mut client = Client::over(stream, &client_peer()).unwrap();
  let big = json!({ "pad": "x".repeat(MAX_LINE_BYTES) });
  assert!(matches!(
    client.call::<_, Value>(Method::Submit, &big),
    Err(ClientError::Encode(EncodeError::TooLong { .. }))
  ));
  match client.call_bare::<Value>(Method::Facts) {
    Err(ClientError::Unreadable(error)) => assert_eq!(error.kind(), ErrorKind::LineTooLong),
    other => panic!("a line over the limit was due, and the call gave {other:?}"),
  }
  assert_eq!(
    methods_of(&host.join().unwrap()),
    ["hello", "facts"],
    "the call over the limit was sent"
  );
}

#[test]
fn a_connection_that_the_host_refuses_at_once_is_refused_with_its_kind() {
  let busy = ErrorObject::new(
    ErrorKind::Busy,
    "the host has as many connections open as its policy allows",
    "connect again later",
  );
  let (stream, host) = scripted(vec![Turn::Say(response_line(Response::error(None, busy)))]);
  assert!(matches!(
    Client::over(stream, &client_peer()),
    Err(ClientError::Refused(object)) if object.kind() == ErrorKind::Busy
  ));
  host.join().unwrap();
}

#[test]
fn a_host_that_sends_a_request_in_place_of_an_answer_is_not_a_response() {
  let request = encode_line(&Message::Request(Request::bare(Id::Num(1), Method::Facts))).unwrap();
  let (stream, host) = scripted(vec![Turn::Answer(hello_ok()), Turn::Answer(request)]);
  let mut client = Client::over(stream, &client_peer()).unwrap();
  assert!(matches!(
    client.call_bare::<Value>(Method::Facts),
    Err(ClientError::NotResponse)
  ));
  host.join().unwrap();
}

#[test]
fn connect_reports_a_socket_where_no_cybrid_listens() {
  let path = std::env::temp_dir()
    .join(format!("cybri-no-cybrid-{}", std::process::id()))
    .join("cybrid.sock");
  match Client::connect(&Endpoint::Socket(path.clone()), &client_peer()) {
    Err(ClientError::Connect { path: got, .. }) => assert_eq!(got, path),
    Err(other) => panic!("a connect error was due, and the client gave {other}"),
    Ok(_) => panic!("a client reached a cybrid at {}", path.display()),
  }
}

/// The wait for an answer to hello in the test of a peer that never answers.
/// No test that needs a script to start or to write takes this wait: a
/// `/bin/sh` under load can take longer than it to start (I71c0ab5).
const SHORT_WAIT: Duration = Duration::from_millis(500);

/// The failure of a connection through the ssh endpoint, which must fail.
/// Each script in the place of ssh here ends the session itself, so the
/// client waits the long bound [`REPLY_WAIT`] for it, and a slow start of
/// the script changes no answer (I71c0ab5).
fn failure(ssh: &Ssh) -> ClientError {
  failure_within(ssh, REPLY_WAIT)
}

/// As [`failure`], with a wait of its own for the answer to hello.
fn failure_within(ssh: &Ssh, wait: Duration) -> ClientError {
  match Client::connect_within(&Endpoint::Ssh(ssh.clone()), &client_peer(), wait) {
    Err(error) => error,
    Ok(_) => panic!(
      "the client reached a cybrid through {}",
      ssh.program.display()
    ),
  }
}

/// AT-f40ef29e.1 (with AT-40783178.1): ssh's arguments, with its keepalive.
/// It is also the acceptance test AT-81f8306a.131, for AC-81f8306a.33: an ssh
/// that is not the approver's keeps BatchMode=yes and no agent.
#[test]
fn the_ssh_endpoint_gives_ssh_no_config_the_agent_s_key_alone_a_strict_check_a_keepalive_and_false()
{
  let ssh = Ssh::new(
    "agent@host",
    Path::new("/keys/agent"),
    Path::new("/keys/known_hosts"),
  );
  assert_eq!(ssh.program, PathBuf::from("ssh"));
  let args: Vec<String> = ssh
    .args()
    .into_iter()
    .map(|arg| arg.into_string().unwrap())
    .collect();
  let interval = format!("ServerAliveInterval={SERVER_ALIVE_INTERVAL_S}");
  let count = format!("ServerAliveCountMax={SERVER_ALIVE_COUNT_MAX}");
  assert_eq!(
    args,
    [
      "-F",
      "/dev/null",
      "-T",
      "-e",
      "none",
      "-o",
      "BatchMode=yes",
      "-o",
      "IdentitiesOnly=yes",
      "-o",
      "IdentityAgent=none",
      "-i",
      "/keys/agent",
      "-o",
      "StrictHostKeyChecking=yes",
      "-o",
      "GlobalKnownHostsFile=/dev/null",
      "-o",
      "UserKnownHostsFile=/keys/known_hosts",
      "-o",
      interval.as_str(),
      "-o",
      count.as_str(),
      "--",
      "agent@host",
      "false",
    ]
  );
}

/// I71c0ab5: a peer that never answers hello ends the client after the wait,
/// and well within the long bound. It reads nothing of the peer, so a slow
/// start of the script changes no answer.
#[test]
fn a_peer_that_never_answers_ends_the_client_within_its_bound() {
  let dir = TestDir::new("ssh-never-answers");
  let ssh = fake_ssh(dir.path(), "exec cat > /dev/null");
  let start = Instant::now();
  let error = failure_within(&ssh, SHORT_WAIT);
  let took = start.elapsed();
  assert!(matches!(error, ClientError::NoAnswer { .. }), "{error}");
  assert!(
    took >= SHORT_WAIT && took < REPLY_WAIT,
    "the client ended after {took:?}"
  );
}

/// I71c0ab5: the peer gets ssh's arguments, and the hello as the first line
/// of the session. The script reads that one line, keeps it, and ends the
/// session itself, so the test waits for the script and for no clock.
#[test]
fn a_peer_that_reads_gets_ssh_s_arguments_and_the_hello_first() {
  let dir = TestDir::new("ssh-reads");
  let args = dir.path().join("args");
  let input = dir.path().join("input");
  let ssh = fake_ssh(
    dir.path(),
    &format!(
      "printf '%s\\n' \"$@\" > '{}'\nIFS= read -r line\nprintf '%s\\n' \"$line\" > '{}'\nexit 1",
      args.display(),
      input.display()
    ),
  );
  let error = failure(&ssh);
  assert!(
    matches!(error, ClientError::NoBridge { status: 1, .. }),
    "the client gave {error}"
  );
  let given: Vec<String> = fs::read_to_string(&args)
    .unwrap()
    .lines()
    .map(str::to_owned)
    .collect();
  let want: Vec<String> = ssh
    .args()
    .into_iter()
    .map(|arg| arg.into_string().unwrap())
    .collect();
  assert_eq!(given, want);
  let sent = fs::read(&input).unwrap();
  assert_eq!(
    sent.iter().filter(|byte| **byte == b'\n').count(),
    1,
    "the script kept more than one line: {}",
    String::from_utf8_lossy(&sent)
  );
  let Ok(Message::Request(hello)) = decode_line(sent.strip_suffix(b"\n").unwrap()) else {
    panic!("the peer got a line that is not a request");
  };
  assert_eq!(hello.known_method(), Some(Method::Hello));
  let greeting: Hello = hello.params_as().unwrap();
  assert_eq!(
    greeting,
    Hello {
      proto: CURRENT,
      peer: client_peer(),
      identity: None,
    }
  );
}

/// AT-4cfb96d5.3: the words of a session that ends before an answer to
/// hello, with a status of ssh other than 255.
#[test]
fn a_session_that_ends_before_an_answer_to_hello_says_that_no_bridge_answered_with_the_status_of_ssh()
 {
  // 1, as sshd runs false for a key with no forced command, and 127, as a
  // shell gives for a forced command that it cannot find.
  for status in [1, 127] {
    let dir = TestDir::new(&format!("ssh-no-bridge-{status}"));
    let ssh = fake_ssh(dir.path(), &format!("exit {status}"));
    let error = failure(&ssh);
    match &error {
      ClientError::NoBridge {
        destination,
        status: got,
      } => {
        assert_eq!(destination, &ssh.destination);
        assert_eq!(*got, status);
      }
      other => panic!("the client gave {other}"),
    }
    let words = error.to_string();
    let said = [
      "no cybrid bridge answered".to_owned(),
      format!("with status {status} of ssh"),
      "has no forced command on that host".to_owned(),
      "or its command did not start".to_owned(),
    ];
    for part in said {
      assert!(words.contains(&part), "{words:?} does not say {part:?}");
    }
  }
}

#[test]
fn a_failure_of_ssh_itself_says_that_ssh_failed_with_its_status() {
  let dir = TestDir::new("ssh-failed");
  let ssh = fake_ssh(dir.path(), &format!("exit {SSH_FAILED}"));
  match failure(&ssh) {
    ClientError::SshFailed {
      destination,
      status,
    } => {
      assert_eq!(destination, ssh.destination);
      assert_eq!(status, SSH_FAILED);
    }
    other => panic!("the client gave {other}"),
  }
}

#[test]
fn a_refusal_from_the_bridge_reaches_the_client_as_its_refusal() {
  let dir = TestDir::new("ssh-refused");
  let refusal = ErrorObject::new(
    ErrorKind::InvalidRequest,
    "the bridge takes only a session whose remote command is false",
    "connect with the remote command false",
  );
  let line = encode_line(&Message::Response(Response::error(None, refusal.clone()))).unwrap();
  let answer = dir.path().join("answer");
  fs::write(&answer, line).unwrap();
  let ssh = fake_ssh(dir.path(), &format!("cat '{}'\nexit 1", answer.display()));
  match failure(&ssh) {
    ClientError::Refused(object) => assert_eq!(object, refusal),
    other => panic!("the client gave {other}"),
  }
}

#[test]
fn a_path_that_ssh_would_expand_or_split_is_refused_and_no_ssh_starts() {
  let dir = TestDir::new("ssh-paths");
  let started = dir.path().join("started");
  let ssh = fake_ssh(dir.path(), &format!("touch '{}'", started.display()));
  let paths = [
    "agent.key",
    "/keys/an agent",
    "/keys/%h",
    "/keys/$HOME",
    "/keys/a\"b",
  ];
  for path in paths {
    for bad in [
      Ssh {
        key: PathBuf::from(path),
        ..ssh.clone()
      },
      Ssh {
        known_hosts: PathBuf::from(path),
        ..ssh.clone()
      },
    ] {
      assert!(
        matches!(failure(&bad), ClientError::SshPath { .. }),
        "{path:?} was taken"
      );
    }
  }
  assert!(
    !started.exists(),
    "ssh started for a path that it would change"
  );
}

/// The margin of a client in the tests of AT-f40ef29e.1, in the place of
/// ANSWER_MARGIN.
const TEST_MARGIN: Duration = Duration::from_millis(300);

/// The bound of a call in those tests.
const TEST_BOUND: Duration = Duration::from_secs(1);

/// How much later than its bound and margin a call can end in those tests:
/// the time that the client takes to wake and to read.
const SLACK: Duration = Duration::from_secs(3);

/// How long a silent bridge keeps its session open, longer than a call's
/// bound, margin, and slack, so that a client with no bound on its read sees
/// the session end, and not the margin.
const SILENT: Duration = Duration::from_secs(10);

/// A wait for one job, with the tests' bound.
fn test_wait() -> Wait {
  Wait {
    jobs: vec![job()],
    until: Until::All,
    bound: Seconds(TEST_BOUND.as_secs()),
  }
}

/// AT-f40ef29e.1: a bridge that answers hello and then goes silent. The
/// wait ends with no answer within its bound and the margin, and the bridge
/// got the wait.
#[test]
fn a_bridge_that_goes_silent_after_hello_ends_a_wait_within_its_bound_and_the_margin() {
  let dir = TestDir::new("ssh-silent");
  let answer = dir.path().join("answer");
  fs::write(&answer, hello_ok()).unwrap();
  let request = dir.path().join("request");
  let ssh = fake_ssh(
    dir.path(),
    &format!(
      "IFS= read -r hello\ncat '{}'\nIFS= read -r request\nprintf '%s\\n' \"$request\" > '{}'\nexec sleep {}",
      answer.display(),
      request.display(),
      SILENT.as_secs()
    ),
  );
  let mut client = Client::connect_within(&Endpoint::Ssh(ssh), &client_peer(), REPLY_WAIT)
    .unwrap()
    .with_answer_margin(TEST_MARGIN);
  let start = Instant::now();
  let ended = wait_end(&mut client, &test_wait(), Budget::DEFAULT);
  let took = start.elapsed();
  match ended {
    Err(WaitEndError::Client(ClientError::NoAnswerWithin { method, waited_ms })) => {
      assert_eq!(method, Method::Wait);
      assert_eq!(waited_ms, (TEST_BOUND + TEST_MARGIN).as_millis());
    }
    other => panic!("the wait gave {other:?}"),
  }
  assert!(
    took >= TEST_BOUND + TEST_MARGIN && took < TEST_BOUND + TEST_MARGIN + SLACK,
    "the wait ended after {took:?}"
  );
  let sent = fs::read(&request).unwrap();
  let Ok(Message::Request(wait)) = decode_line(&sent) else {
    panic!("the bridge got a line that is not a request");
  };
  assert_eq!(wait.known_method(), Some(Method::Wait));
}

/// AT-f40ef29e.1: an answer that comes after the margin, but within the
/// call's bound and the margin, is the call's answer.
#[test]
fn a_call_whose_answer_comes_after_the_margin_but_within_its_bound_and_the_margin_takes_it() {
  let late = TEST_MARGIN + (TEST_BOUND / 2);
  let answer = json!({ "jobs": [], "bound_passed": true });
  let (stream, host) = scripted(vec![
    Turn::Answer(hello_ok()),
    Turn::AnswerAfter(
      late,
      response_line(Response::ok(Id::Num(2), &answer).unwrap()),
    ),
  ]);
  let mut client = Client::over(stream, &client_peer())
    .unwrap()
    .with_answer_margin(TEST_MARGIN);
  let got: Value = client
    .call_bounded(Method::Wait, &test_wait(), TEST_BOUND)
    .unwrap();
  assert_eq!(got, answer);
  assert_eq!(methods_of(&host.join().unwrap()), ["hello", "wait"]);
}

/// AT-f40ef29e.1: a call that gets no answer ends with no answer within its
/// bound and the margin, and the client sends no other line, eg no cancel,
/// so the job goes on.
#[test]
fn a_call_that_gets_no_answer_sends_nothing_more_so_its_job_goes_on() {
  let listen = TEST_BOUND + TEST_MARGIN + SLACK;
  let (stream, host) = scripted(vec![Turn::Answer(hello_ok()), Turn::ReadThenListen(listen)]);
  let mut client = Client::over(stream, &client_peer())
    .unwrap()
    .with_answer_margin(TEST_MARGIN);
  let error = client
    .call_bounded::<_, Value>(Method::Wait, &test_wait(), TEST_BOUND)
    .unwrap_err();
  assert!(
    matches!(
      error,
      ClientError::NoAnswerWithin {
        method: Method::Wait,
        ..
      }
    ),
    "{error}"
  );
  // The client stays open while the host listens, so that a line that it
  // sent after the error would reach the host.
  let read = host.join().unwrap();
  drop(client);
  assert_eq!(methods_of(&read), ["hello", "wait"]);
}

/// The ssh of the approver's verbs, to a host.
fn approver_ssh() -> Ssh {
  Ssh::new(
    "approver@host",
    Path::new("/keys/approver"),
    Path::new("/keys/known_hosts"),
  )
}

/// The words of ssh's arguments.
fn words(ssh: &Ssh) -> Vec<String> {
  ssh
    .args()
    .into_iter()
    .map(|arg| arg.into_string().unwrap())
    .collect()
}

/// The acceptance test AT-81f8306a.130, for AC-81f8306a.33: the approver's ssh
/// can ask at the terminal for its key's passphrase: in the place of
/// BatchMode=yes it offers the public key alone, so it never asks for a
/// password of the host, and it still takes no agent.
#[test]
fn the_approver_s_ssh_asks_for_a_passphrase_with_the_public_key_alone_and_no_agent() {
  let ssh = approver_ssh();
  let Endpoint::Ssh(asking) = Endpoint::Ssh(ssh.clone()).for_approver() else {
    panic!("an ssh endpoint stays an ssh endpoint");
  };
  let want: Vec<String> = words(&ssh)
    .into_iter()
    .map(|word| {
      if word == "BatchMode=yes" {
        "PreferredAuthentications=publickey".to_owned()
      } else {
        word
      }
    })
    .collect();
  assert_eq!(words(&asking), want);
  assert!(
    words(&asking)
      .iter()
      .any(|word| word == "IdentityAgent=none")
  );
}

/// The acceptance test AT-81f8306a.133, for AC-81f8306a.33: the approver's
/// ssh waits the criterion's 120 s for the answer to hello, and each other
/// endpoint waits HELLO_WAIT.
#[test]
fn the_approver_s_ssh_waits_120_s_for_hello() {
  let ssh = Endpoint::Ssh(approver_ssh());
  assert_eq!(ssh.for_approver().hello_wait(), Duration::from_secs(120));
  assert_eq!(ssh.hello_wait(), HELLO_WAIT);
  let socket = Endpoint::Socket(PathBuf::from("/run/cybrid.sock"));
  assert_eq!(socket.for_approver().hello_wait(), HELLO_WAIT);
}

/// The acceptance test AT-81f8306a.134, for AC-81f8306a.33: the approver's ssh
/// asks at the terminal, never through an askpass program. A script in the
/// place of ssh writes what it sees, and ends: the client reads that end at
/// once, with the script's status.
#[test]
fn the_approver_s_ssh_takes_no_askpass() {
  let dir = TestDir::new("ssh-askpass");
  let seen = dir.path().join("askpass");
  let ssh = fake_ssh(
    dir.path(),
    &format!(
      "printf '%s' \"${{SSH_ASKPASS_REQUIRE:-unset}}\" > '{}'\nexit 1",
      seen.display()
    ),
  );
  let Endpoint::Ssh(asking) = Endpoint::Ssh(ssh).for_approver() else {
    panic!("an ssh endpoint stays an ssh endpoint");
  };
  let error = failure(&asking);
  assert_eq!(fs::read_to_string(&seen).unwrap(), "never", "{error}");
  assert!(
    matches!(error, ClientError::NoBridge { status: 1, .. }),
    "the client gave {error}"
  );
}

/// The acceptance test AT-81f8306a.144, for I8c8ed1c: each ssh that an
/// endpoint starts, an agent's and the approver's, runs with the variable of
/// an ssh agent taken out of its environment.
#[test]
fn each_ssh_of_an_endpoint_runs_with_no_agent_in_its_environment() {
  let dir = TestDir::new("ssh-no-agent");
  let ssh = fake_ssh(dir.path(), "exit 1");
  let Endpoint::Ssh(asking) = Endpoint::Ssh(ssh.clone()).for_approver() else {
    panic!("an ssh endpoint stays an ssh endpoint");
  };
  let removed: Vec<bool> = [&ssh, &asking]
    .iter()
    .map(|each| {
      each
        .command()
        .get_envs()
        .any(|env| env == (std::ffi::OsStr::new(NO_AGENT), None))
    })
    .collect();
  assert_eq!(removed, [true, true]);
}

/// I0732fb2: a host that closes with the client's hello unread gives a reset
/// to the client's read, and the client says that the stream closed.
#[test]
fn a_host_that_closes_with_the_hello_unread_is_closed() {
  let (stream, host) = resetting();
  let closes = thread::spawn(move || close_unread(host));
  let error = Client::over(stream, &client_peer()).err();
  closes.join().unwrap();
  assert!(matches!(error, Some(ClientError::Closed)), "{error:?}");
}

/// I0732fb2: a write that fails because the host closed the stream, with a
/// broken pipe or with a reset, gives what the host said first, eg busy.
#[test]
fn a_write_to_a_closed_stream_gives_what_the_host_said_first() {
  for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::ConnectionReset] {
    let busy = ErrorObject::new(ErrorKind::Busy, "host is busy", "connect again later");
    let said = response_line(Response::error(None, busy.clone()));
    let (stream, host) = scripted(vec![
      Turn::Answer(hello_ok()),
      Turn::Say(said),
      Turn::ReadThenClose,
    ]);
    let mut client = Client::over(stream, &client_peer()).unwrap();
    match client.connection.after_failed_write(kind.into()) {
      ClientError::Refused(object) => assert_eq!(object, busy),
      other => panic!("after {kind:?}, the client gave {other}"),
    }
    drop(client);
    host.join().unwrap();
  }
}

/// The failure of a session whose stream failed with an error of `kind`, and
/// whose ssh exited with `status`. ssh has exited when the session is at its
/// end, so a slow start of the script changes no answer.
fn ended(kind: io::ErrorKind, status: i32) -> ClientError {
  let dir = TestDir::new(&format!("ssh-ended-{kind:?}-{status}"));
  let ssh = fake_ssh(dir.path(), &format!("exit {status}"));
  let mut child = ssh
    .command()
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .spawn()
    .unwrap();
  child.wait().unwrap();
  ssh.ended(&mut child, ClientError::Stream(kind.into()))
}

/// I0732fb2: a write that fails because the peer closed the stream, with a
/// broken pipe or with a reset, gives the status of ssh. Another failure of
/// the stream stays itself.
#[test]
fn a_write_to_a_closed_stream_gives_the_status_of_ssh() {
  for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::ConnectionReset] {
    match ended(kind, 1) {
      ClientError::NoBridge { status, .. } => assert_eq!(status, 1),
      other => panic!("after {kind:?} and status 1, the client gave {other}"),
    }
    match ended(kind, SSH_FAILED) {
      ClientError::SshFailed { status, .. } => assert_eq!(status, SSH_FAILED),
      other => panic!("after {kind:?} and status {SSH_FAILED}, the client gave {other}"),
    }
  }
  match ended(io::ErrorKind::Other, 1) {
    ClientError::Stream(error) => assert_eq!(error.kind(), io::ErrorKind::Other),
    other => panic!("after another failure of the stream, the client gave {other}"),
  }
}

/// If53a1f6: a trace sink that keeps nothing. It closes the host, by
/// [`close_peer`], at the line with `mark` that comes after `passes` such
/// lines, when that line has gone on the stream or come from it. So a test
/// closes the host between two steps of the client, with no race.
struct CloseAt {
  mark: &'static [u8],
  passes: usize,
  host: Option<UnixStream>,
  client: UnixStream,
}

impl CloseAt {
  /// The host's close, once.
  fn close(&mut self) {
    if let Some(host) = self.host.take() {
      close_peer(host, &self.client);
    }
  }
}

impl io::Write for CloseAt {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    if bytes == self.mark {
      if self.passes == 0 {
        // The host closes here.
        self.close();
      }
      self.passes = self.passes.saturating_sub(1);
    }
    Ok(bytes.len())
  }

  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// If53a1f6: the trace of a client on `client` whose host, on `host`,
/// closes as [`CloseAt`] says.
fn closes_at(
  mark: &'static [u8],
  passes: usize,
  host: UnixStream,
  client: &UnixStream,
) -> Option<Trace> {
  let sink = CloseAt {
    mark,
    passes,
    host: Some(host),
    client: client.try_clone().unwrap(),
  };
  Some(Trace::to(sink))
}

/// If53a1f6: greet with a wait, to a host that said busy and closed before
/// the client's hello, gives the host's refusal. macOS refuses to set the
/// wait of a read on a stream whose peer closed, and such a read does not
/// wait.
#[test]
fn greet_with_a_wait_to_a_host_that_said_busy_and_closed_gives_the_refusal() {
  let (stream, host) = UnixStream::pair().unwrap();
  let busy = ErrorObject::new(ErrorKind::Busy, "host is busy", "connect again later");
  let said = response_line(Response::error(None, busy.clone()));
  write_line(&mut &host, &said).unwrap();
  close_peer(host, &stream);
  let greeted = Client::greet(stream, &client_peer(), Some(REPLY_WAIT), None);
  match greeted {
    Err(ClientError::Refused(object)) => assert_eq!(object, busy),
    other => panic!("busy was due, and greet gave {:?}", other.err()),
  }
}

/// If53a1f6: greet puts the stream's wait back after the answer to hello,
/// with no failure when the host closed after its answer. The trace closes
/// the host when the client has read the answer, before the put-back. macOS
/// refuses that put-back, so the red of this test shows on macOS alone.
#[test]
fn greet_puts_the_wait_back_when_the_host_closed_after_its_answer() {
  let (stream, host) = UnixStream::pair().unwrap();
  write_line(&mut &host, &hello_ok()).unwrap();
  let trace = closes_at(READ, 0, host, &stream);
  let greeted = Client::greet(stream, &client_peer(), None, trace);
  assert!(greeted.is_ok(), "greet gave {:?}", greeted.err());
}

/// If53a1f6: a call to a host that answered it and closed gives the answer.
/// The call sets its wait after its write, and the trace closes the host
/// when the call has gone on the stream, so the set meets a closed stream.
/// macOS refuses that set, so the red of this test shows on macOS alone.
#[test]
fn a_call_to_a_host_that_answered_and_closed_gives_the_answer() {
  let (stream, host) = UnixStream::pair().unwrap();
  let facts = json!({ "host": "h" });
  let answer = response_line(Response::ok(Id::Num(2), &facts).unwrap());
  for line in [hello_ok(), answer] {
    write_line(&mut &host, &line).unwrap();
  }
  let trace = closes_at(SENT, 1, host, &stream);
  let mut client = Client::greet(stream, &client_peer(), None, trace).unwrap();
  let got = client.call_bare::<Value>(Method::Facts);
  assert_eq!(got.map_err(|error| error.to_string()), Ok(facts));
}

/// If53a1f6: a call whose write fails because the host closed, when the
/// host said nothing first, is closed: the one read after the write gives
/// the end. Both systems.
#[test]
fn a_call_to_a_host_that_closed_and_said_nothing_is_closed() {
  let (stream, host) = UnixStream::pair().unwrap();
  write_line(&mut &host, &hello_ok()).unwrap();
  let ours = stream.try_clone().unwrap();
  let mut client = Client::over(stream, &client_peer()).unwrap();
  // The host reads the hello, so it closes with nothing unread.
  let hello = read_line(&mut BufReader::new(&host)).unwrap();
  assert!(matches!(hello, LineRead::Line(_)), "{hello:?}");
  close_peer(host, &ours);
  let called = client.call_bare::<Value>(Method::Facts).err();
  assert!(matches!(called, Some(ClientError::Closed)), "{called:?}");
}

/// If53a1f6: the error of a write that failed because the host closed.
fn broken_pipe() -> io::Error {
  io::ErrorKind::BrokenPipe.into()
}

/// If53a1f6: whether the client kept the error of the write that failed.
fn kept_the_write(error: &ClientError) -> bool {
  matches!(error, ClientError::Stream(kept) if kept.kind() == io::ErrorKind::BrokenPipe)
}

/// If53a1f6: after a failed write, a read that fails with an error that is
/// not the end keeps the write's error, eg a read whose wait passed.
#[test]
fn a_failed_write_then_a_failed_read_keeps_the_write_s_error() {
  let error = closed_write(broken_pipe(), Err(io::ErrorKind::WouldBlock.into()));
  assert!(kept_the_write(&error), "{error:?}");
}

/// If53a1f6: after a failed write, a line that is not an answer keeps the
/// write's error: a line that is not JSON, a response whose error names no
/// next step, which the client reads as a line that it refuses, and a
/// request.
#[test]
fn a_failed_write_then_a_line_that_is_not_an_answer_keeps_the_write_s_error() {
  let request = encode_line(&Message::Request(Request::bare(Id::Num(1), Method::Facts))).unwrap();
  let lines: [&[u8]; 3] = [
    b"{\n",
    b"{\"jsonrpc\":\"2.0\",\"id\":2,\"error\":{\"code\":-32004,\"message\":\"busy\"}}\n",
    &request,
  ];
  for line in lines {
    let read = read_message(&mut BufReader::new(line));
    let error = closed_write(broken_pipe(), read);
    let shown = String::from_utf8_lossy(line);
    assert!(kept_the_write(&error), "{shown:?} gave {error:?}");
  }
}

/// If53a1f6: after a failed write, an answer with a result keeps the
/// write's error: the call did not go out whole, so no answer is its
/// answer.
#[test]
fn a_failed_write_then_an_answer_with_a_result_keeps_the_write_s_error() {
  let answer = response_line(Response::ok(Id::Num(2), &json!({})).unwrap());
  let read = read_message(&mut BufReader::new(&answer[..]));
  let error = closed_write(broken_pipe(), read);
  assert!(kept_the_write(&error), "{error:?}");
}
