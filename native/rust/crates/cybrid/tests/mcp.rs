//! The acceptance test AT-a5eb5e67.1, for AC-a5eb5e67.1: cybri's MCP
//! server against a cybrid that this crate's binary started in its daemon
//! mode. cybri_submit of a work whose revision the host lacks sends the
//! revision from the clone that the host list names, and then submits the
//! same work with the same request id, once: cc signs that meaning for
//! AC-a5eb5e67.3. A submit at a revision that the host holds sends nothing.
//! A refusal of the host during the send is a tool error with its error
//! object, as each refusal is.
//! The log of tool calls has one line for each call, with its bytes, its
//! time, and its outcome. The tests of each tool through the fake of the
//! facade are in cybri's mcp/tests.rs.

use std::collections::BTreeMap;
use std::path::Path;

use cybri::cli::connect;
use cybri::mcp::Server;
use cybrisvcs::fatline::client::Endpoint;
use cybrisvcs::fatline::testing::{Kept, sent};
use cybrisvcs::model::ids::{RepoName, Rev};
use cybrisvcs::wire::envelope::JSONRPC;
use cybrisvcs::wire::error::{ErrorKind, ErrorObject};
use serde_json::{Value, json};

use crate::support::{Daemon, Fallible, Home, REPO, clone_of, commit_file, full_home};

/// A server whose one host is the home's cybrid, and whose host list names
/// `clone` as the clone of the home's project.
fn server(home: &Home, clone: &Path) -> Fallible<Server> {
  Ok(Server::new(
    BTreeMap::from([("h".to_owned(), Endpoint::Socket(home.socket.clone()))]),
    BTreeMap::from([(RepoName::parse(REPO)?, clone.to_owned())]),
  ))
}

/// The result of a `tools/call` of `name` with `arguments`. cybri's own tests
/// make the same request in their `tool`: the two stay apart, because cybri
/// has no feature `testing` that could give one helper to the tests of
/// another crate, and the request is a few lines.
fn call(server: &mut Server, name: &str, arguments: Value) -> Fallible<Value> {
  let request = json!({
    "jsonrpc": JSONRPC,
    "id": 1,
    "method": "tools/call",
    "params": { "name": name, "arguments": arguments }
  });
  let answer = server
    .answer(&request.to_string(), &connect)
    .ok_or("the server gave no answer")?;
  Ok(answer["result"].clone())
}

/// The work of the home's project at `rev`, as a client sends it: one step
/// of the verb pass, whose run names no lens.
fn work_at(home: &Home, rev: &Rev) -> Fallible<Value> {
  let mut work = home.work(&[("pass", &[], None)])?;
  work.workspace.rev = rev.clone();
  Ok(sent(&work))
}

#[test]
fn a_submit_of_a_revision_that_the_host_lacks_sends_it_from_the_listed_clone_and_submits_the_same_work_again()
 {
  let home = Home::new("mcp-send").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let rev = commit_file(&clone, "a-file", b"a line\n").unwrap();
  let mut server = server(&home, &clone).unwrap();
  let arguments = json!({ "request": "r1", "work": work_at(&home, &rev).unwrap() });
  let first = call(&mut server, "cybri_submit", arguments.clone()).unwrap();
  assert_eq!(first["isError"], json!(false), "{first}");
  let answer = &first["structuredContent"];
  assert!(answer["job"].is_string(), "{answer}");
  assert_eq!(
    answer["sent"]["bundle"]["base"],
    json!(home.rev),
    "the bundle is on the commit that the host held: {answer}"
  );
  // The same request again is the same job, and nothing goes: the host now
  // holds the revision.
  let again = call(&mut server, "cybri_submit", arguments).unwrap();
  assert_eq!(again["isError"], json!(false), "{again}");
  assert_eq!(again["structuredContent"]["job"], answer["job"]);
  assert!(again["structuredContent"].get("sent").is_none(), "{again}");
}

#[test]
fn the_log_of_tool_calls_has_one_line_for_each_call_with_its_bytes_its_time_and_its_outcome() {
  let home = Home::new("mcp-calls").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let kept = Kept::default();
  let mut server = server(&home, &clone).unwrap().with_calls(kept.clone());
  let facts = call(&mut server, "cybri_facts", json!({})).unwrap();
  assert_eq!(facts["isError"], json!(false), "{facts}");
  let unknown = call(&mut server, "cybri_status", json!({ "job": "j404" })).unwrap();
  assert_eq!(unknown["isError"], json!(true), "{unknown}");
  let lines: Vec<Value> = String::from_utf8(kept.bytes())
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let outcomes: Vec<(&str, &str)> = lines
    .iter()
    .map(|line| {
      (
        line["tool"].as_str().unwrap(),
        line["outcome"].as_str().unwrap(),
      )
    })
    .collect();
  assert_eq!(
    outcomes,
    [("cybri_facts", "ok"), ("cybri_status", "job_unknown")]
  );
  for line in &lines {
    assert_eq!(line["host"], json!("h"), "{line}");
    assert!(line["args_bytes"].as_u64().unwrap() > 0, "{line}");
    assert!(line["result_bytes"].as_u64().unwrap() > 0, "{line}");
    assert!(line["ms"].is_u64(), "{line}");
  }
}

#[test]
fn a_refusal_of_the_host_during_the_send_is_a_tool_error_with_its_error_object() {
  // The host keeps more free space than its disk has, so its mirror
  // refuses the send's first chunk with disk_low.
  let home = full_home("mcp-send-refused").unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let rev = commit_file(&clone, "a-file", b"a line\n").unwrap();
  let mut server = server(&home, &clone).unwrap();
  let arguments = json!({ "request": "r1", "work": work_at(&home, &rev).unwrap() });
  let result = call(&mut server, "cybri_submit", arguments).unwrap();
  assert_eq!(result["isError"], json!(true), "{result}");
  let object: ErrorObject = serde_json::from_value(result["structuredContent"].clone()).unwrap();
  assert_eq!(object.kind(), ErrorKind::DiskLow, "{result}");
}
