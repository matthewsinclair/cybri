//! The tests of cybri's MCP server: its own methods, and each of its seven
//! tools through serve with the fake of the facade. Each tool's arguments,
//! less `host`, are its method's params, and its answer is the method's
//! result. A refusal is a tool error with the host's error object, and an
//! argument that does not fit is a tool error, with no call. The tests of a
//! submit that sends a revision through a real cybrid, and of the log of
//! tool calls, are in cybrid's tests/mcp.rs.

use cybrisvcs::fatline::testing::{Fake, REPLY_WAIT, job, serving, work};
use cybrisvcs::model::ids::Rev;
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::wire::Budget;

use super::*;
use crate::cli::peer;

/// A server whose hosts are these names, each at a socket that no test
/// connects to.
fn server_of(names: &[&str]) -> Server {
  let hosts = names
    .iter()
    .map(|name| {
      let path = PathBuf::from(format!("/nowhere/{name}.sock"));
      ((*name).to_owned(), Endpoint::Socket(path))
    })
    .collect();
  Server::new(hosts, BTreeMap::new())
}

/// The server's answer to `request`, with each session against serve with
/// `fake`.
fn ask(server: &mut Server, fake: &Fake, request: &Value) -> Option<Value> {
  let mut answer = None;
  serving(fake, 4, |connector| {
    let connect = |_: &Endpoint, _: Option<Trace>| {
      let stream = connector.stream();
      stream.set_read_timeout(Some(REPLY_WAIT)).unwrap();
      Client::over(stream, &peer())
    };
    answer = server.answer(&request.to_string(), &connect);
  })
  .assert_clean();
  answer
}

/// A request of `method` with `params`.
fn request(method: &str, params: Value) -> Value {
  json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
}

/// The result of a `tools/call` of `name` with `arguments`, against `fake`.
fn tool(server: &mut Server, fake: &Fake, name: &str, arguments: Value) -> Value {
  let call = request(
    "tools/call",
    json!({ "name": name, "arguments": arguments }),
  );
  let answer = ask(server, fake, &call).unwrap();
  assert_eq!(answer["id"], json!(7), "{answer}");
  answer["result"].clone()
}

#[test]
fn initialize_names_the_server_its_tools_and_the_version_that_both_speak() {
  let mut server = server_of(&["h1"]);
  let fake = Fake::default();
  for (asked, given) in [(VERSIONS[1], VERSIONS[1]), ("1999-01-01", VERSIONS[0])] {
    let answer = ask(
      &mut server,
      &fake,
      &request("initialize", json!({ "protocolVersion": asked })),
    )
    .unwrap();
    let result = &answer["result"];
    assert_eq!(result["protocolVersion"], json!(given), "{answer}");
    assert_eq!(result["serverInfo"]["name"], json!("cybri"), "{answer}");
    assert_eq!(result["capabilities"]["tools"]["listChanged"], json!(false));
  }
  assert!(fake.methods().is_empty(), "initialize reached a host");
}

#[test]
fn tools_list_gives_the_seven_tools_with_host_as_a_name_of_the_list() {
  let fake = Fake::default();
  for names in [&["h1"][..], &["h1", "h2"][..]] {
    let mut server = server_of(names);
    let answer = ask(&mut server, &fake, &request("tools/list", json!({}))).unwrap();
    let tools = answer["result"]["tools"].as_array().unwrap().clone();
    let given: Vec<&str> = tools
      .iter()
      .map(|tool| tool["name"].as_str().unwrap())
      .collect();
    let want: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
    assert_eq!(given, want);
    for listed in &tools {
      let schema = &listed["inputSchema"];
      assert_eq!(schema["type"], json!("object"), "{listed}");
      assert_eq!(
        schema["properties"]["host"]["enum"],
        json!(names),
        "{listed}"
      );
      let needs_host = schema["required"]
        .as_array()
        .unwrap()
        .contains(&json!("host"));
      assert_eq!(needs_host, names.len() > 1, "{listed}");
    }
  }
}

#[test]
fn each_tool_makes_its_one_call_with_its_arguments_as_the_methods_params() {
  let budget = serde_json::to_value(Budget::default()).unwrap();
  let cases = [
    ("cybri_facts", json!({}), Method::Facts),
    (
      "cybri_submit",
      json!({ "request": "r1", "work": work() }),
      Method::Submit,
    ),
    (
      "cybri_wait",
      json!({ "jobs": [job()], "until": "any", "bound_s": WAIT_CAP_S }),
      Method::Wait,
    ),
    (
      "cybri_status",
      json!({ "job": job(), "budget": budget }),
      Method::Status,
    ),
    (
      "cybri_result",
      json!({ "job": job(), "budget": budget }),
      Method::Result,
    ),
    (
      "cybri_logs",
      json!({ "job": job(), "task": "1", "stream": "stderr", "lens": "tap", "budget": budget }),
      Method::Logs,
    ),
    ("cybri_cancel", json!({ "job": job() }), Method::Cancel),
  ];
  for (name, arguments, method) in cases {
    let fake = Fake::default();
    let mut server = server_of(&["h1"]);
    let mut with_host = arguments.clone();
    with_host["host"] = json!("h1");
    let result = tool(&mut server, &fake, name, with_host);
    assert_eq!(fake.methods(), [Method::Hello, method], "{name}");
    let call = fake.calls().pop().unwrap();
    let params = if method == Method::Facts {
      Value::Null
    } else {
      arguments
    };
    assert_eq!(call.params, params, "{name}");
    assert_eq!(result["isError"], json!(false), "{name}: {result}");
    assert_eq!(
      Some(result["structuredContent"].clone()),
      call.result,
      "{name}"
    );
    let text = result["content"][0]["text"].as_str().unwrap();
    assert_eq!(
      serde_json::from_str::<Value>(text).unwrap(),
      result["structuredContent"]
    );
  }
}

#[test]
fn a_refusal_is_a_tool_error_with_the_hosts_error_object() {
  let fake = Fake::default();
  let refusal = Refusal::JobUnknown { job: job() };
  fake.refuse(Some(refusal.clone()));
  let mut server = server_of(&["h1"]);
  let result = tool(&mut server, &fake, "cybri_cancel", json!({ "job": job() }));
  assert_eq!(result["isError"], json!(true), "{result}");
  let object: ErrorObject = serde_json::from_value(result["structuredContent"].clone()).unwrap();
  assert_eq!(object.kind(), refusal.kind());
}

#[test]
fn a_submit_that_the_host_refuses_with_rev_missing_and_no_listed_clone_is_that_refusal() {
  let fake = Fake::default();
  let work = work();
  let refusal = Refusal::RevMissing {
    repo: work.workspace.repo.clone(),
    rev: work.workspace.rev.clone(),
  };
  fake.refuse(Some(refusal.clone()));
  let mut server = server_of(&["h1"]);
  let result = tool(
    &mut server,
    &fake,
    "cybri_submit",
    json!({ "request": "r1", "work": work }),
  );
  assert_eq!(result["isError"], json!(true), "{result}");
  let object: ErrorObject = serde_json::from_value(result["structuredContent"].clone()).unwrap();
  assert_eq!(object.kind(), ErrorKind::RevMissing);
  assert_eq!(
    fake.methods(),
    [Method::Hello, Method::Submit],
    "with no clone listed, nothing more goes"
  );
}

#[test]
fn an_argument_that_does_not_fit_is_a_tool_error_and_no_call_goes() {
  let rev = Rev::parse(&"a".repeat(40)).unwrap();
  let cases = [
    ("cybri_status", json!({ "job": 5 })),
    ("cybri_status", json!({})),
    ("cybri_facts", json!({ "budget": 4096 })),
    (
      "cybri_logs",
      json!({ "job": job(), "task": "1", "stream": "stdin" }),
    ),
    (
      "cybri_submit",
      json!({ "request": "r1", "work": { "rev": rev } }),
    ),
    (
      "cybri_wait",
      json!({ "jobs": [], "until": "all", "bound_s": 1 }),
    ),
  ];
  for (name, arguments) in cases {
    let fake = Fake::default();
    let mut server = server_of(&["h1"]);
    let result = tool(&mut server, &fake, name, arguments.clone());
    assert_eq!(
      result["isError"],
      json!(true),
      "{name} {arguments}: {result}"
    );
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(
      text.contains("do not fit") || text.contains("no arguments"),
      "{text}"
    );
    assert!(
      fake.methods().is_empty(),
      "{name} {arguments} reached a host"
    );
  }
}

#[test]
fn a_wait_over_the_cap_is_a_tool_error_that_says_to_wait_again_and_no_call_goes() {
  let fake = Fake::default();
  let mut server = server_of(&["h1"]);
  let result = tool(
    &mut server,
    &fake,
    "cybri_wait",
    json!({ "jobs": [job()], "until": "all", "bound_s": WAIT_CAP_S + 1 }),
  );
  assert_eq!(result["isError"], json!(true), "{result}");
  let text = result["content"][0]["text"].as_str().unwrap();
  assert!(text.contains("wait again"), "{text}");
  assert!(fake.methods().is_empty(), "the wait reached a host");
}

#[test]
fn host_defaults_to_the_one_host_and_is_needed_and_checked_with_two() {
  let fake = Fake::default();
  let mut one = server_of(&["h1"]);
  let result = tool(&mut one, &fake, "cybri_facts", json!({}));
  assert_eq!(result["isError"], json!(false), "{result}");
  let mut two = server_of(&["h1", "h2"]);
  for (arguments, said) in [
    (json!({}), "host is needed"),
    (json!({ "host": "h3" }), "has no host"),
  ] {
    let fake = Fake::default();
    let result = tool(&mut two, &fake, "cybri_facts", arguments);
    assert_eq!(result["isError"], json!(true), "{result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.contains(said), "{text}");
    assert!(fake.methods().is_empty(), "the call reached a host");
  }
}

#[test]
fn json_rpc_errors_for_a_bad_line_an_unknown_method_or_tool_and_no_answer_to_a_notification() {
  let fake = Fake::default();
  let mut server = server_of(&["h1"]);
  let connect = |_: &Endpoint, _: Option<Trace>| Err(ClientError::Closed);
  let unknown_method = request("resources/list", json!({})).to_string();
  let unknown_tool = request("tools/call", json!({ "name": "cybri_push" })).to_string();
  let cases = [
    ("not json", json!(null), PARSE_ERROR),
    (unknown_method.as_str(), json!(7), METHOD_NOT_FOUND),
    (unknown_tool.as_str(), json!(7), INVALID_PARAMS),
  ];
  for (line, id, code) in cases {
    let answer = server.answer(line, &connect).unwrap();
    assert_eq!(answer["id"], id, "{line}");
    assert_eq!(answer["error"]["code"], json!(code), "{line}");
  }
  let notification = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
  assert_eq!(server.answer(&notification.to_string(), &connect), None);
  let ping = server
    .answer(&request("ping", json!({})).to_string(), &connect)
    .unwrap();
  assert_eq!(ping["result"], json!({}));
  assert!(fake.methods().is_empty());
}
