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
//! The last test is of the trace flag, which no criterion names: each run
//! with `--trace <file>` adds each line that cybri sent and read to the end
//! of the file, after its mark, the hello of each session first.

use std::ffi::OsString;
use std::fs;

use cybri::cli::{Exit, Report, connect, endpoint, parse, run, trace};
use cybrisvcs::fatline::trace::{READ, SENT};
use cybrisvcs::model::calls::{Cancelled, LogView, Submitted, Waited};
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::result::{JobResult, JobStatus};
use cybrisvcs::model::state::JobState;
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::wire::envelope::Id;
use cybrisvcs::wire::error::{ErrorKind, ErrorObject};
use cybrisvcs::wire::line::decode_line;
use cybrisvcs::wire::{Message, Method};

use crate::support::{Daemon, Fallible, Gate, HOST, Home, PATIENCE};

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
  let waited: Waited = serde_json::from_str(answer(&report)?)?;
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
  let logs: LogView = serde_json::from_str(answer(&logs).unwrap()).unwrap();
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
