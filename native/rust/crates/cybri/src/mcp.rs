//! `cybri mcp`: a server of the Model Context Protocol on stdio, whose
//! tools are the methods of the facade that an agent calls.
//!
//! The server reads one JSON-RPC message on each line of stdin, and writes
//! one on each line of stdout, as MCP's stdio transport says. It serves
//! `initialize`, `ping`, `tools/list`, and `tools/call`, and it takes the
//! notification `notifications/initialized`. It writes its own words on
//! stderr.
//!
//! Each tool is one method of the facade. A tool reads its arguments, less
//! `host`, into the method's own params, so an argument that does not fit
//! is a tool error, and no call goes. Its answer is the method's result, as
//! one JSON object in the tool result's text and in its structured content.
//! A refusal of the host is a tool error with the host's error object. A
//! failure of the connection is a tool error with the client's words.
//!
//! The host list, a file that the human writes, names each host that the
//! tools reach, with its endpoint, and the local clone of each project.
//! Each tool's `host` is a name of the list, so a Claude can reach only the
//! hosts that the list names. `cybri_submit` sends the revision of a work
//! that the host does not hold, from the project's clone, and submits
//! again, once. Each tool call is one session with the host: connect,
//! `hello`, the call, and the end.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use cybrisvcs::fatline::client::{Client, ClientError, Endpoint, Ssh};
use cybrisvcs::fatline::send::{SendError, send};
use cybrisvcs::fatline::trace::Trace;
use cybrisvcs::job::files::HostLenses;
use cybrisvcs::model::calls::{JobRef, JobView, LogsOf, Submit, Wait};
use cybrisvcs::model::ids::RepoName;
use cybrisvcs::wire::error::{ErrorKind, ErrorObject};
use cybrisvcs::wire::socket::socket_path;
use cybrisvcs::wire::{Budget, Method};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::cli::{Exit, UsageError, connect};

/// How `cybri mcp` is used.
pub const USAGE: &str = "usage: cybri mcp [--hosts <file>] [--trace <file>] [--calls <file>]";

/// The versions of MCP that the server speaks, newest first.
pub const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// The longest bound that `cybri_wait` takes, in seconds. It keeps the API
/// call after a wait within the 5 minutes of claude's prompt cache: in step
/// 3's measure, a gap of 252 s between two calls still read the cache, and
/// gaps of 347 s and more did not. claude's own limit for one tool call is
/// far longer. A Claude waits again for a longer job.
pub const WAIT_CAP_S: u64 = 240;

/// The name of the one host when no list is given: the cybrid on this
/// host, at its own socket.
pub const LOCAL: &str = "local";

/// How the server connects to a host's endpoint, with the trace: cybri's
/// own [`connect`] in `cybri mcp`, or a connection to a fake in a test.
pub type Connect<'a> = dyn Fn(&Endpoint, Option<Trace>) -> Result<Client, ClientError> + 'a;

/// JSON-RPC's code for a line that is not JSON.
const PARSE_ERROR: i64 = -32700;

/// JSON-RPC's code for a message that is not a request.
const INVALID_REQUEST: i64 = -32600;

/// JSON-RPC's code for a method that the server does not serve.
const METHOD_NOT_FOUND: i64 = -32601;

/// JSON-RPC's code for params that do not fit, eg a tool that the server
/// does not have.
const INVALID_PARAMS: i64 = -32602;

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
}

/// A tool: its name, the method that it calls, the shape of the method's
/// params, its description, and its arguments less `host`, as JSON Schema.
struct Tool {
  name: &'static str,
  method: Method,
  params: Params,
  description: &'static str,
  properties: fn() -> Value,
  required: &'static [&'static str],
}

/// Each tool, in the order of the list that hv read.
static TOOLS: [Tool; 7] = [
  Tool {
    name: "cybri_facts",
    method: Method::Facts,
    params: Params::None,
    description: "The host's facts: its system, cores, memory, load, disks, lanes, and tool versions.",
    properties: || json!({}),
    required: &[],
  },
  Tool {
    name: "cybri_submit",
    method: Method::Submit,
    params: Params::Submit,
    description: "Submits a work: a project at a commit, and its steps. The same request id gives the same job, so a retry is safe.",
    properties: || {
      json!({
        "request": { "type": "string", "description": "An id that you choose for this submit." },
        "work": work_schema()
      })
    },
    required: &["request", "work"],
  },
  Tool {
    name: "cybri_wait",
    method: Method::Wait,
    params: Params::Wait,
    description: "Waits until any or all of the jobs end, or until the bound passes. Wait once in each call, and wait again for a longer job.",
    properties: || {
      json!({
        "jobs": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
        "until": { "type": "string", "enum": ["any", "all"] },
        "bound_s": { "type": "integer", "minimum": 0, "maximum": WAIT_CAP_S }
      })
    },
    required: &["jobs", "until", "bound_s"],
  },
  Tool {
    name: "cybri_status",
    method: Method::Status,
    params: Params::View,
    description: "Each task of a job and where it stands: its state, its end, its time, and the counts of its tests once the task has ended. The answer is cut to the budget in bytes, and a task takes up to about 180.",
    properties: || json!({ "job": { "type": "string" }, "budget": budget_schema() }),
    required: &["job"],
  },
  Tool {
    name: "cybri_result",
    method: Method::Result,
    params: Params::View,
    description: "A job's verdict and what it rests on: counts, and the first failures that fit the budget in bytes.",
    properties: || json!({ "job": { "type": "string" }, "budget": budget_schema() }),
    required: &["job"],
  },
  Tool {
    name: "cybri_logs",
    method: Method::Logs,
    params: Params::Logs,
    description: "Lines of one stream of a task, through a lens, cut to the budget in bytes.",
    properties: || {
      json!({
        "job": { "type": "string" },
        "task": { "type": "string" },
        "stream": { "type": "string", "enum": ["stdout", "stderr"] },
        "lens": lens_schema(),
        "budget": budget_schema()
      })
    },
    required: &["job", "task"],
  },
  Tool {
    name: "cybri_cancel",
    method: Method::Cancel,
    params: Params::Job,
    description: "Cancels a job, and gives its state after the cancel is on disk.",
    properties: || json!({ "job": { "type": "string" } }),
    required: &["job"],
  },
];

/// The schema of a work, made from the work's own types, with the lenses
/// that a host reads, so a model reads each field and each closed set of a
/// work before its first submit.
fn work_schema() -> Value {
  cybrisvcs::model::work::schema(&HostLenses::reads())
}

/// The schema of a view's budget: the bytes that its answer may take, from
/// the smallest budget that a host takes to the largest, and the budget of
/// a call that gives none.
fn budget_schema() -> Value {
  json!({
    "type": "integer",
    "minimum": Budget::MIN.bytes(),
    "maximum": Budget::MAX.bytes(),
    "default": Budget::DEFAULT.bytes(),
    "description": "The most bytes that the answer takes."
  })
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
    "description": "Lens tap gives only the lines that explain a failure, so a task that passes gives 0 lines; its counts are in cybri_status."
  })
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
  /// Reads the arguments of `cybri mcp`, after `mcp`. Each flag comes at
  /// most once.
  pub fn parse(args: &[OsString]) -> Result<Options, UsageError> {
    let mut options = Options::default();
    let mut rest = args;
    while let Some((flag, after)) = rest.split_first() {
      let (name, slot) = match flag.to_str() {
        Some("--hosts") => ("--hosts", &mut options.hosts),
        Some("--trace") => ("--trace", &mut options.trace),
        Some("--calls") => ("--calls", &mut options.calls),
        _ => {
          return Err(UsageError::Unknown {
            verb: "mcp",
            argument: flag.to_string_lossy().into_owned(),
          });
        }
      };
      let Some((value, after)) = after.split_first() else {
        return Err(UsageError::NoValue { flag: name });
      };
      if slot.replace(PathBuf::from(value)).is_some() {
        return Err(UsageError::Twice { flag: name });
      }
      rest = after;
    }
    Ok(options)
  }
}

/// The host list, as the human writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListShape {
  hosts: BTreeMap<String, HostShape>,
  #[serde(default)]
  clones: BTreeMap<RepoName, PathBuf>,
}

/// A host of the list: a socket, or a cybrid through ssh.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum HostShape {
  Socket(PathBuf),
  Ssh {
    destination: String,
    key: PathBuf,
    known_hosts: PathBuf,
  },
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
/// and the trace and the log of tool calls, when there are ones.
pub struct Server {
  hosts: BTreeMap<String, Endpoint>,
  clones: BTreeMap<RepoName, PathBuf>,
  trace: Option<Trace>,
  calls: Option<Box<dyn Write>>,
}

impl Server {
  /// A server for these hosts and clones, with no trace and no log.
  pub fn new(hosts: BTreeMap<String, Endpoint>, clones: BTreeMap<RepoName, PathBuf>) -> Server {
    Server {
      hosts,
      clones,
      trace: None,
      calls: None,
    }
  }

  /// The server that the options name. With no list, its one host is
  /// [`LOCAL`], at the socket that cybrid listens on.
  pub fn open(options: &Options) -> Result<Server, StartError> {
    let mut server = match &options.hosts {
      Some(path) => read_list(path)?,
      None => {
        let state = env::var_os("XDG_STATE_HOME");
        let home = env::var_os("HOME");
        let path = socket_path(state.as_deref(), home.as_deref())
          .map_err(|error| StartError::Socket(error.to_string()))?;
        Server::new(
          BTreeMap::from([(LOCAL.to_owned(), Endpoint::Socket(path))]),
          BTreeMap::new(),
        )
      }
    };
    if let Some(path) = &options.trace {
      server.trace = Some(Trace::to(append(path)?));
    }
    if let Some(path) = &options.calls {
      server.calls = Some(Box::new(append(path)?));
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
      Err(error) => return Some(failure(&Value::Null, PARSE_ERROR, &error.to_string())),
    };
    let id = message.get("id").cloned();
    let Some(method) = message.get("method").and_then(Value::as_str) else {
      return id.map(|id| failure(&id, INVALID_REQUEST, "a request names its method"));
    };
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let id = id?;
    let outcome = match method {
      "initialize" => Ok(initialized(&params)),
      "ping" => Ok(json!({})),
      "tools/list" => Ok(json!({ "tools": self.tools() })),
      "tools/call" => self.call(&params, connect),
      _ => Err((
        METHOD_NOT_FOUND,
        format!("the server does not serve {method}"),
      )),
    };
    Some(match outcome {
      Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
      Err((code, message)) => failure(&id, code, &message),
    })
  }

  /// Each tool, with its schema. `host` is a name of the list, and it is
  /// needed when the list has more than one host.
  fn tools(&self) -> Vec<Value> {
    let names: Vec<&String> = self.hosts.keys().collect();
    TOOLS
      .iter()
      .map(|tool| {
        let mut properties = (tool.properties)();
        if let Some(map) = properties.as_object_mut() {
          map.insert(
            "host".to_owned(),
            json!({ "type": "string", "enum": names, "description": "The host, by its name in the host list." }),
          );
        }
        let mut required: Vec<&str> = tool.required.to_vec();
        if names.len() > 1 {
          required.insert(0, "host");
        }
        json!({
          "name": tool.name,
          "description": tool.description,
          "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
          }
        })
      })
      .collect()
  }

  /// Calls a tool, and logs the call. A tool that the server does not have
  /// is an error of the request; each other failure is a tool error.
  fn call(&mut self, params: &Value, connect: &Connect<'_>) -> Result<Value, (i64, String)> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let Some(tool) = TOOLS.iter().find(|tool| tool.name == name) else {
      return Err((INVALID_PARAMS, format!("the server has no tool {name:?}")));
    };
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    let start = Instant::now();
    let (host, done) = self.run(tool, arguments.clone(), connect);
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
    self.log(&Logged {
      tool: tool.name,
      host,
      args_bytes: arguments.to_string().len(),
      result_bytes: result.to_string().len(),
      ms: start.elapsed().as_millis(),
      outcome: match &done {
        Ok(_) => "ok".to_owned(),
        Err(Failure::Refused(object)) => object.kind().as_str().to_owned(),
        Err(Failure::Failed(_)) => "failed".to_owned(),
      },
    });
    Ok(result)
  }

  /// Runs a tool: picks its host, reads its params, and makes its call.
  /// Gives the host's name, when the arguments named one that the list has.
  fn run(
    &self,
    tool: &Tool,
    arguments: Value,
    connect: &Connect<'_>,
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
    let done = checked(tool.params, arguments).and_then(|params| {
      let mut client = connect(endpoint, self.trace.clone()).map_err(|error| failed(&error))?;
      match tool.params {
        Params::None => client.call_bare(tool.method).map_err(Failure::of),
        Params::Submit => self.submit(&mut client, &params),
        _ => client.call(tool.method, &params).map_err(Failure::of),
      }
    });
    (Some(name), done)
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

  /// Submits a work. A host that does not hold the work's revision refuses
  /// with `rev_missing`: the tool then sends the revision from the clone
  /// that the list names for the work's project, and submits again, once.
  /// The answer then also has the bundle that went, as `sent`. A refusal of
  /// the host during the send is a tool error with its error object, as each
  /// refusal is, eg `chunk_out_of_order` with its byte, or `disk_low`. Each
  /// other failure of the send is a tool error in its words.
  fn submit(&self, client: &mut Client, params: &Value) -> Result<Value, Failure> {
    match client.call::<Value, Value>(Method::Submit, params) {
      Err(ClientError::Refused(object)) if object.kind() == ErrorKind::RevMissing => {
        let submit: Submit = serde_json::from_value(params.clone())
          .map_err(|error| Failure::Failed(error.to_string()))?;
        let workspace = &submit.work.workspace;
        let Some(clone) = self.clones.get(&workspace.repo) else {
          return Err(Failure::Refused(object));
        };
        let sent =
          send(client, &workspace.repo, &workspace.rev, clone).map_err(|error| match error {
            SendError::Client(error) => Failure::of(error),
            other => Failure::Failed(format!("cybri: {other}")),
          })?;
        let sent = serde_json::to_value(&sent).map_err(|error| {
          Failure::Failed(format!(
            "cybri: the send's result cannot be written: {error}"
          ))
        })?;
        let mut answer: Value = client.call(Method::Submit, params).map_err(Failure::of)?;
        if let Some(map) = answer.as_object_mut() {
          map.insert("sent".to_owned(), sent);
        }
        Ok(answer)
      }
      other => other.map_err(Failure::of),
    }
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
  Failure::Failed(format!("cybri: {error}"))
}

/// The params of a method, read from a tool's arguments into the method's
/// own shape, and written again. A wait over [`WAIT_CAP_S`] is refused.
fn checked(params: Params, arguments: Map<String, Value>) -> Result<Value, Failure> {
  if params == Params::Wait
    && arguments
      .get("bound_s")
      .and_then(Value::as_u64)
      .is_some_and(|bound| bound > WAIT_CAP_S)
  {
    return Err(Failure::Failed(format!(
      "cybri_wait takes a bound_s of at most {WAIT_CAP_S} s: wait again for a longer job"
    )));
  }
  let arguments = Value::Object(arguments);
  let fitted = match params {
    Params::None if arguments.as_object().is_some_and(Map::is_empty) => return Ok(Value::Null),
    Params::None => {
      return Err(Failure::Failed(
        "the arguments do not fit: this tool takes no arguments but host".to_owned(),
      ));
    }
    Params::Submit => fit::<Submit>(arguments),
    Params::Wait => fit::<Wait>(arguments),
    Params::View => fit::<JobView>(arguments),
    Params::Logs => fit::<LogsOf>(arguments),
    Params::Job => fit::<JobRef>(arguments),
  };
  fitted.map_err(|error| Failure::Failed(format!("the arguments do not fit: {error}")))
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
  json!({
    "protocolVersion": version,
    "capabilities": { "tools": { "listChanged": false } },
    "serverInfo": { "name": "cybri", "version": env!("CARGO_PKG_VERSION") }
  })
}

/// A JSON-RPC error.
fn failure(id: &Value, code: i64, message: &str) -> Value {
  json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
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
        HostShape::Ssh {
          destination,
          key,
          known_hosts,
        } => Endpoint::Ssh(Ssh::new(&destination, &key, &known_hosts)),
      };
      (name, endpoint)
    })
    .collect();
  Ok(Server::new(hosts, list.clones))
}

/// A file, opened to append.
fn append(path: &Path) -> Result<fs::File, StartError> {
  OpenOptions::new()
    .create(true)
    .append(true)
    .open(path)
    .map_err(|error| StartError::File {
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
      eprintln!("cybri mcp: {error}\n{USAGE}");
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

#[cfg(test)]
mod tests;
