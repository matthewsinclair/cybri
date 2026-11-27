//! The client's side of fatline: it reaches a cybrid, says `hello`, and
//! calls one method at a time.
//!
//! An [`Endpoint`] names a cybrid: for now, the socket of the cybrid on this
//! host. The client says `hello` first, in this build's version, and keeps
//! the host's answer. A call names a method that the answer names. For each
//! call the client sends one request line and reads one response line,
//! through [`lines`](crate::fatline::lines), and gives the result in its
//! shape. It reports each failure by its kind: see [`ClientError`].

use std::io::{self, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::fatline::lines::{Received, SendError, read_message, write_message};
use crate::wire::envelope::{Id, Message, Outcome, Request, ResultError};
use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::hello::{Hello, HelloOk, Peer};
use crate::wire::line::{DecodeError, EncodeError};
use crate::wire::method::Method;
use crate::wire::version::CURRENT;

/// Where a cybrid listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
  /// The socket of the cybrid on this host, at this path. The path comes
  /// from [`socket_path`](crate::wire::socket::socket_path), as cybrid's
  /// does.
  Socket(PathBuf),
}

/// Why the client did not get a call's result.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
  /// The client could not reach the cybrid at the endpoint.
  #[error("cannot reach the cybrid at {}: {error}", .path.display())]
  Connect {
    /// The socket's path.
    path: PathBuf,
    /// Why the client could not reach it.
    #[source]
    error: io::Error,
  },
  /// The host refused the call or the connection, with this error object.
  #[error("the host refused: {} ({})", .0.message(), .0.kind().as_str())]
  Refused(ErrorObject),
  /// The host speaks a version that this build cannot talk to.
  #[error("the host speaks a version that this build cannot talk to: {}", .0.message())]
  Version(ErrorObject),
  /// The host's answer to `hello` does not name the method, so the client
  /// sent nothing.
  #[error("the host does not answer {}", .0.as_str())]
  NotServed(Method),
  /// The stream closed before the host answered.
  #[error("the stream closed before the host answered")]
  Closed,
  /// The host answered another id.
  #[error("the host answered the id {got:?}, and the call has the id {sent:?}")]
  OtherId {
    /// The call's id.
    sent: Id,
    /// The id of the answer.
    got: Option<Id>,
  },
  /// The host sent a line that the client cannot read: a line over the
  /// limit, or a line that is not a message.
  #[error("the host sent a line that the client cannot read: {0}")]
  Unreadable(#[source] DecodeError),
  /// The host sent a request or a notification where a response was due.
  #[error("the host sent a request or a notification, and a response was due")]
  NotResponse,
  /// The call does not go on a line, eg params over the line limit, so the
  /// client sent nothing.
  #[error("the call does not go on a line, so the client sent nothing: {0}")]
  Encode(#[source] EncodeError),
  /// The result does not fit its shape.
  #[error("the result does not fit its shape: {0}")]
  Shape(#[source] serde_json::Error),
  /// The stream failed.
  #[error("the stream failed: {0}")]
  Stream(#[source] io::Error),
}

/// A connection to one cybrid, after `hello`.
pub struct Client {
  connection: Connection,
  host: HelloOk,
}

impl Client {
  /// Reaches the cybrid at the endpoint, and says `hello` as `peer`.
  pub fn connect(endpoint: &Endpoint, peer: &Peer) -> Result<Client, ClientError> {
    match endpoint {
      Endpoint::Socket(path) => {
        let stream = UnixStream::connect(path).map_err(|error| ClientError::Connect {
          path: path.clone(),
          error,
        })?;
        Client::over(stream, peer)
      }
    }
  }

  /// Says `hello` as `peer` on a stream that is open to a cybrid. A host
  /// that speaks a version that this build cannot talk to gives
  /// [`ClientError::Version`].
  pub fn over(stream: UnixStream, peer: &Peer) -> Result<Client, ClientError> {
    let reader = BufReader::new(stream.try_clone().map_err(ClientError::Stream)?);
    let mut connection = Connection {
      reader,
      writer: stream,
      last: 0,
    };
    let greeting = Hello {
      proto: CURRENT,
      peer: peer.clone(),
      identity: None,
    };
    let answer = connection
      .exchange(Method::Hello, Some(&json(&greeting)?))
      .map_err(|error| match error {
        ClientError::Refused(object) if object.kind() == ErrorKind::ProtoVersion => {
          ClientError::Version(object)
        }
        other => other,
      })?;
    let host = serde_json::from_value(answer).map_err(ClientError::Shape)?;
    Ok(Client { connection, host })
  }

  /// The host's answer to `hello`: its version, its program, and the
  /// methods that it answers.
  pub fn host(&self) -> &HelloOk {
    &self.host
  }

  /// Calls a method with its params, and gives the result in the shape `R`.
  pub fn call<P: Serialize, R: DeserializeOwned>(
    &mut self,
    method: Method,
    params: &P,
  ) -> Result<R, ClientError> {
    self.check(method)?;
    let result = self.connection.exchange(method, Some(&json(params)?))?;
    serde_json::from_value(result).map_err(ClientError::Shape)
  }

  /// Calls a method that takes no params, and gives the result in the shape
  /// `R`.
  pub fn call_bare<R: DeserializeOwned>(&mut self, method: Method) -> Result<R, ClientError> {
    self.check(method)?;
    let result = self.connection.exchange(method, None)?;
    serde_json::from_value(result).map_err(ClientError::Shape)
  }

  /// Refuses a method that the host's answer to `hello` does not name.
  fn check(&self, method: Method) -> Result<(), ClientError> {
    if self.host.methods.iter().any(|name| name == method.as_str()) {
      Ok(())
    } else {
      Err(ClientError::NotServed(method))
    }
  }
}

/// The streams of a connection, and the id of its last call.
struct Connection {
  reader: BufReader<UnixStream>,
  writer: UnixStream,
  /// The id of the last call: `hello` has the id 1.
  last: u64,
}

impl Connection {
  /// Sends one request for the method, with its params if it takes any, and
  /// reads the answer: the result, or the host's error object.
  fn exchange(&mut self, method: Method, params: Option<&Value>) -> Result<Value, ClientError> {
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
    let response = match read_message(&mut self.reader).map_err(ClientError::Stream)? {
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

  /// The failure of a write. When the host closed the stream, it may have
  /// said why first, eg busy: then the failure is the host's refusal.
  fn after_failed_write(&mut self, error: io::Error) -> ClientError {
    if error.kind() != io::ErrorKind::BrokenPipe {
      return ClientError::Stream(error);
    }
    match read_message(&mut self.reader) {
      Ok(Received::Message(Message::Response(response))) => match response.into_result::<Value>() {
        Err(ResultError::Remote(object)) => ClientError::Refused(object),
        _ => ClientError::Stream(error),
      },
      _ => ClientError::Stream(error),
    }
  }
}

/// A value in JSON, for the params of a call.
fn json<T: Serialize>(value: &T) -> Result<Value, ClientError> {
  serde_json::to_value(value).map_err(|error| ClientError::Encode(EncodeError::Json(error)))
}

#[cfg(test)]
mod tests;
