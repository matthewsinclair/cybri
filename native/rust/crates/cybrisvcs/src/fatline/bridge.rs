//! The bridge: `cybrid bridge --identity <name>`, the forced command of an
//! agent's ssh key.
//!
//! sshd runs the bridge in the place of the remote command that the client
//! names, which is `false`, and gives that command in
//! `SSH_ORIGINAL_COMMAND`. A key with no forced command runs `false`, which
//! reads no line, so no protocol line reaches a shell. The bridge takes a
//! session whose `SSH_ORIGINAL_COMMAND` is exactly `false`, and refuses each
//! other session.
//!
//! The bridge connects to the local cybrid's socket, and relays protocol
//! lines between its stdio and the socket, each line whole. Each `hello`
//! that it passes to the socket names the identity of its forced command,
//! so each call through the bridge carries that identity, and a client's
//! `hello` that names one is refused. A line that the bridge cannot pass
//! gets its error with no id, and the bridge reads the next line. It starts
//! no other program.
//!
//! A refusal before the relay is one error line with no id on the bridge's
//! output, and the bridge then connects to no socket.

use std::ffi::{OsStr, OsString};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::fatline::lines::{LineRead, peer_closed, read_line, shut_already, write_line};
use crate::model::ids::{IdError, IdentityName};
use crate::model::refusal::INTERNAL_NEXT;
use crate::wire::envelope::{Message, Request};
use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::hello::Hello;
use crate::wire::line::{DecodeError, decode_line, encode_line, error_line};
use crate::wire::method::Method;
use crate::wire::socket::{HOME_VAR, STATE_HOME_VAR, SocketPathError, socket_path};

/// The flag that names the identity of the forced command.
pub const IDENTITY: &str = "--identity";

/// The remote command that cybri's client names. sshd gives it to the
/// forced command as `SSH_ORIGINAL_COMMAND`.
pub const REMOTE_COMMAND: &str = "false";

/// The name that stands for the host's own user in a comlog. No agent has
/// it.
const LOCAL: &str = crate::model::calls::LOCAL;

/// Why the bridge's arguments are not `--identity <name>`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ArgsError {
  /// No `--identity` came.
  #[error("no {IDENTITY} came")]
  NoIdentity,
  /// `--identity` came with no name after it, or an empty one.
  #[error("{IDENTITY} came with no name")]
  NoName,
  /// `--identity` came twice.
  #[error("{IDENTITY} came twice")]
  Twice,
  /// An argument that the bridge does not take.
  #[error("bridge takes no argument {0:?}")]
  Unknown(String),
  /// An argument is not UTF-8 text.
  #[error("argument is not UTF-8 text")]
  NotText,
  /// The name is not a name of an identity.
  #[error("{IDENTITY} names no identity: {0}")]
  Name(#[from] IdError),
  /// The name stands for the host's own user.
  #[error("{IDENTITY} names {LOCAL}, which stands for the host's own user")]
  Local,
}

/// Why the bridge does not take a session.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
  /// The session names no remote command.
  #[error("session names no remote command")]
  NotSet,
  /// The session names an empty remote command.
  #[error("session names an empty remote command")]
  Empty,
  /// The session names a remote command that is not `false`.
  #[error("session names a remote command that is not {REMOTE_COMMAND}")]
  Other,
}

/// Why the bridge ended with a failure.
#[derive(Debug, thiserror::Error)]
pub enum BridgeError {
  /// The bridge refused the session before the relay, and its output has
  /// this error object.
  #[error("bridge refused session: {}", .0.message())]
  Refused(ErrorObject),
  /// A stream failed: the client's, the socket's, or the bridge's output.
  #[error("bridge stream failed: {0}")]
  Stream(#[from] io::Error),
}

/// What the bridge reads from its environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
  /// `SSH_ORIGINAL_COMMAND`: the remote command that the client named.
  pub original_command: Option<OsString>,
  /// `XDG_STATE_HOME`, for the socket's path.
  pub xdg_state_home: Option<OsString>,
  /// `HOME`, for the socket's path.
  pub home: Option<OsString>,
}

impl Env {
  /// The bridge's environment, from the variables that sshd gave it.
  pub fn read() -> Env {
    Env {
      original_command: std::env::var_os("SSH_ORIGINAL_COMMAND"),
      xdg_state_home: std::env::var_os(STATE_HOME_VAR),
      home: std::env::var_os(HOME_VAR),
    }
  }
}

/// The identity of the forced command, from the bridge's arguments after
/// `cybrid bridge`: `--identity <name>` once, and nothing else.
pub fn identity_of(args: &[OsString]) -> Result<IdentityName, ArgsError> {
  let mut name = None;
  let mut args = args.iter();
  while let Some(arg) = args.next() {
    let arg = arg.to_str().ok_or(ArgsError::NotText)?;
    if arg != IDENTITY {
      return Err(ArgsError::Unknown(arg.to_owned()));
    }
    let value = args.next().ok_or(ArgsError::NoName)?;
    let value = value.to_str().ok_or(ArgsError::NotText)?;
    if value.is_empty() {
      return Err(ArgsError::NoName);
    }
    if name.replace(value).is_some() {
      return Err(ArgsError::Twice);
    }
  }
  let name = name.ok_or(ArgsError::NoIdentity)?;
  let identity = IdentityName::parse(name)?;
  if identity.is_local() {
    return Err(ArgsError::Local);
  }
  Ok(identity)
}

/// Takes a session whose remote command is exactly `false`, and refuses
/// each other session.
pub fn check_session(original_command: Option<&OsStr>) -> Result<(), SessionError> {
  match original_command {
    None => Err(SessionError::NotSet),
    Some(command) if command.is_empty() => Err(SessionError::Empty),
    Some(command) if command == REMOTE_COMMAND => Ok(()),
    Some(_) => Err(SessionError::Other),
  }
}

/// Runs the bridge on its arguments and its environment, with the client
/// on `input` and `output`. It checks the arguments and the session, then
/// connects to the local cybrid's socket and relays lines until the host's
/// side ends. A refusal writes its error line on `output` and connects to
/// no socket.
pub fn run<R, W>(args: &[OsString], env: &Env, input: R, mut output: W) -> Result<(), BridgeError>
where
  R: Read + Send + 'static,
  W: Write + Send + 'static,
{
  let identity = match identity_of(args) {
    Ok(identity) => identity,
    Err(error) => return refuse(&mut output, not_its_command(&error)),
  };
  if let Err(error) = check_session(env.original_command.as_deref()) {
    return refuse(&mut output, not_its_session(&error));
  }
  let path = match socket_path(env.xdg_state_home.as_deref(), env.home.as_deref()) {
    Ok(path) => path,
    Err(error) => return refuse(&mut output, no_socket_path(&error)),
  };
  let socket = match UnixStream::connect(&path) {
    Ok(socket) => socket,
    Err(error) => return refuse(&mut output, no_cybrid(&error)),
  };
  relay(identity, input, output, socket)
}

/// Relays lines between the client and the socket, until the host's side
/// ends. Lines from the client go to the socket on a thread of its own, so a
/// line that the host does not answer, eg a notification, stalls nothing.
/// When the client's side ends, the bridge ends its writes to the socket,
/// and the host then ends its side. When the host closed first, that thread
/// ends with no failure.
fn relay<R, W>(
  identity: IdentityName,
  input: R,
  output: W,
  socket: UnixStream,
) -> Result<(), BridgeError>
where
  R: Read + Send + 'static,
  W: Write + Send + 'static,
{
  let output = Arc::new(Mutex::new(output));
  let from_host = BufReader::new(socket.try_clone()?);
  let to_host = {
    let output = Arc::clone(&output);
    thread::Builder::new()
      .name("bridge-up".to_owned())
      .spawn(move || upstream(&identity, BufReader::new(input), socket, &output))?
  };
  downstream(from_host, &output)?;
  if to_host.is_finished() {
    match to_host.join() {
      Ok(result) => result?,
      Err(_) => {
        return Err(io::Error::other("bridge's thread for client's lines failed").into());
      }
    }
  }
  Ok(())
}

/// The lines from the client, to the socket. Each `hello` names the bridge's
/// identity on its way. A line that the bridge cannot pass gets its error
/// with no id on the client's output. A host that closed ends the writes with
/// no failure: its side's end then ends the bridge, as at each end.
fn upstream<R: BufRead, W: Write>(
  identity: &IdentityName,
  mut input: R,
  mut socket: UnixStream,
  output: &Mutex<W>,
) -> io::Result<()> {
  loop {
    let for_host = match read_line(&mut input)? {
      LineRead::End => return end_writes(&socket),
      LineRead::TooLong { len } => {
        to_client(output, &DecodeError::TooLong { len }.to_error_object())?;
        None
      }
      LineRead::Line(line) => match decode_line(&line) {
        Err(error) => {
          to_client(output, &error.to_error_object())?;
          None
        }
        Ok(Message::Request(request)) if request.known_method() == Some(Method::Hello) => {
          match with_identity(&request, identity) {
            Ok(hello) => Some(hello),
            Err(error) => {
              answer(output, &request, error)?;
              None
            }
          }
        }
        Ok(_) => Some(whole(line)),
      },
    };
    if let Some(line) = for_host {
      match write_line(&mut socket, &line) {
        Ok(()) => {}
        Err(error) if peer_closed(&error) => return Ok(()),
        Err(error) => return Err(error),
      }
    }
  }
}

/// The lines from the host, to the client. A line that is not a message
/// that the bridge can pass gets an internal error with no id.
fn downstream<R: BufRead, W: Write>(mut from_host: R, output: &Mutex<W>) -> io::Result<()> {
  loop {
    match read_line(&mut from_host)? {
      LineRead::End => return Ok(()),
      LineRead::TooLong { len } => {
        to_client(output, &host_fault(&DecodeError::TooLong { len }))?;
      }
      LineRead::Line(line) => match decode_line(&line) {
        Ok(_) => pass(output, &whole(line))?,
        Err(error) => to_client(output, &host_fault(&error))?,
      },
    }
  }
}

/// The line of a client's `hello` with the bridge's identity in it. A
/// `hello` that names an identity, or whose params are not a hello's, gets
/// `invalid_params`.
fn with_identity(request: &Request, identity: &IdentityName) -> Result<Vec<u8>, ErrorObject> {
  let greeting: Hello = request.params_as()?;
  if greeting.identity.is_some() {
    return Err(ErrorObject::new(
      ErrorKind::InvalidParams,
      "hello names an identity, and through bridge, key's forced command names it",
      "say hello with no identity",
    ));
  }
  let named = Hello {
    identity: Some(identity.as_str().to_owned()),
    ..greeting
  };
  let request = Request::new(request.id().clone(), Method::Hello, &named)
    .map_err(|error| internal(&format!("hello does not go on a line: {error}")))?;
  encode_line(&Message::Request(request))
    .map_err(|error| internal(&format!("hello does not go on a line: {error}")))
}

/// Ends the bridge's writes to the host. A host that has ended its side
/// already needs no end, so the error that its socket gives then (see
/// `shut_already`) is no failure.
fn end_writes(socket: &UnixStream) -> io::Result<()> {
  match socket.shutdown(Shutdown::Write) {
    Err(error) if shut_already(&error) => Ok(()),
    ended => ended,
  }
}

/// A line's bytes with its newline.
fn whole(mut line: Vec<u8>) -> Vec<u8> {
  line.push(b'\n');
  line
}

/// Writes a refusal's error line on the output, and gives the refusal.
fn refuse<W: Write>(output: &mut W, error: ErrorObject) -> Result<(), BridgeError> {
  let line =
    error_line(None, error.clone()).map_err(|encode| io::Error::other(encode.to_string()))?;
  write_line(output, &line)?;
  Err(BridgeError::Refused(error))
}

/// Writes an error with no id on the client's output.
fn to_client<W: Write>(output: &Mutex<W>, error: &ErrorObject) -> io::Result<()> {
  let line =
    error_line(None, error.clone()).map_err(|encode| io::Error::other(encode.to_string()))?;
  pass(output, &line)
}

/// Writes the error that answers a request on the client's output.
fn answer<W: Write>(output: &Mutex<W>, request: &Request, error: ErrorObject) -> io::Result<()> {
  let line = error_line(Some(request.id().clone()), error)
    .map_err(|encode| io::Error::other(encode.to_string()))?;
  pass(output, &line)
}

/// Writes a whole line on the client's output, one line at a time.
fn pass<W: Write>(output: &Mutex<W>, line: &[u8]) -> io::Result<()> {
  let mut output = output
    .lock()
    .map_err(|_| io::Error::other("bridge's output failed on another thread"))?;
  write_line(&mut *output, line)
}

/// The error for arguments that are not `--identity <name>`: a fault of the
/// key's forced command, so of the host.
fn not_its_command(error: &ArgsError) -> ErrorObject {
  ErrorObject::new(
    ErrorKind::Internal,
    format!("key's forced command is not cybrid bridge {IDENTITY} <name>: {error}"),
    "tell the host's owner: the key's forced command names one identity that the host's policy has",
  )
}

/// The error for a session that the bridge does not take.
fn not_its_session(error: &SessionError) -> ErrorObject {
  ErrorObject::new(
    ErrorKind::InvalidRequest,
    format!("bridge takes only a session whose remote command is {REMOTE_COMMAND}: {error}"),
    format!("connect with the remote command {REMOTE_COMMAND}, as cybri's client does"),
  )
}

/// The error for a host whose socket has no path.
fn no_socket_path(error: &SocketPathError) -> ErrorObject {
  internal(&format!("host's socket has no path: {error}"))
}

/// The error for a host whose cybrid does not listen at its socket. The
/// message does not name the path, which is the host's own.
fn no_cybrid(error: &io::Error) -> ErrorObject {
  internal(&format!(
    "host's cybrid does not listen at its socket: {error}"
  ))
}

/// The error for a line from the host that the bridge cannot pass.
fn host_fault(error: &DecodeError) -> ErrorObject {
  internal(&format!(
    "host sent a line that bridge cannot pass: {error}"
  ))
}

/// An `internal` error, with the step to take next, which the host's own
/// internal error gives too: [`INTERNAL_NEXT`].
fn internal(what: &str) -> ErrorObject {
  ErrorObject::new(ErrorKind::Internal, what.to_owned(), INTERNAL_NEXT)
}

#[cfg(test)]
mod tests;
