//! The handshake. The first call on each connection is `hello`. Each side
//! says its protocol version and who it is, and the host names the methods
//! it serves.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::method::Method;
use crate::wire::version::ProtoVersion;

/// One end of a connection: a program and its version, eg cybri 0.1.0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
  /// The program's name, eg cybri or cybrid.
  pub name: String,
  /// The program's version, eg 0.1.0.
  pub version: String,
}

/// The params of `hello`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
  /// The protocol version the caller speaks.
  pub proto: ProtoVersion,
  /// The caller.
  pub peer: Peer,
  /// The agent's identity, on a connection that came through ssh. The
  /// bridge's forced command names it, and a client never does: the bridge
  /// refuses a client's hello that names one. With none, the caller is the
  /// host's own user on the local socket.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub identity: Option<String>,
}

/// The result of `hello`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelloOk {
  /// The protocol version the host speaks.
  pub proto: ProtoVersion,
  /// The host's program.
  pub peer: Peer,
  /// The methods the host serves, by name.
  pub methods: Vec<String>,
}

/// The host's answer to a hello: its `HelloOk` when the versions can talk,
/// or the `proto_version` error that names the version the host speaks.
pub fn answer(
  ours: ProtoVersion,
  host: &Peer,
  served: &[Method],
  hello: &Hello,
) -> Result<HelloOk, ErrorObject> {
  if !ours.compatible_with(hello.proto) {
    let mut detail = Map::new();
    detail.insert("host_speaks".to_owned(), Value::String(ours.to_string()));
    return Err(
      ErrorObject::new(
        ErrorKind::ProtoVersion,
        format!(
          "this host speaks {ours}, and {} speaks {}",
          hello.peer.name, hello.proto
        ),
        format!("connect with a client that speaks {ours}"),
      )
      .with_detail(Value::Object(detail)),
    );
  }
  Ok(HelloOk {
    proto: ours,
    peer: host.clone(),
    methods: served
      .iter()
      .map(|method| method.as_str().to_owned())
      .collect(),
  })
}

/// The error for a call that came before `hello`.
pub fn hello_required(method: &str) -> ErrorObject {
  let hello = Method::Hello.as_str();
  ErrorObject::new(
    ErrorKind::HelloRequired,
    format!("{method} came before {hello}"),
    format!("call {hello} first, then call again"),
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::wire::version::CURRENT;

  fn peer(name: &str) -> Peer {
    Peer {
      name: name.to_owned(),
      version: "0.1.0".to_owned(),
    }
  }

  #[test]
  fn the_same_version_gets_the_methods_served() {
    let served = [Method::Hello, Method::Facts];
    let hello = Hello {
      proto: CURRENT,
      peer: peer("cybri"),
      identity: None,
    };
    let ok = answer(CURRENT, &peer("cybrid"), &served, &hello).unwrap();
    let names: Vec<&str> = served.iter().map(|method| method.as_str()).collect();
    assert_eq!(ok.methods, names);
    assert_eq!(ok.proto, CURRENT);
  }

  #[test]
  fn a_version_that_cannot_talk_gets_the_hosts_version() {
    let hello = Hello {
      proto: ProtoVersion {
        major: CURRENT.major + 1,
        minor: 0,
      },
      peer: peer("cybri"),
      identity: None,
    };
    let error = answer(CURRENT, &peer("cybrid"), &[], &hello).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ProtoVersion);
    let speaks = error.detail().and_then(|detail| detail.get("host_speaks"));
    assert_eq!(speaks, Some(&Value::String(CURRENT.to_string())));
  }

  #[test]
  fn an_identity_goes_on_the_wire_only_when_one_is_named() {
    let mut hello = Hello {
      proto: CURRENT,
      peer: peer("cybri"),
      identity: None,
    };
    let without = serde_json::to_value(&hello).unwrap();
    assert_eq!(without.get("identity"), None);
    hello.identity = Some("agent-1".to_owned());
    let with = serde_json::to_string(&hello).unwrap();
    assert_eq!(serde_json::from_str::<Hello>(&with).unwrap(), hello);
  }

  #[test]
  fn a_hello_with_a_field_it_does_not_know_is_refused() {
    let wire = r#"{"proto":"cybri/0.1","peer":{"name":"cybri","version":"0.1.0"},"shell":"sh"}"#;
    assert!(serde_json::from_str::<Hello>(wire).is_err());
  }
}
