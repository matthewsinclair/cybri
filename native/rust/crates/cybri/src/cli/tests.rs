//! The acceptance test AT-5dcf37a7.2, for AC-5dcf37a7.2: each verb of the
//! command line makes its one call through fatline's client: facts, submit,
//! status, result, logs, and cancel. wait makes its call, and then reads the
//! end of each job that has ended through fatline's end, as the
//! acceptance test AT-9a3c7dc3.5, for AC-9a3c7dc3.1. logs makes its call for
//! the window that its words name, through fatline's window, and gives the
//! host's answer as it came (the host bank's package 8). The tests
//! run each verb against serve with the fake of the facade, and check the method, the
//! params, the output, and the exit code. The result goes to stdout as one
//! JSON line in the protocol's shape, and a refusal's error object goes to
//! stderr as one JSON line. Each way that a run ends has an exit code of its
//! own.
//!
//! Two tests here are of the trace flag, which no criterion names: its file
//! comes before the verb, and a file that cannot be opened is a usage
//! error. The test of what a trace holds is in cybrid's tests.
//!
//! The test of an approval that the hello does not name is the acceptance
//! test AT-81f8306a.51, for AC-81f8306a.17.
//!
//! The last four tests are parts of the acceptance tests AT-4cfb96d5.1 and
//! AT-4cfb96d5.2, for AC-4cfb96d5.1 and AC-4cfb96d5.2: the flags of an ssh
//! endpoint and their usage errors, and the words and the exits of `send`.
//! The tests of a verb through ssh and of a send to a host are in cybrid's
//! tests.

use std::os::unix::net::UnixStream;

use cybrisvcs::fatline::end::{Read, default_budget, end};
use cybrisvcs::fatline::testing::{Fake, job, make_key, parked_job, serving, verifies, work};
use cybrisvcs::fatline::window::DEFAULT_WINDOW_BYTES;
use cybrisvcs::model::calls::Waited;
use cybrisvcs::model::ids::Sha256;
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::wire::Budget;
use cybrisvcs::wire::error::ErrorObject;
use cybrisvcs::wire::socket::socket_path;
use serde_json::json;
use testkit::dir::TestDir;

use super::*;

/// The arguments, as the process gives them.
fn args(words: &[&str]) -> Vec<OsString> {
  words.iter().map(OsString::from).collect()
}

/// An endpoint whose path no test connects to.
fn nowhere() -> Endpoint {
  Endpoint::Socket(PathBuf::from("/nowhere/cybrid.sock"))
}

/// Runs cybri with these words against serve with `fake`, as with `--ssh`
/// and the `--key` at `key`.
fn against_with_key(fake: &Fake, words: &[&str], key: &Path) -> Report {
  let command = parse(&args(words)).unwrap();
  let endpoint = Endpoint::Ssh(Ssh {
    program: PathBuf::from("ssh"),
    destination: "approver@host".to_owned(),
    key: key.to_owned(),
    known_hosts: key.with_extension("known_hosts"),
    asks_passphrase: false,
  });
  let mut report = None;
  serving(fake, 1, |connector| {
    let connect = |_: &Endpoint| Client::over(connector.stream(), &peer());
    report = Some(run(&command, &endpoint, connect, &mut &b""[..]));
  })
  .assert_clean();
  report.unwrap()
}

/// Runs cybri with these arguments against serve with `fake`, with `input`
/// as its stdin, and gives the report.
fn against(fake: &Fake, words: &[&str], input: &[u8]) -> Report {
  let command = parse(&args(words)).unwrap();
  let mut report = None;
  serving(fake, 1, |connector| {
    let connect = |_: &Endpoint| Client::over(connector.stream(), &peer());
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

/// A part of the acceptance test AT-81f8306a.46, for AC-81f8306a.13: the
/// command line's config makes its one call, with no params, and prints the
/// host's answer.
#[test]
fn config_makes_its_one_call_with_no_params() {
  let expected = Expected {
    method: Method::Config,
    params: Value::Null,
    exit: Exit::Answered,
  };
  makes_its_one_call(&["config"], b"", expected);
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

/// The result of the fake's call at `at`, as the type `T`.
fn result_at<T: DeserializeOwned>(fake: &Fake, at: usize) -> T {
  serde_json::from_value(fake.calls()[at].result.clone().unwrap()).unwrap()
}

/// A part of the acceptance test AT-9a3c7dc3.5: the command line's wait
/// sends its jobs, its bound, and until all by default, and its result is
/// the end of the job that has ended, through fatline's end, from a wait, a
/// status, and a result on one connection, within the default budget of
/// one job.
#[test]
fn wait_gives_the_end_of_a_job_that_has_ended_through_fatline_s_end() {
  let fake = Fake::default();
  fake.give_verdict(Some(Verdict::Pass));
  let report = against(&fake, &["wait", "j1", "--bound", "60"], b"");
  assert_eq!(
    fake.methods(),
    [Method::Hello, Method::Wait, Method::Status, Method::Result]
  );
  assert_eq!(
    fake.calls()[1].params,
    json!({ "jobs": ["j1"], "until": "all", "bound_s": 60 })
  );
  let waited: Waited = result_at(&fake, 1);
  let read = Read {
    status: result_at(&fake, 2),
    result: result_at(&fake, 3),
  };
  let want = end(waited, &[read], &[], default_budget(1)).unwrap();
  assert_eq!(
    json_line(report.out.as_deref()),
    serde_json::to_value(&want).unwrap()
  );
  assert_eq!(report.err, None);
  assert_eq!(report.exit, Exit::Answered);
}

/// A part of the acceptance test AT-9a3c7dc3.5: the command line's wait
/// takes a budget for its end, which is not a param of the method, and a
/// wait whose bound passed makes its one call and is not yet.
#[test]
fn wait_takes_a_budget_for_its_end_and_is_not_yet_when_its_bound_passes() {
  let fake = Fake::default();
  fake.pass_bound(true);
  let bytes = (Budget::DEFAULT.bytes() * 2).to_string();
  let words = [
    "wait",
    "j1",
    "j2",
    "--bound",
    "5",
    "--until",
    "any",
    "--budget",
    bytes.as_str(),
  ];
  let command = parse(&args(&words)).unwrap();
  let Verb::Wait { budget, .. } = &command.verb else {
    panic!("wait parsed as {:?}", command.verb);
  };
  assert_eq!(
    budget.map(|budget| budget.bytes().to_string()),
    Some(bytes.clone())
  );
  let report = against(&fake, &words, b"");
  assert_eq!(fake.methods(), [Method::Hello, Method::Wait]);
  assert_eq!(
    fake.calls()[1].params,
    json!({ "jobs": ["j1", "j2"], "until": "any", "bound_s": 5 })
  );
  assert_eq!(report.exit, Exit::NotYet);
  let small = (Budget::MIN.bytes() - 1).to_string();
  let refused = parse(&args(&[
    "wait",
    "j1",
    "--bound",
    "5",
    "--budget",
    small.as_str(),
  ]));
  assert!(
    matches!(refused, Err(UsageError::Params { .. })),
    "{refused:?}"
  );
}

/// A part of the acceptance test AT-9a3c7dc3.5: a wait whose end cannot be
/// made from what the host gave, here a job that ended with no verdict in
/// its result, exits as failed, with the end's words on stderr.
#[test]
fn a_wait_whose_end_cannot_be_made_exits_as_failed_with_its_words() {
  let fake = Fake::default();
  let report = against(&fake, &["wait", "j1", "--bound", "60"], b"");
  assert_eq!(report.exit, Exit::Failed);
  assert_eq!(report.out, None);
  let err = report.err.unwrap();
  assert!(
    err.starts_with("cybri: ") && err.contains("no verdict"),
    "{err}"
  );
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

/// The acceptance test AT-81f8306a.62, for AC-81f8306a.11, and a part of
/// AT-d81be5b7.2, changed at cybri/0.2: logs makes its one call for the log's
/// tail within the window's default budget, with its job, its task, its
/// stream, and its lens, and its result is the host's answer as it came.
#[test]
fn logs_asks_for_the_tail_and_gives_the_host_s_answer_as_it_came() {
  let fake = Fake::default();
  fake.give_five_lines();
  let words = [
    "logs", "j1", "--task", "1.2", "--stream", "stderr", "--lens", "tap",
  ];
  let report = against(&fake, &words, b"");
  assert_eq!(fake.methods(), [Method::Hello, Method::Logs]);
  let call = fake.calls().pop().unwrap();
  let want = json!({
    "job": "j1",
    "task": "1.2",
    "stream": "stderr",
    "lens": "tap",
    "budget": DEFAULT_WINDOW_BYTES,
  });
  assert_eq!(call.params, want);
  assert_eq!(json_line(report.out.as_deref()), call.result.unwrap());
  assert_eq!(report.err, None);
  assert_eq!(report.exit, Exit::Answered);
}

/// The acceptance test AT-81f8306a.63, for AC-81f8306a.11, and a part of
/// AT-d81be5b7.2, changed at cybri/0.2: --from, --lines, and --budget are the
/// window, the count, and the budget of logs' one call.
#[test]
fn logs_takes_from_lines_and_budget_for_the_host_s_window() {
  let bytes = Budget::MIN.bytes() * 2;
  let bytes_text = bytes.to_string();
  let cases = [
    (
      vec!["--from", "start"],
      json!({ "from": "start", "budget": DEFAULT_WINDOW_BYTES }),
    ),
    (
      vec!["--from", "end", "--lines", "3"],
      json!({ "lines": 3, "budget": DEFAULT_WINDOW_BYTES }),
    ),
    (
      vec!["--from", "start", "--budget", bytes_text.as_str()],
      json!({ "from": "start", "budget": bytes }),
    ),
  ];
  for (flags, asked) in cases {
    let fake = Fake::default();
    fake.give_five_lines();
    let mut words = vec!["logs", "j1", "--task", "1"];
    words.extend(flags.iter().copied());
    let report = against(&fake, &words, b"");
    assert_eq!(fake.methods(), [Method::Hello, Method::Logs], "{flags:?}");
    let call = fake.calls().pop().unwrap();
    let mut want = json!({ "job": "j1", "task": "1", "stream": "stdout" });
    for (key, value) in asked.as_object().unwrap() {
      want[key] = value.clone();
    }
    assert_eq!(call.params, want, "{flags:?}");
    assert_eq!(
      json_line(report.out.as_deref()),
      call.result.unwrap(),
      "{flags:?}"
    );
    assert_eq!(report.exit, Exit::Answered, "{flags:?}");
  }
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

/// The acceptance test AT-0.4 of STaeb93a7, for AC-0.14: cybri's verb jobs
/// makes the one call of jobs, with its flags as the method's params, and
/// gives the host's answer.
#[test]
fn jobs_makes_its_one_call_with_its_flags_as_params() {
  let expected = Expected {
    method: Method::Jobs,
    params: json!({ "ended": 2, "cpu": true, "budget": 4096 }),
    exit: Exit::Answered,
  };
  let words = ["jobs", "--ended", "2", "--cpu", "true", "--budget", "4096"];
  makes_its_one_call(&words, b"", expected);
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
    fake.give_verdict(Some(Verdict::Pass));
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

/// A cybrid that stops refuses with host_stopping, whose next step is that
/// of no cybrid, so cybri exits as no cybrid does. The error object is on
/// stderr, so a reader can still tell the two apart. This is cybri's map
/// of host_stopping, which ic signs for AC-3ee0736f.3.
#[test]
fn a_cybrid_that_stops_puts_host_stopping_on_stderr_and_exits_as_no_cybrid() {
  let fake = Fake::default();
  let refusal = Refusal::HostStopping {};
  fake.refuse(Some(refusal.clone()));
  let report = against(&fake, &["wait", "j1", "--bound", "1"], b"");
  assert_eq!(report.exit, Exit::NoCybrid);
  assert_eq!(report.out, None);
  let object: ErrorObject = serde_json::from_value(json_line(report.err.as_deref())).unwrap();
  assert_eq!(object.kind(), refusal.kind());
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
    &["config", "devbin"],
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
    &["logs", "j1", "--task", "1", "--from", "middle"],
    &["logs", "j1", "--task", "1", "--lines", "0"],
    &["logs", "j1", "--task", "1", "--lines", "some"],
    &["logs", "j1", "--task", "1", "--budget", "1"],
    &["cancel"],
    &["cancel", "j1", "--now", "yes"],
    &["jobs", "j1"],
    &["jobs", "--cpu", "yes"],
    &["jobs", "--ended", "-1"],
    &["approvals.list", "j1"],
    &["approvals.grant"],
    &["approvals.grant", "j1"],
    &["approvals.grant", "j1", "--digest", "abc"],
  ];
  for words in refused {
    assert!(parse(&args(words)).is_err(), "{words:?} was taken");
  }
  // A grant names its host, which its signature covers.
  let digest = "a".repeat(64);
  let no_host = ["approvals.grant", "j1", "--digest", &digest];
  assert!(parse(&args(&no_host)).is_err(), "{no_host:?} was taken");
  let error = parse(&args(&["status"])).unwrap_err();
  let report = Report::usage(&error);
  assert_eq!(report.exit, Exit::Usage);
  assert_eq!(report.out, None);
  let err = report.err.unwrap();
  assert!(
    err.starts_with(&format!("cybri: {error}\n")) && err.contains(&usage()),
    "{err}"
  );
}

/// The acceptance test AT-81f8306a.51, for AC-81f8306a.17: an approval on a
/// connection whose hello does not name it, eg the local socket's, sends
/// nothing and exits as failed. Its words say that only the approver's key
/// reaches it, over --ssh.
#[test]
fn an_approval_that_the_hello_does_not_name_says_that_only_the_approver_s_key_reaches_it() {
  let digest = "a".repeat(64);
  let verbs: [&[&str]; 2] = [
    &["approvals.list"],
    &["approvals.grant", "j1", "--digest", &digest, "--host", "h1"],
  ];
  for words in verbs {
    let fake = Fake::default();
    let report = against(&fake, words, b"");
    assert_eq!(report.exit, Exit::Failed, "{words:?}");
    assert_eq!(fake.methods(), [Method::Hello], "{words:?}");
    let err = report.err.unwrap();
    assert!(err.contains("only the approver's key reaches"), "{err}");
    assert!(
      err.contains("over --ssh with the approver's --key"),
      "{err}"
    );
  }
}

/// The acceptance test AT-81f8306a.129, for AC-81f8306a.17: a grant over a
/// connection whose hello does not name it stops at the hello, with a key to
/// sign with too, and its words name approvals.grant.
#[test]
fn a_grant_that_the_hello_does_not_name_stops_before_it_reads_the_list() {
  let digest = "a".repeat(64);
  let words = ["approvals.grant", "j1", "--digest", &digest, "--host", "h1"];
  let report = against_with_key(&Fake::default(), &words, Path::new("/nowhere/approver.key"));
  let err = report.err.unwrap();
  assert!(err.contains("does not name approvals.grant"), "{err}");
}

/// The acceptance test AT-81f8306a.124, for AC-81f8306a.32: approvals.list
/// shows a list whose jobs are those of their works, and shows nothing of one
/// that is not, with words on stderr.
#[test]
fn approvals_list_shows_nothing_of_a_list_that_is_not_that_of_its_works() {
  let fake = Fake::approving_local();
  fake.give_parked(vec![parked_job(work())]);
  let shown = against(&fake, &["approvals.list"], b"");
  assert_eq!(shown.exit, Exit::Answered, "{shown:?}");
  assert_eq!(
    json_line(shown.out.as_deref()),
    fake.calls().pop().unwrap().result.unwrap()
  );
  let mut lying = parked_job(work());
  lying.repo = RepoName::parse("harmless").unwrap();
  fake.give_parked(vec![lying]);
  let refused = against(&fake, &["approvals.list"], b"");
  assert_eq!(refused.exit, Exit::Failed, "{refused:?}");
  assert_eq!(refused.out, None);
  let err = refused.err.unwrap();
  assert!(err.contains("grant nothing"), "{err}");
}

/// The acceptance test AT-81f8306a.125, for AC-81f8306a.31: approvals.grant
/// signs grant_text of the --host name, the job, and the digest with the
/// --key, in the grant's namespace, and sends that signature with the grant.
#[test]
fn a_grant_signs_the_named_host_the_job_and_the_digest_with_the_key() {
  let dir = TestDir::new("grant-sign");
  let key = dir.path().join("approver.key");
  let public = make_key(&key);
  let fake = Fake::approving_local();
  let parked = parked_job(work());
  let digest = parked.digest;
  fake.give_parked(vec![parked]);
  let hex = digest.0.to_string();
  let words = ["approvals.grant", "j1", "--digest", &hex, "--host", "h1"];
  let report = against_with_key(&fake, &words, &key);
  assert_eq!(report.exit, Exit::Answered, "{report:?}");
  let call = fake.calls().pop().unwrap();
  assert_eq!(call.method, Method::ApprovalsGrant);
  let sent: ApprovalGrant = serde_json::from_value(call.params).unwrap();
  assert_eq!((sent.job, sent.digest), (job(), digest));
  let text = grant_text(&HostName::parse("h1").unwrap(), &job(), &digest);
  assert!(verifies(
    dir.path(),
    &public,
    GRANT_NAMESPACE,
    text.as_bytes(),
    &sent.signature
  ));
}

/// The acceptance test AT-81f8306a.58, for AC-81f8306a.17: a method that
/// hello does not name, and that is no approval, eg tree.have on a host with
/// no mirror, says nothing of the approver.
#[test]
fn a_method_that_hello_does_not_name_says_nothing_of_the_approver_unless_it_is_an_approval() {
  let report = Report::failure(&ClientError::NotServed(Method::TreeHave));
  let err = report.err.unwrap();
  assert!(!err.contains("approver"), "{err}");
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
  let endpoint = endpoint(&command, socket_path(None, None)).unwrap();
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
    endpoint(&command, socket_path(Some(state), None)),
    Ok(Endpoint::Socket(socket_path(Some(state), None).unwrap()))
  );
  assert_eq!(
    endpoint(&command, socket_path(None, None)),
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

/// A part of the acceptance test AT-4cfb96d5.1: `--ssh` names a cybrid on
/// another host with `--key` and `--known-hosts`, before the verb, in any
/// order, and the endpoint is fatline's ssh endpoint through the system's
/// ssh.
#[test]
fn ssh_names_a_cybrid_on_another_host_with_its_key_and_its_known_hosts_in_any_order() {
  let remote = Ssh::new(
    "agent@host",
    Path::new("/keys/agent"),
    Path::new("/keys/known_hosts"),
  );
  let orders: &[&[&str]] = &[
    &[
      "--ssh",
      "agent@host",
      "--key",
      "/keys/agent",
      "--known-hosts",
      "/keys/known_hosts",
      "facts",
    ],
    &[
      "--known-hosts",
      "/keys/known_hosts",
      "--trace",
      "t.log",
      "--key",
      "/keys/agent",
      "--ssh",
      "agent@host",
      "facts",
    ],
  ];
  for words in orders {
    let command = parse(&args(words)).unwrap();
    assert_eq!(command.ssh.as_ref(), Some(&remote), "{words:?}");
    assert_eq!(command.socket, None, "{words:?}");
    assert_eq!(
      endpoint(&command, socket_path(None, None)),
      Ok(Endpoint::Ssh(remote.clone())),
      "{words:?}"
    );
  }
}

/// A part of the acceptance test AT-4cfb96d5.1: a command line that names
/// a socket and ssh, or ssh with no key or no known hosts file, or a key or
/// a known hosts file with no ssh, is a usage error. The parse makes no
/// endpoint, so no ssh starts. A path that ssh would not take as it is is
/// refused before ssh starts, as the tests of fatline's client show.
#[test]
fn ssh_with_a_socket_or_with_no_key_or_no_known_hosts_is_a_usage_error() {
  let cases: &[(&[&str], UsageError)] = &[
    (
      &[
        "--socket",
        "/s.sock",
        "--ssh",
        "a@h",
        "--key",
        "/k",
        "--known-hosts",
        "/kh",
        "facts",
      ],
      UsageError::Both {
        one: SOCKET,
        other: SSH,
      },
    ),
    (
      &["--ssh", "a@h", "--known-hosts", "/kh", "facts"],
      UsageError::Needs {
        flag: SSH,
        needs: KEY,
      },
    ),
    (
      &["--ssh", "a@h", "--key", "/k", "facts"],
      UsageError::Needs {
        flag: SSH,
        needs: KNOWN_HOSTS,
      },
    ),
    (
      &["--key", "/k", "facts"],
      UsageError::Needs {
        flag: KEY,
        needs: SSH,
      },
    ),
    (
      &["--known-hosts", "/kh", "facts"],
      UsageError::Needs {
        flag: KNOWN_HOSTS,
        needs: SSH,
      },
    ),
    (&["--ssh"], UsageError::NoValue { flag: SSH }),
    (
      &[
        "--ssh",
        "a@h",
        "--ssh",
        "b@h",
        "--key",
        "/k",
        "--known-hosts",
        "/kh",
        "facts",
      ],
      UsageError::Twice { flag: SSH },
    ),
  ];
  for (words, refused) in cases {
    let error = parse(&args(words)).unwrap_err();
    assert_eq!(&error, refused, "{words:?}");
    assert_eq!(Report::usage(&error).exit, Exit::Usage, "{words:?}");
  }
}

/// A part of the acceptance test AT-4cfb96d5.2: `send <repo> <rev> --clone
/// <dir>` names the project, the commit's full id, and the clone, and it
/// needs each of them.
#[test]
fn send_names_its_repo_its_revision_and_its_clone() {
  let rev = "a".repeat(40);
  let command = parse(&args(&[
    "send",
    "devbin",
    rev.as_str(),
    "--clone",
    "work/clone",
  ]))
  .unwrap();
  assert_eq!(
    command.verb,
    Verb::Send {
      repo: RepoName::parse("devbin").unwrap(),
      rev: Rev::parse(&rev).unwrap(),
      clone: PathBuf::from("work/clone"),
    }
  );
  let refused: &[&[&str]] = &[
    &["send"],
    &["send", "devbin"],
    &["send", "devbin", rev.as_str()],
    &["send", "devbin", "main", "--clone", "c"],
    &["send", "not a repo", rev.as_str(), "--clone", "c"],
    &["send", "devbin", rev.as_str(), "extra", "--clone", "c"],
    &[
      "send",
      "devbin",
      rev.as_str(),
      "--clone",
      "c",
      "--clone",
      "d",
    ],
    &[
      "send",
      "devbin",
      rev.as_str(),
      "--budget",
      "1",
      "--clone",
      "c",
    ],
  ];
  for words in refused {
    assert!(parse(&args(words)).is_err(), "{words:?} was taken");
  }
}

/// A part of the acceptance test AT-4cfb96d5.2: a send that fails ends by
/// what failed. A clone with no commit at the revision is a usage error, a
/// failure of git or an answer that breaks the protocol ends the run as
/// failed, and a call that failed ends as each call does.
#[test]
fn a_send_that_fails_ends_by_what_failed_with_its_words_on_stderr() {
  let rev = Rev::parse(&"a".repeat(40)).unwrap();
  let cases = [
    (
      SendError::NoCommit {
        repository: PathBuf::from("clone"),
        rev: rev.clone(),
      },
      Exit::Usage,
    ),
    (
      SendError::Local {
        what: "make the bundle",
        why: "the disk is full".to_owned(),
      },
      Exit::Failed,
    ),
    (
      SendError::NotHeld {
        bundle: Sha256::of(b"bundle"),
        rev,
      },
      Exit::Failed,
    ),
    (SendError::Client(ClientError::Closed), Exit::Failed),
  ];
  for (error, exit) in cases {
    let report = Report::send_failure(&error);
    assert_eq!(report.exit, exit, "{error}");
    assert_eq!(report.out, None, "{error}");
    assert_eq!(report.err, Some(format!("cybri: {error}\n")));
  }
}

/// The acceptance test AT-81f8306a.132, for AC-81f8306a.33: approvals.list and
/// approvals.grant connect through an ssh that can ask for the key's
/// passphrase, and each other verb through one that cannot.
#[test]
fn only_the_approvals_connect_through_an_ssh_that_can_ask_for_a_passphrase() {
  let digest = "a".repeat(64);
  let cases: [(&[&str], bool); 3] = [
    (&["approvals.list"], true),
    (
      &["approvals.grant", "j1", "--digest", &digest, "--host", "h1"],
      true,
    ),
    (&["facts"], false),
  ];
  let ssh = Ssh::new(
    "approver@host",
    Path::new("/keys/approver"),
    Path::new("/keys/known_hosts"),
  );
  for (words, asks) in cases {
    let command = parse(&args(words)).unwrap();
    let mut reached = None;
    let connect = |endpoint: &Endpoint| {
      reached = Some(endpoint.clone());
      Err(ClientError::Closed)
    };
    let report = run(
      &command,
      &Endpoint::Ssh(ssh.clone()),
      connect,
      &mut &b""[..],
    );
    assert_eq!(report.exit, Exit::Failed, "{words:?}");
    let Some(Endpoint::Ssh(used)) = reached else {
      panic!("{words:?} did not connect through ssh");
    };
    assert_eq!(used.asks_passphrase, asks, "{words:?}");
  }
}

/// The acceptance test AT-81f8306a.148, for I8b08d42: each method is a verb
/// of the command line, but the methods that only the client reaches, as
/// Method::reach says, are no verbs.
#[test]
fn each_method_is_a_verb_but_the_methods_that_only_the_client_reaches() {
  let refused: Vec<(&str, bool)> = Method::ALL
    .iter()
    .map(|method| {
      let parsed = parse(&args(&[method.as_str()]));
      let unknown = matches!(parsed, Err(UsageError::UnknownVerb(_)));
      (method.as_str(), unknown)
    })
    .collect();
  let want: Vec<(&str, bool)> = Method::ALL
    .iter()
    .map(|method| (method.as_str(), method.reach() == Reach::Client))
    .collect();
  assert_eq!(refused, want);
}

/// The names that the usage gives for `flag`, eg `any` and `all` for
/// `--until`.
fn usage_choices(flag: &str) -> Vec<String> {
  let text = usage();
  let open = format!("[{flag} ");
  let start = text.find(&open).unwrap() + open.len();
  let end = start + text[start..].find(']').unwrap();
  text[start..end].split('|').map(str::to_owned).collect()
}

/// The acceptance test AT-81f8306a.280, for I6a20f83: the usage gives the
/// names of a wait's until and of a log's stream from their types, and the
/// command line takes each name that the usage gives.
#[test]
fn the_usage_gives_each_until_and_stream_of_their_types_and_each_is_taken() {
  let untils = usage_choices("--until");
  assert_eq!(untils, Until::ALL.map(Until::as_str));
  for until in &untils {
    let words = ["wait", "j1", "--bound", "1", "--until", until.as_str()];
    let command = parse(&args(&words)).unwrap();
    let Verb::Wait { wait, .. } = &command.verb else {
      panic!("wait parsed as {:?}", command.verb);
    };
    assert_eq!(wait.until.as_str(), until);
  }
  let streams = usage_choices("--stream");
  assert_eq!(streams, Stream::ALL.map(Stream::as_str));
  for stream in &streams {
    let words = ["logs", "j1", "--task", "1", "--stream", stream.as_str()];
    let command = parse(&args(&words)).unwrap();
    let Verb::Logs { logs, .. } = &command.verb else {
      panic!("logs parsed as {:?}", command.verb);
    };
    assert_eq!(logs.stream.as_str(), stream);
  }
}

/// The acceptance test AT-81f8306a.282, for I538fac1: the usage gives the
/// sides of a log's window from their type, the command line takes each
/// side that the usage gives, and the usage ends with the line of cybri mcp
/// that cybri mcp gives.
#[test]
fn the_usage_gives_each_side_of_its_type_and_the_line_of_cybri_mcp() {
  let sides = usage_choices("--from");
  assert_eq!(sides, Side::ALL.map(Side::as_str));
  for side in &sides {
    let words = ["logs", "j1", "--task", "1", "--from", side.as_str()];
    let command = parse(&args(&words)).unwrap();
    let Verb::Logs { window, .. } = &command.verb else {
      panic!("logs parsed as {:?}", command.verb);
    };
    assert_eq!(window.from.as_str(), side);
  }
  let text = usage();
  assert!(text.ends_with(&format!(" {}", crate::mcp::LINE)), "{text}");
}
