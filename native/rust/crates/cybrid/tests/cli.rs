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
//!
//! The acceptance tests AT-81f8306a.54 to .56, for AC-81f8306a.16 and .17:
//! the approver's key, through the bridge, shows each parked job with
//! `cybri approvals.list`, and `cybri approvals.grant` lets it go only with
//! the digest of its work. The agent of their home can only read, so each of
//! its runs parks.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use cybri::cli::{Exit, Report, connect, endpoint, parse, run, trace};
use cybrisvcs::fatline::client::{Endpoint, Ssh};
use cybrisvcs::fatline::end::WaitEnd;
use cybrisvcs::fatline::send::Sent;
use cybrisvcs::fatline::testing::{fake_ssh, make_key};
use cybrisvcs::fatline::trace::{READ, SENT};
use cybrisvcs::model::calls::{Approvals, Cancelled, JobNow, LogView, Submitted};
use cybrisvcs::model::event::WorkDigest;
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::grant::EffectClass;
use cybrisvcs::model::ids::IdentityName;
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::result::{JobResult, JobStatus};
use cybrisvcs::model::state::JobState;
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::wire::envelope::Id;
use cybrisvcs::wire::error::{ErrorKind, ErrorObject};
use cybrisvcs::wire::line::decode_line;
use cybrisvcs::wire::socket::socket_path;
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
  let endpoint = endpoint(&command, socket_path(None, None))?;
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

/// The acceptance test AT-81f8306a.64, for AC-81f8306a.11: logs gives the
/// host's window of a log: with a count and no side, its last lines, the
/// number of the first, and the bytes of the log before it.
#[test]
fn logs_with_a_count_gives_the_host_s_last_lines_and_the_bytes_before_them() {
  let home = Home::new("cli-window").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let job = submit(&home, "w1", &[("pass", &[], Some(LensName::Tap))]).unwrap();
  ended(&home, &job).unwrap();
  let logs = cybri(&home, &["logs", &job, "--task", "0", "--lines", "1"], b"").unwrap();
  assert_eq!(logs.exit, Exit::Answered, "{logs:?}");
  let logs: LogView = serde_json::from_str(answer(&logs).unwrap()).unwrap();
  let lines: Vec<&str> = logs
    .lines
    .items()
    .iter()
    .map(|line| line.as_str())
    .collect();
  assert_eq!(lines, ["ok 1 - it passes"]);
  assert_eq!(logs.first_line, Some(2));
  assert_eq!(logs.bytes_before, u64::try_from("1..1\n".len()).ok());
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
/// `cybrid bridge --identity <identity>` as sshd runs a key's forced
/// command: with the remote command that the client named, its last
/// argument, in `SSH_ORIGINAL_COMMAND`, and with the home's state
/// directory. Each identity's fake has a directory of its own, so a home can
/// have more than one.
fn bridge_by_ssh(home: &Home, ran: &Path, identity: &str) -> Fallible<Ssh> {
  let dir = home.dir.path().join(format!("ssh-{identity}"));
  fs::create_dir(&dir)?;
  let body = format!(
    "touch '{}'\nfor arg; do last=$arg; done\nexport SSH_ORIGINAL_COMMAND=\"$last\"\nexport XDG_STATE_HOME='{}'\nexec '{CYBRID}' bridge --identity {identity}",
    ran.display(),
    home.xdg.display(),
  );
  Ok(fake_ssh(&dir, &body))
}

/// Names the agent in the home's policy, with a grant of its project up to
/// `ceiling`, and the approver, its identity and the line of its public key,
/// so that the host takes a call through the bridge, which names the
/// identity. The home's policy names no identity, because each other test
/// calls as the local caller. It runs before the home's cybrid starts.
fn name_the_agent(home: &Home, ceiling: &str, approver: Option<(&str, &str)>) -> Fallible<()> {
  let mut policy: Value = serde_json::from_slice(&fs::read(&home.policy)?)?;
  let mut identities = Map::new();
  identities.insert(
    AGENT.to_owned(),
    json!({ "projects": [REPO], "ceiling": ceiling, "secrets": [], "transfers_at_once": 4 }),
  );
  let object = policy
    .as_object_mut()
    .ok_or("the home's policy is not an object")?;
  object.insert("identities".to_owned(), Value::Object(identities));
  let approver = approver.map(|(identity, key)| json!({ "identity": identity, "key": key }));
  object.insert("approver".to_owned(), json!(approver));
  fs::write(&home.policy, serde_json::to_vec_pretty(&policy)?)?;
  Ok(())
}

#[test]
fn a_verb_with_an_ssh_endpoint_goes_through_the_ssh_endpoint_of_fatlines_client() {
  let home = Home::new("cli-ssh").unwrap();
  name_the_agent(&home, "change", None).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let ran = home.dir.path().join("ran");
  let fake = bridge_by_ssh(&home, &ran, AGENT).unwrap();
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
    endpoint(&command, socket_path(None, None)).unwrap(),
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

/// The approver's identity in the policy of a home whose agent can only
/// read.
const APPROVER: &str = "hv";

/// Runs cybri with these words over `fake`, as cybri's main runs a command
/// with `--ssh`, with the fake in the place of the system's ssh, and gives
/// the report.
fn over_ssh(fake: &Ssh, words: &[&str], input: &[u8]) -> Fallible<Report> {
  let key = fake.key.to_str().ok_or("the key's path is not UTF-8")?;
  let known_hosts = fake
    .known_hosts
    .to_str()
    .ok_or("the known hosts' path is not UTF-8")?;
  let named = [
    "--ssh",
    fake.destination.as_str(),
    "--key",
    key,
    "--known-hosts",
    known_hosts,
  ];
  let args: Vec<OsString> = named.iter().chain(words).map(OsString::from).collect();
  let command = parse(&args)?;
  Ok(run(
    &command,
    &Endpoint::Ssh(fake.clone()),
    |endpoint| connect(endpoint, None),
    &mut &input[..],
  ))
}

/// A home whose agent can only read, with its cybrid, the one job that the
/// agent's run parked, and the ssh of the approver's key. The daemon stops
/// before the home goes.
struct Parked {
  _daemon: Daemon,
  job: String,
  approver: Ssh,
  home: Home,
}

fn parked(name: &str) -> Fallible<Parked> {
  let home = Home::new(name)?;
  let ran = home.dir.path().join("ran");
  // The approver's key is a throwaway of this test, at the path that its ssh
  // names as --key.
  let approver = bridge_by_ssh(&home, &ran, APPROVER)?;
  let public = make_key(&approver.key);
  name_the_agent(&home, "read", Some((APPROVER, &public)))?;
  let daemon = Daemon::start(&home, "cybrid.log")?;
  let agent = bridge_by_ssh(&home, &ran, AGENT)?;
  let work = serde_json::to_vec(&home.work(&[("pass", &[], None)])?)?;
  let report = over_ssh(&agent, &["submit", "--request", "p1", "--work", "-"], &work)?;
  let submitted: Submitted = serde_json::from_str(answer(&report)?)?;
  if !submitted.parked {
    return Err(format!("the agent's run did not park: {submitted:?}").into());
  }
  Ok(Parked {
    _daemon: daemon,
    job: submitted.job.to_string(),
    approver,
    home,
  })
}

/// The parked jobs, as the approver's `cybri approvals.list` gives them.
fn listed(approver: &Ssh) -> Fallible<Approvals> {
  let report = over_ssh(approver, &["approvals.list"], b"")?;
  if report.exit != Exit::Answered {
    return Err(format!("approvals.list exits {:?}: {report:?}", report.exit).into());
  }
  Ok(serde_json::from_str(answer(&report)?)?)
}

/// The acceptance test AT-81f8306a.54, for AC-81f8306a.16: the approver's
/// `cybri approvals.list` shows the parked job with its identity, repo, rev,
/// surface, and each task's verb, class, and args.
#[test]
fn approvals_list_over_the_approver_s_key_shows_the_parked_job() {
  let parked = parked("cli-approve-list").unwrap();
  let approvals = listed(&parked.approver).unwrap();
  let [job] = approvals.jobs.items() else {
    panic!("one job is parked: {approvals:?}");
  };
  assert_eq!(job.job.to_string(), parked.job);
  assert_eq!(job.identity.as_ref().map(IdentityName::as_str), Some(AGENT));
  assert_eq!(job.repo.as_str(), REPO);
  assert_eq!(job.rev, parked.home.rev);
  assert_eq!(job.surface.path, Path::new("bin/surface"));
  assert_eq!(job.digest, WorkDigest::of(&job.work).unwrap());
  assert_eq!(job.surface.args, Vec::<String>::new());
  let [task] = job.tasks.as_slice() else {
    panic!("the job has one task: {job:?}");
  };
  assert_eq!(task.verb.to_string(), "pass");
  assert_eq!(task.class, EffectClass::Build);
  assert_eq!(task.args, Vec::<String>::new());
}

/// The acceptance test AT-81f8306a.55, for AC-81f8306a.17 and .32: `cybri
/// approvals.grant` with another digest than that of the job's work signs
/// nothing and sends no grant, and the job stays parked.
#[test]
fn a_grant_with_another_digest_signs_nothing_and_the_job_stays_parked() {
  let parked = parked("cli-approve-digest").unwrap();
  let other = "0".repeat(64);
  let words = [
    "approvals.grant",
    &parked.job,
    "--digest",
    &other,
    "--host",
    HOST,
  ];
  let report = over_ssh(&parked.approver, &words, b"").unwrap();
  assert_eq!(report.exit, Exit::Failed, "{report:?}");
  let err = report.err.unwrap();
  assert!(err.contains("nothing is signed"), "{err}");
  let approvals = listed(&parked.approver).unwrap();
  assert_eq!(approvals.jobs.items().len(), 1, "{approvals:?}");
}

/// The acceptance test AT-81f8306a.56, for AC-81f8306a.17: `cybri
/// approvals.grant` with the digest that `approvals.list` showed lets the
/// parked job go, and the job runs the work of that digest.
#[test]
fn a_grant_with_the_listed_digest_lets_the_parked_job_run() {
  let parked = parked("cli-approve-grant").unwrap();
  let approvals = listed(&parked.approver).unwrap();
  let [job] = approvals.jobs.items() else {
    panic!("one job is parked: {approvals:?}");
  };
  let digest = serde_json::to_value(job.digest).unwrap();
  let report = over_ssh(
    &parked.approver,
    &[
      "approvals.grant",
      &parked.job,
      "--digest",
      digest.as_str().unwrap(),
      "--host",
      HOST,
    ],
    b"",
  )
  .unwrap();
  assert_eq!(report.exit, Exit::Answered, "{report:?}");
  let granted: JobNow = serde_json::from_str(answer(&report).unwrap()).unwrap();
  assert_eq!(granted.job.to_string(), parked.job);
  assert_ne!(granted.state, JobState::Parked);
  let left = listed(&parked.approver).unwrap();
  assert!(left.jobs.items().is_empty(), "{left:?}");
  ended(&parked.home, &parked.job).unwrap();
  let result = cybri(&parked.home, &["result", &parked.job], b"").unwrap();
  assert_eq!(result.exit, Exit::Answered, "{result:?}");
  let result: JobResult = serde_json::from_str(answer(&result).unwrap()).unwrap();
  assert_eq!(result.inputs.work, job.digest);
}

/// The digest of the one parked job, in the words of the wire, as
/// approvals.list shows it.
fn parked_digest(approver: &Ssh) -> Fallible<String> {
  let approvals = listed(approver)?;
  let [job] = approvals.jobs.items() else {
    return Err(format!("one job is parked: {approvals:?}").into());
  };
  let digest = serde_json::to_value(job.digest)?;
  Ok(
    digest
      .as_str()
      .ok_or("the digest is not a string")?
      .to_owned(),
  )
}

/// Checks that a grant over `approver` naming `host` gets signature_refused,
/// and that the job stays parked.
fn refused_for_its_signature(parked: &Parked, approver: &Ssh, host: &str) -> Fallible<()> {
  let digest = parked_digest(&parked.approver)?;
  let words = [
    "approvals.grant",
    &parked.job,
    "--digest",
    &digest,
    "--host",
    host,
  ];
  let report = over_ssh(approver, &words, b"")?;
  let object: ErrorObject = serde_json::from_str(one_line(report.err.as_deref())?)?;
  if report.exit != Exit::Refused || object.kind() != ErrorKind::SignatureRefused {
    return Err(format!("the grant was not refused for its signature: {report:?}").into());
  }
  parked_digest(&parked.approver).map(drop)
}

/// The acceptance test AT-81f8306a.122, for AC-81f8306a.31: a grant signed
/// with another key than the policy's gets signature_refused, and the job
/// stays parked.
#[test]
fn a_grant_signed_with_another_key_is_refused_and_the_job_stays_parked() {
  let parked = parked("cli-approve-key").unwrap();
  let other = parked.home.dir.path().join("other.key");
  make_key(&other);
  let approver = Ssh {
    key: other,
    ..parked.approver.clone()
  };
  refused_for_its_signature(&parked, &approver, HOST).unwrap();
}

/// The acceptance test AT-81f8306a.123, for AC-81f8306a.31: a grant that
/// names another host than the policy's gets signature_refused, because its
/// signature covers the host that --host names, and the job stays parked.
#[test]
fn a_grant_that_names_another_host_is_refused_and_the_job_stays_parked() {
  let parked = parked("cli-approve-host").unwrap();
  refused_for_its_signature(&parked, &parked.approver, "another-host").unwrap();
}
