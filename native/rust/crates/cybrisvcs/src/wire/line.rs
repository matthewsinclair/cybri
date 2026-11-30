//! One message on each line: the codec between bytes and messages.
//!
//! The codec is pure. The side that reads a stream splits it on newlines,
//! and stops reading a line at `MAX_LINE_BYTES`, before it calls
//! `decode_line`.

use serde::Serialize;
use serde_json::error::Category;

use crate::wire::envelope::{EnvelopeError, Id, Message, RawMessage, Response};
use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::method::Method;

/// The longest line either side takes, its newline included: 1 MiB.
pub const MAX_LINE_BYTES: usize = 1 << 20;

/// Why a value could not be put on the wire.
#[derive(Debug, thiserror::Error)]
pub enum EncodeError {
  /// serde_json could not serialise it.
  #[error("could not serialise: {0}")]
  Json(#[from] serde_json::Error),
  /// Params and results must be JSON objects.
  #[error("params and results must serialise to JSON objects")]
  NotObject,
  /// The line would be longer than either side takes.
  #[error("the line would be {len} bytes, and the limit is {MAX_LINE_BYTES}")]
  TooLong {
    /// The line's length, its newline included.
    len: usize,
  },
}

/// Why a line did not decode.
#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
  /// The line is longer than either side takes.
  #[error("the line is {len} bytes, and the limit is {MAX_LINE_BYTES}")]
  TooLong {
    /// The line's length, its newline included, whether or not it came.
    len: usize,
  },
  /// The line holds a JSON array, which is a batch.
  #[error("the line holds a JSON array, which is a batch, and Cybri takes one object on each line")]
  Batch,
  /// The line is not JSON.
  #[error("the line is not JSON: {0}")]
  NotJson(serde_json::Error),
  /// The line is JSON, but not in the shape of a message.
  #[error("the line is not in the shape of a JSON-RPC 2.0 message: {0}")]
  Shape(serde_json::Error),
  /// The line is in the shape of a message, but breaks a rule of the envelope.
  #[error("the line breaks a rule of the envelope: {0}")]
  Envelope(#[from] EnvelopeError),
}

impl DecodeError {
  /// The kind of error to send back.
  pub fn kind(&self) -> ErrorKind {
    match self {
      DecodeError::TooLong { .. } => ErrorKind::LineTooLong,
      DecodeError::NotJson(_) => ErrorKind::ParseError,
      DecodeError::Batch | DecodeError::Shape(_) | DecodeError::Envelope(_) => {
        ErrorKind::InvalidRequest
      }
    }
  }

  /// The error to send back, with the next step.
  pub fn to_error_object(&self) -> ErrorObject {
    let next = match self {
      DecodeError::TooLong { .. } => format!(
        "send at most {MAX_LINE_BYTES} bytes on a line, and send a bundle as {} chunks",
        Method::TreePut.as_str()
      ),
      DecodeError::NotJson(_) => "send one JSON object on each line".to_owned(),
      DecodeError::Batch => "send each call on its own line".to_owned(),
      DecodeError::Shape(_) | DecodeError::Envelope(_) => "send a JSON-RPC 2.0 object: jsonrpc \"2.0\", an id and a method for a call, and params as an object".to_owned(),
    };
    ErrorObject::new(self.kind(), self.to_string(), next)
  }
}

/// The canonical bytes of a value: its compact JSON, with each struct's
/// fields in the order that its type declares them. A line is these bytes
/// and a newline. A digest of a value, eg of a work, is taken over these
/// bytes, after the value is read, so it does not depend on the sender's
/// spacing or key order.
///
/// The bytes are canonical when the value's type holds no float, no
/// `serde_json::Value`, and no map with unordered keys: a map is a
/// `BTreeMap`, so its keys sort.
pub fn canonical<T: Serialize>(value: &T) -> Result<Vec<u8>, EncodeError> {
  Ok(serde_json::to_vec(value)?)
}

/// Puts a message on one line: its canonical bytes, then a newline. JSON
/// escapes each newline inside a string, so the line's only newline is its
/// last byte.
pub fn encode_line(message: &Message) -> Result<Vec<u8>, EncodeError> {
  let mut bytes = canonical(message)?;
  check_line_len(bytes.len()).map_err(|len| EncodeError::TooLong { len })?;
  bytes.push(b'\n');
  Ok(bytes)
}

/// Puts an error response on one line: the error that answers the request
/// of `id`, or, with no id, an error that answers no request that can be
/// named, eg a line that is not a request. Each side of fatline writes its
/// error responses through this one function.
pub fn error_line(id: Option<Id>, error: ErrorObject) -> Result<Vec<u8>, EncodeError> {
  encode_line(&Message::Response(Response::error(id, error)))
}

/// Reads the message on one line. The newline at its end may be there or
/// not, and the limit counts it either way.
pub fn decode_line(line: &[u8]) -> Result<Message, DecodeError> {
  let body = line.strip_suffix(b"\n").unwrap_or(line);
  check_line_len(body.len()).map_err(|len| DecodeError::TooLong { len })?;
  if body.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'[') {
    return Err(DecodeError::Batch);
  }
  let raw: RawMessage = serde_json::from_slice(body).map_err(|e| match e.classify() {
    Category::Data => DecodeError::Shape(e),
    Category::Io | Category::Syntax | Category::Eof => DecodeError::NotJson(e),
  })?;
  Ok(Message::try_from(raw)?)
}

/// Checks the length of a line with a body of `body_len` bytes, its newline
/// included, and gives that length when it is over the limit. Both sides of
/// the codec make this one check, and so does the reader in
/// [`crate::fatline::lines`], so a line that one side sends is a line that
/// the other side takes.
pub(crate) fn check_line_len(body_len: usize) -> Result<(), usize> {
  let len = body_len.saturating_add(1);
  if len > MAX_LINE_BYTES {
    Err(len)
  } else {
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::wire::envelope::{Id, Notification, Request, Response};
  use crate::wire::hello::{Hello, Peer, answer, hello_required};
  use crate::wire::version::{CURRENT, ProtoVersion};

  /// Each fixture's name is written once: it gives the constant's bytes,
  /// from `fixtures/<name>.jsonl`, and the fixture's entry in `FIXTURES`.
  macro_rules! fixtures {
    ($($constant:ident = $name:literal,)+) => {
      $(const $constant: &[u8] = include_bytes!(concat!("../../fixtures/", $name, ".jsonl"));)+
      const FIXTURES: &[(&str, &[u8])] = &[$(($name, $constant)),+];
    };
  }

  fixtures! {
    HELLO_REQUEST = "hello.request",
    HELLO_RESPONSE = "hello.response",
    ERROR_HELLO_REQUIRED = "error.hello_required",
    ERROR_PROTO_VERSION = "error.proto_version",
    RESULT_COUNTS = "result.counts",
    RESULT_SHOWN_LINES = "result.shown_lines",
    STATUS_NO_TESTS = "status.no_tests",
    STATUS_COUNTS = "status.counts",
  }

  fn line(message: Message) -> String {
    String::from_utf8(encode_line(&message).unwrap()).unwrap()
  }

  fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
  }

  fn client() -> Peer {
    Peer {
      name: "cybri".to_owned(),
      version: "0.1.0".to_owned(),
    }
  }

  fn host() -> Peer {
    Peer {
      name: "cybrid".to_owned(),
      version: "0.1.0".to_owned(),
    }
  }

  const SERVED: [Method; 11] = [
    Method::Hello,
    Method::Facts,
    Method::Config,
    Method::Submit,
    Method::Wait,
    Method::Status,
    Method::Result,
    Method::Logs,
    Method::Cancel,
    Method::TreeHave,
    Method::TreePut,
  ];

  #[test]
  fn every_file_in_fixtures_is_a_listed_fixture() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures");
    let mut on_disk: Vec<String> = std::fs::read_dir(dir)
      .unwrap()
      .map(|entry| entry.unwrap().file_name().into_string().unwrap())
      .collect();
    on_disk.sort_unstable();
    let mut listed: Vec<String> = FIXTURES
      .iter()
      .map(|(name, _)| format!("{name}.jsonl"))
      .collect();
    listed.sort_unstable();
    assert_eq!(on_disk, listed, "fixtures/ and FIXTURES differ");
  }

  #[test]
  fn each_fixture_decodes_and_encodes_to_its_own_bytes() {
    for &(name, bytes) in FIXTURES {
      let message = decode_line(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
      assert_eq!(
        line(message),
        text(bytes),
        "{name} did not encode to its own bytes"
      );
    }
  }

  #[test]
  fn the_typed_shapes_make_the_fixtures_and_read_them_back() {
    let hello = Hello {
      proto: CURRENT,
      peer: client(),
      identity: None,
    };
    let request = Request::new(Id::Num(1), Method::Hello, &hello).unwrap();
    assert_eq!(line(Message::Request(request)), text(HELLO_REQUEST));
    match decode_line(HELLO_REQUEST).unwrap() {
      Message::Request(request) => assert_eq!(request.params_as::<Hello>().unwrap(), hello),
      other => panic!("hello.request decoded as {other:?}"),
    }

    let ok = answer(CURRENT, &host(), &SERVED, &hello).unwrap();
    let response = Response::ok(Id::Num(1), &ok).unwrap();
    assert_eq!(line(Message::Response(response)), text(HELLO_RESPONSE));

    let error = hello_required(Method::Facts.as_str());
    let response = Response::error(Some(Id::Num(2)), error);
    assert_eq!(
      line(Message::Response(response)),
      text(ERROR_HELLO_REQUIRED)
    );

    let newer = Hello {
      proto: ProtoVersion {
        major: CURRENT.major,
        minor: CURRENT.minor + 1,
      },
      peer: client(),
      identity: None,
    };
    let error = answer(CURRENT, &host(), &SERVED, &newer).unwrap_err();
    let response = Response::error(Some(Id::Num(1)), error);
    assert_eq!(line(Message::Response(response)), text(ERROR_PROTO_VERSION));

    // The model's TestCounts makes result.counts, and its LogView makes
    // result.shown_lines, so their typed checks are in model::counts and
    // model::calls: the wire's code does not use the model.
  }

  #[test]
  fn lines_that_break_the_envelope_are_refused_with_their_kind() {
    let error_object = r#"{"code":-32603,"message":"m","data":{"kind":"internal","next":"n"}}"#;
    let both = format!(r#"{{"jsonrpc":"2.0","id":1,"result":{{}},"error":{error_object}}}"#);
    let cases: &[(&str, ErrorKind)] = &[
      ("{", ErrorKind::ParseError),
      (
        r#"{"jsonrpc":"2.0","id":1,"method":"hello"} {"jsonrpc":"2.0","id":2,"method":"facts"}"#,
        ErrorKind::ParseError,
      ),
      (
        r#"[{"jsonrpc":"2.0","id":1,"method":"hello"}]"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"1.0","id":1,"method":"hello"}"#,
        ErrorKind::InvalidRequest,
      ),
      (r#"{"id":1,"method":"hello"}"#, ErrorKind::InvalidRequest),
      (
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","extra":true}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":null,"method":"hello"}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1.5,"method":"hello"}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":-1,"method":"hello"}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","params":[1]}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","result":{}}"#,
        ErrorKind::InvalidRequest,
      ),
      (both.as_str(), ErrorKind::InvalidRequest),
      (
        r#"{"jsonrpc":"2.0","result":{}}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"result":42}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"result":{},"params":{}}"#,
        ErrorKind::InvalidRequest,
      ),
      (r#"{"jsonrpc":"2.0","id":1}"#, ErrorKind::InvalidRequest),
      (
        r#"{"jsonrpc":"2.0","id":1,"method":null}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","params":null}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","error":null}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"result":{},"error":null}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"result":null}"#,
        ErrorKind::InvalidRequest,
      ),
      (
        r#"{"jsonrpc":"2.0","id":1,"result":{},"params":null}"#,
        ErrorKind::InvalidRequest,
      ),
    ];
    for (input, kind) in cases {
      let error = decode_line(input.as_bytes())
        .err()
        .unwrap_or_else(|| panic!("{input} was taken"));
      assert_eq!(error.kind(), *kind, "{input}: {error}");
      let object = error.to_error_object();
      assert_eq!(object.kind(), *kind);
      assert!(!object.next().is_empty(), "{input}: no next step");
    }
  }

  #[test]
  fn a_call_with_no_id_is_a_notification() {
    let message = decode_line(br#"{"jsonrpc":"2.0","method":"logs"}"#).unwrap();
    assert!(matches!(message, Message::Notification(ref n) if n.method() == "logs"));
  }

  #[test]
  fn an_error_for_an_unreadable_request_has_a_null_id() {
    let input = br#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"m","data":{"kind":"parse_error","next":"n"}}}"#;
    match decode_line(input).unwrap() {
      Message::Response(response) => assert_eq!(response.id(), None),
      other => panic!("decoded as {other:?}"),
    }
  }

  #[test]
  fn the_limit_counts_the_newline_whether_or_not_it_came() {
    let padded = |pad: String| {
      let params = serde_json::json!({ "pad": pad });
      Message::Notification(Notification::new(Method::Logs, &params).unwrap())
    };
    let frame = canonical(&padded(String::new())).unwrap().len();
    let with_body = |body_len: usize| padded("x".repeat(body_len - frame));

    // The longest body: with its newline, the line is the limit exactly.
    let longest = with_body(MAX_LINE_BYTES - 1);
    let line = encode_line(&longest).unwrap();
    assert_eq!(line.len(), MAX_LINE_BYTES);
    assert!(decode_line(&line).is_ok(), "the longest line was refused");
    let body = &line[..line.len() - 1];
    assert!(
      decode_line(body).is_ok(),
      "the longest line was refused without its newline"
    );

    // One byte more, and both sides refuse it, with its newline or without.
    let over = with_body(MAX_LINE_BYTES);
    assert!(matches!(
      encode_line(&over),
      Err(EncodeError::TooLong { len }) if len == MAX_LINE_BYTES + 1
    ));
    let mut line = canonical(&over).unwrap();
    assert_eq!(
      decode_line(&line).unwrap_err().kind(),
      ErrorKind::LineTooLong
    );
    line.push(b'\n');
    assert_eq!(
      decode_line(&line).unwrap_err().kind(),
      ErrorKind::LineTooLong
    );
  }

  #[test]
  fn a_line_over_the_limit_is_refused_before_it_is_parsed() {
    let mut input = vec![b' '; MAX_LINE_BYTES];
    input.push(b'\n');
    let error = decode_line(&input).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LineTooLong);
  }

  #[test]
  fn a_line_over_the_limit_is_not_encoded() {
    #[derive(Serialize)]
    struct Big {
      text: String,
    }
    let big = Big {
      text: "x".repeat(MAX_LINE_BYTES),
    };
    let response = Response::ok(Id::Num(1), &big).unwrap();
    assert!(matches!(
      encode_line(&Message::Response(response)),
      Err(EncodeError::TooLong { .. })
    ));
  }

  #[test]
  fn a_string_with_newlines_stays_on_one_line() {
    #[derive(Serialize)]
    struct Text {
      text: String,
    }
    let text = Text {
      text: "a\nb\r\nc".to_owned(),
    };
    let response = Response::ok(Id::Num(1), &text).unwrap();
    let bytes = encode_line(&Message::Response(response)).unwrap();
    let newlines: Vec<usize> = bytes
      .iter()
      .enumerate()
      .filter(|(_, byte)| **byte == b'\n')
      .map(|(at, _)| at)
      .collect();
    assert_eq!(
      newlines,
      vec![bytes.len() - 1],
      "a newline is inside the line"
    );
  }

  /// The acceptance test AT-81f8306a.146, for Idd77a1f: an error line is the
  /// error response on one line, with the id of the request that it answers
  /// or with none, and it reads back as that response.
  #[test]
  fn an_error_line_is_the_error_response_on_one_line_with_its_id_or_none() {
    let error = ErrorObject::new(ErrorKind::Busy, "the host is busy", "connect again later");
    let ids = [Some(Id::Num(7)), None];
    let lines: Vec<Vec<u8>> = ids
      .iter()
      .map(|id| error_line(id.clone(), error.clone()).unwrap())
      .collect();
    let read: Vec<Message> = lines
      .iter()
      .map(|line| decode_line(line).unwrap())
      .collect();
    let want: Vec<Message> = ids
      .iter()
      .map(|id| Message::Response(Response::error(id.clone(), error.clone())))
      .collect();
    assert_eq!(read, want);
    let newlines: Vec<Vec<usize>> = lines
      .iter()
      .map(|line| (0..line.len()).filter(|at| line[*at] == b'\n').collect())
      .collect();
    let last: Vec<Vec<usize>> = lines.iter().map(|line| vec![line.len() - 1]).collect();
    assert_eq!(newlines, last, "a line's one newline is its last byte");
  }
}
