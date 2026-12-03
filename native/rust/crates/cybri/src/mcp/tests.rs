//! The tests of cybri's MCP server: its own methods, and each of its tools
//! through serve with the fake of the facade. Each tool's arguments,
//! less `host`, are its method's params, and its answer is the method's
//! result, but for cybri_wait, whose answer is the end of each job that has
//! ended, cybri_logs, whose answer is a window of the log, and cybri_submit
//! with `revisions`, whose answer has a row for each revision. A refusal is a
//! tool error with the host's error object, and an argument that does not fit
//! is a tool error, with no call. The tests of
//! a submit that sends a revision through a real cybrid, and of the log of
//! tool calls, are in cybrid's tests/mcp.rs.
//!
//! The acceptance test AT-cceb6251.1, for AC-cceb6251.1, is the tools' side
//! after step 3's measure: cybri_submit's work is the schema of the model's
//! work, with the lenses that a host reads; each view's budget runs from the
//! smallest budget to the largest, with the default; a logs lens is one that
//! a host reads; and cybri_wait takes a bound up to its cap and refuses a
//! larger one (the tests of the call with each tool's arguments, of a wait
//! whose job has ended, and of a wait over the cap).
//!
//! The acceptance test AT-9a3c7dc3.2, for AC-9a3c7dc3.1 and AC-9a3c7dc3.2,
//! is the tools' part of the batch after the Socratic pass: cybri_wait gives
//! the end of a job that has ended from the calls of one connection, through
//! fatline's end, and a wait whose bound passed makes its one call and gives
//! no end; its budget is the tool's, and not a param of the method; and
//! cybri_submit's answer counts the tasks that end on their exit code alone,
//! as the host counts them at cybri/0.2. Its lenses, as the host filled
//! them, are the acceptance test AT-81f8306a.48, for AC-81f8306a.2.
//! A run that leaves its lens out now goes to the host as it is, which the
//! acceptance test AT-81f8306a.47, for AC-81f8306a.4, checks.
//! The tests of the end itself are the acceptance test AT-9a3c7dc3.1, in
//! cybrisvcs's fatline/end/tests.rs, and those of the command line's wait
//! are AT-9a3c7dc3.5, in cli/tests.rs.
//!
//! The acceptance tests AT-6afed86c.1, .2, and .3, for AC-6afed86c.1, .2,
//! and .3, are the tool's shape of one submit for several revisions.
//! AT-6afed86c.1: cybri_submit's revisions take 1 to MOST_REVISIONS distinct
//! commits in the shape of a work's revision, the work then leaves its
//! revision out, and a call that names both or neither, or a list out of its
//! bounds, is a tool error with no call. AT-6afed86c.2: the tool sends one
//! submit for each revision, in order, on one connection, each with the
//! request id that request_at gives, and a request over the room or two
//! revisions that share their first hex digits is a tool error with no call.
//! AT-6afed86c.3: the answer has one row for each revision in order, with its
//! host's answer, with the lenses and the exit_only_tasks of that revision,
//! or with its refusal; a refusal goes on to the next revision, and a
//! failure of the link stops the list, with a failed row and a not_sent
//! row for each revision after it. The tests of the model's part are
//! AT-6afed86c.4 and .5, in cybrisvcs's model/calls.rs.
//!
//! The window of a log is the host's (the host bank's package 8), and
//! AT-d81be5b7.1 changed with it: cybri_logs makes its one call for the window that its arguments name, from the end
//! by default, and its answer is the host's as it came; from, lines, and a
//! budget up to the tool's most are the window, the count, and the budget of
//! that call; and a side, a count, or a budget out of range is a tool error
//! with no call. The tests of the command line's logs are in cli/tests.rs.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};

use cybrisvcs::fatline::client::Ssh;
use cybrisvcs::fatline::end::{Read, default_budget, end};
use cybrisvcs::fatline::serve::served;
use cybrisvcs::fatline::testing::{
  Fake, Turn, agent, answer_line, hello_ok, job, methods_of, scripted, sent, serving, work,
};
use cybrisvcs::fatline::window::DEFAULT_WINDOW_BYTES;
use cybrisvcs::model::LensName;
use cybrisvcs::model::calls::{Caller, MOST_REVISIONS, Submitted, Waited, request_at};
use cybrisvcs::model::ids::Rev;
use cybrisvcs::model::refusal::Refusal;
use cybrisvcs::model::result::{JobResult, JobStatus};
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::wire::{Budget, Reach};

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
    let connect = |_: &Endpoint, _: Option<Trace>| Client::over(connector.stream(), &peer());
    answer = server.answer(&request.to_string(), &connect);
  })
  .assert_clean();
  answer
}

/// A request of `method` with `params`.
fn request(method: &str, params: Value) -> Value {
  json!({ "jsonrpc": JSONRPC, "id": 7, "method": method, "params": params })
}

/// The result of a tool call of `name` with `arguments`, against `fake`. The
/// request is `testing::tools_call`'s, which cybrid's tests send too.
fn tool(server: &mut Server, fake: &Fake, name: &str, arguments: Value) -> Value {
  let call = testing::tools_call(7, name, arguments);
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
    let me = peer();
    let info = json!({ "name": me.name, "version": me.version });
    assert_eq!(result["serverInfo"], info, "{answer}");
    assert_eq!(result["capabilities"]["tools"]["listChanged"], json!(false));
  }
  assert!(fake.methods().is_empty(), "initialize reached a host");
}

#[test]
fn tools_list_gives_each_tool_with_host_as_a_name_of_the_list() {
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

/// A part of the acceptance test AT-81f8306a.45, for AC-81f8306a.18: no
/// approval is an MCP tool. Each tool calls a method that an agent reaches,
/// and so no tool calls approvals.list or approvals.grant, which only the
/// human reaches.
#[test]
fn each_tool_calls_a_method_that_an_agent_reaches_so_no_approval_is_a_tool() {
  // The control: each approval is the human's alone, so a tool that called
  // one would fail the check of its reach.
  for approval in [Method::ApprovalsList, Method::ApprovalsGrant] {
    assert_eq!(approval.reach(), Reach::Human, "{}", approval.as_str());
  }
  for tool in &TOOLS {
    assert_eq!(
      tool.method.reach(),
      Reach::Agent,
      "{} calls {}",
      tool.name,
      tool.method.as_str()
    );
  }
}

/// The acceptance test AT-81f8306a.149, for I8b08d42: each method that serve
/// routes for an agent, and that an agent reaches, is the method of a tool,
/// so the tools are the methods of the facade that an agent calls.
#[test]
fn each_method_that_serve_routes_for_an_agent_is_the_method_of_a_tool() {
  let routed: BTreeSet<&str> = served(&Fake::default(), &Caller::Agent(agent("core")))
    .into_iter()
    .filter(|method| method.reach() == Reach::Agent)
    .map(Method::as_str)
    .collect();
  let tools: BTreeSet<&str> = TOOLS.iter().map(|tool| tool.method.as_str()).collect();
  assert_eq!(tools, routed);
}

/// The input schema of the tool `name`, as tools/list gives it.
fn input_schema(name: &str) -> Value {
  let listed = server_of(&["h1"]).tools().unwrap();
  let tool = listed
    .iter()
    .find(|tool| tool["name"] == json!(name))
    .unwrap_or_else(|| panic!("tools/list has no {name}"));
  tool["inputSchema"].clone()
}

/// A part of the acceptance test AT-cceb6251.1: each view that takes a
/// budget gives its range and its default in its schema, from the budget's
/// own constants, so a model asks for no budget that a host refuses.
/// cybri_logs's budget is its window's, which a test of AT-d81be5b7.1 checks.
#[test]
fn each_view_takes_a_budget_from_the_smallest_to_the_largest_with_the_default() {
  let views: Vec<&str> = TOOLS
    .iter()
    .filter(|tool| tool.params == Params::View)
    .map(|tool| tool.name)
    .collect();
  assert!(!views.is_empty(), "no tool takes a budget");
  for name in views {
    let budget = &input_schema(name)["properties"]["budget"];
    assert_eq!(budget["type"], json!("integer"), "{name}: {budget}");
    assert_eq!(
      budget["minimum"],
      json!(Budget::MIN.bytes()),
      "{name}: {budget}"
    );
    assert_eq!(
      budget["maximum"],
      json!(Budget::MAX.bytes()),
      "{name}: {budget}"
    );
    assert_eq!(
      budget["default"],
      json!(Budget::DEFAULT.bytes()),
      "{name}: {budget}"
    );
  }
}

/// A part of the acceptance test AT-cceb6251.1: cybri_submit's work is the
/// one schema that the model makes from the work's types for a submit, with
/// the lenses that a host reads, so the tool and the host's types cannot
/// differ. AT-6afed86c.1: that schema leaves the work's revision out of its
/// required fields, because a submit with revisions leaves it out.
#[test]
fn a_submits_work_is_the_works_schema_with_the_lenses_that_a_host_reads() {
  let work = &input_schema("cybri_submit")["properties"]["work"];
  let model = submit_work_schema(&HostLenses::reads()).unwrap();
  assert_eq!(work, &model, "{work}");
}

/// A part of the acceptance test AT-cceb6251.1: the lens of cybri_logs is
/// one of the lenses that a host of this build reads, as its facts list
/// them, and not each lens that the model names.
#[test]
fn a_logs_lens_is_one_of_the_lenses_that_a_host_reads() {
  let reads: Vec<&str> = HostLenses::reads()
    .into_iter()
    .map(|lens| lens.as_str())
    .collect();
  assert!(!reads.is_empty(), "a host reads no lens");
  let lens = &input_schema("cybri_logs")["properties"]["lens"];
  assert_eq!(lens["type"], json!("string"), "{lens}");
  assert_eq!(lens["enum"], json!(reads), "{lens}");
}

/// cybri_config's case is a part of the acceptance test AT-81f8306a.46, for
/// AC-81f8306a.13: the tool makes one call of config, with no params, and
/// its answer is the host's answer.
#[test]
fn each_tool_of_one_method_makes_its_one_call_with_its_arguments_as_the_methods_params() {
  let budget = serde_json::to_value(Budget::default()).unwrap();
  let cases = [
    ("cybri_facts", json!({}), Method::Facts),
    ("cybri_config", json!({}), Method::Config),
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
    ("cybri_cancel", json!({ "job": job() }), Method::Cancel),
    (
      "cybri_jobs",
      json!({ "ended": 1, "cpu": true, "budget": budget }),
      Method::Jobs,
    ),
  ];
  for (name, arguments, method) in cases {
    let fake = Fake::default();
    let mut server = server_of(&["h1"]);
    let mut with_host = arguments.clone();
    with_host["host"] = json!("h1");
    let result = tool(&mut server, &fake, name, with_host);
    assert_eq!(fake.methods(), [Method::Hello, method], "{name}");
    let call = fake.calls().pop().unwrap();
    let params = if matches!(method, Method::Facts | Method::Config) {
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

/// The acceptance test AT-81f8306a.60, for AC-81f8306a.11, and a part of
/// AT-d81be5b7.1, changed at cybri/0.2: cybri_logs makes its one call for the
/// log's tail within the window's default budget, with the params of logs
/// that its arguments name, and its answer is the host's as it came.
#[test]
fn cybri_logs_asks_for_the_tail_and_gives_the_host_s_answer_as_it_came() {
  let fake = Fake::default();
  fake.give_five_lines();
  let mut server = server_of(&["h1"]);
  let arguments = json!({
    "host": "h1", "job": job(), "task": "1", "stream": "stderr", "lens": "tap"
  });
  let result = tool(&mut server, &fake, "cybri_logs", arguments);
  assert_eq!(result["isError"], json!(false), "{result}");
  assert_eq!(fake.methods(), [Method::Hello, Method::Logs]);
  let asked = json!({
    "job": job(), "task": "1", "stream": "stderr", "lens": "tap", "budget": DEFAULT_WINDOW_BYTES
  });
  assert_eq!(params_of(&fake, Method::Logs), [asked]);
  let host = fake.calls().pop().unwrap().result.unwrap();
  assert_eq!(result["structuredContent"], host, "{result}");
  let text = result["content"][0]["text"].as_str().unwrap();
  assert_eq!(serde_json::from_str::<Value>(text).unwrap(), host);
}

/// A part of AT-d81be5b7.1, changed at cybri/0.2: from, lines, and a budget
/// up to the tool's most are the window, the count, and the budget of
/// cybri_logs's one call.
#[test]
fn cybri_logs_takes_from_lines_and_a_budget_up_to_its_most() {
  let cases = [
    (
      json!({ "from": "start" }),
      json!({ "from": "start", "budget": DEFAULT_WINDOW_BYTES }),
    ),
    (
      json!({ "from": "end", "lines": 3 }),
      json!({ "lines": 3, "budget": DEFAULT_WINDOW_BYTES }),
    ),
    (
      json!({ "budget": LOGS_MOST_BYTES }),
      json!({ "budget": LOGS_MOST_BYTES }),
    ),
  ];
  for (window_arguments, asked) in cases {
    let fake = Fake::default();
    fake.give_five_lines();
    let mut server = server_of(&["h1"]);
    let mut arguments = json!({ "job": job(), "task": "1" });
    for (key, value) in window_arguments.as_object().unwrap() {
      arguments[key] = value.clone();
    }
    let result = tool(&mut server, &fake, "cybri_logs", arguments);
    assert_eq!(
      result["isError"],
      json!(false),
      "{window_arguments}: {result}"
    );
    assert_eq!(
      fake.methods(),
      [Method::Hello, Method::Logs],
      "{window_arguments}"
    );
    let mut want = json!({ "job": job(), "task": "1", "stream": "stdout" });
    for (key, value) in asked.as_object().unwrap() {
      want[key] = value.clone();
    }
    assert_eq!(params_of(&fake, Method::Logs), [want], "{window_arguments}");
    let host = fake.calls().pop().unwrap().result.unwrap();
    assert_eq!(result["structuredContent"], host, "{window_arguments}");
  }
}

/// The acceptance test AT-81f8306a.61, for AC-81f8306a.11: cybri_logs takes
/// no window, which from names: one given is a tool error, and no call goes.
#[test]
fn cybri_logs_takes_no_window_because_from_names_the_side() {
  let fake = Fake::default();
  let mut server = server_of(&["h1"]);
  let arguments = json!({ "job": job(), "task": "1", "window": "head" });
  let result = tool(&mut server, &fake, "cybri_logs", arguments);
  assert_eq!(result["isError"], json!(true), "{result}");
  let text = result["content"][0]["text"].as_str().unwrap();
  assert!(text.contains("from"), "{text}");
  assert!(fake.methods().is_empty(), "the call reached a host");
}

/// AT-d81be5b7.1 and .2: cybri_logs's schema takes from, end or start with
/// end the default; lines from 1; and a budget from the smallest that a
/// host takes to the tool's most, with the window's default. Each argument
/// that the tool takes out for the window is in the schema.
#[test]
fn cybri_logs_takes_from_end_by_default_lines_from_one_and_a_budget_up_to_its_most() {
  let properties = &input_schema("cybri_logs")["properties"];
  let from = &properties["from"];
  assert_eq!(from["type"], json!("string"), "{from}");
  assert_eq!(from["enum"], json!(["end", "start"]), "{from}");
  assert_eq!(from["default"], json!("end"), "{from}");
  let lines = &properties["lines"];
  let asked = &shape_of::<Asked>()["properties"]["lines"];
  assert_eq!(lines["type"], asked["type"], "{lines}");
  assert_eq!(lines["minimum"], json!(1), "{lines}");
  let budget = &properties["budget"];
  assert_eq!(budget["type"], json!("integer"), "{budget}");
  assert_eq!(budget["minimum"], json!(Budget::MIN.bytes()), "{budget}");
  assert_eq!(budget["maximum"], json!(LOGS_MOST_BYTES), "{budget}");
  assert_eq!(budget["default"], json!(DEFAULT_WINDOW_BYTES), "{budget}");
  assert!(
    DEFAULT_WINDOW_BYTES <= LOGS_MOST_BYTES && LOGS_MOST_BYTES <= Budget::MAX.bytes(),
    "the default or the most is out of a budget's range"
  );
  let window = shape_of::<Asked>();
  for key in window["properties"].as_object().unwrap().keys() {
    assert!(properties.get(key).is_some(), "the schema has no {key}");
  }
}

/// The params of the fake's calls of `method`, in order.
fn params_of(fake: &Fake, method: Method) -> Vec<Value> {
  fake
    .calls()
    .into_iter()
    .filter(|call| call.method == method)
    .map(|call| call.params)
    .collect()
}

/// The result of the fake's last call of `method`, as the type `T`.
fn result_of<T: DeserializeOwned>(fake: &Fake, method: Method) -> T {
  let call = fake
    .calls()
    .into_iter()
    .rev()
    .find(|call| call.method == method)
    .unwrap_or_else(|| panic!("the fake took no {method:?}"));
  serde_json::from_value(call.result.unwrap()).unwrap()
}

/// A part of the acceptance tests AT-9a3c7dc3.2 and AT-cceb6251.1: a wait
/// at the cap whose job has ended gives the end of that job, from a wait, a
/// status, and a result on one connection. The end is fatline's, from what
/// the fake gave, within the default budget of one job, and the status and
/// the result are read with the largest budget.
#[test]
fn a_wait_whose_job_has_ended_gives_its_end_from_a_wait_a_status_and_a_result_on_one_connection() {
  let fake = Fake::default();
  fake.give_verdict(Some(Verdict::Pass));
  let mut server = server_of(&["h1"]);
  let arguments = json!({ "jobs": [job()], "until": "all", "bound_s": WAIT_CAP_S });
  let result = tool(&mut server, &fake, "cybri_wait", arguments.clone());
  assert_eq!(result["isError"], json!(false), "{result}");
  assert_eq!(
    fake.methods(),
    [Method::Hello, Method::Wait, Method::Status, Method::Result]
  );
  assert_eq!(params_of(&fake, Method::Wait), [arguments]);
  let view = json!({ "job": job(), "budget": Budget::MAX.bytes() });
  assert_eq!(
    params_of(&fake, Method::Status),
    std::slice::from_ref(&view)
  );
  assert_eq!(params_of(&fake, Method::Result), [view]);
  let waited: Waited = result_of(&fake, Method::Wait);
  let read = Read {
    status: result_of::<JobStatus>(&fake, Method::Status),
    result: result_of::<JobResult>(&fake, Method::Result),
  };
  let want = end(waited, &[read], &[], default_budget(1)).unwrap();
  assert_eq!(
    result["structuredContent"],
    serde_json::to_value(&want).unwrap()
  );
  assert_eq!(
    result["structuredContent"]["jobs"][0]["end"]["verdict"],
    json!("pass"),
    "{result}"
  );
  let text = result["content"][0]["text"].as_str().unwrap();
  assert_eq!(
    serde_json::from_str::<Value>(text).unwrap(),
    result["structuredContent"]
  );
}

/// A part of the acceptance test AT-9a3c7dc3.2: a wait whose bound passed
/// before its job ended makes its one call, and its answer has no end.
#[test]
fn a_wait_whose_bound_passed_makes_its_one_call_and_gives_no_end() {
  let fake = Fake::default();
  fake.pass_bound(true);
  let mut server = server_of(&["h1"]);
  let arguments = json!({ "jobs": [job()], "until": "any", "bound_s": 1 });
  let result = tool(&mut server, &fake, "cybri_wait", arguments);
  assert_eq!(result["isError"], json!(false), "{result}");
  assert_eq!(fake.methods(), [Method::Hello, Method::Wait]);
  assert_eq!(
    result["structuredContent"],
    json!({ "jobs": [{ "job": job(), "state": "queued" }], "bound_passed": true })
  );
}

/// A part of the acceptance test AT-9a3c7dc3.2: a wait's budget is the
/// tool's, so it is not in the method's params, and a budget out of range
/// is a tool error, with no call.
#[test]
fn a_wait_s_budget_is_not_a_param_of_the_method_and_one_out_of_range_is_a_tool_error() {
  let fake = Fake::default();
  fake.pass_bound(true);
  let mut server = server_of(&["h1"]);
  let wait = json!({ "jobs": [job()], "until": "any", "bound_s": 1 });
  let mut arguments = wait.clone();
  arguments["budget"] = json!(Budget::MAX.bytes());
  let result = tool(&mut server, &fake, "cybri_wait", arguments);
  assert_eq!(result["isError"], json!(false), "{result}");
  assert_eq!(params_of(&fake, Method::Wait), std::slice::from_ref(&wait));
  for budget in [Budget::MIN.bytes() - 1, Budget::MAX.bytes() + 1] {
    let fake = Fake::default();
    let mut arguments = wait.clone();
    arguments["budget"] = json!(budget);
    let result = tool(&mut server, &fake, "cybri_wait", arguments);
    assert_eq!(result["isError"], json!(true), "{budget}: {result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("arguments do not fit: "), "{text}");
    assert!(
      fake.methods().is_empty(),
      "a wait with a budget of {budget} reached a host"
    );
  }
}

/// A part of the acceptance test AT-9a3c7dc3.2: a wait's budget runs from
/// the smallest budget to the largest, from the budget's own constants, and
/// its words give the default for each job, which grows with the jobs.
#[test]
fn a_wait_s_budget_runs_from_the_smallest_to_the_largest_and_its_default_is_for_each_job() {
  let budget = &input_schema("cybri_wait")["properties"]["budget"];
  assert_eq!(budget["type"], json!("integer"), "{budget}");
  assert_eq!(budget["minimum"], json!(Budget::MIN.bytes()), "{budget}");
  assert_eq!(budget["maximum"], json!(Budget::MAX.bytes()), "{budget}");
  assert!(budget.get("default").is_none(), "{budget}");
  let words = budget["description"].as_str().unwrap();
  let each = format!("{} for each job", Budget::DEFAULT.bytes());
  assert!(words.contains(&each), "{words}");
  let required = &input_schema("cybri_wait")["required"];
  assert!(
    !required.as_array().unwrap().contains(&json!("budget")),
    "{required}"
  );
}

/// A clock that gives these times in order, one at each read, for a server
/// that reads its clock at the start and at the end of each tool call.
fn clock_of(times: Vec<Instant>) -> impl Fn() -> Instant {
  let times = RefCell::new(VecDeque::from(times));
  move || {
    times
      .borrow_mut()
      .pop_front()
      .expect("the server read its clock more often than the test planned")
  }
}

/// The bound of each wait that reached the fake, in order.
fn wait_bounds(fake: &Fake) -> Vec<Value> {
  params_of(fake, Method::Wait)
    .into_iter()
    .map(|params| params["bound_s"].clone())
    .collect()
}

/// A wait at the cap for the fake's job, whose end the fake gives.
fn wait_at_the_cap() -> Value {
  json!({ "jobs": [job()], "until": "all", "bound_s": WAIT_CAP_S })
}

/// A part of the acceptance test AT-9a3c7dc3.6, for AC-9a3c7dc3.6: of two
/// waits of the cap in one batch of tool calls, the second goes to the host
/// with a bound of 0, because the first took the whole cap.
#[test]
fn two_waits_of_the_cap_in_one_batch_of_calls_give_the_second_a_bound_of_0() {
  let cap = Duration::from_secs(WAIT_CAP_S);
  let next = BATCH_GAP / 2;
  let t0 = Instant::now();
  let times = vec![t0, t0 + cap, t0 + cap + next, t0 + cap + next];
  let mut server = server_of(&["h1"]).with_clock(clock_of(times));
  let fake = Fake::default();
  fake.give_verdict(Some(Verdict::Pass));
  for _ in 0..2 {
    let result = tool(&mut server, &fake, "cybri_wait", wait_at_the_cap());
    assert_eq!(result["isError"], json!(false), "{result}");
  }
  assert_eq!(wait_bounds(&fake), [json!(WAIT_CAP_S), json!(0)]);
}

/// A part of the acceptance test AT-9a3c7dc3.6: a wait that comes in the
/// batch of a submit goes with the cap less the time since the submit
/// started, which is rounded up to whole seconds, so the bound is rounded
/// down and the batch never waits more than the cap.
#[test]
fn a_wait_in_the_batch_of_a_submit_gets_the_cap_less_the_time_since_the_submit_started() {
  let took = Duration::from_millis(2100);
  let t0 = Instant::now();
  let times = vec![t0, t0 + took, t0 + took, t0 + took];
  let mut server = server_of(&["h1"]).with_clock(clock_of(times));
  let fake = Fake::default();
  fake.give_verdict(Some(Verdict::Pass));
  let submit = tool(
    &mut server,
    &fake,
    "cybri_submit",
    json!({ "request": "r1", "work": sent(&work()) }),
  );
  assert_eq!(submit["isError"], json!(false), "{submit}");
  let result = tool(&mut server, &fake, "cybri_wait", wait_at_the_cap());
  assert_eq!(result["isError"], json!(false), "{result}");
  let spent = took.as_secs() + u64::from(took.subsec_nanos() > 0);
  assert_eq!(wait_bounds(&fake), [json!(WAIT_CAP_S - spent)]);
}

/// A part of the acceptance test AT-9a3c7dc3.6: a call that starts more than
/// the batch's gap after the last answer starts a new batch, so a wait
/// there gets the whole cap again.
#[test]
fn a_wait_after_a_gap_longer_than_the_batch_s_gets_the_whole_cap() {
  let cap = Duration::from_secs(WAIT_CAP_S);
  let later = BATCH_GAP * 2;
  let t0 = Instant::now();
  let times = vec![t0, t0 + cap, t0 + cap + later, t0 + cap + later];
  let mut server = server_of(&["h1"]).with_clock(clock_of(times));
  let fake = Fake::default();
  fake.give_verdict(Some(Verdict::Pass));
  for _ in 0..2 {
    let result = tool(&mut server, &fake, "cybri_wait", wait_at_the_cap());
    assert_eq!(result["isError"], json!(false), "{result}");
  }
  assert_eq!(wait_bounds(&fake), [json!(WAIT_CAP_S), json!(WAIT_CAP_S)]);
}

/// A part of the acceptance test AT-9a3c7dc3.2, changed at cybri/0.2:
/// cybri_submit's answer counts the tasks that end on their exit code alone
/// as its host counts them, from the lenses that the host filled. The host
/// here fills tap in the one run of the fake's work, which names no lens, so
/// its count is not the count of the work as sent. The work reaches the
/// host as the model writes it.
#[test]
fn a_submit_s_answer_counts_the_tasks_that_end_on_their_exit_code_alone() {
  let fake = Fake::filling(LensName::Tap);
  let mut server = server_of(&["h1"]);
  let arguments = json!({ "request": "r1", "work": sent(&work()) });
  let result = tool(&mut server, &fake, "cybri_submit", arguments.clone());
  assert_eq!(result["isError"], json!(false), "{result}");
  let submit: Submit = serde_json::from_value(arguments).unwrap();
  assert_eq!(
    params_of(&fake, Method::Submit),
    [serde_json::to_value(&submit).unwrap()]
  );
  let host = fake.calls().pop().unwrap().result.unwrap();
  assert_ne!(
    host["exit_only_tasks"],
    json!(work().exit_only_tasks().unwrap()),
    "the control: the host's count is not the count of the work as sent"
  );
  assert_eq!(
    result["structuredContent"]["exit_only_tasks"], host["exit_only_tasks"],
    "{result}"
  );
}

/// The acceptance test AT-81f8306a.48, for AC-81f8306a.2: cybri_submit's
/// answer is its host's answer as it came, with each step's lens as the host
/// filled it, and whether the job parked. The host here fills tap in the one
/// run of the fake's work, which names no lens, and parks the job.
#[test]
fn a_submit_s_answer_is_its_host_s_as_it_came_with_the_lenses_that_the_host_filled() {
  let fake = Fake::filling(LensName::Tap).parking();
  let mut server = server_of(&["h1"]);
  let arguments = json!({ "request": "r1", "work": sent(&work()) });
  let result = tool(&mut server, &fake, "cybri_submit", arguments);
  assert_eq!(result["isError"], json!(false), "{result}");
  let host = fake.calls().pop().unwrap().result.unwrap();
  assert_ne!(
    host["lenses"],
    json!(work().lenses()),
    "the control: the host filled a lens"
  );
  assert_eq!(host["parked"], json!(true), "the control: the host parked");
  assert_eq!(result["structuredContent"], host, "{result}");
}

/// A part of the acceptance test AT-81f8306a.47, for AC-81f8306a.4: a
/// submit whose run leaves its lens key out goes to the host as it is, with
/// no lens, for a step that runs once and for a step that runs once for each
/// item, because the host fills each run's lens.
#[test]
fn a_submit_whose_run_leaves_its_lens_out_goes_to_the_host_with_no_lens() {
  let once = serde_json::to_value(work()).unwrap();
  let mut each = sent(&work());
  each["steps"][0]["does"] = json!({
    "each": { "items": ["a", "b"], "at_once": 1, "run": { "verb": "lint", "args": ["{item}"] } }
  });
  for work in [once, each] {
    let fake = Fake::default();
    let mut server = server_of(&["h1"]);
    let result = tool(
      &mut server,
      &fake,
      "cybri_submit",
      json!({ "request": "r1", "work": work }),
    );
    assert_eq!(result["isError"], json!(false), "{result}");
    assert_eq!(fake.methods(), [Method::Hello, Method::Submit]);
    let submitted = params_of(&fake, Method::Submit);
    let does = &submitted[0]["work"]["steps"][0]["does"];
    let run = does.get("run").or_else(|| does["each"].get("run")).unwrap();
    assert!(run.get("lens").is_none_or(Value::is_null), "{does}");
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
    json!({ "request": "r1", "work": sent(&work) }),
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
      "cybri_logs",
      json!({ "job": job(), "task": "1", "from": "middle" }),
    ),
    (
      "cybri_logs",
      json!({ "job": job(), "task": "1", "lines": 0 }),
    ),
    (
      "cybri_logs",
      json!({ "job": job(), "task": "1", "budget": LOGS_MOST_BYTES + 1 }),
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
      text.starts_with("arguments do not fit: ") || text.contains("no arguments"),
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
    (json!({ "host": "h3" }), "host list has no host"),
  ] {
    let fake = Fake::default();
    let result = tool(&mut two, &fake, "cybri_facts", arguments);
    assert_eq!(result["isError"], json!(true), "{result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with(said), "{text}");
    assert!(fake.methods().is_empty(), "the call reached a host");
  }
}

#[test]
fn json_rpc_errors_for_a_bad_line_an_unknown_method_or_tool_and_no_answer_to_a_notification() {
  let fake = Fake::default();
  let mut server = server_of(&["h1"]);
  let connect = |_: &Endpoint, _: Option<Trace>| Err(ClientError::Closed);
  let unknown_method = request("resources/list", json!({})).to_string();
  let unknown_tool = testing::tools_call(7, "cybri_push", json!({})).to_string();
  let cases = [
    ("not json", json!(null), ErrorKind::ParseError),
    (unknown_method.as_str(), json!(7), ErrorKind::MethodNotFound),
    (unknown_tool.as_str(), json!(7), ErrorKind::InvalidParams),
  ];
  for (line, id, kind) in cases {
    let answer = server.answer(line, &connect).unwrap();
    assert_eq!(answer["id"], id, "{line}");
    assert_eq!(answer["error"]["code"], json!(kind.code()), "{line}");
  }
  let notification = json!({ "jsonrpc": JSONRPC, "method": "notifications/initialized" });
  assert_eq!(server.answer(&notification.to_string(), &connect), None);
  let ping = server
    .answer(&request("ping", json!({})).to_string(), &connect)
    .unwrap();
  assert_eq!(ping["result"], json!({}));
  assert!(fake.methods().is_empty());
}

/// The hex digits of a full revision of the fixture's work.
fn full_hex() -> usize {
  work().workspace.rev.as_str().len()
}

/// A full revision whose first REVISION_SUFFIX_HEX digits are `digit` and
/// whose others are 0. Two of them made of different digits differ in their
/// first digits alone, so a request id from any other part of them is one
/// id for both.
fn rev_of(digit: char) -> Rev {
  let head = digit.to_string().repeat(REVISION_SUFFIX_HEX);
  Rev::parse(&format!(
    "{head}{}",
    "0".repeat(full_hex() - REVISION_SUFFIX_HEX)
  ))
  .unwrap()
}

/// The fixture's work as a client sends it, with no revision of its own.
fn sent_with_no_rev() -> Value {
  let mut sent = sent(&work());
  sent["workspace"].as_object_mut().unwrap().remove("rev");
  sent
}

/// cybri_submit's arguments for the fixture's work at each of `revisions`.
fn submit_with(revisions: &[Rev]) -> Value {
  json!({ "request": "r1", "work": sent_with_no_rev(), "revisions": revisions })
}

/// The result of cybri_submit with `arguments` against a fresh fake, and
/// that fake.
fn submitted(arguments: Value) -> (Value, Fake) {
  let fake = Fake::default();
  let mut server = server_of(&["h1"]);
  let result = tool(&mut server, &fake, "cybri_submit", arguments);
  (result, fake)
}

/// A part of AT-6afed86c.1: revisions take 1 to MOST_REVISIONS distinct
/// commits, each in the shape of the work's own revision, and the request's
/// words give its room. The tool's words say when to name revisions and what
/// the answer holds (AC-6afed86c.4).
#[test]
fn a_submit_s_revisions_take_up_to_the_most_distinct_commits_in_the_shape_of_a_work_s_revision() {
  let schema = input_schema("cybri_submit");
  let revisions = &schema["properties"]["revisions"];
  assert_eq!(revisions["type"], json!("array"));
  assert_eq!(revisions["minItems"], json!(1));
  assert_eq!(revisions["maxItems"], json!(MOST_REVISIONS));
  assert_eq!(revisions["uniqueItems"], json!(true));
  let model = cybrisvcs::model::work::schema(&HostLenses::reads());
  assert_eq!(
    revisions["items"],
    model["properties"]["workspace"]["properties"]["rev"]
  );
  assert!(
    !schema["required"]
      .as_array()
      .unwrap()
      .contains(&json!(REVISIONS))
  );
  let request = &schema["properties"]["request"];
  assert_eq!(request["maxLength"], json!(RequestId::MAX));
  let words = request["description"].as_str().unwrap();
  for part in [
    REQUEST_ROOM_WITH_REVISION.to_string(),
    REVISION_SUFFIX_HEX.to_string(),
    REVISION_MARK.to_owned(),
  ] {
    assert!(words.contains(&part), "{words}");
  }
  let listed = server_of(&["h1"]).tools().unwrap();
  let submit = listed
    .iter()
    .find(|tool| tool["name"] == json!("cybri_submit"))
    .unwrap();
  let said = submit["description"].as_str().unwrap();
  for part in [
    REVISIONS,
    "workspace.rev",
    "refusal",
    "failed",
    "not_sent",
    "same arguments",
  ] {
    assert!(said.contains(part), "{said}");
  }
}

/// A part of AT-6afed86c.1: a submit that names its work's revision and
/// revisions too, or neither, is a tool error, and no call goes.
#[test]
fn a_submit_that_names_both_a_revision_and_revisions_or_neither_is_a_tool_error_and_no_call_goes() {
  let both = json!({ "request": "r1", "work": sent(&work()), "revisions": [rev_of('1')] });
  let neither = json!({ "request": "r1", "work": sent_with_no_rev() });
  for arguments in [both, neither] {
    let (result, fake) = submitted(arguments);
    assert_eq!(result["isError"], json!(true), "{result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("revision"), "{text}");
    assert!(fake.methods().is_empty(), "the submit reached a host");
  }
}

/// A part of AT-6afed86c.1: a list with no revision, with more than the
/// most, or with one that is not a full commit id, is a tool error, and no
/// call goes.
#[test]
fn a_list_of_revisions_out_of_its_bounds_is_a_tool_error_and_no_call_goes() {
  // One more than the most, each with first digits of its own, so that the
  // list is refused for its count alone.
  let tail = "0".repeat(full_hex() - REVISION_SUFFIX_HEX);
  let many: Vec<Value> = (0..=MOST_REVISIONS)
    .map(|n| json!(format!("{n:0width$x}{tail}", width = REVISION_SUFFIX_HEX)))
    .collect();
  for list in [json!([]), Value::Array(many), json!(["abc"])] {
    let (result, fake) =
      submitted(json!({ "request": "r1", "work": sent_with_no_rev(), "revisions": list }));
    assert_eq!(result["isError"], json!(true), "{result}");
    assert!(fake.methods().is_empty(), "the submit reached a host");
  }
}

/// A part of AT-6afed86c.2: the tool sends one submit for each revision, in
/// the list's order, on one connection, each with the request id of the
/// criterion's form, which request_at gives: the request id, the mark, and
/// the revision's first hex digits. Each work is at its revision.
#[test]
fn a_submit_with_revisions_sends_one_submit_for_each_in_order_with_its_request_id() {
  let revisions = [rev_of('1'), rev_of('2'), rev_of('3')];
  let (result, fake) = submitted(submit_with(&revisions));
  assert_eq!(result["isError"], json!(false), "{result}");
  let mut want = vec![Method::Hello];
  want.extend(revisions.iter().map(|_| Method::Submit));
  assert_eq!(fake.methods(), want);
  let request = RequestId::parse("r1").unwrap();
  let given = params_of(&fake, Method::Submit);
  assert_eq!(given.len(), revisions.len());
  for (rev, params) in revisions.iter().zip(&given) {
    let submit: Submit = serde_json::from_value(params.clone()).unwrap();
    let form = format!(
      "{request}{REVISION_MARK}{}",
      &rev.as_str()[..REVISION_SUFFIX_HEX]
    );
    assert_eq!(submit.request.as_str(), form);
    assert_eq!(submit.request, request_at(&request, rev).unwrap());
    let mut at = work();
    at.workspace.rev = rev.clone();
    assert_eq!(submit.work, at);
  }
}

/// A part of AT-6afed86c.2: with revisions, a request id longer than the
/// room is a tool error that names the room, and no call goes, and one as
/// long as the room goes.
#[test]
fn a_request_over_the_room_with_revisions_is_a_tool_error_and_no_call_goes() {
  for (bytes, refused) in [
    (REQUEST_ROOM_WITH_REVISION + 1, true),
    (REQUEST_ROOM_WITH_REVISION, false),
  ] {
    let mut arguments = submit_with(&[rev_of('1')]);
    arguments["request"] = json!("r".repeat(bytes));
    let (result, fake) = submitted(arguments);
    assert_eq!(result["isError"], json!(refused), "{result}");
    assert_eq!(fake.methods().is_empty(), refused, "{result}");
    if refused {
      let text = result["content"][0]["text"].as_str().unwrap();
      assert!(
        text.contains(&REQUEST_ROOM_WITH_REVISION.to_string()),
        "{text}"
      );
    }
  }
}

/// A part of AT-6afed86c.2: two revisions that share their first hex
/// digits would give one request id, so the list is a tool error, and no
/// call goes.
#[test]
fn a_list_whose_revisions_share_their_first_hex_digits_is_a_tool_error_and_no_call_goes() {
  let full = work().workspace.rev.as_str().len();
  let head = "a".repeat(REVISION_SUFFIX_HEX);
  let one = Rev::parse(&format!("{head}{}", "b".repeat(full - REVISION_SUFFIX_HEX))).unwrap();
  let two = Rev::parse(&format!("{head}{}", "c".repeat(full - REVISION_SUFFIX_HEX))).unwrap();
  let (result, fake) = submitted(submit_with(&[one, two]));
  assert_eq!(result["isError"], json!(true), "{result}");
  let text = result["content"][0]["text"].as_str().unwrap();
  assert!(text.contains("share"), "{text}");
  assert!(fake.methods().is_empty(), "the submit reached a host");
}

/// The acceptance test AT-81f8306a.57, for AC-81f8306a.2: a work that cannot
/// be planned, at several revisions, is a tool error, and no call goes.
#[test]
fn a_work_that_cannot_be_planned_at_several_revisions_is_a_tool_error_and_no_call_goes() {
  let mut arguments = submit_with(&[rev_of('1'), rev_of('2')]);
  arguments["work"]["steps"] = json!([]);
  let (result, fake) = submitted(arguments);
  assert_eq!(result["isError"], json!(true), "{result}");
  let text = result["content"][0]["text"].as_str().unwrap();
  assert!(text.contains(": work cannot be planned: "), "{text}");
  assert!(fake.methods().is_empty(), "the submit reached a host");
}

/// A part of AT-6afed86c.3, changed at cybri/0.2: the answer has one row
/// for each revision, in the list's order: the revision, and its host's
/// answer as it came, with the job, the lenses, and the exit_only_tasks of
/// that revision. The tool adds no count of its own. The host here fills tap
/// in the run that names no lens, so its count is not the work's, and gives
/// each submit a job of its own.
#[test]
fn the_answer_gives_each_revision_its_job_in_order_with_its_hosts_lenses_and_count() {
  let revisions = [rev_of('1'), rev_of('2')];
  let fake = Fake::filling(LensName::Tap).numbering();
  let mut server = server_of(&["h1"]);
  let result = tool(&mut server, &fake, "cybri_submit", submit_with(&revisions));
  assert_eq!(result["isError"], json!(false), "{result}");
  let rows: Vec<Value> = fake
    .calls()
    .into_iter()
    .filter(|call| call.method == Method::Submit)
    .zip(&revisions)
    .map(|(call, rev)| {
      let mut row = call.result.unwrap();
      row["rev"] = json!(rev.as_str());
      row
    })
    .collect();
  assert_eq!(rows.len(), revisions.len());
  assert_eq!(result["structuredContent"], json!({ "jobs": rows }));
}

/// A part of AT-6afed86c.3: a refusal of one revision is its row, with the
/// host's error object, and the revisions after it still go.
#[test]
fn a_refusal_of_one_revision_is_its_row_and_the_revisions_after_it_still_go() {
  let revisions = [rev_of('1'), rev_of('2'), rev_of('3')];
  let fake = Fake::default();
  let refusal = Refusal::JobUnknown { job: job() };
  fake.refuse_rev(revisions[1].clone(), refusal.clone());
  let mut server = server_of(&["h1"]);
  let result = tool(&mut server, &fake, "cybri_submit", submit_with(&revisions));
  assert_eq!(result["isError"], json!(false), "{result}");
  let rows = result["structuredContent"]["jobs"]
    .as_array()
    .unwrap()
    .clone();
  assert_eq!(rows.len(), revisions.len());
  assert_eq!(rows[0]["job"], json!(job()), "{result}");
  let object: ErrorObject = serde_json::from_value(rows[1]["refused"].clone()).unwrap();
  assert_eq!(object.kind(), refusal.kind());
  assert_eq!(rows[2]["job"], json!(job()), "{result}");
  assert_eq!(
    params_of(&fake, Method::Submit).len(),
    revisions.len(),
    "a submit was not sent"
  );
}

/// A part of AT-6afed86c.3: a failure of the link stops the list. The
/// revision whose submit got no answer has a row that says failed, with the
/// client's words, and each revision after it has a row that says not_sent,
/// as no submit of it went.
#[test]
fn a_failure_of_the_link_stops_the_list_with_a_failed_row_and_not_sent_rows_after_it() {
  let revisions = [rev_of('1'), rev_of('2'), rev_of('3')];
  // A host that answers hello and the first submit, then reads the second
  // submit and closes the stream with no answer.
  let submitted = Submitted {
    job: job(),
    lenses: vec![None],
    exit_only_tasks: 1,
    parked: false,
  };
  let (ours, host) = scripted(vec![
    Turn::Answer(hello_ok()),
    Turn::Answer(answer_line(2, &submitted)),
    Turn::ReadThenClose,
  ]);
  let stream = RefCell::new(Some(ours));
  let connect = |_: &Endpoint, _: Option<Trace>| {
    let stream = stream.borrow_mut().take().ok_or(ClientError::Closed)?;
    Client::over(stream, &peer())
  };
  let call = testing::tools_call(7, "cybri_submit", submit_with(&revisions));
  let mut server = server_of(&["h1"]);
  let answer = server.answer(&call.to_string(), &connect).unwrap();
  let result = &answer["result"];
  assert_eq!(result["isError"], json!(false), "{result}");
  let rows = result["structuredContent"]["jobs"].as_array().unwrap();
  assert_eq!(rows.len(), revisions.len());
  assert_eq!(rows[0]["job"], json!(job()), "{result}");
  assert!(
    rows[1]["failed"]
      .as_str()
      .is_some_and(|words| !words.is_empty()),
    "{result}"
  );
  assert_eq!(rows[2]["not_sent"], json!(true), "{result}");
  for (row, rev) in rows.iter().zip(&revisions) {
    assert_eq!(row["rev"], json!(rev.as_str()), "{row}");
  }
  // hello, then a submit of each revision up to the one that failed: no
  // submit of a revision after it went.
  let failed_at = rows
    .iter()
    .position(|row| row.get("failed").is_some())
    .unwrap();
  let mut want = vec![Method::Hello.as_str().to_owned()];
  want.extend((0..=failed_at).map(|_| Method::Submit.as_str().to_owned()));
  assert_eq!(methods_of(&host.join().unwrap()), want);
}

/// The acceptance test AT-81f8306a.151, for I345d11e: a host list that names
/// a host twice, or a clone twice, is refused, as each file that a person
/// writes is, so it loses no entry.
#[test]
fn a_host_list_that_names_a_host_or_a_clone_twice_is_refused() {
  let host = r#"{ "socket": "/run/cybri/a.sock" }"#;
  let once = format!(r#"{{ "hosts": {{ "h1": {host} }}, "clones": {{ "devbin": "/src/a" }} }}"#);
  assert!(hosts::parse(once.as_bytes()).is_ok(), "{once}");
  let twice = [
    format!(r#"{{ "hosts": {{ "h1": {host}, "h1": {host} }} }}"#),
    format!(
      r#"{{ "hosts": {{ "h1": {host} }}, "clones": {{ "devbin": "/src/a", "devbin": "/src/b" }} }}"#
    ),
  ];
  assert!(
    twice
      .iter()
      .all(|text| hosts::parse(text.as_bytes()).is_err()),
    "{twice:?}"
  );
}

/// The acceptance test AT-81f8306a.152, for Ic9db7a4: an ssh host of the
/// host list reads into fatline's Ssh, the one home of an ssh endpoint's
/// destination, key, and known hosts file, as the command line's flags make
/// it, and the list cannot name ssh's program.
#[test]
fn a_host_list_s_ssh_host_is_fatline_s_ssh_and_names_no_program() {
  let ssh = json!({
    "destination": "agent@host",
    "key": "/keys/agent",
    "known_hosts": "/keys/known_hosts"
  });
  let text = json!({ "hosts": { "h1": { "ssh": ssh } } });
  let list = hosts::parse(text.to_string().as_bytes()).unwrap();
  let want = Ssh::new(
    "agent@host",
    Path::new("/keys/agent"),
    Path::new("/keys/known_hosts"),
  );
  assert!(
    matches!(list.hosts.get("h1"), Some(Endpoint::Ssh(read)) if *read == want),
    "{list:?}"
  );
  let mut named = ssh.clone();
  named["program"] = json!("/bin/sh");
  let refused = json!({ "hosts": { "h1": { "ssh": named } } });
  let refused = hosts::parse(refused.to_string().as_bytes());
  assert!(refused.is_err(), "{refused:?}");
}

/// The acceptance test AT-81f8306a.153, for I8eb2a66: cybri mcp reads its
/// flags by the command line's one rule: each flag takes one value and comes
/// at most once, and an argument that is no flag of it is refused.
#[test]
fn cybri_mcp_reads_its_flags_by_the_command_line_s_rule() {
  let read = |words: &[&str]| {
    let args: Vec<OsString> = words.iter().map(OsString::from).collect();
    Options::parse(&args)
  };
  let given = Options {
    hosts: Some(PathBuf::from("hosts.json")),
    trace: Some(PathBuf::from("trace.jsonl")),
    calls: None,
  };
  assert_eq!(
    read(&[HOSTS, "hosts.json", TRACE, "trace.jsonl"]),
    Ok(given)
  );
  assert_eq!(
    read(&[HOSTS, "a.json", HOSTS, "b.json"]),
    Err(UsageError::Twice { flag: HOSTS })
  );
  assert_eq!(read(&[CALLS]), Err(UsageError::NoValue { flag: CALLS }));
  assert!(
    matches!(read(&["serve"]), Err(UsageError::Unknown { .. })),
    "a word was taken"
  );
}

/// The acceptance test AT-81f8306a.154, for Ia2c3cb7: each tool's arguments
/// come from its params' own type: the names, the closed sets, and the
/// required names of the type's schema, so a rename in the model reaches
/// the tool. A tool adds only `host`, and a wait its budget.
#[test]
fn each_tool_s_arguments_come_from_its_params_own_type() {
  let names = |schema: &Value| -> BTreeSet<String> {
    schema["properties"]
      .as_object()
      .unwrap()
      .keys()
      .filter(|name| *name != "host")
      .cloned()
      .collect()
  };
  let cancel = input_schema("cybri_cancel");
  assert_eq!(names(&cancel), names(&shape_of::<JobRef>()));
  let status = input_schema("cybri_status");
  assert_eq!(names(&status), names(&shape_of::<JobView>()));
  let wait = input_schema("cybri_wait");
  let model = shape_of::<Wait>();
  let mut args = names(&model);
  args.insert("budget".to_owned());
  assert_eq!(names(&wait), args);
  assert_eq!(
    wait["properties"]["until"]["enum"],
    model["properties"]["until"]["enum"]
  );
  assert_eq!(wait["required"], model["required"]);
}

/// The acceptance test AT-81f8306a.281, for I538fac1: the words of a wait's
/// budget give the rule of default_budget, a share for each job up to a
/// most, with its numbers.
#[test]
fn a_wait_s_budget_words_give_the_rule_of_the_default_budget() {
  let budget = &input_schema("cybri_wait")["properties"]["budget"];
  let words = budget["description"].as_str().unwrap();
  let each = u64::from(default_budget(1).bytes());
  let most = u64::from(default_budget(usize::MAX).bytes());
  assert!(
    words.contains(&format!("it is {each} for each job")),
    "{words}"
  );
  assert!(words.contains(&format!("at most {most}.")), "{words}");
  for jobs in 1..=most / each + 1 {
    let given = default_budget(usize::try_from(jobs).unwrap());
    assert_eq!(
      u64::from(given.bytes()),
      (each * jobs).min(most),
      "{jobs} jobs"
    );
  }
}

/// The acceptance test AT-81f8306a.286, for I022de8c: cybri_submit's words
/// on its answer are the docs of Submitted's own fields, so the rules of the
/// lenses, of the tasks that end on their exit code alone, and of a parked
/// job have one home, the model's docs.
#[test]
fn cybri_submit_s_words_on_its_answer_are_the_docs_of_submitted() {
  let listed = server_of(&["h1"]).tools().unwrap();
  let submit = listed
    .iter()
    .find(|tool| tool["name"] == json!("cybri_submit"))
    .unwrap();
  let said = submit["description"].as_str().unwrap();
  let schema = schema_of::<Submitted>();
  let fields = schema["properties"].as_object().unwrap();
  assert!(!fields.is_empty(), "{schema}");
  for (name, field) in fields {
    let doc: Vec<&str> = field["description"]
      .as_str()
      .unwrap()
      .split_whitespace()
      .collect();
    let words = format!("{name}: {}", doc.join(" "));
    assert!(said.contains(&words), "{said} does not hold {words}");
  }
}

/// The acceptance test AT-81f8306a.287, for I022de8c: the words on the lens
/// devbin-seal give the prefix of a seal line from lens::seal, its one home.
#[test]
fn the_words_on_the_seal_lens_give_its_prefix_from_its_home() {
  let words = lens_schema()["description"].as_str().unwrap().to_owned();
  assert!(words.contains(&format!("`{}`", seal::PREFIX)), "{words}");
}

/// The acceptance test AT-81f8306a.288, for I022de8c: the note on the MCP
/// tools, docs/research/cybri-mcp-tools.md, gives the numbers that the code
/// takes, so a change to one of them fails here until the note says it too.
#[test]
fn the_note_on_the_tools_gives_the_numbers_that_the_code_takes() {
  let note = include_str!("../../../../../../docs/research/cybri-mcp-tools.md");
  assert_eq!(
    Budget::DEFAULT,
    Budget::MIN,
    "the note says that the default is also the smallest budget"
  );
  let default = Budget::DEFAULT.bytes();
  let max = LOGS_MOST_BYTES;
  let each = default_budget(1).bytes();
  let gap = BATCH_GAP.as_secs_f64();
  for said in [
    format!("1 to {MOST_REVISIONS} commits"),
    format!("the request id then has at most {REQUEST_ROOM_WITH_REVISION} bytes"),
    format!("`budget` (at most {max})"),
    format!("the protocol's default, {default} bytes, which is also the smallest budget"),
    format!("`cybri_wait`'s default is {each} bytes for each job that it names"),
    format!("`cybri_logs`'s default is {DEFAULT_WINDOW_BYTES} bytes, and its largest is {max}"),
    format!("the cap of `cybri_wait`'s bound, {WAIT_CAP_S} s"),
    format!("at most {gap} s after the server's last answer"),
  ] {
    assert!(note.contains(&said), "the note does not say: {said}");
  }
}

/// A doc with each run of white space as one space, as the words give it.
fn spaced(doc: &str) -> String {
  doc.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Each field's name and doc in a schema, at any depth: each property that
/// has a description, and each value of a list of values by its title.
fn described(part: &Value, found: &mut Vec<(String, String)>) {
  match part {
    Value::Object(fields) => {
      let named = fields.get("properties").and_then(Value::as_object);
      for (name, field) in named.into_iter().flatten() {
        if let Some(doc) = field["description"].as_str() {
          found.push((name.clone(), spaced(doc)));
        }
      }
      let values = fields.get("prefixItems").and_then(Value::as_array);
      for value in values.into_iter().flatten() {
        let title = value["title"].as_str();
        if let Some((name, doc)) = title.zip(value["description"].as_str()) {
          found.push((name.to_owned(), spaced(doc)));
        }
      }
      fields.values().for_each(|field| described(field, found));
    }
    Value::Array(parts) => parts.iter().for_each(|part| described(part, found)),
    _ => {}
  }
}

/// The acceptance test AT-0d4c4793.1, for AC-0d4c4793.1 (Id5e5e97):
/// the words of cybri_wait, cybri_status, and cybri_logs on
/// their answers are the docs of their answer types' fields at any depth,
/// so the meaning of each field has one home, the docs of the model and of
/// the wait's end, and no tool's words restate it.
#[test]
fn the_words_of_wait_status_and_logs_on_their_answers_are_their_types_docs() {
  for (tool, schema) in [
    ("cybri_wait", schema_of::<WaitEnd>()),
    ("cybri_status", schema_of::<JobStatus>()),
    ("cybri_logs", schema_of::<LogView>()),
  ] {
    words_hold_each_doc(tool, &schema);
  }
}

/// Checks that the words of `tool` on its answer hold each field doc of
/// `schema`, its answer type's, at any depth, and that the schema has
/// fields below its top.
fn words_hold_each_doc(tool: &str, schema: &Value) {
  let listed = server_of(&["h1"]).tools().unwrap();
  let found = listed.iter().find(|listed| listed["name"] == json!(tool));
  let said = found.unwrap()["description"].as_str().unwrap();
  let mut docs = Vec::new();
  described(schema, &mut docs);
  let top = schema["properties"].as_object().unwrap();
  assert!(docs.len() > top.len(), "{tool}: {schema}");
  for (name, doc) in docs {
    let words = format!("{name}: {doc}");
    assert!(said.contains(&words), "{tool} lacks {words}");
  }
}

/// The acceptance test AT-0.5 of STaeb93a7, for AC-0.14: the words of
/// cybri_jobs on its answer are the docs of the fields of Jobs at any
/// depth, and its input's words on ended and cpu are the docs of JobsOf.
#[test]
fn the_words_of_cybri_jobs_are_the_docs_of_jobs_and_its_params() {
  words_hold_each_doc("cybri_jobs", &schema_of::<Jobs>());
  let params = schema_of::<JobsOf>();
  let input = input_schema("cybri_jobs");
  for name in ["ended", "cpu"] {
    let doc = &params["properties"][name]["description"];
    assert_eq!(&input["properties"][name]["description"], doc, "{name}");
  }
}

/// The acceptance test AT-081d276e.2 of ST9bc6d82, for AC-081d276e.1: the
/// words of cybri_facts on its answer are the docs of the fields of Facts at
/// any depth, the SOE version among them, so what a fact is has one home.
#[test]
fn the_words_of_cybri_facts_are_the_docs_of_facts() {
  words_hold_each_doc("cybri_facts", &schema_of::<Facts>());
  let said = server_of(&["h1"]).tools().unwrap();
  let facts = said
    .iter()
    .find(|tool| tool["name"] == json!("cybri_facts"));
  let words = facts.unwrap()["description"].as_str().unwrap();
  assert!(words.contains("soe: "), "{words}");
}
