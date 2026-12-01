//! Tests of the shape of facts on the wire, for ST9bc6d82/081d, the SOE
//! version in facts. They are its acceptance test AT-081d276e.1, of ic's
//! range.

use serde_json::Value;

use super::*;
use crate::wire::schema::schema_of;

/// Facts with a value in each field, the SOE version among them.
fn facts(soe: Option<Rev>) -> Facts {
  Facts {
    host: HostName::parse("host-1").unwrap(),
    at: Timestamp { unix_ms: 0 },
    os: "linux".to_owned(),
    arch: "aarch64".to_owned(),
    cores: 1,
    memory_bytes: 1,
    load: [0.0; 3],
    disks: vec![Disk {
      mount: "/".to_owned(),
      free_bytes: 1,
      total_bytes: 1,
    }],
    lanes: vec![Lane {
      lane: LaneName::parse("bats").unwrap(),
      capacity: 1,
      memory_max_bytes: None,
      in_use: 0,
    }],
    tools: BTreeMap::from([("git".to_owned(), "2.47".to_owned())]),
    lenses: vec![LensName::Tap],
    cybrid: "0.1.0".to_owned(),
    soe,
  }
}

/// The acceptance test AT-081d276e.1 of ST9bc6d82, for AC-081d276e.1 and
/// AC-081d276e.2: facts always give the SOE version, the revision when the
/// host declares one and null when it declares none, never left out; and
/// the schema of facts names the fields that the wire gives, in their
/// order, with the load as three numbers and the tools as a map of text.
#[test]
fn facts_always_give_the_soe_version_and_their_schema_is_their_wire() {
  let rev = Rev::parse(&"a".repeat(Rev::SHA1_HEX)).unwrap();
  let declared = serde_json::to_value(facts(Some(rev.clone()))).unwrap();
  assert_eq!(declared["soe"], Value::from(rev.to_string()));
  let none = serde_json::to_value(facts(None)).unwrap();
  assert_eq!(none.get("soe"), Some(&Value::Null), "{none}");
  let schema = schema_of::<Facts>();
  let fields = schema["properties"].as_object().unwrap();
  let named: Vec<&String> = fields.keys().collect();
  let given: Vec<&String> = none.as_object().unwrap().keys().collect();
  assert_eq!(named, given);
  let load = &fields["load"];
  assert_eq!(load["type"], "array", "{load}");
  assert_eq!(load["minItems"], load["maxItems"], "{load}");
  assert_eq!(load["minItems"], facts(None).load.len(), "{load}");
  assert_eq!(fields["tools"]["type"], "object");
  let read: Facts = serde_json::from_value(declared).unwrap();
  assert_eq!(read, facts(Some(rev)));
}
