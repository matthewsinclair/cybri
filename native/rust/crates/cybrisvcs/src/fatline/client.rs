//! The client's side of fatline: it reaches a cybrid, says `hello`, and
//! calls one method at a time.
//!
//! An [`Endpoint`] names a cybrid: the socket of the cybrid on this host, or
//! a cybrid on another host through ssh, with an agent's key, where the
//! key's forced command is `cybrid bridge`. The client says `hello` first,
//! in this build's version, and keeps the host's answer. Its hello holds
//! nothing that an agent chose, and it sends no other line until the
//! answer to hello is whole and valid, within the endpoint's
//! [`Endpoint::hello_wait`]: [`HELLO_WAIT`], or [`APPROVER_HELLO_WAIT`] for an
//! ssh that may first ask the human for the key's passphrase. So a peer that
//! is not a cybrid gets that one line and no more. A call names a method
//! that the answer names. For each call the client sends one request line
//! and reads one response line, through [`lines`](crate::fatline::lines),
//! and gives the result in its shape. It reports each failure by its kind:
//! see [`ClientError`]. A client of [`Client::connect_traced`] also writes
//! each line of its session to a [`Trace`].
//!
//! The link stays live. After hello, the client reads each answer within
//! the call's own bound and [`ANSWER_MARGIN`]: a wait's bound for a wait,
//! and none for the other calls. A host that gives no answer in that time
//! ends the call with [`ClientError::NoAnswerWithin`], and the client sends
//! nothing more, so a job of the call goes on on its host. Through ssh, the
//! client also gives ssh its keepalive, [`SERVER_ALIVE_INTERVAL_S`] and
//! [`SERVER_ALIVE_COUNT_MAX`], so ssh ends a session whose link broke with
//! no close message, and the client reads the end of its stream.

use std::env;
use std::ffi::OsString;
use std::io::{self, BufReader};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fatline::bridge::REMOTE_COMMAND;
use crate::fatline::lines::{
  Received, SendError, peer_closed, read_message, set_read_wait, timed_out, write_message,
};
use crate::fatline::trace::{READ, SENT, Tee, Trace};
use crate::wire::envelope::{Id, Message, Outcome, Request, ResultError};
use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::hello::{Hello, HelloOk, Peer};
use crate::wire::line::{DecodeError, EncodeError};
use crate::wire::method::Method;
use crate::wire::socket::{HOME_VAR, STATE_HOME_VAR, SocketPathError, socket_path};
use crate::wire::version::CURRENT;

/// The longest that the client waits for the host's answer to `hello`. A
/// peer that does not answer in time ends the client's attempt.
pub const HELLO_WAIT: Duration = Duration::from_secs(30);

/// The longest that the approver's ssh waits for the answer to `hello`,
/// which comes once the human has typed the key's passphrase (hv's decision
/// 96).
pub const APPROVER_HELLO_WAIT: Duration = Duration::from_secs(120);

/// The variable and value that keep an OpenSSH program from asking through
/// an askpass program: ssh, and ssh-keygen when it signs, ask the human at
/// the terminal for a key's passphrase.
pub const NO_ASKPASS: (&str, &str) = ("SSH_ASKPASS_REQUIRE", "never");

/// The variable that names the socket of an ssh agent. Each OpenSSH program
/// that fatline starts, ssh and ssh-keygen, runs with it taken out of its
/// environment, so neither takes a key from an agent: each uses the one key
/// file that it names. ssh also takes `-o IdentityAgent=none` from
/// [`Ssh::args`], so no config of its own names an agent either.
pub const NO_AGENT: &str = "SSH_AUTH_SOCK";

/// The most that the client waits for an answer after `hello`, beyond the
/// call's own bound. A call with no bound of its own, eg `status` or a chunk
/// of a send, has this margin alone, so it holds the host's slowest answer
/// of that kind: the last chunk of a send, which the host verifies and
/// fetches into its mirror before it answers.
pub const ANSWER_MARGIN: Duration = Duration::from_secs(120);

/// ssh's `ServerAliveInterval`: after this many seconds with no data from
/// the host, ssh asks the host's sshd for an answer, inside the session.
pub const SERVER_ALIVE_INTERVAL_S: u32 = 15;

/// ssh's `ServerAliveCountMax`: after this many asks in a row with no
/// answer, ssh ends the session. With [`SERVER_ALIVE_INTERVAL_S`], a link
/// that broke with no close message ends in about 45 s.
pub const SERVER_ALIVE_COUNT_MAX: u32 = 3;

/// The exit status of ssh when ssh itself failed, eg on a refused host key.
const SSH_FAILED: i32 = 255;

/// The longest that the client waits for ssh to exit after its session
/// ended, to read its exit status.
const REAP_WAIT: Duration = Duration::from_secs(2);

/// Where a cybrid listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
  /// The socket of the cybrid on this host, at this path. The path comes
  /// from [`socket_path`], as cybrid's
  /// does.
  Socket(PathBuf),
  /// A cybrid on another host, through ssh.
  Ssh(Ssh),
}

impl Endpoint {
  /// The endpoint as the approver's verbs reach it: an ssh that may ask the
  /// human at the terminal for the key's passphrase (hv's decision 96).
  pub fn for_approver(&self) -> Endpoint {
    match self {
      Endpoint::Socket(path) => Endpoint::Socket(path.clone()),
      Endpoint::Ssh(ssh) => Endpoint::Ssh(Ssh {
        asks_passphrase: true,
        ..ssh.clone()
      }),
    }
  }

  /// How long a connection waits for the answer to `hello`: an ssh that may
  /// ask for a passphrase waits while the human types it.
  pub fn hello_wait(&self) -> Duration {
    match self {
      Endpoint::Ssh(ssh) if ssh.asks_passphrase => APPROVER_HELLO_WAIT,
      _ => HELLO_WAIT,
    }
  }
}

/// A cybrid on another host, through ssh with an agent's key. The host's
/// line for the key runs `cybrid bridge --identity <name>` in the place of
/// the remote command that the client names, which is `false`.
///
/// It is the one home of an ssh endpoint's destination, key, and known
/// hosts file: the command line builds one from its flags, and a file that a
/// person writes, eg cybri mcp's host list, reads into one. A file names
/// those three alone: its program is the system's ssh, and it asks for no
/// passphrase.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ssh {
  /// The program: `ssh`, which the system's `PATH` finds. A test can name
  /// another one.
  #[serde(skip_deserializing, default = "system_ssh")]
  pub program: PathBuf,
  /// The destination, with its user, eg `agent@host`.
  pub destination: String,
  /// The agent's private key: an absolute path.
  pub key: PathBuf,
  /// The known hosts file that holds the host's key: an absolute path.
  pub known_hosts: PathBuf,
  /// Whether ssh may ask the human at the terminal for the key's passphrase,
  /// as only the approver's verbs do.
  #[serde(skip_deserializing)]
  pub asks_passphrase: bool,
}

/// The system's ssh, which `PATH` finds.
fn system_ssh() -> PathBuf {
  PathBuf::from("ssh")
}

impl Ssh {
  /// The system's ssh, to `destination`, with the agent's key and the known
  /// hosts file that holds the host's key.
  pub fn new(destination: &str, key: &Path, known_hosts: &Path) -> Ssh {
    Ssh {
      program: system_ssh(),
      destination: destination.to_owned(),
      key: key.to_owned(),
      known_hosts: known_hosts.to_owned(),
      asks_passphrase: false,
    }
  }

  /// The arguments that the client gives ssh. ssh reads no config file, so
  /// only these arguments count. It opens no terminal on the host, takes no
  /// escape, and asks nothing, but for an ssh that may ask for its key's
  /// passphrase: that one asks at the terminal, and offers the public key
  /// alone, so it never asks for a password of the host. It offers the one
  /// key, with no agent. It
  /// checks the host's key strictly against the one known hosts file. It
  /// keeps the link live with [`SERVER_ALIVE_INTERVAL_S`] and
  /// [`SERVER_ALIVE_COUNT_MAX`]. After `--` and the destination, it names
  /// the remote command `false`.
  pub fn args(&self) -> Vec<OsString> {
    let asking = if self.asks_passphrase {
      "PreferredAuthentications=publickey"
    } else {
      "BatchMode=yes"
    };
    let mut args: Vec<OsString> = [
      "-F",
      "/dev/null",
      "-T",
      "-e",
      "none",
      "-o",
      asking,
      "-o",
      "IdentitiesOnly=yes",
      "-o",
      "IdentityAgent=none",
      "-i",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.push(self.key.clone().into_os_string());
    for option in [
      "StrictHostKeyChecking=yes",
      "GlobalKnownHostsFile=/dev/null",
    ] {
      args.push(OsString::from("-o"));
      args.push(OsString::from(option));
    }
    let mut known_hosts = OsString::from("UserKnownHostsFile=");
    known_hosts.push(&self.known_hosts);
    args.push(OsString::from("-o"));
    args.push(known_hosts);
    for option in [
      format!("ServerAliveInterval={SERVER_ALIVE_INTERVAL_S}"),
      format!("ServerAliveCountMax={SERVER_ALIVE_COUNT_MAX}"),
    ] {
      args.push(OsString::from("-o"));
      args.push(OsString::from(option));
    }
    args.push(OsString::from("--"));
    args.push(OsString::from(&self.destination));
    args.push(OsString::from(REMOTE_COMMAND));
    args
  }

  /// Refuses a key or a known hosts file that ssh would not take as it is.
  fn check(&self) -> Result<(), ClientError> {
    for (what, path) in [("key", &self.key), ("known hosts file", &self.known_hosts)] {
      if !plain(path) {
        return Err(ClientError::SshPath {
          what,
          path: path.clone(),
        });
      }
    }
    Ok(())
  }

  /// The command that starts ssh for this endpoint: its program, its
  /// arguments, and its environment, with no stdin and no stdout yet. It
  /// takes [`NO_AGENT`] out of the environment. An ssh that may ask for its
  /// key's passphrase gets [`NO_ASKPASS`], so it asks the human at the
  /// terminal, never an askpass program.
  pub(crate) fn command(&self) -> Command {
    let mut command = Command::new(&self.program);
    command
      .args(self.args())
      .env_remove(NO_AGENT)
      .envs(self.asks_passphrase.then_some(NO_ASKPASS));
    command
  }

  /// Starts ssh, says `hello` through it as `peer`, and waits at most
  /// `wait` for the answer. Each line of the session goes to `trace`, when
  /// there is one.
  fn connect(
    &self,
    peer: &Peer,
    wait: Duration,
    trace: Option<Trace>,
  ) -> Result<Client, ClientError> {
    self.check()?;
    let (ours, theirs) = UnixStream::pair().map_err(ClientError::Stream)?;
    let input = OwnedFd::from(theirs.try_clone().map_err(ClientError::Stream)?);
    // The command is a temporary, so it drops its copies of the child's
    // ends of the pair as soon as ssh starts. Then the client reads the end
    // of its stream when ssh exits.
    let mut child = self
      .command()
      .stdin(Stdio::from(input))
      .stdout(Stdio::from(OwnedFd::from(theirs)))
      .spawn()
      .map_err(|error| ClientError::Spawn {
        program: self.program.clone(),
        error,
      })?;
    match Client::greet(ours, peer, Some(wait), trace) {
      Ok(mut client) => {
        client.child = Some(child);
        Ok(client)
      }
      Err(error) => Err(self.ended(&mut child, error)),
    }
  }

  /// The failure of a session that gave no answer to `hello`. A failure of
  /// ssh itself has ssh's exit status, 255, and ssh's own words are on
  /// stderr. A session that ended first with another status had no cybrid
  /// bridge: the client knows that status, and not why.
  fn ended(&self, child: &mut Child, error: ClientError) -> ClientError {
    let closed = match &error {
      ClientError::Closed => true,
      ClientError::Stream(error) => peer_closed(error),
      _ => false,
    };
    if !closed {
      stop(child);
      return error;
    }
    match reap(child) {
      Some(SSH_FAILED) => ClientError::SshFailed {
        destination: self.destination.clone(),
        status: SSH_FAILED,
      },
      Some(status) => ClientError::NoBridge {
        destination: self.destination.clone(),
        status,
      },
      None => error,
    }
  }
}

/// True for a path that ssh takes as it is: absolute, and with no white
/// space, which splits a known hosts option, and no `%`, `$`, quote, or
/// backslash, which ssh reads as a token or a quote.
fn plain(path: &Path) -> bool {
  path.is_absolute()
    && path.to_str().is_some_and(|text| {
      !text
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '%' | '$' | '"' | '\'' | '\\'))
    })
}

/// The exit status of ssh after its session ended, within [`REAP_WAIT`]. An
/// ssh that has not exited by then is stopped, and has no status.
fn reap(child: &mut Child) -> Option<i32> {
  let until = Instant::now() + REAP_WAIT;
  loop {
    match child.try_wait() {
      Ok(Some(status)) => return status.code(),
      Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(10)),
      Ok(None) => break,
      Err(error) => {
        eprintln!("fatline: cannot read the status of ssh: {error}");
        break;
      }
    }
  }
  stop(child);
  None
}

/// Kills ssh and reaps it. It has no caller to give an error to, so it
/// reports one on stderr.
fn stop(child: &mut Child) {
  if let Err(error) = child.kill() {
    eprintln!("fatline: cannot stop ssh: {error}");
    return;
  }
  if let Err(error) = child.wait() {
    eprintln!("fatline: cannot reap ssh: {error}");
  }
}

/// Why the client did not get a call's result.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
  /// The client could not reach the cybrid at the endpoint.
  #[error("cannot reach cybrid at {}: {error}", .path.display())]
  Connect {
    /// The socket's path.
    path: PathBuf,
    /// Why the client could not reach it.
    #[source]
    error: io::Error,
  },
  /// The host refused the call or the connection, with this error object.
  #[error("host refused: {} ({})", .0.message(), .0.kind().as_str())]
  Refused(ErrorObject),
  /// The host speaks a version that this build cannot talk to.
  #[error("host speaks a version that this build cannot talk to: {}", .0.message())]
  Version(ErrorObject),
  /// The host's answer to `hello` does not name the method for this
  /// connection's caller, so the client sent nothing.
  #[error("host's hello does not name {} for this caller", .0.as_str())]
  NotServed(Method),
  /// The stream closed before the host answered.
  #[error("stream closed before host answered")]
  Closed,
  /// The host answered another id.
  #[error("host answered id {got:?}, and call has id {sent:?}")]
  OtherId {
    /// The call's id.
    sent: Id,
    /// The id of the answer.
    got: Option<Id>,
  },
  /// The host sent a line that the client cannot read: a line over the
  /// limit, or a line that is not a message.
  #[error("host sent a line that client cannot read: {0}")]
  Unreadable(#[source] DecodeError),
  /// The host sent a request or a notification where a response was due.
  #[error("host sent a request or a notification, and a response was due")]
  NotResponse,
  /// The call does not go on a line, eg params over the line limit, so the
  /// client sent nothing.
  #[error("call does not go on a line, so client sent nothing: {0}")]
  Encode(#[source] EncodeError),
  /// The result does not fit its shape.
  #[error("result does not fit its shape: {0}")]
  Shape(#[source] serde_json::Error),
  /// The stream failed.
  #[error("stream failed: {0}")]
  Stream(#[source] io::Error),
  /// The host gave no answer to `hello` within the wait.
  #[error("host gave no answer to hello within {waited_ms} ms")]
  NoAnswer {
    /// The wait, in milliseconds.
    waited_ms: u128,
  },
  /// After `hello`, the host gave no answer to a call within the call's
  /// bound and [`ANSWER_MARGIN`], so the client takes the link as broken and
  /// ends the call. It sends nothing more, eg no cancel, so a job of the
  /// call goes on on its host.
  #[error(
    "host gave no answer to {} within {waited_ms} ms, so client takes link as broken; a job of that call continues on its host",
    .method.as_str()
  )]
  NoAnswerWithin {
    /// The call's method.
    method: Method,
    /// The wait: the call's bound and the margin, in milliseconds.
    waited_ms: u128,
  },
  /// The ssh session ended before an answer to `hello`, with a status of
  /// ssh other than 255, so no cybrid bridge answered. The client knows
  /// that and the status, and not which cause it was: the agent's key has
  /// no forced command on that host, so ssh ran the remote command `false`,
  /// or the key's command did not start.
  #[error(
    "no cybrid bridge answered on {destination}: session ended before an answer to hello, with status {status} of ssh, so agent's key has no forced command on that host, or its command did not start"
  )]
  NoBridge {
    /// The destination.
    destination: String,
    /// ssh's exit status.
    status: i32,
  },
  /// ssh itself failed, eg on a host key that the known hosts file does not
  /// hold. ssh's own words are on stderr.
  #[error("ssh to {destination} failed with status {status}, and its words are on stderr")]
  SshFailed {
    /// The destination.
    destination: String,
    /// ssh's exit status.
    status: i32,
  },
  /// The client could not start ssh.
  #[error("cannot start {}: {error}", .program.display())]
  Spawn {
    /// The program.
    program: PathBuf,
    /// Why it could not start.
    #[source]
    error: io::Error,
  },
  /// A path of the ssh endpoint is not one that ssh takes as it is, so the
  /// client started nothing.
  #[error(
    "{what} {} is not a path that ssh takes as it is: it must be absolute, with no white space, %, $, quote, or backslash",
    .path.display()
  )]
  SshPath {
    /// What the path is.
    what: &'static str,
    /// The path.
    path: PathBuf,
  },
}

/// A connection to one cybrid, after `hello`.
pub struct Client {
  connection: Connection,
  host: HelloOk,
  /// ssh, for a cybrid through ssh. The client stops it when it is dropped.
  child: Option<Child>,
}

impl Drop for Client {
  fn drop(&mut self) {
    if let Some(child) = &mut self.child {
      stop(child);
    }
  }
}

impl Client {
  /// Reaches the cybrid at the endpoint, and says `hello` as `peer`. It
  /// waits at most [`Endpoint::hello_wait`] for the answer.
  pub fn connect(endpoint: &Endpoint, peer: &Peer) -> Result<Client, ClientError> {
    Client::connect_within(endpoint, peer, endpoint.hello_wait())
  }

  /// As [`Client::connect`], with a wait of its own for the answer to
  /// `hello`.
  pub fn connect_within(
    endpoint: &Endpoint,
    peer: &Peer,
    wait: Duration,
  ) -> Result<Client, ClientError> {
    Client::open(endpoint, peer, wait, None)
  }

  /// As [`Client::connect`], and each line of the session, its hello first,
  /// goes to `trace` as it goes on the stream: see
  /// [`trace`](crate::fatline::trace).
  pub fn connect_traced(
    endpoint: &Endpoint,
    peer: &Peer,
    trace: Trace,
  ) -> Result<Client, ClientError> {
    Client::open(endpoint, peer, endpoint.hello_wait(), Some(trace))
  }

  /// Reaches the cybrid at the endpoint, says `hello` as `peer`, and waits
  /// at most `wait` for the answer, with the trace if there is one.
  fn open(
    endpoint: &Endpoint,
    peer: &Peer,
    wait: Duration,
    trace: Option<Trace>,
  ) -> Result<Client, ClientError> {
    match endpoint {
      Endpoint::Socket(path) => {
        let stream = UnixStream::connect(path).map_err(|error| ClientError::Connect {
          path: path.clone(),
          error,
        })?;
        Client::greet(stream, peer, Some(wait), trace)
      }
      Endpoint::Ssh(ssh) => ssh.connect(peer, wait, trace),
    }
  }

  /// Says `hello` as `peer` on a stream that is open to a cybrid. A host
  /// that speaks a version that this build cannot talk to gives
  /// [`ClientError::Version`].
  pub fn over(stream: UnixStream, peer: &Peer) -> Result<Client, ClientError> {
    Client::greet(stream, peer, None, None)
  }

  /// Says `hello` as `peer` on the stream, and waits at most `wait` for the
  /// answer, if a wait is given. The stream's own wait comes back after the
  /// answer. Each line of the session goes to `trace`, when there is one.
  fn greet(
    stream: UnixStream,
    peer: &Peer,
    wait: Option<Duration>,
    trace: Option<Trace>,
  ) -> Result<Client, ClientError> {
    let before = stream.read_timeout().map_err(ClientError::Stream)?;
    if let Some(wait) = wait {
      set_read_wait(&stream, Some(wait)).map_err(ClientError::Stream)?;
    }
    let from_host = stream.try_clone().map_err(ClientError::Stream)?;
    let mut connection = Connection {
      reader: BufReader::new(Tee::new(from_host, trace.clone(), READ)),
      writer: Tee::new(stream, trace, SENT),
      last: 0,
      margin: ANSWER_MARGIN,
    };
    let greeting = Hello {
      proto: CURRENT,
      peer: peer.clone(),
      identity: None,
    };
    // The wait for hello's answer is the stream's, set above.
    let answer = connection
      .exchange(Method::Hello, Some(&json(&greeting)?), None)
      .map_err(|error| match error {
        ClientError::Refused(object) if object.kind() == ErrorKind::ProtoVersion => {
          ClientError::Version(object)
        }
        ClientError::Stream(error) if timed_out(&error) => ClientError::NoAnswer {
          waited_ms: wait.unwrap_or_default().as_millis(),
        },
        other => other,
      })?;
    let host = serde_json::from_value(answer).map_err(ClientError::Shape)?;
    set_read_wait(connection.writer.stream(), before).map_err(ClientError::Stream)?;
    Ok(Client {
      connection,
      host,
      child: None,
    })
  }

  /// The host's answer to `hello`: its version, its program, and the
  /// methods that it answers.
  pub fn host(&self) -> &HelloOk {
    &self.host
  }

  /// Calls a method with its params, and gives the result in the shape `R`.
  /// The client waits for the answer for [`ANSWER_MARGIN`].
  pub fn call<P: Serialize, R: DeserializeOwned>(
    &mut self,
    method: Method,
    params: &P,
  ) -> Result<R, ClientError> {
    self.call_bounded(method, params, Duration::ZERO)
  }

  /// As [`Client::call`], for a call that can take up to `bound` at the
  /// host, eg a `wait` for its bound: the client waits for the answer for
  /// `bound` and [`ANSWER_MARGIN`].
  pub fn call_bounded<P: Serialize, R: DeserializeOwned>(
    &mut self,
    method: Method,
    params: &P,
    bound: Duration,
  ) -> Result<R, ClientError> {
    self.check_served(method)?;
    let within = bound.saturating_add(self.connection.margin);
    let result = self
      .connection
      .exchange(method, Some(&json(params)?), Some(within))?;
    serde_json::from_value(result).map_err(ClientError::Shape)
  }

  /// Calls a method that takes no params, and gives the result in the shape
  /// `R`. The client waits for the answer for [`ANSWER_MARGIN`].
  pub fn call_bare<R: DeserializeOwned>(&mut self, method: Method) -> Result<R, ClientError> {
    self.check_served(method)?;
    let within = self.connection.margin;
    let result = self.connection.exchange(method, None, Some(within))?;
    serde_json::from_value(result).map_err(ClientError::Shape)
  }

  /// The client with another margin in the place of [`ANSWER_MARGIN`], for a
  /// test that must not wait two minutes for a host that gives no answer.
  #[cfg(test)]
  pub(crate) fn with_answer_margin(mut self, margin: Duration) -> Client {
    self.connection.margin = margin;
    self
  }

  /// Refuses a method that the host's answer to `hello` does not name. Each
  /// call does so, and a caller that does work before a call, eg signs a
  /// grant, does so first.
  pub fn check_served(&self, method: Method) -> Result<(), ClientError> {
    if self.host.methods.iter().any(|name| name == method.as_str()) {
      Ok(())
    } else {
      Err(ClientError::NotServed(method))
    }
  }
}

/// The streams of a connection, each through its tee, the id of its last
/// call, and the margin of each answer after `hello`.
struct Connection {
  reader: BufReader<Tee>,
  writer: Tee,
  /// The id of the last call: `hello` has the id 1.
  last: u64,
  /// The wait for an answer beyond a call's bound: [`ANSWER_MARGIN`].
  margin: Duration,
}

impl Connection {
  /// Sends one request for the method, with its params if it takes any, and
  /// reads the answer: the result, or the host's error object. With
  /// `within`, the answer must come within that time, or the call ends with
  /// [`ClientError::NoAnswerWithin`]; with none, the stream's own wait holds.
  fn exchange(
    &mut self,
    method: Method,
    params: Option<&Value>,
    within: Option<Duration>,
  ) -> Result<Value, ClientError> {
    self.last += 1;
    let id = Id::Num(self.last);
    let request = match params {
      Some(params) => Request::new(id.clone(), method, params).map_err(ClientError::Encode)?,
      None => Request::bare(id.clone(), method),
    };
    match write_message(&mut self.writer, &Message::Request(request)) {
      Ok(()) => {}
      Err(SendError::Encode(error)) => return Err(ClientError::Encode(error)),
      Err(SendError::Io(error)) => return Err(self.after_failed_write(error)),
    }
    if let Some(within) = within {
      set_read_wait(self.writer.stream(), Some(within)).map_err(ClientError::Stream)?;
    }
    let received = read_message(&mut self.reader).map_err(|error| match within {
      Some(within) if timed_out(&error) => ClientError::NoAnswerWithin {
        method,
        waited_ms: within.as_millis(),
      },
      _ => ClientError::Stream(error),
    })?;
    let response = match received {
      Received::Message(Message::Response(response)) => response,
      Received::Message(_) => return Err(ClientError::NotResponse),
      Received::Refused(error) => return Err(ClientError::Unreadable(error)),
      Received::End => return Err(ClientError::Closed),
    };
    // An error with no id refuses the line or the connection, eg busy.
    let answers = match response.id() {
      Some(got) => *got == id,
      None => matches!(response.outcome(), Outcome::Error(_)),
    };
    if !answers {
      return Err(ClientError::OtherId {
        sent: id,
        got: response.id().cloned(),
      });
    }
    response
      .into_result::<Value>()
      .map_err(|error| match error {
        ResultError::Remote(object) => ClientError::Refused(object),
        ResultError::Shape(error) => ClientError::Shape(error),
      })
  }

  /// The failure of a write. When the host closed the stream, the client
  /// reads one line more, because the host may have said why first, eg busy.
  /// [`closed_write`] gives the failure from that read.
  fn after_failed_write(&mut self, error: io::Error) -> ClientError {
    if !peer_closed(&error) {
      return ClientError::Stream(error);
    }
    closed_write(error, read_message(&mut self.reader))
  }
}

/// The failure of a write to a stream that the host closed, from the one
/// read after it. The end is [`ClientError::Closed`], and the host's refusal,
/// eg busy, is [`ClientError::Refused`]. Each other read keeps the write's
/// error: a read that failed, a line that is not a message, and a message
/// that is not a refusal.
fn closed_write(error: io::Error, read: io::Result<Received>) -> ClientError {
  match read {
    Ok(Received::End) => ClientError::Closed,
    Ok(Received::Message(Message::Response(response))) => match response.into_result::<Value>() {
      Err(ResultError::Remote(object)) => ClientError::Refused(object),
      Ok(_) | Err(ResultError::Shape(_)) => ClientError::Stream(error),
    },
    Ok(Received::Refused(_) | Received::Message(_)) => ClientError::Stream(error),
    Err(_) => ClientError::Stream(error),
  }
}

/// A value in JSON, for the params of a call.
fn json<T: Serialize>(value: &T) -> Result<Value, ClientError> {
  serde_json::to_value(value).map_err(|error| ClientError::Encode(EncodeError::Json(error)))
}

/// The path of cybrid's socket from this process's own environment: the
/// [`socket_path`] of [`STATE_HOME_VAR`] and [`HOME_VAR`]. cybrid, cybri's
/// command line, and its MCP server each call it. It is fatline's, because
/// wire does no I/O.
pub fn socket_path_from_env() -> Result<PathBuf, SocketPathError> {
  socket_path(
    env::var_os(STATE_HOME_VAR).as_deref(),
    env::var_os(HOME_VAR).as_deref(),
  )
}

#[cfg(test)]
mod tests;
