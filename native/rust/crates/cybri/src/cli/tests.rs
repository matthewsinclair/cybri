//! The acceptance test AT-5dcf37a7.2, for AC-5dcf37a7.2: each verb of the
//! command line makes its one call through fatline's client: facts, submit,
//! wait, status, result, logs, and cancel. The tests run each verb against
//! serve with the fake of the facade, and check the method, the params, the
//! output, and the exit code. The result goes to stdout as one JSON line in
//! the protocol's shape, and a refusal's error object goes to stderr as one
//! JSON line. Each way that a run ends has an exit code of its own.
//!
//! Two tests here are of the trace flag, which no criterion names: its file
//! comes before the verb, and a file that cannot be opened is a usage
//! error. The test of what a trace holds is in cybrid's tests.

use std::os::unix::net::UnixStream;

use cybrisvcs::fatline::testing::{Connector, Fake, REPLY_WAIT, job, serving, work};
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::wire::Budget;
use cybrisvcs::wire::error::ErrorObject;
use serde_json::json;

use super::*;

/// The arguments, as the process gives them.
fn args(words: &[&str]) -> Vec<OsString> {
  words.iter().map(OsString::from).collect()
}

/// An endpoint whose path no test connects to.
fn nowhere() -> Endpoint {
  Endpoint::Socket(PathBuf::from("/nowhere/cybrid.sock"))
}

/// A connection that serve takes, with the client's wait bounded.
fn connected(connector: &Connector) -> UnixStream {
  let stream = connector.stream();
  stream.set_read_timeout(Some(REPLY_WAIT)).unwrap();
  stream
}

/// Runs cybri with these arguments against serve with `fake`, with `input`
/// as its stdin, and gives the report.
fn against(fake: &Fake, words: &[&str], input: &[u8]) -> Report {
  let command = parse(&args(words)).unwrap();
  let mut report = None;
  serving(fake, 1, |connector| {
    let connect = |_: &Endpoint| Client::over(connected(connector), &peer());
    report = Some(run(&command, &nowhere(), connect, &mut &input[..]));
  })
  .assert_clean();
  report.unwrap()
}

/// The one line of a stream, read as JSON.
fn json_line(line: Option<&str>) -> Value {
  let line = line.unwrap();
  assert_eq!(
    line.find('\n'),
    Some(line.len() - 1),
    "{line:?} is not one line"
  );
  serde_json::from_str(line).unwrap()
}

/// One verb's call, as a test expects it: the method that the verb calls
/// after `hello`, the params that it sends, and how the run ends.
struct Expected {
  method: Method,
  params: Value,
  exit: Exit,
}

/// Runs cybri with these arguments against serve with the fake, with
/// `input` as its stdin, and checks its one call: the method and its
/// params, the result as one JSON line on stdout, nothing on stderr, and
/// the exit.
fn makes_its_one_call(words: &[&str], input: &[u8], expected: Expected) {
  let fake = Fake::default();
  let report = against(&fake, words, input);
  assert_eq!(fake.methods(), [Method::Hello, expected.method]);
  let call = fake.calls().pop().unwrap();
  assert_eq!(call.params, expected.params);
  assert_eq!(Some(json_line(report.out.as_deref())), call.result);
  assert_eq!(report.err, None);
  assert_eq!(report.exit, expected.exit);
}

#[test]
fn facts_makes_its_one_call_with_no_params() {
  let expected = Expected {
    method: Method::Facts,
    params: Value::Null,
    exit: Exit::Answered,
  };
  makes_its_one_call(&["facts"], b"", expected);
}

#[test]
fn submit_makes_its_one_call_with_its_request_and_the_work_that_it_reads() {
  let input = serde_json::to_vec(&work()).unwrap();
  let expected = Expected {
    method: Method::Submit,
    params: json!({ "request": "r1", "work": work() }),
    exit: Exit::Answered,
  };
  let words = ["submit", "--request", "r1", "--work", "-"];
  makes_its_one_call(&words, &input, expected);
}

#[test]
fn wait_makes_its_one_call_with_its_jobs_its_bound_and_until_all_by_default() {
  let expected = Expected {
    method: Method::Wait,
    params: json!({ "jobs": ["j1"], "until": "all", "bound_s": 60 }),
    exit: Exit::Answered,
  };
  makes_its_one_call(&["wait", "j1", "--bound", "60"], b"", expected);
}

#[test]
fn status_makes_its_one_call_with_its_job_and_its_budget() {
  let expected = Expected {
    method: Method::Status,
    params: json!({ "job": "j1", "budget": 4096 }),
    exit: Exit::Answered,
  };
  makes_its_one_call(&["status", "j1", "--budget", "4096"], b"", expected);
}

#[test]
fn result_makes_its_one_call_with_the_default_budget_and_is_not_yet_before_the_job_ends() {
  let expected = Expected {
    method: Method::Result,
    params: json!({ "job": "j1", "budget": Budget::DEFAULT.bytes() }),
    exit: Exit::NotYet,
  };
  makes_its_one_call(&["result", "j1"], b"", expected);
}

#[test]
fn logs_makes_its_one_call_with_its_job_its_task_its_stream_and_its_lens() {
  let expected = Expected {
    method: Method::Logs,
    params: json!({
      "job": "j1",
      "task": "1.2",
      "stream": "stderr",
      "lens": "tap",
      "budget": Budget::DEFAULT.bytes(),
    }),
    exit: Exit::Answered,
  };
  let words = [
    "logs", "j1", "--task", "1.2", "--stream", "stderr", "--lens", "tap",
  ];
  makes_its_one_call(&words, b"", expected);
}

#[test]
fn cancel_makes_its_one_call_with_its_job() {
  let expected = Expected {
    method: Method::Cancel,
    params: json!({ "job": "j1" }),
    exit: Exit::Answered,
  };
  makes_its_one_call(&["cancel", "j1"], b"", expected);
}

#[test]
fn result_exits_by_the_verdict_and_wait_by_its_bound() {
  let verdicts = [
    (Some(Verdict::Pass), Exit::Answered),
    (Some(Verdict::Fail), Exit::Fail),
    (Some(Verdict::Incomplete), Exit::Incomplete),
    (Some(Verdict::Error), Exit::Error),
    (None, Exit::NotYet),
  ];
  for (verdict, exit) in verdicts {
    let fake = Fake::default();
    fake.give_verdict(verdict);
    let report = against(&fake, &["result", "j1"], b"");
    assert_eq!(report.exit, exit, "{verdict:?}");
    assert_eq!(
      json_line(report.out.as_deref())["verdict"],
      serde_json::to_value(verdict).unwrap()
    );
  }
  for (passes, exit) in [(false, Exit::Answered), (true, Exit::NotYet)] {
    let fake = Fake::default();
    fake.pass_bound(passes);
    let report = against(&fake, &["wait", "j1", "--bound", "1"], b"");
    assert_eq!(report.exit, exit, "the bound passes: {passes}");
    assert_eq!(json_line(report.out.as_deref())["bound_passed"], passes);
  }
}

#[test]
fn a_refusal_goes_to_stderr_as_its_error_object_and_exits_refused() {
  let fake = Fake::default();
  let refusal = Refusal::JobUnknown { job: job() };
  fake.refuse(Some(refusal.clone()));
  let report = against(&fake, &["cancel", "j1"], b"");
  assert_eq!(report.exit, Exit::Refused);
  assert_eq!(report.out, None);
  let object: ErrorObject = serde_json::from_value(json_line(report.err.as_deref())).unwrap();
  assert_eq!(object.kind(), refusal.kind());
  assert_eq!(
    object.detail(),
    Some(&serde_json::to_value(&refusal).unwrap())
  );
}

#[test]
fn arguments_that_ask_for_no_call_are_a_usage_error() {
  let refused: &[&[&str]] = &[
    &[],
    &["--socket"],
    &["--socket", "a", "--socket", "b", "facts"],
    &["--trace"],
    &["--trace", "a", "--trace", "b", "facts"],
    &["--socket", "a", "--trace"],
    &["facts", "--trace", "t.log"],
    &["serve"],
    &["hello"],
    &["tree.have"],
    &["facts", "j1"],
    &["facts", "--budget", "4096"],
    &["submit", "--work", "-"],
    &["submit", "--request", "r1"],
    &["submit", "--request", "not a request id", "--work", "-"],
    &["wait", "--bound", "5"],
    &["wait", "j1"],
    &["wait", "j1", "--bound", "soon"],
    &["wait", "j1", "--bound", "5", "--until", "some"],
    &["status"],
    &["status", "j1", "j2"],
    &["status", "j1", "--budget"],
    &["status", "j1", "--budget", "many"],
    &["status", "j1", "--budget", "1"],
    &["status", "j1", "--budget", "4096", "--budget", "8192"],
    &["result", "j1", "--task", "1"],
    &["logs", "j1"],
    &["logs", "j1", "--task", "one"],
    &["logs", "j1", "--task", "1", "--stream", "stdin"],
    &["logs", "j1", "--task", "1", "--lens", "eyes"],
    &["cancel"],
    &["cancel", "j1", "--now", "yes"],
  ];
  for words in refused {
    assert!(parse(&args(words)).is_err(), "{words:?} was taken");
  }
  let error = parse(&args(&["status"])).unwrap_err();
  let report = Report::usage(&error);
  assert_eq!(report.exit, Exit::Usage);
  assert_eq!(report.out, None);
  let err = report.err.unwrap();
  assert!(
    err.starts_with(&format!("cybri: {error}\n")) && err.contains(USAGE),
    "{err}"
  );
}

#[test]
fn a_work_that_cannot_be_read_is_a_usage_error_and_reaches_no_cybrid() {
  let unread = std::env::temp_dir()
    .join(format!("cybri-no-work-{}", std::process::id()))
    .join("work.json");
  let unread = unread.to_str().unwrap();
  for (from, input) in [("-", &b"not a work"[..]), (unread, &b""[..])] {
    let command = parse(&args(&["submit", "--request", "r1", "--work", from])).unwrap();
    let mut reached = false;
    let connect = |_: &Endpoint| {
      reached = true;
      Err(ClientError::Closed)
    };
    let report = run(&command, &nowhere(), connect, &mut &input[..]);
    assert_eq!(report.exit, Exit::Usage, "{from}");
    assert!(
      !reached,
      "the run reached a cybrid with no work from {from}"
    );
  }
}

#[test]
fn no_cybrid_at_the_socket_is_its_own_exit() {
  let path = std::env::temp_dir()
    .join(format!("cybri-no-cybrid-{}", std::process::id()))
    .join("cybrid.sock");
  let command = parse(&args(&["--socket", path.to_str().unwrap(), "facts"])).unwrap();
  let endpoint = endpoint(&command, None, None).unwrap();
  assert_eq!(endpoint, Endpoint::Socket(path.clone()));
  let connect = |endpoint: &Endpoint| Client::connect(endpoint, &peer());
  let report = run(&command, &endpoint, connect, &mut &b""[..]);
  assert_eq!(report.exit, Exit::NoCybrid);
  assert_eq!(report.out, None);
  let err = report.err.unwrap();
  assert!(err.contains(&path.display().to_string()), "{err}");
}

#[test]
fn a_connection_that_fails_is_its_own_exit() {
  let command = parse(&args(&["facts"])).unwrap();
  let connect = |_: &Endpoint| {
    let (ours, theirs) = UnixStream::pair().unwrap();
    drop(theirs);
    Client::over(ours, &peer())
  };
  let report = run(&command, &nowhere(), connect, &mut &b""[..]);
  assert_eq!(report.exit, Exit::Failed);
  assert_eq!(report.out, None);
  assert!(report.err.unwrap().starts_with("cybri: "));
}

#[test]
fn with_no_socket_named_the_endpoint_is_the_path_that_cybrid_listens_on() {
  let command = parse(&args(&["facts"])).unwrap();
  let state = OsStr::new("/state");
  assert_eq!(
    endpoint(&command, Some(state), None),
    Ok(Endpoint::Socket(socket_path(Some(state), None).unwrap()))
  );
  assert_eq!(
    endpoint(&command, None, None),
    Err(UsageError::Socket(SocketPathError::NoHome))
  );
}

#[test]
fn each_exit_has_the_code_that_the_contract_gives_it() {
  let contract = [
    (Exit::Answered, 0),
    (Exit::Refused, 1),
    (Exit::Usage, 2),
    (Exit::NoCybrid, 3),
    (Exit::Failed, 4),
    (Exit::NotYet, 5),
    (Exit::Fail, 6),
    (Exit::Incomplete, 7),
    (Exit::Error, 8),
  ];
  for (exit, code) in contract {
    assert_eq!(exit.code(), code, "{exit:?}");
  }
}

#[test]
fn the_trace_flag_names_its_file_before_the_verb_in_either_order_with_the_socket() {
  let file = PathBuf::from("t.log");
  let file_word = file.to_str().unwrap();
  let orders: &[&[&str]] = &[
    &["--trace", file_word, "facts"],
    &["--socket", "s.sock", "--trace", file_word, "facts"],
    &["--trace", file_word, "--socket", "s.sock", "facts"],
  ];
  for words in orders {
    let command = parse(&args(words)).unwrap();
    assert_eq!(command.trace.as_ref(), Some(&file), "{words:?}");
    assert_eq!(command.verb, Verb::Facts, "{words:?}");
  }
  assert_eq!(parse(&args(&["facts"])).unwrap().trace, None);
}

#[test]
fn a_trace_file_that_cannot_be_opened_is_a_usage_error() {
  let path = std::env::temp_dir()
    .join(format!("cybri-no-trace-{}", std::process::id()))
    .join("trace.log");
  let command = parse(&args(&["--trace", path.to_str().unwrap(), "facts"])).unwrap();
  let Err(error) = trace(&command) else {
    panic!("{} was opened", path.display());
  };
  assert!(
    matches!(&error, UsageError::TraceFile { path: got, .. } if *got == path),
    "{error}"
  );
  assert_eq!(Report::usage(&error).exit, Exit::Usage);
}
