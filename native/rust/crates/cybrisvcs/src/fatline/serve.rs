//! The server's side of cybrid's local socket.
//!
//! cybrid accepts each connection and gives it to [`serve`], which serves it
//! on a thread of its own while fewer connections are open than the host's
//! policy allows. On each connection the first call is `hello`, which fixes
//! the [`Caller`] while the connection is open. After it, serve reads one
//! request line, gives the call to the function of [`Answer`] for its
//! method, and writes one response line, one call at a time.
//!
//! A host with a mirror answers the tree methods too: [`Answer::mirror`]
//! gives the [`Mirror`], and the answer to `hello` names `tree.have` and
//! `tree.put` only then. On a host with no mirror, a call to either gets
//! `method_not_found`.
//!
//! serve refuses these, each with its error object:
//!
//! - a call before `hello` (`hello_required`), and a second `hello`
//!   (`invalid_request`);
//! - a line over the limit (`line_too_long`), after which it reads the next
//!   line;
//! - a line that is not a message (`parse_error` or `invalid_request`), and
//!   a response from a client (`invalid_request`);
//! - a method that it does not answer (`method_not_found`), and params that
//!   do not fit their method (`invalid_params`);
//! - from the policy's approver, each method but hello and the approvals
//!   (`approvals_only`), and from each other caller, an approval
//!   (`not_approver`);
//! - a connection over the cap (`busy`): one error line with no id, and then
//!   the stream closes;
//! - each request that it reads after a graceful stop began
//!   (`host_stopping`).
//!
//! cybrid begins a graceful stop with [`Stop::begin`], at SIGTERM or SIGINT.
//! From then on, serve takes no new connection. The read side of each
//! connection that waits for a line is shut, so that connection closes. A
//! connection with a call in progress gives the call its answer, answers
//! each line that is then on its stream with `host_stopping`, and closes.
//! From the stop, a read waits at most [`DRAIN_WAIT`], and each answer goes
//! out whole. serve returns when each connection has closed.
//!
//! The error for a line that serve could not read as a request has no id.
//! serve does not answer a notification, because JSON-RPC forbids it, and no
//! method of the protocol is one. A [`Refusal`] from [`Answer`] goes on the
//! wire as the error object of its kind, with its message, its next step,
//! and its fields as the detail.
//!
//! serve uses std only. cybrid owns the socket: its path, its modes, and its
//! listener.

use std::collections::BTreeMap;
use std::io::{self, BufReader};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fatline::lines::{
  Received, read_message, set_read_wait, shut_already, timed_out, write_line,
};
use crate::model::calls::{
  ApprovalGrant, Approvals, Caller, Cancelled, JobNow, JobRef, JobView, LogView, LogsOf, Submit,
  Submitted, Wait, Waited,
};
use crate::model::facts::Facts;
use crate::model::ids::{IdError, IdentityName};
use crate::model::jobs::{Jobs, JobsOf};
use crate::model::refusal::Refusal;
use crate::model::result::{JobResult, JobStatus};
use crate::model::tree::{Held, Receipt, TreeHave, TreePut};
use crate::wire::envelope::{Id, Message, Request, Response};
use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::hello::{self, Hello, Peer};
use crate::wire::line::{EncodeError, encode_line, error_line};
use crate::wire::method::{Method, Reach};
use crate::wire::version::CURRENT;

/// What cybrid answers: the admission of a caller at `hello`, and one
/// function for each method that serve answers after it. cc's facade
/// implements it.
///
/// serve gives each function the caller that `hello` fixed. Each function
/// gives its result, or a [`Refusal`] that says why the host does not do
/// what the call asks.
pub trait Answer: Sync {
  /// Admits the caller at `hello`, or refuses it, eg an identity that the
  /// host's policy does not have. It gives the caller that serve fixes for
  /// the connection: an identity that is the policy's approver is admitted
  /// as [`Caller::Approver`]. serve fixes no caller that this refuses.
  fn admit(&self, caller: &Caller) -> Result<Caller, Refusal>;

  /// `facts`: the host's facts.
  fn facts(&self, caller: &Caller) -> Result<Facts, Refusal>;

  /// `config`: the policy in effect for the caller, with names only: its
  /// ceiling, its secrets' names, the lanes, and each project of its grant
  /// with each verb's class, wait, lens, secrets, and arguments. The
  /// approver gets `approvals_only`.
  fn config(&self, caller: &Caller) -> Result<crate::model::config::Config, Refusal>;

  /// `submit`: takes work, and gives the job that runs it.
  fn submit(&self, caller: &Caller, submit: Submit) -> Result<Submitted, Refusal>;

  /// `wait`: waits until the jobs end as the call says, or its bound passes.
  fn wait(&self, caller: &Caller, wait: Wait) -> Result<Waited, Refusal>;

  /// `status`: each task of a job and where it stands, within the budget.
  fn status(&self, caller: &Caller, view: JobView) -> Result<JobStatus, Refusal>;

  /// `result`: a job's verdict and what it rests on, within the budget. For
  /// a job that has not ended, it is the view so far, with a null verdict.
  fn result(&self, caller: &Caller, view: JobView) -> Result<JobResult, Refusal>;

  /// `logs`: lines of one stream of a task's log, through a lens, within
  /// the budget.
  fn logs(&self, caller: &Caller, logs: LogsOf) -> Result<LogView, Refusal>;

  /// `cancel`: stops a job, and returns when the cancel is on disk. A
  /// cancel of a queued job takes it from the queue, and each of its tasks
  /// ends as not run.
  fn cancel(&self, caller: &Caller, cancel: JobRef) -> Result<Cancelled, Refusal>;

  /// `jobs`: the jobs that the caller may see, as `status` lets it see
  /// them, with what each job and each task of a live job uses, and what
  /// the host and cybrid use, within the budget.
  fn jobs(&self, caller: &Caller, jobs: JobsOf) -> Result<Jobs, Refusal>;

  /// `approvals.list`: each job that waits for the human's grant, for the
  /// approver alone.
  fn approvals_list(&self, caller: &Caller) -> Result<Approvals, Refusal>;

  /// `approvals.grant`: lets a parked job run, for the approver alone, when
  /// the grant names the digest of its work and carries the approver key's
  /// signature. It gives the job and where it stands once the grant is on
  /// disk.
  fn approvals_grant(&self, caller: &Caller, grant: ApprovalGrant) -> Result<JobNow, Refusal>;

  /// The host's mirror, which answers the tree methods. A host with no
  /// mirror answers neither, so the answer to `hello` does not name them.
  fn mirror(&self) -> Option<&dyn Mirror> {
    None
  }
}

/// What the host's mirror answers: the tree methods. The mirror is the store
/// of each project's objects that a job's workspace is cloned from. serve
/// gives each function the caller that `hello` fixed, so a transfer belongs
/// to the caller that began it. cc's facade implements it on a host that has
/// a mirror.
pub trait Mirror: Sync {
  /// `tree.have`: each revision of the call that the mirror holds, in the
  /// call's order.
  fn have(&self, caller: &Caller, have: TreeHave) -> Result<Held, Refusal>;

  /// `tree.put`: takes one chunk of a bundle, and gives what the host holds
  /// of the bundle.
  fn put(&self, caller: &Caller, put: TreePut) -> Result<Receipt, Refusal>;
}

/// How serve runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
  /// The host's program, which the answer to `hello` names.
  pub host: Peer,
  /// The most connections open at one time. The host's policy sets it.
  pub max_connections: usize,
}

/// A failure that serve cannot send to a client. serve gives it to cybrid
/// instead.
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
  /// A connection's stream failed, so the connection closed.
  #[error("connection's stream failed, so connection closed: {0}")]
  Stream(#[source] io::Error),
  /// No thread could start for a connection, so it closed with no answer.
  #[error("no thread could start for a connection, so it closed with no answer: {0}")]
  Spawn(#[source] io::Error),
  /// An answer could not go on a line, and nor could the error in its
  /// place, so the connection closed.
  #[error("answer could not go on a line, so connection closed: {0}")]
  Encode(#[source] EncodeError),
  /// At the stop, the read side of a connection could not be shut, so the
  /// connection closes only when its client closes it.
  #[error(
    "at the stop, the read side of a connection could not be shut, so it closes only when its client closes it: {0}"
  )]
  Shut(#[source] io::Error),
}

/// Serves each connection from `incoming` on a thread of its own, while
/// fewer than [`Config::max_connections`] are open. A connection over the
/// cap gets one `busy` error line, with no id, and then its stream closes. A
/// connection's place under the cap is free before its stream closes, so a
/// client that sees its stream close can connect again at once.
///
/// serve gives `report` each failure that it cannot send to a client. It
/// returns when `incoming` ends, or at the first error from `incoming`,
/// after each connection that it serves has closed. So cybrid decides which
/// errors of its listener end serve. It is [`serve_until`] with a stop that
/// never begins.
pub fn serve<I>(
  incoming: I,
  answer: &dyn Answer,
  config: &Config,
  report: &(dyn Fn(ServeError) + Sync),
) -> io::Result<()>
where
  I: IntoIterator<Item = io::Result<UnixStream>>,
{
  serve_until(incoming, answer, config, report, &Stop::new())
}

/// Serves as [`serve`] does, until the graceful stop begins. After
/// [`Stop::begin`], serve takes no connection from `incoming`: it drops the
/// next one that comes, then drops `incoming`, and returns when each
/// connection that it serves has closed. So after the begin, cybrid wakes
/// serve's accept with a connection of its own. An `incoming` that owns its
/// listener closes the listener when serve drops it, so a client that
/// connects after that is refused at once.
pub fn serve_until<I>(
  incoming: I,
  answer: &dyn Answer,
  config: &Config,
  report: &(dyn Fn(ServeError) + Sync),
  stop: &Stop,
) -> io::Result<()>
where
  I: IntoIterator<Item = io::Result<UnixStream>>,
{
  let open = AtomicUsize::new(0);
  thread::scope(|scope| {
    for stream in incoming {
      let stream = stream?;
      if stop.begun() {
        break;
      }
      if open.load(Ordering::SeqCst) >= config.max_connections {
        if let Err(error) = refuse_busy(&stream, config) {
          report(error);
        }
        continue;
      }
      let slot = Slot::take(&open);
      let watched = stop.watch(stream);
      let spawned = thread::Builder::new()
        .name("fatline".to_owned())
        .spawn_scoped(scope, move || {
          let outcome = connection(&watched, answer, config);
          // The place is free before the stream closes.
          drop(slot);
          drop(watched);
          if let Err(error) = outcome {
            report(error);
          }
        });
      if let Err(error) = spawned {
        report(ServeError::Spawn(error));
      }
    }
    Ok(())
  })
}

/// How long a read waits for a line once the stop has begun. A line that is
/// on the stream comes at once, so the wait is short, and a connection
/// whose client sends no line for this long closes. Only the read waits
/// so: each answer goes out whole, by a write that blocks.
pub const DRAIN_WAIT: Duration = Duration::from_millis(10);

/// The graceful stop of serve. cybrid makes one, gives it to
/// [`serve_until`], and begins it at SIGTERM or SIGINT.
#[derive(Debug, Default)]
pub struct Stop {
  watch: Mutex<Watch>,
}

/// What the stop holds: whether it has begun, and each connection that
/// waits for a line.
#[derive(Debug, Default)]
struct Watch {
  /// Whether the stop has begun.
  begun: bool,
  /// The number that the next connection gets.
  next: u64,
  /// Each connection that waits for a line, by its number. The stop shuts
  /// the read side of each, so its read ends.
  waiting: BTreeMap<u64, Arc<UnixStream>>,
}

impl Stop {
  /// A stop that has not begun.
  pub fn new() -> Self {
    Self::default()
  }

  /// Begins the stop. From then on, serve takes no new connection, and it
  /// answers each request that it reads with `host_stopping`. The read side
  /// of each connection that waits for a line is shut, so that connection
  /// closes. A connection with a call in progress closes when it has given
  /// the call its answer and has answered each line that is then on its
  /// stream. The stop gives `report` each read side that it could not
  /// shut. A connection whose client closed needs no shut, because its
  /// read gives the end, so its shutdown's error is no failure. A second
  /// begin does nothing.
  pub fn begin(&self, report: &(dyn Fn(ServeError) + Sync)) {
    let failed: Vec<io::Error> = {
      let mut watch = self.lock();
      if watch.begun {
        return;
      }
      watch.begun = true;
      watch
        .waiting
        .values()
        .filter_map(|stream| stream.shutdown(Shutdown::Read).err())
        .filter(|error| !shut_already(error))
        .collect()
    };
    for error in failed {
      report(ServeError::Shut(error));
    }
  }

  /// Whether the stop has begun.
  pub fn begun(&self) -> bool {
    self.lock().begun
  }

  /// Watches a connection that serve takes, until the connection ends.
  fn watch(&self, stream: UnixStream) -> Watched<'_> {
    let mut watch = self.lock();
    let number = watch.next;
    watch.next = number.wrapping_add(1);
    Watched {
      stop: self,
      number,
      stream: Arc::new(stream),
    }
  }

  fn lock(&self) -> MutexGuard<'_, Watch> {
    self.watch.lock().unwrap_or_else(PoisonError::into_inner)
  }
}

/// A connection that the stop watches. When it is dropped, the stop forgets
/// it, and its stream closes.
struct Watched<'a> {
  stop: &'a Stop,
  number: u64,
  stream: Arc<UnixStream>,
}

impl Watched<'_> {
  /// The connection's stream.
  fn stream(&self) -> &UnixStream {
    &self.stream
  }

  /// The connection waits for its next line. Before the stop, the stop
  /// holds the connection, so that the stop can shut its read side. After
  /// the stop began, the connection drains: each read waits at most
  /// [`DRAIN_WAIT`], so it reads only the lines that are on its stream. A
  /// stream whose client closed needs no wait, because its reads do not
  /// wait. Its writes still block, so each answer goes out whole. Gives
  /// whether it drains.
  fn waits(&self) -> io::Result<bool> {
    let mut watch = self.stop.lock();
    if !watch.begun {
      watch.waiting.insert(self.number, Arc::clone(&self.stream));
      return Ok(false);
    }
    drop(watch);
    set_read_wait(&self.stream, Some(DRAIN_WAIT))?;
    Ok(true)
  }

  /// The connection's read gave a line, or it ended, so the stop no longer
  /// holds the connection. Gives whether the stop has begun.
  fn reads(&self) -> bool {
    let mut watch = self.stop.lock();
    watch.waiting.remove(&self.number);
    watch.begun
  }
}

impl Drop for Watched<'_> {
  fn drop(&mut self) {
    self.stop.lock().waiting.remove(&self.number);
  }
}

/// The methods that serve answers for `caller` on this host, in the order
/// of [`Method::ALL`]. The answer to `hello` names them. The tree methods
/// are among them only when the host has a mirror. Each is among them only
/// when the caller reaches it: the policy's approver reaches hello and the
/// approvals alone, and each other caller reaches each method but the
/// approvals.
pub fn served(answer: &dyn Answer, caller: &Caller) -> Vec<Method> {
  Method::ALL
    .into_iter()
    .filter(|method| reached(caller, *method).is_ok() && route_on(answer, *method).is_some())
    .collect()
}

/// Whether `caller` reaches `method`, or the refusal that it gets: the
/// policy's approver reaches hello and the approvals alone, and each other
/// caller reaches each method but the approvals, which [`Method::reach`]
/// gives to the human alone. It is serve's one home of that rule: serve
/// checks each call by it, and the answer to `hello` names no method that it
/// refuses. A host checks the caller of an approval again.
fn reached(caller: &Caller, method: Method) -> Result<(), Refusal> {
  let approval = method.reach() == Reach::Human;
  match caller {
    Caller::Approver(_) if approval || method == Method::Hello => Ok(()),
    Caller::Approver(_) => Err(Refusal::ApprovalsOnly { method }),
    Caller::Local | Caller::Agent(_) if approval => Err(Refusal::NotApprover {}),
    Caller::Local | Caller::Agent(_) => Ok(()),
  }
}

/// One connection's place under the cap. Dropping it frees the place.
struct Slot<'a>(&'a AtomicUsize);

impl Slot<'_> {
  /// Takes a place under the cap.
  fn take(open: &AtomicUsize) -> Slot<'_> {
    open.fetch_add(1, Ordering::SeqCst);
    Slot(open)
  }
}

impl Drop for Slot<'_> {
  fn drop(&mut self) {
    self.0.fetch_sub(1, Ordering::SeqCst);
  }
}

/// Serves one connection until its stream ends. After the stop began, each
/// request gets `host_stopping`, and the connection ends when it has
/// answered each line on its stream.
fn connection(
  watched: &Watched<'_>,
  answer: &dyn Answer,
  config: &Config,
) -> Result<(), ServeError> {
  let stream = watched.stream();
  let mut reader = BufReader::new(stream);
  let mut writer = stream;
  let mut caller = None;
  loop {
    let drains = watched.waits().map_err(ServeError::Stream)?;
    let read = read_message(&mut reader);
    let stopping = watched.reads();
    let line = match read {
      // A connection that drains has answered each line on its stream: its
      // read waited for DRAIN_WAIT, and no line came.
      Err(error) if drains && timed_out(&error) => return Ok(()),
      Err(error) => return Err(ServeError::Stream(error)),
      Ok(Received::End) => return Ok(()),
      Ok(Received::Refused(error)) => no_id_line(error.to_error_object())?,
      Ok(Received::Message(Message::Request(request))) => {
        let outcome = if stopping {
          Err(refusal_object(&Refusal::HostStopping {}))
        } else {
          respond(&mut caller, answer, config, &request)
        };
        answer_line(request.id(), outcome)?
      }
      Ok(Received::Message(Message::Response(_))) => no_id_line(response_from_client())?,
      // JSON-RPC forbids an answer to a notification.
      Ok(Received::Message(Message::Notification(_))) => continue,
    };
    write_line(&mut writer, &line).map_err(ServeError::Stream)?;
  }
}

/// The outcome of one request: its result, or its error object. `caller` is
/// none until `hello` fixes it. From then on, a method that the caller does
/// not reach gets its refusal before any route.
fn respond(
  caller: &mut Option<Caller>,
  answer: &dyn Answer,
  config: &Config,
  request: &Request,
) -> Result<Value, ErrorObject> {
  if let (Some(fixed), Some(method)) = (caller.as_ref(), request.known_method()) {
    reached(fixed, method).map_err(|refusal| refusal_object(&refusal))?;
  }
  let route = request
    .known_method()
    .and_then(|method| route_on(answer, method))
    .ok_or_else(|| not_answered(request))?;
  match route {
    Route::Hello if caller.is_some() => Err(hello_again()),
    Route::Hello => {
      let (result, fixed) = greet(answer, config, request)?;
      *caller = Some(fixed);
      Ok(result)
    }
    Route::Call(handler) => handler(answer, greeted(caller.as_ref(), request)?, request),
    Route::Tree(mirror, handler) => handler(mirror, greeted(caller.as_ref(), request)?, request),
  }
}

/// The caller that `hello` fixed, or `hello_required` before it.
fn greeted<'c>(caller: Option<&'c Caller>, request: &Request) -> Result<&'c Caller, ErrorObject> {
  caller.ok_or_else(|| hello::hello_required(request.method()))
}

/// What serve does with a method that it answers.
enum Route<'a> {
  /// `hello`, which serve answers itself.
  Hello,
  /// A call, which a function of [`Answer`] answers.
  Call(Handler),
  /// A tree method, which a function of the host's [`Mirror`] answers.
  Tree(&'a dyn Mirror, TreeHandler),
}

/// A function that answers one method, with the caller that `hello` fixed.
type Handler = fn(&dyn Answer, &Caller, &Request) -> Result<Value, ErrorObject>;

/// A function that answers one tree method, with the caller that `hello`
/// fixed.
type TreeHandler = fn(&dyn Mirror, &Caller, &Request) -> Result<Value, ErrorObject>;

/// The route of each method that serve answers on this host. A tree method
/// has a route only when the host has a mirror. The match names each
/// method, so a method that the protocol adds needs a choice here.
fn route_on(answer: &dyn Answer, method: Method) -> Option<Route<'_>> {
  let route = match method {
    Method::Hello => Route::Hello,
    Method::Facts => Route::Call(|answer, caller, request| {
      call(request, |_: Option<NoParams>| answer.facts(caller))
    }),
    Method::Config => Route::Call(|answer, caller, request| {
      call(request, |_: Option<NoParams>| answer.config(caller))
    }),
    Method::Submit => {
      Route::Call(|answer, caller, request| call(request, |submit| answer.submit(caller, submit)))
    }
    Method::Wait => {
      Route::Call(|answer, caller, request| call(request, |wait| answer.wait(caller, wait)))
    }
    Method::Status => {
      Route::Call(|answer, caller, request| call(request, |view| answer.status(caller, view)))
    }
    Method::Result => {
      Route::Call(|answer, caller, request| call(request, |view| answer.result(caller, view)))
    }
    Method::Logs => {
      Route::Call(|answer, caller, request| call(request, |logs| answer.logs(caller, logs)))
    }
    Method::Cancel => {
      Route::Call(|answer, caller, request| call(request, |cancel| answer.cancel(caller, cancel)))
    }
    Method::Jobs => {
      Route::Call(|answer, caller, request| call(request, |jobs| answer.jobs(caller, jobs)))
    }
    Method::TreeHave => Route::Tree(answer.mirror()?, |mirror, caller, request| {
      call(request, |have| mirror.have(caller, have))
    }),
    Method::TreePut => Route::Tree(answer.mirror()?, |mirror, caller, request| {
      call(request, |put| mirror.put(caller, put))
    }),
    Method::ApprovalsList => Route::Call(|answer, caller, request| {
      call(request, |_: Option<NoParams>| answer.approvals_list(caller))
    }),
    Method::ApprovalsGrant => Route::Call(|answer, caller, request| {
      call(request, |grant| answer.approvals_grant(caller, grant))
    }),
  };
  Some(route)
}

/// The params of a method that takes none: no params, or an empty object.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoParams {}

/// Reads a request's params in the shape `P`, gives them to `function`, and
/// puts its result in JSON. A refusal becomes its error object.
fn call<P, R>(
  request: &Request,
  function: impl FnOnce(P) -> Result<R, Refusal>,
) -> Result<Value, ErrorObject>
where
  P: DeserializeOwned,
  R: Serialize,
{
  let params = request.params_as::<P>()?;
  let result = function(params).map_err(|refusal| refusal_object(&refusal))?;
  json(&result)
}

/// Answers `hello`: checks the caller's version, and asks [`Answer::admit`]
/// to admit the caller that the hello names. serve fixes the caller that
/// the admission gives, and the answer names the methods that serve answers
/// for it.
fn greet(
  answer: &dyn Answer,
  config: &Config,
  request: &Request,
) -> Result<(Value, Caller), ErrorObject> {
  let greeting = request.params_as::<Hello>()?;
  hello::talks(CURRENT, &greeting)?;
  let identity = greeting
    .identity
    .as_deref()
    .map(IdentityName::parse)
    .transpose()
    .map_err(|error| not_a_name(&error))?;
  let named = Caller::named(identity);
  let caller = answer
    .admit(&named)
    .map_err(|refusal| refusal_object(&refusal))?;
  let ok = hello::answer(CURRENT, &config.host, &served(answer, &caller), &greeting)?;
  Ok((json(&ok)?, caller))
}

/// A value in JSON, or the `internal` error in place of a value that JSON
/// does not take.
fn json<T: Serialize>(value: &T) -> Result<Value, ErrorObject> {
  serde_json::to_value(value).map_err(|error| unsendable(&EncodeError::Json(error)))
}

/// A refusal's error object: its kind, its message, its next step, and its
/// fields as the detail. It is the one home of that form, so a test's host
/// made by hand refuses as cybrid serve does.
pub(crate) fn refusal_object(refusal: &Refusal) -> ErrorObject {
  match serde_json::to_value(refusal) {
    Ok(detail) => {
      ErrorObject::new(refusal.kind(), refusal.to_string(), refusal.next()).with_detail(detail)
    }
    Err(error) => unsendable(&EncodeError::Json(error)),
  }
}

/// The error for an identity at `hello` that is not a name.
fn not_a_name(error: &IdError) -> ErrorObject {
  ErrorObject::new(
    ErrorKind::InvalidParams,
    format!("identity that hello names is not a name: {error}"),
    "name an identity as the host's policy names it",
  )
}

/// The error for a second `hello` on a connection, whose caller is fixed.
fn hello_again() -> ErrorObject {
  let hello = Method::Hello.as_str();
  ErrorObject::new(
    ErrorKind::InvalidRequest,
    format!("{hello} came again, and this connection's caller is fixed"),
    format!("open a new connection to call {hello} again"),
  )
}

/// The error for a method that serve does not answer. It does not repeat a
/// name that the protocol does not have, because a client can send any
/// text.
fn not_answered(request: &Request) -> ErrorObject {
  let message = match request.known_method() {
    Some(method) => format!("this host does not answer {}", method.as_str()),
    None => "protocol has no method of that name".to_owned(),
  };
  ErrorObject::new(
    ErrorKind::MethodNotFound,
    message,
    format!(
      "call a method that the answer to {} names",
      Method::Hello.as_str()
    ),
  )
}

/// The error for a response from a client: the host sends no requests, so
/// a client has none to answer.
fn response_from_client() -> ErrorObject {
  ErrorObject::new(
    ErrorKind::InvalidRequest,
    "client sent a response, and host sends no requests",
    "send the host requests only",
  )
}

/// The `internal` error in place of an answer that cannot go on a line.
fn unsendable(error: &EncodeError) -> ErrorObject {
  let next = match error {
    EncodeError::TooLong { .. } => "call again with a smaller budget",
    EncodeError::Json(_) | EncodeError::NotObject => {
      "tell the host's owner: the host made an answer that the wire does not take"
    }
  };
  ErrorObject::new(
    ErrorKind::Internal,
    format!("answer could not go on a line: {error}"),
    next,
  )
}

/// The line that answers a request. An answer that cannot go on a line has
/// an `internal` error with the same id in its place, so each request gets
/// one answer.
fn answer_line(id: &Id, outcome: Result<Value, ErrorObject>) -> Result<Vec<u8>, ServeError> {
  let line = match outcome {
    Ok(result) => Response::ok(id.clone(), &result)
      .and_then(|response| encode_line(&Message::Response(response))),
    Err(error) => error_line(Some(id.clone()), error),
  };
  line
    .or_else(|error| error_line(Some(id.clone()), unsendable(&error)))
    .map_err(ServeError::Encode)
}

/// The line of an error with no id: the answer to a line that serve could
/// not read as a request, and to a connection over the cap.
fn no_id_line(error: ErrorObject) -> Result<Vec<u8>, ServeError> {
  error_line(None, error).map_err(ServeError::Encode)
}

/// Writes the `busy` error, with no id, on a connection over the cap. The
/// stream closes when serve drops it.
fn refuse_busy(stream: &UnixStream, config: &Config) -> Result<(), ServeError> {
  let busy = ErrorObject::new(
    ErrorKind::Busy,
    format!(
      "host has {} connections open, as many as its policy allows",
      config.max_connections
    ),
    "connect again later",
  );
  let line = no_id_line(busy)?;
  let mut writer = stream;
  write_line(&mut writer, &line).map_err(ServeError::Stream)
}

#[cfg(test)]
mod tests;
