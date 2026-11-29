//! The acceptance test AT-5dcf37a7.1, for AC-5dcf37a7.1: the command line
//! reaches each verb of a local cybrid: facts, submit, wait, status, result,
//! logs, and cancel.
//!
//! Each test starts this crate's binary as `cybrid serve <policy file>` in a
//! home of its own, and runs cybri's command line against the binary's
//! socket, which it names with `--socket`. The command line is cybri's
//! library, less its main of three lines. The test reads stdout's one line
//! in the protocol's shape, and checks each run's exit code against the
//! command line's contract.
//!
//! One test is of the trace flag, which no criterion names: each run with
//! `--trace <file>` adds each line that cybri sent and read to the end of
//! the file, after its mark, the hello of each session first.
//!
//! A part of the acceptance test AT-4cfb96d5.1, for AC-4cfb96d5.1: with
//! `--ssh`, a verb goes through fatline's ssh endpoint. A fake ssh stands
//! for ssh and sshd: it runs the binary `cybrid bridge` as the forced
//! command of the agent's key, against the home's cybrid. The tests of the
//! flags are in cybri's cli/tests.rs.
//!
//! A part of the acceptance test AT-4cfb96d5.2, for AC-4cfb96d5.2: `cybri
//! send` puts a revision of a clone of the home's repository on the host,
//! and its line and its exit say that the host holds it. A revision that
//! the clone does not hold is a usage error, and nothing goes. A refusal of
//! the host is the refusal's exit, with its error object on stderr.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use cybri::cli::{Exit, Report, connect, endpoint, parse, run, trace};
use cybrisvcs::fatline::client::{Endpoint, Ssh};
use cybrisvcs::fatline::end::WaitEnd;
use cybrisvcs::fatline::send::Sent;
use cybrisvcs::fatline::testing::fake_ssh;
use cybrisvcs::fatline::trace::{READ, SENT};
use cybrisvcs::fatline::window::Windowed;
use cybrisvcs::model::calls::{Cancelled, Submitted};
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::result::{JobResult, JobStatus};
use cybrisvcs::model::state::JobState;
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::wire::envelope::Id;
use cybrisvcs::wire::error::{ErrorKind, ErrorObject};
use cybrisvcs::wire::line::decode_line;
use cybrisvcs::wire::{Message, Method};
use serde_json::{Map, Value, json};

use crate::support::{
  AGENT, CYBRID, Daemon, Fallible, Gate, HOST, Home, PATIENCE, REPO, clone_of, commit_file,
};

/// Runs cybri with these words after `--socket` and the home's socket, with
/// `input` as its stdin, as cybri's main runs it, and gives the report: its
/// lines and its exit. Words with `--trace <file>` trace the run.
fn cybri(home: &Home, words: &[&str], input: &[u8]) -> Fallible<Report> {
  let mut args = vec![
    OsString::from("--socket"),
    home.socket.clone().into_os_string(),
  ];
  args.extend(words.iter().map(OsString::from));
  let command = parse(&args)?;
  let endpoint = endpoint(&command, None, None)?;
  let trace = trace(&command)?;
  Ok(run(
    &command,
    &endpoint,
    |endpoint| connect(endpoint, trace),
    &mut &input[..],
  ))
}

/// A line of a trace: a request that cybri sent, by its method, or a
/// response that it read, by its id.
#[derive(Debug, Clone, PartialEq)]
enum Traced {
  Sent(Method),
  Read(Id),
}

/// What a line of a trace holds, with its newline.
fn traced(line: &[u8]) -> Fallible<Traced> {
  let body = line
    .strip_suffix(b"\n")
    .ok_or("a line of the trace has no newline")?;
  if let Some(sent) = body.strip_prefix(SENT) {
    return match decode_line(sent)? {
      Message::Request(request) => Ok(Traced::Sent(
        request
          .known_method()
          .ok_or("cybri sent a method that it has not")?,
      )),
      other => Err(format!("cybri sent {other:?}, and a request was due").into()),
    };
  }
  let read = body
    .strip_prefix(READ)
    .ok_or("a line of the trace has no mark")?;
  match decode_line(read)? {
    Message::Response(response) => Ok(Traced::Read(
      response
        .id()
        .cloned()
        .ok_or("cybri read a response with no id")?,
    )),
    other => Err(format!("cybri read {other:?}, and a response was due").into()),
  }
}

/// The one line of a stream: the text before its one newline.
fn one_line(stream: Option<&str>) -> Fallible<&str> {
  let text = stream.ok_or("the stream has no line")?;
  match text.strip_suffix('\n') {
    Some(line) if !line.contains('\n') => Ok(line),
    _ => Err(format!("{text:?} is not one line").into()),
  }
}

/// The answer of a run: its one line on stdout, with nothing on stderr.
fn answer(report: &Report) -> Fallible<&str> {
  if let Some(err) = &report.err {
    return Err(format!("cybri wrote on stderr: {err}").into());
  }
  one_line(report.out.as_deref())
}

/// Submits a job of `steps` through the command line, and gives its id.
fn submit(
  home: &Home,
  request: &str,
  steps: &[(&str, &[&str], Option<LensName>)],
) -> Fallible<String> {
  let work = serde_json::to_vec(&home.work(steps)?)?;
  let report = cybri(
    home,
    &["submit", "--request", request, "--work", "-"],
    &work,
  )?;
  if report.exit != Exit::Answered {
    return Err(format!("submit exits {:?}: {report:?}", report.exit).into());
  }
  let submitted: Submitted = serde_json::from_str(answer(&report)?)?;
  Ok(submitted.job.to_string())
}

/// Waits through the command line until the job has ended.
fn ended(home: &Home, job: &str) -> Fallible<()> {
  let bound = PATIENCE.as_secs().to_string();
  let report = cybri(home, &["wait", job, "--bound", &bound], b"")?;
  let waited: WaitEnd = serde_json::from_str(answer(&report)?)?;
  if report.exit != Exit::Answered || waited.bound_passed {
    return Err(format!("the job did not end within its bound: {waited:?}").into());
  }
  Ok(())
}

#[test]
fn the_command_line_reaches_each_verb_of_a_local_cybrid() {
  let home = Home::new("cli-verbs").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();

  let facts = cybri(&home, &["facts"], b"").unwrap();
  assert_eq!(facts.exit, Exit::Answered);
  let facts: Facts = serde_json::from_str(answer(&facts).unwrap()).unwrap();
  assert_eq!(facts.host.to_string(), HOST);

  let job = submit(&home, "r1", &[("pass", &[], Some(LensName::Tap))]).unwrap();
  ended(&home, &job).unwrap();

  let status = cybri(&home, &["status", &job], b"").unwrap();
  assert_eq!(status.exit, Exit::Answered);
  let status: JobStatus = serde_json::from_str(answer(&status).unwrap()).unwrap();
  assert_eq!(status.state, JobState::Ended);

  let result = cybri(&home, &["result", &job], b"").unwrap();
  assert_eq!(result.exit, Exit::Answered, "a pass exits as answered");
  let result: JobResult = serde_json::from_str(answer(&result).unwrap()).unwrap();
  assert_eq!(result.verdict, Some(Verdict::Pass));
  assert_eq!(result.inputs.rev, home.rev);

  let logs = cybri(
    &home,
    &["logs", &job, "--task", "0", "--stream", "stdout"],
    b"",
  )
  .unwrap();
  assert_eq!(logs.exit, Exit::Answered);
  let logs: Windowed = serde_json::from_str(answer(&logs).unwrap()).unwrap();
  let lines: Vec<&str> = logs
    .lines
    .items()
    .iter()
    .map(|line| line.as_str())
    .collect();
  assert_eq!(lines, ["1..1", "ok 1 - it passes"]);

  let cancelled = cybri(&home, &["cancel", &job], b"").unwrap();
  assert_eq!(cancelled.exit, Exit::Answered);
  let cancelled: Cancelled = serde_json::from_str(answer(&cancelled).unwrap()).unwrap();
  assert_eq!(cancelled.state, JobState::Ended);
}

#[test]
fn result_exits_by_the_verdict_and_not_yet_while_the_job_runs_and_a_refusal_exits_refused() {
  let home = Home::new("cli-exits").unwrap();
  let gate = Gate::new(home.dir.path()).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();

  let fails = submit(&home, "r1", &[("fail", &[], Some(LensName::Tap))]).unwrap();
  ended(&home, &fails).unwrap();
  let result = cybri(&home, &["result", &fails], b"").unwrap();
  assert_eq!(result.exit, Exit::Fail);
  let result: JobResult = serde_json::from_str(answer(&result).unwrap()).unwrap();
  assert_eq!(result.verdict, Some(Verdict::Fail));

  // The held job reads the gate until the test opens it, so it has not
  // ended.
  let held = submit(&home, "r2", &[("hold", &[gate.path()], None)]).unwrap();
  let early = cybri(&home, &["result", &held], b"").unwrap();
  assert_eq!(early.exit, Exit::NotYet);
  let early: JobResult = serde_json::from_str(answer(&early).unwrap()).unwrap();
  assert_eq!(early.verdict, None);
  let cancelled = cybri(&home, &["cancel", &held], b"").unwrap();
  assert_eq!(cancelled.exit, Exit::Answered, "{cancelled:?}");

  // The host has no job of this id, and refuses the call.
  let unknown = cybri(&home, &["status", "j999999"], b"").unwrap();
  assert_eq!(unknown.exit, Exit::Refused);
  assert_eq!(unknown.out, None);
  let object: ErrorObject =
    serde_json::from_str(one_line(unknown.err.as_deref()).unwrap()).unwrap();
  assert_eq!(object.kind(), ErrorKind::JobUnknown);
}

#[test]
fn each_run_with_a_trace_adds_each_line_that_cybri_sent_and_read_to_the_end_of_the_file() {
  let home = Home::new("cli-trace").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let file = home.dir.path().join("trace.log");
  let file_word = file.to_str().unwrap();
  let runs = 2;
  for _ in 0..runs {
    let facts = cybri(&home, &["--trace", file_word, "facts"], b"").unwrap();
    assert_eq!(facts.exit, Exit::Answered);
  }
  let lines: Vec<Traced> = fs::read(&file)
    .unwrap()
    .split_inclusive(|byte| *byte == b'\n')
    .map(traced)
    .collect::<Fallible<_>>()
    .unwrap();
  // Each run is a session of its own: its hello, and then its one call.
  let session = [
    Traced::Sent(Method::Hello),
    Traced::Read(Id::Num(1)),
    Traced::Sent(Method::Facts),
    Traced::Read(Id::Num(2)),
  ];
  let want: Vec<Traced> = (0..runs).flat_map(|_| session.clone()).collect();
  assert_eq!(lines, want);
}

/// A fake ssh that marks that it ran, at `ran`, and then runs the binary
/// `cybrid bridge --identity <agent>` as sshd runs a key's forced command:
/// with the remote command that the client named, its last argument, in
/// `SSH_ORIGINAL_COMMAND`, and with the home's state directory.
fn bridge_by_ssh(home: &Home, ran: &Path) -> Ssh {
  let body = format!(
    "touch '{}'\nfor arg; do last=$arg; done\nexport SSH_ORIGINAL_COMMAND=\"$last\"\nexport XDG_STATE_HOME='{}'\nexec '{CYBRID}' bridge --identity {AGENT}",
    ran.display(),
    home.xdg.display(),
  );
  fake_ssh(home.dir.path(), &body)
}

/// Names the agent in the home's policy, with a grant of its project, so
/// that the host takes a call through the bridge, which names the agent.
/// The home's policy names no identity, because each other test calls as
/// the local caller. It runs before the home's cybrid starts.
fn name_the_agent(home: &Home) -> Fallible<()> {
  let mut policy: Value = serde_json::from_slice(&fs::read(&home.policy)?)?;
  let mut identities = Map::new();
  identities.insert(
    AGENT.to_owned(),
    json!({ "projects": [REPO], "ceiling": "change", "secrets": [], "transfers_at_once": 4 }),
  );
  policy
    .as_object_mut()
    .ok_or("the home's policy is not an object")?
    .insert("identities".to_owned(), Value::Object(identities));
  fs::write(&home.policy, serde_json::to_vec_pretty(&policy)?)?;
  Ok(())
}

#[test]
fn a_verb_with_an_ssh_endpoint_goes_through_the_ssh_endpoint_of_fatlines_client() {
  let home = Home::new("cli-ssh").unwrap();
  name_the_agent(&home).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let ran = home.dir.path().join("ran");
  let fake = bridge_by_ssh(&home, &ran);
  let words = [
    "--ssh",
    fake.destination.as_str(),
    "--key",
    fake.key.to_str().unwrap(),
    "--known-hosts",
    fake.known_hosts.to_str().unwrap(),
    "facts",
  ];
  let command = parse(&words.map(OsString::from)).unwrap();
  // The command line names the system's ssh. The test runs the same
  // endpoint with the fake in the place of the program.
  let named = Ssh {
    program: PathBuf::from("ssh"),
    ..fake.clone()
  };
  assert_eq!(
    endpoint(&command, None, None).unwrap(),
    Endpoint::Ssh(named)
  );
  let report = run(
    &command,
    &Endpoint::Ssh(fake),
    |endpoint| connect(endpoint, None),
    &mut &b""[..],
  );
  assert_eq!(report.exit, Exit::Answered, "{report:?}");
  let facts: Facts = serde_json::from_str(one_line(report.out.as_deref()).unwrap()).unwrap();
  assert_eq!(facts.host.to_string(), HOST);
  assert!(ran.exists(), "the call did not go through ssh");
}

#[test]
fn send_puts_a_revision_of_a_clone_on_the_host_and_its_line_and_its_exit_say_that_the_host_holds_it()
 {
  let home = Home::new("cli-send").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let rev = commit_file(&clone, "a-file", b"a line\n").unwrap();
  let words = [
    "send",
    REPO,
    rev.as_str(),
    "--clone",
    clone.to_str().unwrap(),
  ];
  let first = cybri(&home, &words, b"").unwrap();
  assert_eq!(first.exit, Exit::Answered, "{first:?}");
  let sent: Sent = serde_json::from_str(one_line(first.out.as_deref()).unwrap()).unwrap();
  let bundle = sent.bundle.expect("a bundle went");
  assert_eq!(
    bundle.base.as_ref(),
    Some(&home.rev),
    "the bundle is on the commit that the host held"
  );
  let again = cybri(&home, &words, b"").unwrap();
  assert_eq!(again.exit, Exit::Answered, "{again:?}");
  let held: Sent = serde_json::from_str(one_line(again.out.as_deref()).unwrap()).unwrap();
  assert_eq!(
    held,
    Sent { bundle: None },
    "the host holds the revision, so nothing went again"
  );
}

#[test]
fn send_of_a_revision_that_the_clone_does_not_hold_is_a_usage_error_and_nothing_goes() {
  let home = Home::new("cli-send-none").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let absent = "0".repeat(40);
  let report = cybri(
    &home,
    &[
      "send",
      REPO,
      absent.as_str(),
      "--clone",
      clone.to_str().unwrap(),
    ],
    b"",
  )
  .unwrap();
  assert_eq!(report.exit, Exit::Usage, "{report:?}");
  assert_eq!(report.out, None);
  let err = report.err.unwrap();
  assert!(
    err.contains("holds no commit") && err.contains("nothing went"),
    "{err}"
  );
}

#[test]
fn send_that_the_host_refuses_exits_refused_with_its_error_object_on_stderr() {
  let home = Home::new("cli-send-refused").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let rev = commit_file(&clone, "a-file", b"a line\n").unwrap();
  let report = cybri(
    &home,
    &[
      "send",
      "elsewhere",
      rev.as_str(),
      "--clone",
      clone.to_str().unwrap(),
    ],
    b"",
  )
  .unwrap();
  assert_eq!(report.exit, Exit::Refused, "{report:?}");
  assert_eq!(report.out, None);
  let object: ErrorObject = serde_json::from_str(one_line(report.err.as_deref()).unwrap()).unwrap();
  assert_eq!(object.kind(), ErrorKind::RepoUnknown);
}
