//! `cybri mcp`: a server of the Model Context Protocol on stdio, whose
//! tools are the methods of the facade that an agent calls.
//!
//! The server reads one JSON-RPC message on each line of stdin, and writes
//! one on each line of stdout, as MCP's stdio transport says. It serves
//! `initialize`, `ping`, `tools/list`, and `tools/call`, and it takes the
//! notification `notifications/initialized`. It writes its own words on
//! stderr.
//!
//! Each tool but `cybri_wait` and `cybri_logs` is one method of the facade.
//! A tool reads its arguments, less `host`, into the method's own params, so
//! an argument that does not fit is a tool error, and no call goes. Its
//! answer is the method's result, as one JSON object in the tool result's
//! text and in its structured content. `cybri_wait` takes the params of
//! `wait` and a `budget`. It waits, and then reads the end of each job that
//! has ended, on the same connection, through fatline's
//! [`end`](cybrisvcs::fatline::end), which the command line's wait calls
//! too. Its answer is that end, within the budget. `cybri_logs` takes the
//! params of `logs`, a window, and a budget of at most [`LOGS_MOST_BYTES`].
//! It asks the host for that window of the log within that budget, its last
//! lines by default, through fatline's [`window`](cybrisvcs::fatline::window),
//! which the command line's logs calls too, and its answer is the host's as
//! it came. A refusal of the host is a tool error with the host's error
//! object. A failure of the connection is a tool error with the client's
//! words.
//!
//! The host list, a file that the human writes, names each host that the
//! tools reach, with its endpoint, and the local clone of each project.
//! Each tool's `host` is a name of the list, so a Claude can reach only the
//! hosts that the list names. `cybri_submit` reads its work as a client
//! sends one. A run that leaves its lens out goes as it is, because the host
//! fills each run's lens. It sends the revision of a work that the host does
//! not hold, from the project's clone, and submits again, once. Its answer
//! is the host's: the job, each step's lens as the host filled it, the count
//! of the tasks that end on their exit code alone as `exit_only_tasks`, and
//! whether the job parked. With `revisions`, a list of commits, it submits the one
//! work at each of them on the one host, one job each, in the list's order,
//! from the submits that [`submits_at`] gives before any send. Its answer then
//! has one row for each revision, its job, its refusal, or a failure of the
//! link that stops the list. Each tool call is one session with the host:
//! connect, `hello`, the calls, and the end.
//!
//! The tool calls that start at most [`BATCH_GAP`] after the server's last
//! answer are one batch, the tool calls of one API call, and a wait in a
//! batch waits at most [`WAIT_CAP_S`] less the time since the batch's first
//! call started. So the API call after them keeps the prompt cache.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use cybrisvcs::fatline::client::{Client, ClientError, Endpoint, Ssh, socket_path_from_env};
use cybrisvcs::fatline::end::{WaitEnd, WaitEndError, default_budget, wait_end};
use cybrisvcs::fatline::send::{SendError, send};
use cybrisvcs::fatline::trace::Trace;
use cybrisvcs::fatline::window::{Asked, default_window_budget, logs_window};
use cybrisvcs::job::files::HostLenses;
use cybrisvcs::lens::seal;
use cybrisvcs::model::calls::{
  JobRef, JobView, LogView, LogsOf, REQUEST_ROOM_WITH_REVISION, REVISION_MARK, REVISION_SUFFIX_HEX,
  SchemaMissing, Submit, Submitted, Wait, revisions_schema, submit_work_schema, submits_at,
  work_at_its_rev,
};
use cybrisvcs::model::ids::{RepoName, RequestId, Rev};
use cybrisvcs::model::jobs::{Jobs, JobsOf};
use cybrisvcs::model::result::JobStatus;
use cybrisvcs::model::work::Seconds;
use cybrisvcs::wire::envelope::JSONRPC;
use cybrisvcs::wire::error::{ErrorKind, ErrorObject};
use cybrisvcs::wire::schema::{schema_of, shape_of};
use cybrisvcs::wire::unique;
use cybrisvcs::wire::{Budget, Method};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::cli::{Exit, MCP, TRACE, UsageError, Words, append, connect, peer, words};

/// The line of `cybri mcp` in its usage and in cybri's.
pub const LINE: &str = "cybri mcp [--hosts <file>] [--trace <file>] [--calls <file>]";

/// The flag of `cybri mcp` that names the host list.
const HOSTS: &str = "--hosts";

/// The flag of `cybri mcp` that names the file of the log of tool calls.
const CALLS: &str = "--calls";

/// The versions of MCP that the server speaks, newest first.
pub const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// The MCP method of a tool call, which the server serves, and which the
/// request of `testing::tools_call` names.
const TOOLS_CALL: &str = "tools/call";

/// The longest bound that `cybri_wait` takes, in seconds. It keeps the API
/// call after a wait within the 5 minutes of claude's prompt cache: in step
/// 3's measure, a gap of 252 s between two calls still read the cache, and
/// gaps of 347 s and more did not. claude's own limit for one tool call is
/// far longer. A Claude waits again for a longer job. The waits of one batch
/// of tool calls share the cap: see [`BATCH_GAP`].
pub const WAIT_CAP_S: u64 = 240;

/// The longest gap between the server's last answer and the next tool call
/// that the server takes as one batch: the tool calls of one API call. By
/// claude 2.1.332's code, claude makes the calls of one API call one after
/// another when their tools have no read-only hint, as cybri's tools have
/// none, and the server answers one line at a time, so two waits of the cap
/// in one API call would wait twice the cap. In step 3's runs, a new API
/// call came at least 1.5 s after an answer. No run has shown two waits in
/// one API call. A wait in a batch waits at most the cap less the time
/// since the batch's first call started.
pub const BATCH_GAP: Duration = Duration::from_millis(500);

/// cybri_submit's argument that names several revisions for one work. The
/// tool takes it out of the arguments, so it is not a param of the method.
const REVISIONS: &str = "revisions";

/// The most bytes of an answer of `cybri_logs`, so that one answer stays
/// under claude's cap on one MCP answer, 25,000 tokens by default: claude
/// refused answers of 64,959 and 85,900 characters in the measure batch's
/// run 3.
pub const LOGS_MOST_BYTES: u32 = 40_960;

/// The name of the one host when no list is given: the cybrid on this
/// host, at its own socket.
pub const LOCAL: &str = "local";

/// How the server connects to a host's endpoint, with the trace: cybri's
/// own [`connect`] in `cybri mcp`, or a connection to a fake in a test.
pub type Connect<'a> = dyn Fn(&Endpoint, Option<Trace>) -> Result<Client, ClientError> + 'a;

/// The params of a tool's method, by their shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Params {
  /// No params.
  None,
  /// [`Submit`].
  Submit,
  /// [`Wait`].
  Wait,
  /// [`JobView`].
  View,
  /// [`LogsOf`].
  Logs,
  /// [`JobRef`].
  Job,
  /// [`JobsOf`].
  Jobs,
}

/// A tool: its name, the method that it calls, the shape of the method's
/// params, its description, the words on its answer that come from the docs
/// of the answer's type, and how to make its input, its arguments less
/// `host`.
struct Tool {
  name: &'static str,
  method: Method,
  params: Params,
  description: &'static str,
  answer: Option<fn() -> Result<String, InputMissing>>,
  input: fn() -> Result<Input, InputMissing>,
}

/// Each tool, in the order of the list that hv read, with cybri_config after
/// cybri_facts, because an agent reads both before its first submit.
static TOOLS: [Tool; 9] = [
  Tool {
    name: "cybri_facts",
    method: Method::Facts,
    params: Params::None,
    description: "The host's facts: its system, cores, memory, load, disks, lanes, and tool versions.",
    answer: None,
    input: || Ok(Input::default()),
  },
  Tool {
    name: "cybri_config",
    method: Method::Config,
    params: Params::None,
    description: "The policy in effect for you on the host: your ceiling, the names of your secrets, the host's lanes, and each project that your grant holds. For each verb of a project it gives its class, whether a run of it waits for the human's approval, its lens, the names of its secrets, and the shape of its arguments. A project's seal_lens is true when the host can give its runs the lens devbin-seal, and cybri_submit's words on its answer's lenses say which runs take it. Read it before a submit, to name a verb and its arguments as the host takes them. It names each secret, and never gives a value.",
    answer: None,
    input: || Ok(Input::default()),
  },
  Tool {
    name: "cybri_submit",
    method: Method::Submit,
    params: Params::Submit,
    description: "Submits a work: a project at a commit, and its steps. Write one verb on each item of a list as one each step, not as a run step for each item. The same request id gives the same job, so a retry is safe. Leave each run's lens out, and the host fills it. To run one work at several commits on this host, name them in revisions and leave workspace.rev out of the work: the tool submits one job for each, in the list's order. The answer's jobs then give each revision's job with its lenses and exit_only_tasks, or its refusal, and a refusal does not stop the others. A row that says failed may or may not have a job on the host, and each row after it says not_sent: call again with the same arguments to finish the list, because each request id gives the same job.",
    answer: Some(submit_answer),
    input: submit_input,
  },
  Tool {
    name: "cybri_wait",
    method: Method::Wait,
    params: Params::Wait,
    description: "Waits until any or all of the jobs end, or until the bound passes. A parked job has not ended, so a wait on it alone runs to its bound. The answer is cut to the budget in bytes, so call cybri_status or cybri_result only for what it left out. Wait once in each call, and wait again for a longer job. The tool calls of one message share the cap of the bound, so a wait after other calls of the same message waits only for the time that is left.",
    answer: Some(wait_answer),
    input: wait_input,
  },
  Tool {
    name: "cybri_status",
    method: Method::Status,
    params: Params::View,
    description: "Each task of a job and where it stands, cut to the budget in bytes.",
    answer: Some(status_answer),
    input: view_input,
  },
  Tool {
    name: "cybri_result",
    method: Method::Result,
    params: Params::View,
    description: "A job's verdict and what it rests on: counts, and the first failures that fit the budget in bytes.",
    answer: None,
    input: view_input,
  },
  Tool {
    name: "cybri_logs",
    method: Method::Logs,
    params: Params::Logs,
    description: "Lines of one stream of a task, through a lens, cut to the budget in bytes. By default they are the log's last lines that fit, because a failure's causes are at the end of its log. from start gives the first lines, and lines gives at most that many lines from that side. Call again with from or lines for other lines.",
    answer: Some(logs_answer),
    input: logs_input,
  },
  Tool {
    name: "cybri_cancel",
    method: Method::Cancel,
    params: Params::Job,
    description: "Cancels a job, and gives its state after the cancel is on disk.",
    answer: None,
    input: || input_of(&shape_of::<JobRef>()),
  },
  Tool {
    name: "cybri_jobs",
    method: Method::Jobs,
    params: Params::Jobs,
    description: "The jobs that you may see on the host, with what they, the host, and cybrid use, cut to the budget in bytes.",
    answer: Some(jobs_answer),
    input: jobs_input,
  },
];

/// Why a tool's input cannot be made. Each is a defect of this build, and
/// tools/list gives it as an internal error.
#[derive(Debug, thiserror::Error)]
enum InputMissing {
  /// The schema of a submit's work or of its revisions has nothing where
  /// the tool looks.
  #[error(transparent)]
  Work(#[from] SchemaMissing),
  /// The shape of a tool's params has nothing at this JSON pointer.
  #[error("the shape of the tool's params has nothing at {0}")]
  Shape(String),
  /// The schema of a tool's answer has no doc at this JSON pointer.
  #[error("the schema of the tool's answer has no doc at {0}")]
  Doc(String),
}

/// A tool's arguments less `host`: the schema of each, and the names of the
/// ones that it requires.
#[derive(Debug, Default)]
struct Input {
  properties: Map<String, Value>,
  required: Vec<Value>,
}

impl Input {
  /// The schema of the argument `name`, which the input has.
  fn schema(&mut self, name: &str) -> Result<&mut Map<String, Value>, InputMissing> {
    self
      .properties
      .get_mut(name)
      .and_then(Value::as_object_mut)
      .ok_or_else(|| InputMissing::Shape(format!("/properties/{name}")))
  }

  /// Puts `value` at `key` of the schema of the argument `name`.
  fn set(&mut self, name: &str, key: &str, value: Value) -> Result<(), InputMissing> {
    self.schema(name)?.insert(key.to_owned(), value);
    Ok(())
  }

  /// Puts `schema` in the place of the schema of the argument `name`.
  fn replace(&mut self, name: &str, schema: Value) -> Result<(), InputMissing> {
    self.schema(name)?;
    self.add(name, schema);
    Ok(())
  }

  /// Adds the argument `name` with `schema`, in the place of one of that
  /// name. The input requires it only if its required names have it.
  fn add(&mut self, name: &str, schema: Value) {
    self.properties.insert(name.to_owned(), schema);
  }

  /// Takes the argument `name` out of the input.
  fn without(&mut self, name: &str) -> Result<(), InputMissing> {
    self.schema(name)?;
    self.properties.remove(name);
    self.required.retain(|kept| kept.as_str() != Some(name));
    Ok(())
  }

  /// Adds each argument of `other`, and the ones that it requires.
  fn extend(&mut self, other: Input) {
    self.properties.extend(other.properties);
    self.required.extend(other.required);
  }
}

/// The input of a tool whose arguments are the params of one type, from
/// `shape`, the type's shape ([`shape_of`]): each field with its closed set
/// or its bound, and the fields that the type requires.
fn input_of(shape: &Value) -> Result<Input, InputMissing> {
  let properties = shape
    .get("properties")
    .and_then(Value::as_object)
    .cloned()
    .ok_or_else(|| InputMissing::Shape("/properties".to_owned()))?;
  let required = shape
    .get("required")
    .and_then(Value::as_array)
    .cloned()
    .unwrap_or_default();
  Ok(Input {
    properties,
    required,
  })
}

/// The words of the schema of a budget.
const BUDGET_WORDS: &str = "The most bytes that the answer takes.";

/// cybri_submit's input: the params of `submit`, whose request has the room
/// that its revisions leave, and whose work is the model's schema of a
/// submit's work, with the lenses that a host reads, and the list of
/// revisions.
fn submit_input() -> Result<Input, InputMissing> {
  let mut input = input_of(&shape_of::<Submit>())?;
  input.set("request", "maxLength", json!(RequestId::MAX))?;
  input.set(
    "request",
    "description",
    json!(format!(
      "An id that you choose for this submit. With revisions, it has at most {REQUEST_ROOM_WITH_REVISION} bytes, because each job's request id adds \"{REVISION_MARK}\" and the first {REVISION_SUFFIX_HEX} hex digits of its revision."
    )),
  )?;
  input.replace("work", submit_work_schema(&HostLenses::reads())?)?;
  let mut revisions = revisions_schema()?;
  if let Some(map) = revisions.as_object_mut() {
    map.insert(
      "description".to_owned(),
      json!(
        "Commits at which to run the one work on this host, one job for each, in this order. With them, leave workspace.rev out of the work."
      ),
    );
  }
  input.add(REVISIONS, revisions);
  Ok(input)
}

/// cybri_wait's input: the params of `wait`, whose bound is at most
/// [`WAIT_CAP_S`], and the budget of the end.
fn wait_input() -> Result<Input, InputMissing> {
  let mut input = input_of(&shape_of::<Wait>())?;
  input.set("bound_s", "maximum", json!(WAIT_CAP_S))?;
  input.add("budget", wait_budget_schema());
  Ok(input)
}

/// cybri_jobs's input: the params of `jobs`, with the docs of `ended` and
/// `cpu` from [`JobsOf`], their one home, and the words on a budget.
fn jobs_input() -> Result<Input, InputMissing> {
  let mut input = input_of(&shape_of::<JobsOf>())?;
  let docs = schema_of::<JobsOf>();
  for name in ["ended", "cpu"] {
    let doc = &docs["properties"][name]["description"];
    if !doc.is_string() {
      return Err(InputMissing::Doc(format!("/properties/{name}/description")));
    }
    input.set(name, "description", doc.clone())?;
  }
  input.set("budget", "description", json!(BUDGET_WORDS))?;
  Ok(input)
}

/// The input of cybri_status and cybri_result: the params of a view, whose
/// budget's schema gives its range and its default.
fn view_input() -> Result<Input, InputMissing> {
  let mut input = input_of(&shape_of::<JobView>())?;
  input.set("budget", "description", json!(BUDGET_WORDS))?;
  Ok(input)
}

/// cybri_logs's input: the params of `logs` less the side, the count of
/// lines, and the budget, which fatline's window puts in the call; the window
/// as cybri's caller asks for it ([`Asked`]); and the budget of the window.
/// Its lens is one of the lenses that a host reads.
fn logs_input() -> Result<Input, InputMissing> {
  let mut input = input_of(&shape_of::<LogsOf>())?;
  for client in ["from", "lines", "budget"] {
    input.without(client)?;
  }
  input.replace("lens", lens_schema())?;
  input.extend(input_of(&shape_of::<Asked>())?);
  input.set(
    "from",
    "description",
    json!(
      "The side of the log that the lines start from: end gives its last lines, and start its first."
    ),
  )?;
  input.set(
    "lines",
    "description",
    json!("The most lines from that side. The budget can show fewer."),
  )?;
  input.add("budget", logs_budget_schema());
  Ok(input)
}

/// The schema of a budget, from its type: the range of a budget that a
/// host takes, and the budget of a call that gives none.
fn budget_schema() -> Value {
  let mut schema = shape_of::<Budget>();
  if let Some(map) = schema.as_object_mut() {
    map.insert("description".to_owned(), json!(BUDGET_WORDS));
  }
  schema
}

/// The schema of cybri_logs's budget: from the smallest budget that a host
/// takes to [`LOGS_MOST_BYTES`], and the budget of a window that gives none.
fn logs_budget_schema() -> Value {
  let mut schema = budget_schema();
  if let Some(map) = schema.as_object_mut() {
    map.insert("maximum".to_owned(), json!(LOGS_MOST_BYTES));
    map.insert("default".to_owned(), json!(default_window_budget().bytes()));
  }
  schema
}

/// The schema of a wait's budget: the range of a view's budget, and the
/// budget of a wait that gives none, which grows with its jobs, as
/// [`default_budget`] makes it.
fn wait_budget_schema() -> Value {
  let mut schema = budget_schema();
  if let Some(map) = schema.as_object_mut() {
    map.remove("default");
    map.insert(
      "description".to_owned(),
      json!(format!(
        "The most bytes that the answer takes. With none, it is {} for each job of the wait, and at most {}.",
        default_budget(1).bytes(),
        default_budget(usize::MAX).bytes()
      )),
    );
  }
  schema
}

/// The names of the lenses that a host of this build reads, as its facts
/// list them. A host refuses a lens that is not among them.
fn lens_names() -> Vec<&'static str> {
  HostLenses::reads()
    .into_iter()
    .map(|lens| lens.as_str())
    .collect()
}

/// The schema of a log's lens: one of the lenses that a host reads, and
/// what the test lens shows.
fn lens_schema() -> Value {
  json!({
    "type": "string",
    "enum": lens_names(),
    "description": format!(
      "Lens tap gives only the lines that explain a failure, so a task that passes gives 0 lines; its counts are in cybri_status. Lens devbin-seal gives only the lines that start with `{}`, which devbin prints to stdout.",
      seal::PREFIX
    )
  })
}

/// cybri_submit's words on its answer: each field of [`Submitted`], by its
/// name and then its own doc, so the rules of the lenses, of the tasks that
/// end on their exit code alone, and of a parked job have one home, the
/// model's docs.
fn submit_answer() -> Result<String, InputMissing> {
  answer_words(&schema_of::<Submitted>())
}

/// cybri_wait's words on its answer: each field of [`WaitEnd`] at any depth,
/// so the parts of a job's end and the meaning of a task row's values have
/// one home, the docs of the end and of the model (Id5e5e97).
fn wait_answer() -> Result<String, InputMissing> {
  answer_words(&schema_of::<WaitEnd>())
}

/// cybri_status's words on its answer: each field of [`JobStatus`] at any
/// depth, so a task's state, end, counts, and seal have one home, the
/// model's docs (Id5e5e97).
fn status_answer() -> Result<String, InputMissing> {
  answer_words(&schema_of::<JobStatus>())
}

/// cybri_logs's words on its answer: each field of [`LogView`] at any
/// depth, so the window's fields have one home, the model's docs
/// (Id5e5e97).
fn logs_answer() -> Result<String, InputMissing> {
  answer_words(&schema_of::<LogView>())
}

/// cybri_jobs's words on its answer: each field of [`Jobs`] at any depth,
/// so what each value measures has one home, the model's docs.
fn jobs_answer() -> Result<String, InputMissing> {
  answer_words(&schema_of::<Jobs>())
}

/// The words on an answer from its type's schema: each property at any
/// depth by its path and then its description, in the order of the type's
/// fields, with the line breaks of the doc as spaces. The path of a field
/// inside a list or an option is the path of the list or the option, eg
/// `tasks.items.seal`, and a value of a list that is on the wire as a list
/// of values is named by its title. A property whose name and description
/// were already given is not given again, so the fields of each list and
/// the mark of each untrusted text are said once.
fn answer_words(schema: &Value) -> Result<String, InputMissing> {
  let properties = schema["properties"]
    .as_object()
    .ok_or_else(|| InputMissing::Doc("/properties".to_owned()))?;
  let mut words = AnswerWords {
    said: BTreeSet::new(),
    words: vec!["The answer's fields:".to_owned()],
  };
  words.fields("", "", properties)?;
  Ok(words.words.join(" "))
}

/// The words of [`answer_words`] as it walks the schema: each name and
/// description already given, and the words in their order.
struct AnswerWords {
  said: BTreeSet<(String, String)>,
  words: Vec<String>,
}

impl AnswerWords {
  /// Gives each property of `fields`, under `path`, whose JSON pointer in
  /// the schema is under `at`.
  fn fields(
    &mut self,
    path: &str,
    at: &str,
    fields: &Map<String, Value>,
  ) -> Result<(), InputMissing> {
    for (name, field) in fields {
      self.field(
        &joined(path, name),
        &format!("{at}/properties/{name}"),
        field,
        None,
      )?;
    }
    Ok(())
  }

  /// Gives one field, by its own description, or else by `doc`, the
  /// description of the variant of an enum that holds it as its one
  /// property. Then gives what it holds.
  fn field(
    &mut self,
    path: &str,
    at: &str,
    field: &Value,
    doc: Option<&str>,
  ) -> Result<(), InputMissing> {
    let doc = field["description"]
      .as_str()
      .or(doc)
      .ok_or_else(|| InputMissing::Doc(format!("{at}/description")))?;
    let doc = doc.split_whitespace().collect::<Vec<&str>>().join(" ");
    let name = path.rsplit('.').next().unwrap_or(path).to_owned();
    if self.said.insert((name, doc.clone())) {
      self.words.push(format!("{path}: {doc}"));
    }
    self.held(path, at, field)
  }

  /// Gives what a part of the schema holds: the properties of an object,
  /// the items of a list, each value of a list of values by its title, and
  /// each choice of an option or an enum.
  fn held(&mut self, path: &str, at: &str, part: &Value) -> Result<(), InputMissing> {
    if let Some(fields) = part["properties"].as_object() {
      self.fields(path, at, fields)?;
    }
    if part["items"].is_object() {
      self.held(path, &format!("{at}/items"), &part["items"])?;
    }
    if let Some(values) = part["prefixItems"].as_array() {
      for (place, value) in values.iter().enumerate() {
        let at = format!("{at}/prefixItems/{place}");
        let title = value["title"]
          .as_str()
          .ok_or_else(|| InputMissing::Doc(format!("{at}/title")))?;
        self.field(&joined(path, title), &at, value, None)?;
      }
    }
    for key in ["anyOf", "oneOf"] {
      for (place, choice) in part[key].as_array().into_iter().flatten().enumerate() {
        self.choice(path, &format!("{at}/{key}/{place}"), choice)?;
      }
    }
    Ok(())
  }

  /// Gives one choice of an option or an enum. A variant of an enum that
  /// holds data is an object with the variant's name as its one property,
  /// and the variant's doc is the object's description, so the property
  /// takes that doc.
  fn choice(&mut self, path: &str, at: &str, choice: &Value) -> Result<(), InputMissing> {
    let doc = choice["description"].as_str();
    match (doc, choice["properties"].as_object()) {
      (Some(doc), Some(fields)) if fields.len() == 1 => {
        for (name, field) in fields {
          self.field(
            &joined(path, name),
            &format!("{at}/properties/{name}"),
            field,
            Some(doc),
          )?;
        }
        Ok(())
      }
      _ => self.held(path, at, choice),
    }
  }
}

/// `name` under `path`, with a dot between them, or `name` alone at the top.
fn joined(path: &str, name: &str) -> String {
  if path.is_empty() {
    name.to_owned()
  } else {
    format!("{path}.{name}")
  }
}

/// What `cybri mcp`'s arguments name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
  /// The host list, when the arguments name one.
  pub hosts: Option<PathBuf>,
  /// The file of the trace, when the arguments name one.
  pub trace: Option<PathBuf>,
  /// The file of the log of tool calls, when the arguments name one.
  pub calls: Option<PathBuf>,
}

impl Options {
  /// Reads the arguments of `cybri mcp`, after `mcp`, as the command line
  /// reads a verb's, with no word: each flag takes one value, and comes at
  /// most once.
  pub fn parse(args: &[OsString]) -> Result<Options, UsageError> {
    let given = Words::of(MCP, args, &[HOSTS, TRACE, CALLS])?;
    given.none()?;
    Ok(Options {
      hosts: given.path(HOSTS),
      trace: given.path(TRACE),
      calls: given.path(CALLS),
    })
  }
}

/// The host list, as the human writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListShape {
  // A file that a person writes refuses a host or a clone named twice, so
  // it loses no entry.
  #[serde(deserialize_with = "unique::map")]
  hosts: BTreeMap<String, HostShape>,
  #[serde(default, deserialize_with = "unique::map")]
  clones: BTreeMap<RepoName, PathBuf>,
}

/// A host of the list: a socket, or a cybrid through ssh.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum HostShape {
  Socket(PathBuf),
  Ssh(Ssh),
}

/// Why the server cannot start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
  /// The host list cannot be read, or it names no host.
  #[error("cannot read the host list {}: {why}", .path.display())]
  Hosts {
    /// The list.
    path: PathBuf,
    /// Why.
    why: String,
  },
  /// No list is named, and cybrid's own socket cannot be found.
  #[error("no host list is named, and cybrid's socket cannot be found: {0}")]
  Socket(String),
  /// A file to write cannot be opened.
  #[error("cannot open {}: {why}", .path.display())]
  File {
    /// The file.
    path: PathBuf,
    /// Why.
    why: String,
  },
}

/// The server: the hosts that its tools reach, the clone of each project,
/// the trace and the log of tool calls, when there are ones, and the clock
/// and the batch of its guard for waits in a row.
pub struct Server {
  hosts: BTreeMap<String, Endpoint>,
  clones: BTreeMap<RepoName, PathBuf>,
  trace: Option<Trace>,
  calls: Option<Box<dyn Write>>,
  /// The clock, which the server reads at the start and at the end of each
  /// tool call.
  clock: Box<dyn Fn() -> Instant>,
  /// The batch of tool calls that the last call was a part of.
  batch: Option<Batch>,
}

/// A batch of tool calls: when its first call started, and when its last
/// answer went.
#[derive(Debug, Clone, Copy)]
struct Batch {
  start: Instant,
  answered: Instant,
}

impl Server {
  /// A server for these hosts and clones, with no trace and no log, and the
  /// system's clock.
  pub fn new(hosts: BTreeMap<String, Endpoint>, clones: BTreeMap<RepoName, PathBuf>) -> Server {
    Server {
      hosts,
      clones,
      trace: None,
      calls: None,
      clock: Box::new(Instant::now),
      batch: None,
    }
  }

  /// The same server, with `clock` in the place of the system's clock, for
  /// a test of the guard for waits in a row.
  pub fn with_clock(mut self, clock: impl Fn() -> Instant + 'static) -> Server {
    self.clock = Box::new(clock);
    self
  }

  /// The seconds of [`WAIT_CAP_S`] that a tool call which starts at `now`
  /// may still wait in its batch. A call that starts at most [`BATCH_GAP`]
  /// after the last answer is a part of that answer's batch, and each other
  /// call starts a new batch. The time since the batch's start is rounded up
  /// to whole seconds, so the waits of one batch never pass the cap in all.
  fn left_in_batch(&mut self, now: Instant) -> u64 {
    let start = match self.batch {
      Some(batch) if now.saturating_duration_since(batch.answered) <= BATCH_GAP => batch.start,
      _ => now,
    };
    self.batch = Some(Batch {
      start,
      answered: now,
    });
    let spent = now.saturating_duration_since(start);
    let spent_s = spent.as_secs() + u64::from(spent.subsec_nanos() > 0);
    WAIT_CAP_S.saturating_sub(spent_s)
  }

  /// The server that the options name. With no list, its one host is
  /// [`LOCAL`], at the socket that cybrid listens on.
  pub fn open(options: &Options) -> Result<Server, StartError> {
    let mut server = match &options.hosts {
      Some(path) => read_list(path)?,
      None => {
        let path = socket_path_from_env().map_err(|error| StartError::Socket(error.to_string()))?;
        Server::new(
          BTreeMap::from([(LOCAL.to_owned(), Endpoint::Socket(path))]),
          BTreeMap::new(),
        )
      }
    };
    if let Some(path) = &options.trace {
      server.trace = Some(Trace::to(opened(path)?));
    }
    if let Some(path) = &options.calls {
      server.calls = Some(Box::new(opened(path)?));
    }
    Ok(server)
  }

  /// Logs each tool call to `log`, one JSON line each.
  pub fn with_calls(mut self, log: impl Write + 'static) -> Server {
    self.calls = Some(Box::new(log));
    self
  }

  /// The answer to one line, if it needs one: a notification gets none.
  /// `connect` connects to a host's endpoint, with the trace.
  pub fn answer(&mut self, line: &str, connect: &Connect<'_>) -> Option<Value> {
    let message: Value = match serde_json::from_str(line) {
      Ok(message) => message,
      Err(error) => {
        let kind = ErrorKind::ParseError;
        return Some(failure(&Value::Null, kind, &error.to_string()));
      }
    };
    let id = message.get("id").cloned();
    let Some(method) = message.get("method").and_then(Value::as_str) else {
      let kind = ErrorKind::InvalidRequest;
      return id.map(|id| failure(&id, kind, "a request names its method"));
    };
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let id = id?;
    let outcome = match method {
      "initialize" => Ok(initialized(&params)),
      "ping" => Ok(json!({})),
      "tools/list" => self
        .tools()
        .map(|tools| json!({ "tools": tools }))
        .map_err(|error| (ErrorKind::Internal, words(error))),
      TOOLS_CALL => self.call(&params, connect),
      _ => Err((
        ErrorKind::MethodNotFound,
        format!("the server does not serve {method}"),
      )),
    };
    Some(match outcome {
      Ok(result) => json!({ "jsonrpc": JSONRPC, "id": id, "result": result }),
      Err((code, message)) => failure(&id, code, &message),
    })
  }

  /// Each tool, with its schema. `host` is a name of the list, and it is
  /// needed when the list has more than one host.
  fn tools(&self) -> Result<Vec<Value>, InputMissing> {
    let names: Vec<&String> = self.hosts.keys().collect();
    TOOLS
      .iter()
      .map(|tool| {
        let mut input = (tool.input)()?;
        input.add(
          "host",
          json!({ "type": "string", "enum": names, "description": "The host, by its name in the host list." }),
        );
        if names.len() > 1 {
          input.required.insert(0, json!("host"));
        }
        let mut description = tool.description.to_owned();
        if let Some(answer) = tool.answer {
          description.push(' ');
          description.push_str(&answer()?);
        }
        Ok(json!({
          "name": tool.name,
          "description": description,
          "inputSchema": {
            "type": "object",
            "properties": input.properties,
            "required": input.required,
            "additionalProperties": false
          }
        }))
      })
      .collect()
  }

  /// Calls a tool, and logs the call. A tool that the server does not have
  /// is an error of the request; each other failure is a tool error.
  fn call(&mut self, params: &Value, connect: &Connect<'_>) -> Result<Value, (ErrorKind, String)> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let Some(tool) = TOOLS.iter().find(|tool| tool.name == name) else {
      return Err((
        ErrorKind::InvalidParams,
        format!("the server has no tool {name:?}"),
      ));
    };
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    let start = (self.clock)();
    let left = self.left_in_batch(start);
    let (host, done) = self.run(tool, arguments.clone(), connect, left);
    let result = match &done {
      Ok(answer) => tool_answer(answer, false),
      Err(Failure::Refused(object)) => {
        tool_answer(&serde_json::to_value(object).unwrap_or(Value::Null), true)
      }
      Err(Failure::Failed(words)) => json!({
        "content": [{ "type": "text", "text": words }],
        "isError": true
      }),
    };
    let answered = (self.clock)();
    self.batch = self.batch.map(|batch| Batch { answered, ..batch });
    self.log(&Logged {
      tool: tool.name,
      host,
      args_bytes: arguments.to_string().len(),
      result_bytes: result.to_string().len(),
      ms: answered.saturating_duration_since(start).as_millis(),
      outcome: match &done {
        Ok(_) => "ok".to_owned(),
        Err(Failure::Refused(object)) => object.kind().as_str().to_owned(),
        Err(Failure::Failed(_)) => "failed".to_owned(),
      },
    });
    Ok(result)
  }

  /// Runs a tool: picks its host, reads its params, and makes its call. A
  /// wait waits at most `left` seconds, the part of the cap that its batch
  /// has left. Gives the host's name, when the arguments named one that the
  /// list has.
  fn run(
    &self,
    tool: &Tool,
    arguments: Value,
    connect: &Connect<'_>,
    left: u64,
  ) -> (Option<String>, Result<Value, Failure>) {
    let Value::Object(mut arguments) = arguments else {
      return (
        None,
        Err(Failure::Failed(
          "the arguments are not an object".to_owned(),
        )),
      );
    };
    let (name, endpoint) = match self.host(arguments.remove("host")) {
      Ok(host) => host,
      Err(failure) => return (None, Err(failure)),
    };
    let done = match tool.params {
      Params::Wait => self.wait(endpoint, arguments, connect, left),
      Params::Logs => self.logs(endpoint, arguments, connect),
      Params::Submit if arguments.contains_key(REVISIONS) => {
        self.submit_each(endpoint, arguments, connect)
      }
      _ => checked(tool.params, arguments).and_then(|params| {
        let mut client = self.connection(endpoint, connect)?;
        match tool.params {
          Params::None => client.call_bare(tool.method).map_err(Failure::of),
          Params::Submit => self.submit(&mut client, &params),
          _ => client.call(tool.method, &params).map_err(Failure::of),
        }
      }),
    };
    (Some(name), done)
  }

  /// Waits at most `left` seconds, and gives the end of each job that has
  /// ended, through fatline's end, within the budget that the arguments
  /// name. With none, the budget is the default for the wait's jobs. A
  /// wait whose bound is over [`WAIT_CAP_S`] is refused.
  fn wait(
    &self,
    endpoint: &Endpoint,
    mut arguments: Map<String, Value>,
    connect: &Connect<'_>,
    left: u64,
  ) -> Result<Value, Failure> {
    let budget = budget_of(&mut arguments)?;
    let wait: Wait = serde_json::from_value(checked(Params::Wait, arguments)?).map_err(unfit)?;
    if wait.bound.0 > WAIT_CAP_S {
      return Err(Failure::Failed(format!(
        "cybri_wait takes a bound_s of at most {WAIT_CAP_S} s: wait again for a longer job"
      )));
    }
    let wait = Wait {
      bound: Seconds(wait.bound.0.min(left)),
      ..wait
    };
    let budget = budget.unwrap_or_else(|| default_budget(wait.jobs.len()));
    let mut client = self.connection(endpoint, connect)?;
    let end = wait_end(&mut client, &wait, budget).map_err(|error| match error {
      WaitEndError::Client(error) => Failure::of(error),
      WaitEndError::End(error) => Failure::Failed(words(error)),
    })?;
    serde_json::to_value(&end)
      .map_err(|error| Failure::Failed(words(format!("the end cannot be written: {error}"))))
  }

  /// Gives a window of a task's log through fatline's window: the window
  /// that the arguments name, its last lines by default, within their
  /// budget, as the host cuts it, and the host's answer as it came. With
  /// none, the budget is the window's default. A budget over
  /// [`LOGS_MOST_BYTES`] is refused.
  fn logs(
    &self,
    endpoint: &Endpoint,
    mut arguments: Map<String, Value>,
    connect: &Connect<'_>,
  ) -> Result<Value, Failure> {
    // The arguments that name the window are the fields of fatline's Asked,
    // by its shape. The tool takes them out of the arguments, and fatline's
    // window puts them in the call.
    let window = input_of(&shape_of::<Asked>()).map_err(|error| Failure::Failed(words(error)))?;
    let mut asked = Map::new();
    for name in window.properties.keys() {
      if let Some(value) = arguments.remove(name) {
        asked.insert(name.clone(), value);
      }
    }
    let asked: Asked = serde_json::from_value(Value::Object(asked)).map_err(unfit)?;
    let budget = budget_of(&mut arguments)?.unwrap_or_else(default_window_budget);
    if budget.bytes() > LOGS_MOST_BYTES {
      return Err(unfit(format!(
        "cybri_logs takes a budget of at most {LOGS_MOST_BYTES} bytes"
      )));
    }
    let logs = serde_json::from_value(checked(Params::Logs, arguments)?).map_err(unfit)?;
    let mut client = self.connection(endpoint, connect)?;
    let view = logs_window(&mut client, &logs, asked, budget).map_err(Failure::of)?;
    serde_json::to_value(&view)
      .map_err(|error| Failure::Failed(words(format!("the window cannot be written: {error}"))))
  }

  /// A connection to the host at `endpoint`, through `connect`, with the
  /// server's trace. A failure to connect is the client's, in its words.
  fn connection(&self, endpoint: &Endpoint, connect: &Connect<'_>) -> Result<Client, Failure> {
    connect(endpoint, self.trace.clone()).map_err(|error| failed(&error))
  }

  /// The host that a tool names, or the one host of the list.
  fn host(&self, named: Option<Value>) -> Result<(String, &Endpoint), Failure> {
    let name = match named {
      Some(Value::String(name)) => name,
      Some(other) => return Err(Failure::Failed(format!("host is a name, not {other}"))),
      None if self.hosts.len() == 1 => self.hosts.keys().next().cloned().unwrap_or_default(),
      None => {
        return Err(Failure::Failed(
          "host is needed: name a host of the list".to_owned(),
        ));
      }
    };
    match self.hosts.get(&name) {
      Some(endpoint) => Ok((name, endpoint)),
      None => Err(Failure::Failed(format!(
        "the host list has no host {name:?}: name one of {:?}",
        self.hosts.keys().collect::<Vec<_>>()
      ))),
    }
  }

  /// Submits one work at each revision of a list, on the one host, from the
  /// submits that [`submits_at`] gives before any send, so a list or a work
  /// that is wrong is a tool error and no call goes. They go in the list's
  /// order on one connection, each as one submit goes, with its send of a
  /// revision that the host does not hold. The answer's `jobs` has one row
  /// for each revision: its job, or its refusal with the host's error
  /// object, and a refusal goes on to the next revision. Any other failure
  /// stops the list, because the host may or may not hold that revision's
  /// job: its row says `failed`, with the words, and each later revision's
  /// row says `not_sent`. Each job's row is its host's answer, with the
  /// lenses and the `exit_only_tasks` of its revision, because the host
  /// fills each run's lens at the job's revision.
  fn submit_each(
    &self,
    endpoint: &Endpoint,
    mut arguments: Map<String, Value>,
    connect: &Connect<'_>,
  ) -> Result<Value, Failure> {
    let revisions: Vec<Rev> =
      serde_json::from_value(arguments.remove(REVISIONS).unwrap_or(Value::Null))
        .map_err(|error| unfit(format!("revisions: {error}")))?;
    let request: RequestId =
      serde_json::from_value(arguments.remove("request").unwrap_or(Value::Null))
        .map_err(|error| unfit(format!("request: {error}")))?;
    let sent = arguments.remove("work").unwrap_or(Value::Null);
    if let Some(key) = arguments.keys().next() {
      return Err(unfit(format!("unknown field `{key}`")));
    }
    let submits = submits_at(&request, &sent, &revisions).map_err(unfit)?;
    // The submits differ only in their revision and their request id, so the
    // plan of the first stands for each.
    if let Some(first) = submits.first() {
      first
        .work
        .plan()
        .map_err(|error| Failure::Failed(words(format!("the work cannot be planned: {error}"))))?;
    }
    let mut client = self.connection(endpoint, connect)?;
    let mut rows = Vec::with_capacity(submits.len());
    let mut stopped = false;
    for submit in &submits {
      let rev = Value::from(submit.work.workspace.rev.as_str());
      if stopped {
        rows.push(json!({ "rev": rev, "not_sent": true }));
        continue;
      }
      let params = serde_json::to_value(submit)
        .map_err(|error| Failure::Failed(words(format!("a submit cannot be written: {error}"))))?;
      match self.submit(&mut client, &params) {
        Ok(answer) => {
          let mut row = Map::new();
          row.insert("rev".to_owned(), rev);
          if let Value::Object(fields) = answer {
            row.extend(fields);
          }
          rows.push(Value::Object(row));
        }
        Err(Failure::Refused(object)) => rows.push(json!({ "rev": rev, "refused": object })),
        Err(Failure::Failed(words)) => {
          rows.push(json!({ "rev": rev, "failed": words }));
          stopped = true;
        }
      }
    }
    Ok(json!({ "jobs": rows }))
  }

  /// Submits a work. A host that does not hold the work's revision refuses
  /// with `rev_missing`: the tool then sends the revision from the clone
  /// that the list names for the work's project, and submits again, once.
  /// The answer then also has the bundle that went, as `sent`. A refusal of
  /// the host during the send is a tool error with its error object, as each
  /// refusal is, eg `chunk_out_of_order` with its byte, `disk_low`, or
  /// `transfers_busy` when the caller holds its most open transfers. Each
  /// error object has the host's next step. Each other failure of the send
  /// is a tool error in its words. The answer of a job is the host's, as it
  /// came: the job, each step's lens as the host filled it,
  /// `exit_only_tasks`, and whether the job parked.
  fn submit(&self, client: &mut Client, params: &Value) -> Result<Value, Failure> {
    let submit: Submit =
      serde_json::from_value(params.clone()).map_err(|error| Failure::Failed(error.to_string()))?;
    match client.call::<Value, Value>(Method::Submit, params) {
      Err(ClientError::Refused(object)) if object.kind() == ErrorKind::RevMissing => {
        self.send_and_submit(client, &submit, params, object)
      }
      other => other.map_err(Failure::of),
    }
  }

  /// Sends the revision of a submit that the host refused with
  /// `rev_missing`, from the clone that the list names for its project, and
  /// submits again. With no clone listed, the answer is that refusal.
  fn send_and_submit(
    &self,
    client: &mut Client,
    submit: &Submit,
    params: &Value,
    refusal: ErrorObject,
  ) -> Result<Value, Failure> {
    let workspace = &submit.work.workspace;
    let Some(clone) = self.clones.get(&workspace.repo) else {
      return Err(Failure::Refused(refusal));
    };
    let sent =
      send(client, &workspace.repo, &workspace.rev, clone).map_err(|error| match error {
        SendError::Client(error) => Failure::of(error),
        other => Failure::Failed(words(other)),
      })?;
    let sent = serde_json::to_value(&sent).map_err(|error| {
      Failure::Failed(words(format!(
        "the send's result cannot be written: {error}"
      )))
    })?;
    let mut answer: Value = client.call(Method::Submit, params).map_err(Failure::of)?;
    if let Some(map) = answer.as_object_mut() {
      map.insert("sent".to_owned(), sent);
    }
    Ok(answer)
  }

  /// Writes one line of the log of tool calls, when there is one. A line
  /// that the log does not take is said on stderr, and the call goes on.
  fn log(&mut self, logged: &Logged) {
    let Some(log) = &mut self.calls else {
      return;
    };
    let line = serde_json::to_string(logged).unwrap_or_default();
    if let Err(error) = writeln!(log, "{line}").and_then(|()| log.flush()) {
      eprintln!("cybri mcp: cannot write the log of tool calls: {error}");
    }
  }
}

/// One line of the log of tool calls.
#[derive(Serialize)]
struct Logged {
  tool: &'static str,
  host: Option<String>,
  args_bytes: usize,
  result_bytes: usize,
  ms: u128,
  outcome: String,
}

/// Why a tool did not give the method's result.
#[derive(Debug)]
enum Failure {
  /// The host refused the call.
  Refused(ErrorObject),
  /// Another failure, in words.
  Failed(String),
}

impl Failure {
  /// The failure of a call.
  fn of(error: ClientError) -> Failure {
    match error {
      ClientError::Refused(object) => Failure::Refused(object),
      other => failed(&other),
    }
  }
}

/// A failure of the client, in its words.
fn failed(error: &ClientError) -> Failure {
  Failure::Failed(words(error))
}

/// The failure of arguments that do not fit a tool, and why: the one form of
/// that tool error.
fn unfit(why: impl std::fmt::Display) -> Failure {
  Failure::Failed(format!("the arguments do not fit: {why}"))
}

/// The budget that a tool's arguments name, taken out of them, or none when
/// they name none.
fn budget_of(arguments: &mut Map<String, Value>) -> Result<Option<Budget>, Failure> {
  arguments
    .remove("budget")
    .map(serde_json::from_value::<Budget>)
    .transpose()
    .map_err(unfit)
}

/// The params of a method, read from a tool's arguments into the method's
/// own shape, and written again. A submit's work is read first as the model
/// reads a work that a client sends.
fn checked(params: Params, arguments: Map<String, Value>) -> Result<Value, Failure> {
  if params == Params::Submit {
    // A submit with no revisions names its work's revision, which the
    // schema does not require, by the model's rule.
    let work = arguments.get("work").cloned().unwrap_or(Value::Null);
    work_at_its_rev(&work).map_err(unfit)?;
  }
  let arguments = Value::Object(arguments);
  let fitted = match params {
    Params::None if arguments.as_object().is_some_and(Map::is_empty) => return Ok(Value::Null),
    Params::None => return Err(unfit("this tool takes no arguments but host")),
    Params::Submit => fit::<Submit>(arguments),
    Params::Wait => fit::<Wait>(arguments),
    Params::View => fit::<JobView>(arguments),
    Params::Logs => fit::<LogsOf>(arguments),
    Params::Job => fit::<JobRef>(arguments),
    Params::Jobs => fit::<JobsOf>(arguments),
  };
  fitted.map_err(unfit)
}

/// The arguments, read into the shape `P` as the wire reads it, and
/// written again.
fn fit<P: DeserializeOwned + Serialize>(arguments: Value) -> Result<Value, serde_json::Error> {
  let params: P = serde_json::from_value(arguments)?;
  serde_json::to_value(params)
}

/// A tool's answer: the value as one JSON object in the text and in the
/// structured content.
fn tool_answer(value: &Value, error: bool) -> Value {
  json!({
    "content": [{ "type": "text", "text": value.to_string() }],
    "structuredContent": value,
    "isError": error
  })
}

/// The answer to `initialize`: the version that the client asks for, if
/// the server speaks it, else the server's newest.
fn initialized(params: &Value) -> Value {
  let asked = params.get("protocolVersion").and_then(Value::as_str);
  let version = asked
    .filter(|asked| VERSIONS.contains(asked))
    .unwrap_or(VERSIONS[0]);
  let me = peer();
  json!({
    "protocolVersion": version,
    "capabilities": { "tools": { "listChanged": false } },
    "serverInfo": { "name": me.name, "version": me.version }
  })
}

/// A JSON-RPC error of this kind. Its version and its code are the wire's
/// own: MCP is another protocol, but these values are JSON-RPC's.
fn failure(id: &Value, kind: ErrorKind, message: &str) -> Value {
  json!({ "jsonrpc": JSONRPC, "id": id, "error": { "code": kind.code(), "message": message } })
}

/// The server of a host list file.
fn read_list(path: &Path) -> Result<Server, StartError> {
  let unread = |why: String| StartError::Hosts {
    path: path.to_path_buf(),
    why,
  };
  let bytes = fs::read(path).map_err(|error| unread(error.to_string()))?;
  let list: ListShape =
    serde_json::from_slice(&bytes).map_err(|error| unread(error.to_string()))?;
  if list.hosts.is_empty() {
    return Err(unread("it names no host".to_owned()));
  }
  let hosts = list
    .hosts
    .into_iter()
    .map(|(name, host)| {
      let endpoint = match host {
        HostShape::Socket(path) => Endpoint::Socket(path),
        HostShape::Ssh(ssh) => Endpoint::Ssh(ssh),
      };
      (name, endpoint)
    })
    .collect();
  Ok(Server::new(hosts, list.clones))
}

/// A file of the server's own, opened to append by the command line's
/// [`append`].
fn opened(path: &Path) -> Result<fs::File, StartError> {
  append(path).map_err(|error| StartError::File {
    path: path.to_path_buf(),
    why: error.to_string(),
  })
}

/// Serves the lines of `input` until it ends, and writes each answer as
/// one line to `output`.
pub fn serve(
  server: &mut Server,
  connect: &Connect<'_>,
  input: impl BufRead,
  mut output: impl Write,
) -> io::Result<()> {
  for line in input.lines() {
    let line = line?;
    if line.trim().is_empty() {
      continue;
    }
    if let Some(answer) = server.answer(&line, connect) {
      writeln!(output, "{answer}")?;
      output.flush()?;
    }
  }
  Ok(())
}

/// Runs `cybri mcp` on its arguments, after `mcp`, and gives its exit code.
pub fn main(args: &[OsString]) -> ExitCode {
  let options = match Options::parse(args) {
    Ok(options) => options,
    Err(error) => {
      eprintln!("cybri mcp: {error}\nusage: {LINE}");
      return ExitCode::from(Exit::Usage.code());
    }
  };
  let mut server = match Server::open(&options) {
    Ok(server) => server,
    Err(error) => {
      eprintln!("cybri mcp: {error}");
      return ExitCode::from(Exit::Usage.code());
    }
  };
  let served = serve(
    &mut server,
    &connect,
    io::stdin().lock(),
    io::stdout().lock(),
  );
  match served {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => {
      eprintln!("cybri mcp: {error}");
      ExitCode::from(Exit::Failed.code())
    }
  }
}

#[cfg(any(test, feature = "testing"))]
pub mod testing;

#[cfg(test)]
mod tests;
