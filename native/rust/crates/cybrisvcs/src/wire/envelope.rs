//! The JSON-RPC 2.0 envelope: requests, notifications, and responses.
//!
//! Cybri takes part of JSON-RPC 2.0: one object on each line and never a
//! batch, params and results that are always objects, and ids that are whole
//! numbers or strings.

use serde::de::DeserializeOwned;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::line::EncodeError;
use crate::wire::method::Method;

/// The value of the `jsonrpc` member.
pub const JSONRPC: &str = "2.0";

/// The `jsonrpc` member: "2.0" on the wire, and nothing else is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct V2;

impl Serialize for V2 {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(JSONRPC)
  }
}

impl<'de> Deserialize<'de> for V2 {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let text = String::deserialize(deserializer)?;
    if text == JSONRPC {
      Ok(V2)
    } else {
      Err(serde::de::Error::custom(format!(
        "jsonrpc must be \"{JSONRPC}\", not {text:?}"
      )))
    }
  }
}

/// A request's id, which its response echoes. JSON-RPC allows a number or a
/// string. Cybri's clients send numbers, counting up from 1 on each
/// connection.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(untagged)]
pub enum Id {
  /// A whole number from 0.
  Num(u64),
  /// A string.
  Str(String),
}

static NULL: Value = Value::Null;

/// A call that expects a response.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
  jsonrpc: V2,
  id: Id,
  method: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  params: Option<Value>,
}

impl Request {
  /// A request for a method, with params that serialise to an object.
  pub fn new<P: Serialize>(id: Id, method: Method, params: &P) -> Result<Request, EncodeError> {
    Ok(Request {
      jsonrpc: V2,
      id,
      method: method.as_str().to_owned(),
      params: Some(object(params)?),
    })
  }

  /// A request for a method that takes no params.
  pub fn bare(id: Id, method: Method) -> Request {
    Request {
      jsonrpc: V2,
      id,
      method: method.as_str().to_owned(),
      params: None,
    }
  }

  /// The id the response echoes.
  pub fn id(&self) -> &Id {
    &self.id
  }

  /// The method's name, as it came.
  pub fn method(&self) -> &str {
    &self.method
  }

  /// The method, if the protocol defines one with that name.
  pub fn known_method(&self) -> Option<Method> {
    Method::parse(&self.method)
  }

  /// The params, as they came.
  pub fn params(&self) -> Option<&Value> {
    self.params.as_ref()
  }

  /// The params in the shape `P`, or the `invalid_params` error to send back.
  pub fn params_as<P: DeserializeOwned>(&self) -> Result<P, ErrorObject> {
    P::deserialize(self.params.as_ref().unwrap_or(&NULL)).map_err(|e| {
      ErrorObject::new(
        ErrorKind::InvalidParams,
        format!("the params of {} do not fit its shape: {e}", self.method),
        format!(
          "send {} the params its shape in cybrisvcs defines",
          self.method
        ),
      )
    })
  }
}

/// A message that expects no response.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notification {
  jsonrpc: V2,
  method: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  params: Option<Value>,
}

impl Notification {
  /// A notification for a method, with params that serialise to an object.
  pub fn new<P: Serialize>(method: Method, params: &P) -> Result<Notification, EncodeError> {
    Ok(Notification {
      jsonrpc: V2,
      method: method.as_str().to_owned(),
      params: Some(object(params)?),
    })
  }

  /// The method's name, as it came.
  pub fn method(&self) -> &str {
    &self.method
  }

  /// The params, as they came.
  pub fn params(&self) -> Option<&Value> {
    self.params.as_ref()
  }
}

/// The answer to a request: its result, or an error.
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
  id: Option<Id>,
  outcome: Outcome,
}

/// What a response carries.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
  /// The method's result, in the shape the method defines. Always an object.
  Result(Value),
  /// What went wrong.
  Error(ErrorObject),
}

/// Why a response's result could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ResultError {
  /// The host returned an error.
  #[error("the host returned an error: {}", .0.message())]
  Remote(ErrorObject),
  /// The result does not fit the shape asked for.
  #[error("the result does not fit its shape: {0}")]
  Shape(serde_json::Error),
}

impl Response {
  /// A response with a result that serialises to an object.
  pub fn ok<R: Serialize>(id: Id, result: &R) -> Result<Response, EncodeError> {
    Ok(Response {
      id: Some(id),
      outcome: Outcome::Result(object(result)?),
    })
  }

  /// A response with an error. The id is `None` only when the request was too
  /// broken to read one.
  pub fn error(id: Option<Id>, error: ErrorObject) -> Response {
    Response {
      id,
      outcome: Outcome::Error(error),
    }
  }

  /// The id of the request it answers.
  pub fn id(&self) -> Option<&Id> {
    self.id.as_ref()
  }

  /// The result or the error.
  pub fn outcome(&self) -> &Outcome {
    &self.outcome
  }

  /// The result in the shape `R`, or the host's error.
  pub fn into_result<R: DeserializeOwned>(self) -> Result<R, ResultError> {
    match self.outcome {
      Outcome::Result(value) => serde_json::from_value(value).map_err(ResultError::Shape),
      Outcome::Error(error) => Err(ResultError::Remote(error)),
    }
  }
}

impl Serialize for Response {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    let mut state = serializer.serialize_struct("Response", 3)?;
    state.serialize_field("jsonrpc", &V2)?;
    state.serialize_field("id", &self.id)?;
    match &self.outcome {
      Outcome::Result(value) => state.serialize_field("result", value)?,
      Outcome::Error(error) => state.serialize_field("error", error)?,
    }
    state.end()
  }
}

/// The message on one line.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Message {
  /// A call that expects a response.
  Request(Request),
  /// A message that expects no response.
  Notification(Notification),
  /// The answer to a request.
  Response(Response),
}

impl<'de> Deserialize<'de> for Message {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let raw = RawMessage::deserialize(deserializer)?;
    Message::try_from(raw).map_err(serde::de::Error::custom)
  }
}

/// Why a JSON object is not a message Cybri takes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EnvelopeError {
  /// A message with a method also carries a result or an error.
  #[error("a message with a method cannot carry a result or an error")]
  MethodWithOutcome,
  /// A response carries both a result and an error.
  #[error("a response carries a result or an error, not both")]
  BothOutcomes,
  /// A message has no method, no result, and no error.
  #[error("a message needs a method, a result, or an error")]
  Empty,
  /// A response has no id.
  #[error("a response needs an id, which is null only when the request could not be read")]
  ResponseWithoutId,
  /// A response carries params.
  #[error("a response cannot carry params")]
  ResponseWithParams,
  /// An id is not a whole number from 0 or a string.
  #[error("an id must be a whole number from 0, or a string")]
  BadId,
  /// The params are not an object.
  #[error("params must be a JSON object")]
  ParamsNotObject,
  /// The result is not an object.
  #[error("a result must be a JSON object")]
  ResultNotObject,
}

/// A message as it comes off the wire, before its rules are checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawMessage {
  #[serde(rename = "jsonrpc")]
  _jsonrpc: V2,
  #[serde(default, deserialize_with = "present")]
  id: Option<Value>,
  #[serde(default, deserialize_with = "present")]
  method: Option<String>,
  #[serde(default, deserialize_with = "present")]
  params: Option<Value>,
  #[serde(default, deserialize_with = "present")]
  result: Option<Value>,
  #[serde(default, deserialize_with = "present")]
  error: Option<ErrorObject>,
}

/// Reads a member that is there as `Some`, even when it is null. An absent
/// member stays `None`. So a null id and no id are told apart, and a null
/// method, params, result, or error meets the rules for that member. It is
/// never read as absent.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
  deserializer: D,
) -> Result<Option<T>, D::Error> {
  T::deserialize(deserializer).map(Some)
}

fn id_from(value: Value) -> Result<Id, EnvelopeError> {
  match value {
    Value::Number(number) => number.as_u64().map(Id::Num).ok_or(EnvelopeError::BadId),
    Value::String(text) => Ok(Id::Str(text)),
    _ => Err(EnvelopeError::BadId),
  }
}

impl TryFrom<RawMessage> for Message {
  type Error = EnvelopeError;

  fn try_from(raw: RawMessage) -> Result<Self, Self::Error> {
    if raw
      .params
      .as_ref()
      .is_some_and(|params| !params.is_object())
    {
      return Err(EnvelopeError::ParamsNotObject);
    }
    match (raw.method, raw.result, raw.error) {
      (Some(method), None, None) => match raw.id {
        None => Ok(Message::Notification(Notification {
          jsonrpc: V2,
          method,
          params: raw.params,
        })),
        Some(id) => Ok(Message::Request(Request {
          jsonrpc: V2,
          id: id_from(id)?,
          method,
          params: raw.params,
        })),
      },
      (Some(_), _, _) => Err(EnvelopeError::MethodWithOutcome),
      (None, Some(_), Some(_)) => Err(EnvelopeError::BothOutcomes),
      (None, None, None) => Err(EnvelopeError::Empty),
      (None, result, error) => {
        if raw.params.is_some() {
          return Err(EnvelopeError::ResponseWithParams);
        }
        let id = match raw.id {
          None => return Err(EnvelopeError::ResponseWithoutId),
          Some(Value::Null) => None,
          Some(id) => Some(id_from(id)?),
        };
        let outcome = match (result, error) {
          (Some(value), None) if value.is_object() => Outcome::Result(value),
          (Some(_), None) => return Err(EnvelopeError::ResultNotObject),
          (None, Some(error)) => Outcome::Error(error),
          // INVARIANT: the arms above took both and neither.
          _ => return Err(EnvelopeError::Empty),
        };
        Ok(Message::Response(Response { id, outcome }))
      }
    }
  }
}

fn object<T: Serialize>(value: &T) -> Result<Value, EncodeError> {
  let value = serde_json::to_value(value)?;
  if value.is_object() {
    Ok(value)
  } else {
    Err(EncodeError::NotObject)
  }
}

#[cfg(test)]
mod tests {
  use serde::Deserialize;

  use super::*;

  #[derive(Debug, PartialEq, Serialize, Deserialize)]
  #[serde(deny_unknown_fields)]
  struct Probe {
    word: String,
  }

  #[test]
  fn params_that_are_not_an_object_are_refused_before_they_are_sent() {
    let refused = Request::new(Id::Num(1), Method::Facts, &42);
    assert!(matches!(refused, Err(EncodeError::NotObject)));
  }

  #[test]
  fn params_in_the_wrong_shape_give_invalid_params_with_a_next_step() {
    let request = Request::new(
      Id::Num(1),
      Method::Facts,
      &serde_json::json!({ "other": 1 }),
    )
    .unwrap();
    let error = request.params_as::<Probe>().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidParams);
    assert!(!error.next().is_empty());
  }

  #[test]
  fn params_in_the_right_shape_come_back() {
    let sent = Probe {
      word: "lint".to_owned(),
    };
    let request = Request::new(Id::Num(1), Method::Submit, &sent).unwrap();
    assert_eq!(request.params_as::<Probe>().unwrap(), sent);
    assert_eq!(request.known_method(), Some(Method::Submit));
  }

  #[test]
  fn a_result_comes_back_in_its_shape_and_an_error_as_remote() {
    let sent = Probe {
      word: "ok".to_owned(),
    };
    let response = Response::ok(Id::Num(3), &sent).unwrap();
    assert_eq!(response.into_result::<Probe>().unwrap(), sent);

    let error = ErrorObject::new(ErrorKind::Internal, "it broke", "retry once");
    let response = Response::error(Some(Id::Num(4)), error.clone());
    assert!(matches!(response.into_result::<Probe>(), Err(ResultError::Remote(e)) if e == error));
  }
}
