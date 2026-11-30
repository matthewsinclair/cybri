//! AT-3ee0736f.1: on SIGTERM or SIGINT, cybrid serve accepts no new
//! connection. A call in progress gets its answer, and a wait in progress
//! ends at once with host_stopping. A call that comes on an open connection
//! after the stop starts gets host_stopping too. Then each connection
//! closes, and cybrid exits 0. A second cybrid then takes the same state
//! directory.
//!
//! AT-3ee0736f.2: a job that runs at the stop runs on to its verdict, and
//! the next cybrid gives its result.
//!
//! Each test starts this crate's binary as `cybrid serve <policy file>`, as
//! the leader of a process group of its own, and sends the signal to that
//! group, as launchd does at a stop and a terminal does at ctrl-c. So a
//! job's cymgr runs on only when it has left cybrid's group. A test that
//! needs its own lines on a connection writes them itself, after a `hello`
//! through fatline's client, and reads each answer within the tests'
//! patience. The home, the daemon, the client, and the calls are support's.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::slice;

use cybrisvcs::fatline::client::{Client, ClientError};
use cybrisvcs::fatline::lines::{Received, read_message};
use cybrisvcs::fatline::testing::client_peer;
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::model::calls::Wait;
use cybrisvcs::model::event::EventKind;
use cybrisvcs::model::ids::JobId;
use cybrisvcs::model::lens::LensName;
use cybrisvcs::model::state::JobState;
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::model::work::Seconds;
use cybrisvcs::wire::envelope::{Id, Message, Outcome, Request};
use cybrisvcs::wire::error::ErrorKind;
use cybrisvcs::wire::line::encode_line;
use cybrisvcs::wire::method::Method;

use crate::support::calls::{result, submit};
use crate::support::{Daemon, Fallible, Gate, Home, PATIENCE, client, holding, until, wait_all};

/// A connection to the home's cybrid, after its `hello`, on which the test
/// writes its own lines and reads each answer. A read waits at most the
/// tests' patience, so a cybrid that sends no line fails the test.
fn greeted(home: &Home) -> Fallible<UnixStream> {
  let stream = UnixStream::connect(&home.socket)?;
  let said_hello = Client::over(stream.try_clone()?, &client_peer())?;
  drop(said_hello);
  stream.set_read_timeout(Some(PATIENCE))?;
  Ok(stream)
}

/// The line of a call with the id `id` and no params.
fn bare(id: u64, method: Method) -> Fallible<Vec<u8>> {
  Ok(encode_line(&Message::Request(Request::bare(
    Id::Num(id),
    method,
  )))?)
}

/// The line of a wait with the id `id` until each of the jobs has ended.
/// Its bound is twice the tests' patience. At its bound, a wait of a host
/// that stops gives host_stopping too, so a wait that the stop does not end
/// must fail at the read of its answer, which waits for the patience alone.
fn wait_line(id: u64, jobs: &[JobId]) -> Fallible<Vec<u8>> {
  let wait = Wait {
    bound: Seconds(PATIENCE.as_secs().saturating_mul(2)),
    ..wait_all(jobs)
  };
  let request = Request::new(Id::Num(id), Method::Wait, &wait)?;
  Ok(encode_line(&Message::Request(request))?)
}

/// The next answer on the stream: the id that it answers, and its outcome.
fn answer(reader: &mut impl BufRead) -> Fallible<(Option<Id>, Outcome)> {
  match read_message(reader)? {
    Received::Message(Message::Response(response)) => {
      Ok((response.id().cloned(), response.outcome().clone()))
    }
    other => Err(format!("cybrid sent no answer: {other:?}").into()),
  }
}

/// Checks that the next answer on the stream is `host_stopping`, for the
/// call with the id `id`.
fn host_stopping(reader: &mut impl BufRead, id: u64) -> Fallible<()> {
  let (answered, outcome) = answer(reader)?;
  assert_eq!(answered, Some(Id::Num(id)), "{outcome:?}");
  assert!(
    matches!(&outcome, Outcome::Error(error) if error.kind() == ErrorKind::HostStopping),
    "call {id} did not get host_stopping: {outcome:?}"
  );
  Ok(())
}

/// What cybrid writes on the connection until it closes it.
fn rest(mut stream: &UnixStream) -> Fallible<Vec<u8>> {
  let mut rest = Vec::new();
  stream.read_to_end(&mut rest)?;
  Ok(rest)
}

/// Checks that a new client of the home's cybrid gets no answer: the
/// socket refuses it, or its stream closes, or it fails. An answer, eg
/// `host_stopping` to its `hello`, would mean that cybrid took the
/// connection after the stop began.
fn unanswered(home: &Home) {
  let late = client(home).map(|_| "an answer to hello");
  assert!(
    !matches!(late, Ok(_) | Err(ClientError::Refused(_))),
    "a client got an answer after the stop began: {late:?}"
  );
}

#[test]
fn at_sigterm_and_then_at_sigint_cybrid_closes_each_open_connection_takes_no_new_one_and_exits_0() {
  let home = Home::new("stop-idle").unwrap();
  for (signal, log) in [("TERM", "term.log"), ("INT", "int.log")] {
    let mut daemon = Daemon::start_leader(&home, log).unwrap();
    let open = greeted(&home).unwrap();

    daemon.signal_group(signal).unwrap();
    assert_eq!(rest(&open).unwrap(), b"", "SIG{signal}");
    unanswered(&home);
    let status = daemon.exited().unwrap();
    assert_eq!(
      status.code(),
      Some(0),
      "SIG{signal}: {status}: {}",
      daemon.said().unwrap()
    );
  }
}

#[test]
fn a_wait_in_progress_at_the_stop_ends_with_host_stopping_and_so_does_each_call_after_it() {
  let home = Home::new("stop-wait").unwrap();
  let state = StateDir::new(&home.state_dir);
  let gate = Gate::new(home.dir.path()).unwrap();
  let mut daemon = Daemon::start_leader(&home, "cybrid.log").unwrap();
  let mut submitter = client(&home).unwrap();
  let work = home.work(&[("hold", &[gate.path()], None)]).unwrap();
  let job = submit(&mut submitter, "r1", work).unwrap();
  holding(&state, &job).unwrap();
  drop(submitter);

  // One write puts three calls on the stream: facts, a wait for the held
  // job, and facts again. The answer to the first means that cybrid has
  // read the write, and its thread goes on to the wait with no read
  // between. The signal comes after the test reads that answer and starts
  // kill, so the wait is in progress at the stop.
  let (first, waits, after) = (1, 2, 3);
  let mut stream = greeted(&home).unwrap();
  let calls = [
    bare(first, Method::Facts).unwrap(),
    wait_line(waits, slice::from_ref(&job)).unwrap(),
    bare(after, Method::Facts).unwrap(),
  ]
  .concat();
  stream.write_all(&calls).unwrap();
  let mut reader = BufReader::new(&stream);
  let (answered, outcome) = answer(&mut reader).unwrap();
  assert_eq!(answered, Some(Id::Num(first)));
  assert!(matches!(outcome, Outcome::Result(_)), "{outcome:?}");

  daemon.signal_group("TERM").unwrap();
  host_stopping(&mut reader, waits).unwrap();
  host_stopping(&mut reader, after).unwrap();
  assert!(matches!(read_message(&mut reader).unwrap(), Received::End));
  let status = daemon.exited().unwrap();
  assert_eq!(
    status.code(),
    Some(0),
    "{status}: {}",
    daemon.said().unwrap()
  );

  gate.open();
  until(&state, &job, |kind| {
    matches!(kind, EventKind::JobEnded { .. })
  })
  .unwrap();
}

#[test]
fn a_job_that_runs_at_the_stop_runs_on_to_its_verdict_and_the_next_cybrid_gives_its_result() {
  let home = Home::new("stop-job").unwrap();
  let state = StateDir::new(&home.state_dir);
  let gate = Gate::new(home.dir.path()).unwrap();
  let mut first = Daemon::start_leader(&home, "first.log").unwrap();
  let mut submitter = client(&home).unwrap();
  let steps: &[(&str, &[&str], Option<LensName>)] = &[
    ("hold", &[gate.path()], None),
    ("pass", &[], Some(LensName::Tap)),
  ];
  let job = submit(&mut submitter, "r1", home.work(steps).unwrap()).unwrap();
  holding(&state, &job).unwrap();
  drop(submitter);

  first.signal_group("INT").unwrap();
  let status = first.exited().unwrap();
  assert_eq!(
    status.code(),
    Some(0),
    "{status}: {}",
    first.said().unwrap()
  );
  gate.open();
  until(&state, &job, |kind| {
    matches!(kind, EventKind::JobEnded { .. })
  })
  .unwrap();

  let _second = Daemon::start_leader(&home, "second.log").unwrap();
  let mut later = client(&home).unwrap();
  let end = result(&mut later, &job).unwrap();
  assert_eq!(end.state, JobState::Ended, "{end:?}");
  assert_eq!(end.verdict, Some(Verdict::Pass), "{end:?}");
}
