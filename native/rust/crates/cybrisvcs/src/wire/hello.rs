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
  /// The methods that the host serves for the caller, by name.
  pub methods: Vec<String>,
}

/// The host's answer to a hello: its `HelloOk`, which names `served`, when
/// the versions can talk ([`talks`]), or else the `proto_version` error.
pub fn answer(
  ours: ProtoVersion,
  host: &Peer,
  served: &[Method],
  hello: &Hello,
) -> Result<HelloOk, ErrorObject> {
  talks(ours, hello)?;
  Ok(HelloOk {
    proto: ours,
    peer: host.clone(),
    methods: served
      .iter()
      .map(|method| method.as_str().to_owned())
      .collect(),
  })
}

/// Checks that the peer of `hello` can talk to a host that speaks `ours`,
/// or gives the `proto_version` error. The error names both versions: the
/// host's as `host_speaks`, and the caller's as `caller_speaks`.
pub fn talks(ours: ProtoVersion, hello: &Hello) -> Result<(), ErrorObject> {
  if !ours.compatible_with(hello.proto) {
    let mut detail = Map::new();
    detail.insert("host_speaks".to_owned(), Value::String(ours.to_string()));
    detail.insert(
      "caller_speaks".to_owned(),
      Value::String(hello.proto.to_string()),
    );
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
  Ok(())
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
  use crate::wire::testing::{client_peer, host_peer};
  use crate::wire::version::CURRENT;

  #[test]
  fn the_same_version_gets_the_methods_served() {
    let served = [Method::Hello, Method::Facts];
    let hello = Hello {
      proto: CURRENT,
      peer: client_peer(),
      identity: None,
    };
    let ok = answer(CURRENT, &host_peer(), &served, &hello).unwrap();
    let names: Vec<&str> = served.iter().map(|method| method.as_str()).collect();
    assert_eq!(ok.methods, names);
    assert_eq!(ok.proto, CURRENT);
  }

  /// The hello of a peer that speaks `proto`.
  fn hello_at(proto: ProtoVersion) -> Hello {
    Hello {
      proto,
      peer: client_peer(),
      identity: None,
    }
  }

  /// A part of the acceptance test AT-81f8306a.43, for AC-81f8306a.12: this
  /// build speaks cybri/0.3, since hv's decision 130 (the SOE version in
  /// facts and in a result, ST9bc6d82/081d).
  #[test]
  fn this_build_speaks_cybri_0_3() {
    assert_eq!(CURRENT.to_string(), "cybri/0.3");
  }

  /// A part of the acceptance test AT-81f8306a.43, for AC-81f8306a.12: the
  /// host refuses a peer of each other version: the minor before, the next
  /// minor, and the next major. This build has a minor before it.
  #[test]
  fn the_host_refuses_a_peer_of_each_other_version() {
    let others = [
      ProtoVersion {
        major: CURRENT.major,
        minor: CURRENT.minor - 1,
      },
      ProtoVersion {
        major: CURRENT.major,
        minor: CURRENT.minor + 1,
      },
      ProtoVersion {
        major: CURRENT.major + 1,
        minor: 0,
      },
    ];
    for other in others {
      let refused = answer(CURRENT, &host_peer(), &[], &hello_at(other));
      match refused {
        Err(error) => assert_eq!(error.kind(), ErrorKind::ProtoVersion, "{other}"),
        Ok(ok) => panic!("a peer of {other} got {ok:?}"),
      }
    }
  }

  /// The next major, which no rule of the minors lets talk, and the host's
  /// refusal of a peer that speaks it.
  fn refusal_of_the_next_major() -> (ProtoVersion, ErrorObject) {
    let other = ProtoVersion {
      major: CURRENT.major + 1,
      minor: 0,
    };
    let error = answer(CURRENT, &host_peer(), &[], &hello_at(other)).unwrap_err();
    (other, error)
  }

  /// A part of the acceptance test AT-81f8306a.43, for AC-81f8306a.12: the
  /// refusal's detail names both versions, the host's as `host_speaks` and
  /// the caller's as `caller_speaks`.
  #[test]
  fn the_refusal_of_another_version_names_both_versions_in_its_detail() {
    let (other, error) = refusal_of_the_next_major();
    let named = |key: &str| error.detail().and_then(|detail| detail.get(key)).cloned();
    assert_eq!(
      named("host_speaks"),
      Some(Value::String(CURRENT.to_string()))
    );
    assert_eq!(
      named("caller_speaks"),
      Some(Value::String(other.to_string()))
    );
  }

  /// A part of the acceptance test AT-81f8306a.43, for AC-81f8306a.12: the
  /// refusal's words name both versions.
  #[test]
  fn the_refusal_of_another_version_names_both_versions_in_its_words() {
    let (other, error) = refusal_of_the_next_major();
    let message = error.message();
    assert!(
      message.contains(&CURRENT.to_string()) && message.contains(&other.to_string()),
      "{message}"
    );
  }

  #[test]
  fn an_identity_goes_on_the_wire_only_when_one_is_named() {
    let mut hello = Hello {
      proto: CURRENT,
      peer: client_peer(),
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
