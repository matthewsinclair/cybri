//! The command line: one verb, the calls that it makes to a cybrid, and its
//! answer.
//!
//! [`parse`] reads the arguments into a [`Command`]. Each verb but `send` is
//! a method of the protocol, and its arguments become the method's params in
//! their shape on the wire, so the command line takes what the protocol
//! takes. `send` puts a revision of a local repository into the host's
//! mirror, through fatline's [`send`](cybrisvcs::fatline::send), and its
//! result is the send's result. `wait` also takes `--budget`, and reads the
//! end of each job that has ended on the same connection, through fatline's
//! [`end`](cybrisvcs::fatline::end), as cybri's MCP server does: its result
//! is that end. `logs` also takes `--from` and `--lines`, and asks the host
//! for that window of the log within `--budget`, through fatline's
//! [`window`](cybrisvcs::fatline::window), as cybri's MCP server does: its
//! result is the host's answer, the log's last lines by default. [`run`]
//! makes the calls through fatline's client and gives a
//! [`Report`]: the line for stdout, the line for stderr, and the [`Exit`].
//!
//! cybri reaches the cybrid at a socket, or with `--ssh` on another host,
//! through fatline's ssh endpoint, with the agent's key and the known hosts
//! file that holds the host's key.
//!
//! The approvals are the approver's. The command line shows a list of parked
//! jobs only when each job's digest, repo, rev, and tasks are those of the
//! work that the host sends with it, through fatline's
//! [`parked`]. A grant first reads that list,
//! and signs the `--host` name, the job, and the digest with the approver's
//! `--key`, through fatline's [`sign`](cybrisvcs::fatline::sign), only
//! once the job's work has that digest.
//!
//! The result goes to stdout as one line of JSON, in the protocol's shape. A
//! refusal by the host puts its error object on stderr as one line of JSON,
//! and each other failure puts one line of text there. Each way that a run
//! ends has an exit code of its own: see [`Exit`].
//!
//! With `--trace <file>`, each line that cybri sends and reads also goes to
//! the end of that file, after `> ` or `< `, so that the runs of one job
//! make one trace of its lines on the wire: see
//! [`trace`](cybrisvcs::fatline::trace).

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cybrisvcs::fatline::client::{Client, ClientError, Endpoint, Ssh, socket_path_from_env};
use cybrisvcs::fatline::end::{EndError, WaitEndError, default_budget, wait_end};
use cybrisvcs::fatline::parked::{self, ParkedError};
use cybrisvcs::fatline::send::{SendError, send};
use cybrisvcs::fatline::sign::{SIGNER, SignError, sign};
use cybrisvcs::fatline::trace::Trace;
use cybrisvcs::fatline::window::{Asked, default_window_budget, logs_window};
use cybrisvcs::model::calls::{
  APPROVER_HOST_FLAG, APPROVER_KEY_FLAG, ApprovalGrant, Approvals, Cancelled, GRANT_NAMESPACE,
  JobNow, JobRef, JobView, LogsOf, Side, Submit, Submitted, Until, Wait, grant_text,
};
use cybrisvcs::model::config::Config;
use cybrisvcs::model::event::{Stream, WorkDigest};
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::ids::{HostName, JobId, RepoName, RequestId, Rev};
use cybrisvcs::model::jobs::{Jobs, JobsOf};
use cybrisvcs::model::result::{JobResult, JobStatus};
use cybrisvcs::model::verdict::Verdict;
use cybrisvcs::model::work::Work;
use cybrisvcs::wire::error::ErrorKind;
use cybrisvcs::wire::hello::Peer;
use cybrisvcs::wire::socket::SocketPathError;
use cybrisvcs::wire::{Budget, Method, Reach};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// How cybri is used. The names of a wait's until, a log's stream, and a
/// window's side come from their types, and the line of `cybri mcp` from
/// [`crate::mcp::LINE`].
pub fn usage() -> String {
  format!(
    "\
usage: cybri [--socket <path> | --ssh <destination> --key <file> --known-hosts <file>] [--trace <file>] <verb>
  facts
  config
  submit --request <id> --work <file, or - for stdin>
  wait <job>... --bound <seconds> [--until {until}] [--budget <bytes>]
  status <job> [--budget <bytes>]
  result <job> [--budget <bytes>]
  logs <job> --task <path> [--stream {stream}] [--lens <name>] [--from {from}] [--lines <count>] [--budget <bytes>]
  cancel <job>
  jobs [--ended <count>] [--cpu true|false] [--budget <bytes>]
  approvals.list
  approvals.grant <job> --digest <sha256> --host <name>
  send <repo> <rev> --clone <dir>
       {mcp}",
    until = choices(&Until::ALL.map(Until::as_str)),
    stream = choices(&Stream::ALL.map(Stream::as_str)),
    from = choices(&Side::ALL.map(Side::as_str)),
    mcp = crate::mcp::LINE
  )
}

/// The names of a closed set as a usage line gives them, eg `any|all`.
fn choices(names: &[&str]) -> String {
  names.join("|")
}

/// The flag that names the socket of the cybrid. It comes before the verb.
const SOCKET: &str = "--socket";

/// The flag that names the destination of a cybrid on another host, which
/// cybri reaches through ssh in the place of a socket. It comes before the
/// verb, with [`KEY`] and [`KNOWN_HOSTS`].
const SSH: &str = "--ssh";

/// The flag that names the private key for [`SSH`]: the agent's key, or the
/// approver's for the approvals. The host's next step for a refused
/// signature names this flag, so it is the model's [`APPROVER_KEY_FLAG`].
const KEY: &str = APPROVER_KEY_FLAG;

/// The flag that names the known hosts file that holds the host's key, for
/// [`SSH`].
const KNOWN_HOSTS: &str = "--known-hosts";

/// The flag that names the file of the trace. It comes before the verb.
pub(crate) const TRACE: &str = "--trace";

/// Each flag that comes before the verb, in any order, each at most once.
const BEFORE_THE_VERB: [&str; 5] = [SOCKET, SSH, KEY, KNOWN_HOSTS, TRACE];

/// The one verb that is not a method of the protocol: the client's send.
const SEND: &str = "send";

/// The word that runs the MCP server, in the place of a verb and its flags.
pub(crate) const MCP: &str = "mcp";

/// How a run of cybri ends. Its code is the exit code of the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
  /// The host answered. For `result`, the verdict is pass. For `wait`, the
  /// jobs ended as its until says.
  Answered,
  /// The host refused the call, and its error object is on stderr.
  Refused,
  /// The arguments ask for no call that cybri makes, or the work of a
  /// submit cannot be read, or the clone of a send holds no commit with the
  /// revision's id, or the call does not go on a line.
  Usage,
  /// No cybrid takes the call: none listens at the socket, or the cybrid
  /// stops and refuses the call with host_stopping, whose error object is
  /// then on stderr.
  NoCybrid,
  /// The run failed after it began: the connection closed, the two
  /// versions cannot talk, an answer is not one that the protocol has, the
  /// host gave no answer to hello in time, or to a call within its bound and
  /// the client's margin, ssh failed or no cybrid bridge answered, git could
  /// not read the clone of a send or make its bundle, the end of a wait does
  /// not fit its budget, a list of parked jobs is not that of their works or
  /// does not show a grant's job, ssh-keygen did not sign a grant, or stdout
  /// did not take the result.
  Failed,
  /// Not yet: `result` for a job that has not ended, or `wait` when its
  /// bound passed first.
  NotYet,
  /// `result`, and the verdict is fail.
  Fail,
  /// `result`, and the verdict is incomplete.
  Incomplete,
  /// `result`, and the verdict is error.
  Error,
}

impl Exit {
  /// The exit code.
  pub const fn code(self) -> u8 {
    match self {
      Exit::Answered => 0,
      Exit::Refused => 1,
      Exit::Usage => 2,
      Exit::NoCybrid => 3,
      Exit::Failed => 4,
      Exit::NotYet => 5,
      Exit::Fail => 6,
      Exit::Incomplete => 7,
      Exit::Error => 8,
    }
  }
}

/// What cybri's arguments ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
  /// The socket of the cybrid, when the arguments name one.
  pub socket: Option<PathBuf>,
  /// The cybrid on another host, when the arguments name one with `--ssh`.
  pub ssh: Option<Ssh>,
  /// The file of the trace, when the arguments name one.
  pub trace: Option<PathBuf>,
  /// The verb, with its params.
  pub verb: Verb,
}

/// A verb, with the params of its method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verb {
  /// `facts`.
  Facts,
  /// `config`.
  Config,
  /// `submit`, whose work is read when the call is made.
  Submit {
    /// The request id.
    request: RequestId,
    /// Where the work comes from.
    work: Source,
  },
  /// `wait`, which reads the end of each job that has ended.
  Wait {
    /// The method's params.
    wait: Wait,
    /// The budget of the end. With none, it is the default for the wait's
    /// jobs.
    budget: Option<Budget>,
  },
  /// `status`.
  Status(JobView),
  /// `result`.
  Result(JobView),
  /// `logs`, which gives a window of the log.
  Logs {
    /// The method's params, less the window and the budget, which fatline's
    /// window puts in the call.
    logs: LogsOf,
    /// The window.
    window: Asked,
    /// The budget of the window. With none, it is the window's default.
    budget: Option<Budget>,
  },
  /// `cancel`.
  Cancel(JobRef),
  /// `jobs`.
  Jobs(JobsOf),
  /// `approvals.list`: the parked jobs, which the command line shows only
  /// when each is that of its work. Only the approver's key reaches it, over
  /// `--ssh`.
  ApprovalsList,
  /// `approvals.grant`: the grant of one parked job, with its work's
  /// digest and its host's name, which the client signs with the approver's
  /// `--key`, once the host's list shows the job's work with that digest.
  /// Only the approver's key reaches it, over `--ssh`.
  ApprovalsGrant {
    /// The parked job.
    job: JobId,
    /// The digest of its work, as `approvals.list` showed it.
    digest: WorkDigest,
    /// The host's name in its policy, as the human gives it.
    host: HostName,
  },
  /// `send`: the client's send of a revision of a local repository, which
  /// makes `tree.have` and `tree.put` calls.
  Send {
    /// The project on the host.
    repo: RepoName,
    /// The revision: a commit's full id.
    rev: Rev,
    /// The local repository that holds the commit.
    clone: PathBuf,
  },
}

impl Verb {
  /// The method of the protocol that the verb calls, or none for `send`,
  /// which makes the client's own calls of the tree. Who reaches a verb
  /// is its method's [`Method::reach`].
  pub fn method(&self) -> Option<Method> {
    Some(match self {
      Verb::Facts => Method::Facts,
      Verb::Config => Method::Config,
      Verb::Submit { .. } => Method::Submit,
      Verb::Wait { .. } => Method::Wait,
      Verb::Status(_) => Method::Status,
      Verb::Result(_) => Method::Result,
      Verb::Logs { .. } => Method::Logs,
      Verb::Cancel(_) => Method::Cancel,
      Verb::Jobs(_) => Method::Jobs,
      Verb::ApprovalsList => Method::ApprovalsList,
      Verb::ApprovalsGrant { .. } => Method::ApprovalsGrant,
      Verb::Send { .. } => return None,
    })
  }
}

/// Where the work of a submit comes from: one JSON object in the protocol's
/// shape of a work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
  /// stdin, for `--work -`.
  Stdin,
  /// A file.
  File(PathBuf),
}

/// Why cybri's arguments ask for no call that it makes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UsageError {
  /// No verb is named.
  #[error("no verb is named")]
  NoVerb,
  /// cybri has no verb of this name.
  #[error("cybri has no verb {0:?}")]
  UnknownVerb(String),
  /// An argument is not UTF-8 text.
  #[error("the argument {0:?} is not UTF-8 text")]
  NotText(OsString),
  /// The verb does not take this argument.
  #[error("{verb} does not take {argument:?}")]
  Unknown {
    /// The verb.
    verb: &'static str,
    /// The argument.
    argument: String,
  },
  /// A flag came with no value after it.
  #[error("{flag} needs a value")]
  NoValue {
    /// The flag.
    flag: &'static str,
  },
  /// A flag came twice.
  #[error("{flag} is given twice")]
  Twice {
    /// The flag.
    flag: &'static str,
  },
  /// Two flags that each name the cybrid came together.
  #[error("{one} and {other} each name the cybrid, so give one of them")]
  Both {
    /// The first flag.
    one: &'static str,
    /// The second flag.
    other: &'static str,
  },
  /// A flag came without a flag that it needs.
  #[error("{flag} needs {needs}")]
  Needs {
    /// The flag that came.
    flag: &'static str,
    /// The flag that it needs.
    needs: &'static str,
  },
  /// The verb needs an argument that did not come.
  #[error("{verb} needs {what}")]
  Missing {
    /// The verb.
    verb: &'static str,
    /// What it needs.
    what: &'static str,
  },
  /// A flag that takes a whole number has another value.
  #[error("{flag} takes a whole number, and {value:?} is not one")]
  NotANumber {
    /// The flag.
    flag: &'static str,
    /// The value.
    value: String,
  },
  /// The arguments do not make params that the method takes.
  #[error("the arguments of {verb} do not fit its params: {why}")]
  Params {
    /// The verb.
    verb: &'static str,
    /// Why, in the words of the params' read.
    why: String,
  },
  /// The work of a submit cannot be read.
  #[error("the work cannot be read from {from}: {why}")]
  Work {
    /// Where the work was to come from.
    from: String,
    /// Why it cannot be read.
    why: String,
  },
  /// No socket is named, and cybrid's own path cannot be found.
  #[error("no socket is named, and cybrid's path cannot be found: {0}")]
  Socket(SocketPathError),
  /// The file of the trace cannot be opened.
  #[error("cannot open the trace file {}: {why}", .path.display())]
  TraceFile {
    /// The file.
    path: PathBuf,
    /// Why it cannot be opened.
    why: String,
  },
}

/// What a run prints, and how it ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
  /// How the run ends.
  pub exit: Exit,
  /// The line for stdout, with its newline.
  pub out: Option<String>,
  /// The line for stderr, with its newline.
  pub err: Option<String>,
}

impl Report {
  /// The report of a usage error: its words and the usage, on stderr.
  pub fn usage(error: &UsageError) -> Report {
    Report {
      exit: Exit::Usage,
      out: None,
      err: Some(format!("{}\n{}\n", words(error), usage())),
    }
  }

  /// The report of a call that failed. A refusal by the host puts its error
  /// object on stderr as one line of JSON. A cybrid that stops refuses with
  /// host_stopping, and its next step is that of no cybrid: connect again
  /// when cybrid is back. So it exits as no cybrid does.
  pub fn failure(error: &ClientError) -> Report {
    let exit = match error {
      ClientError::Refused(object) if object.kind() == ErrorKind::HostStopping => Exit::NoCybrid,
      ClientError::Refused(_) => Exit::Refused,
      ClientError::Connect { .. } => Exit::NoCybrid,
      ClientError::Encode(_) | ClientError::SshPath { .. } => Exit::Usage,
      ClientError::Version(_)
      | ClientError::NotServed(_)
      | ClientError::Closed
      | ClientError::OtherId { .. }
      | ClientError::Unreadable(_)
      | ClientError::NotResponse
      | ClientError::Shape(_)
      | ClientError::NoAnswer { .. }
      | ClientError::NoAnswerWithin { .. }
      | ClientError::NoBridge { .. }
      | ClientError::SshFailed { .. }
      | ClientError::Spawn { .. }
      | ClientError::Stream(_) => Exit::Failed,
    };
    let text = match error {
      ClientError::NotServed(method) if method.reach() == Reach::Human => {
        let only = format!(
          "only the approver's key reaches {}: call it over {SSH} with the approver's {KEY}",
          method.as_str()
        );
        format!("{}\n{}\n", words(error), words(only))
      }
      _ => format!("{}\n", words(error)),
    };
    let err = match error {
      ClientError::Refused(object) => {
        serde_json::to_string(object).map_or(text, |line| line + "\n")
      }
      _ => text,
    };
    Report {
      exit,
      out: None,
      err: Some(err),
    }
  }

  /// The report of a send that failed. A call of the send that failed is
  /// reported as each call is. A clone that holds no commit with the
  /// revision's id is a usage error, and nothing went. A failure of git, or
  /// an answer that breaks the protocol after chunks went, ends the run as
  /// failed. The words on stderr say what went, as far as cybri knows.
  pub fn send_failure(error: &SendError) -> Report {
    let exit = match error {
      SendError::Client(error) => return Report::failure(error),
      SendError::NoCommit { .. } => Exit::Usage,
      SendError::Local { .. } | SendError::Receipt { .. } | SendError::NotHeld { .. } => {
        Exit::Failed
      }
    };
    Report {
      exit,
      out: None,
      err: Some(format!("{}\n", words(error))),
    }
  }

  /// The report of a wait whose end cannot be made from what the host gave,
  /// eg an end that does not fit its budget. The wait went, so the run ends
  /// as failed, and the words on stderr say why.
  pub fn end_failure(error: &EndError) -> Report {
    Report::failed_with(error)
  }

  /// The report of a list of parked jobs that the client does not show, or
  /// of a grant that it does not sign: the run ends as failed, with the words
  /// on stderr.
  pub fn parked_failure(error: &ParkedError) -> Report {
    Report::failed_with(error)
  }

  /// The report of a grant that the approver's key did not sign: no grant
  /// went, and the run ends as failed, with the words on stderr.
  pub fn sign_failure(error: &SignError) -> Report {
    Report::failed_with(error)
  }

  /// The report of a run that ends as failed, with its reason's words on
  /// stderr, eg of a call whose answer cannot be made from what the host
  /// gave.
  fn failed_with(error: &dyn std::fmt::Display) -> Report {
    Report {
      exit: Exit::Failed,
      out: None,
      err: Some(format!("{}\n", words(error))),
    }
  }
}

/// cybri's name: the name of its peer at each hello and of its MCP server,
/// and the start of each line of its own words.
pub const NAME: &str = "cybri";

/// cybri's own words: `text` after cybri's name, as each line of its own
/// starts, on stderr and in a tool's error.
pub fn words(text: impl std::fmt::Display) -> String {
  format!("{NAME}: {text}")
}

/// The program that cybri names in its `hello`, and that its MCP server names
/// in the answer to `initialize`.
pub fn peer() -> Peer {
  Peer {
    name: NAME.to_owned(),
    version: env!("CARGO_PKG_VERSION").to_owned(),
  }
}

/// Reads cybri's arguments, without `argv[0]`. The flags `--socket`,
/// `--ssh`, `--key`, `--known-hosts`, and `--trace` come before the verb, in
/// any order, and each at most once. `--ssh` names a cybrid on another host
/// in the place of `--socket`, and it needs `--key` and `--known-hosts`.
pub fn parse(args: &[OsString]) -> Result<Command, UsageError> {
  let mut flags = BTreeMap::new();
  let mut rest = args;
  while let Some(flag) = rest
    .first()
    .and_then(|first| BEFORE_THE_VERB.into_iter().find(|flag| first == *flag))
  {
    set_once(&mut flags, flag, rest.get(1))?;
    rest = rest.get(2..).unwrap_or_default();
  }
  let socket = flags.get(SOCKET).copied().map(PathBuf::from);
  let ssh = remote(&flags)?;
  if socket.is_some() && ssh.is_some() {
    return Err(UsageError::Both {
      one: SOCKET,
      other: SSH,
    });
  }
  let Some((verb, args)) = rest.split_first() else {
    return Err(UsageError::NoVerb);
  };
  Ok(Command {
    socket,
    ssh,
    trace: flags.get(TRACE).copied().map(PathBuf::from),
    verb: verb_of(text(verb)?, args)?,
  })
}

/// The cybrid on another host that the flags before the verb name, if they
/// name one: `--ssh` needs `--key` and `--known-hosts`, and each of those
/// needs `--ssh`.
fn remote(flags: &BTreeMap<&'static str, &OsStr>) -> Result<Option<Ssh>, UsageError> {
  let Some(destination) = flags.get(SSH) else {
    let alone = [KEY, KNOWN_HOSTS]
      .into_iter()
      .find(|flag| flags.contains_key(flag));
    return match alone {
      Some(flag) => Err(UsageError::Needs { flag, needs: SSH }),
      None => Ok(None),
    };
  };
  let path = |flag: &'static str| {
    flags
      .get(flag)
      .copied()
      .map(PathBuf::from)
      .ok_or(UsageError::Needs {
        flag: SSH,
        needs: flag,
      })
  };
  Ok(Some(Ssh::new(
    text(destination)?,
    &path(KEY)?,
    &path(KNOWN_HOSTS)?,
  )))
}

/// The verb `name`, with its arguments.
fn verb_of(name: &str, args: &[OsString]) -> Result<Verb, UsageError> {
  if name == SEND {
    return send_verb(args);
  }
  let method = Method::parse(name).ok_or_else(|| UsageError::UnknownVerb(name.to_owned()))?;
  Ok(match method {
    Method::Facts => {
      Words::read(method, args, &[])?.none()?;
      Verb::Facts
    }
    Method::Config => {
      Words::read(method, args, &[])?.none()?;
      Verb::Config
    }
    Method::Submit => submit(args)?,
    Method::Wait => wait(args)?,
    Method::Status => Verb::Status(job_view(method, args)?),
    Method::Result => Verb::Result(job_view(method, args)?),
    Method::Logs => logs(args)?,
    Method::Cancel => Verb::Cancel(cancel(args)?),
    Method::Jobs => Verb::Jobs(jobs(args)?),
    Method::ApprovalsList => {
      Words::read(method, args, &[])?.none()?;
      Verb::ApprovalsList
    }
    Method::ApprovalsGrant => grant(args)?,
    Method::Hello | Method::TreeHave | Method::TreePut => {
      return Err(UsageError::UnknownVerb(name.to_owned()));
    }
  })
}

/// The endpoint of a command: the cybrid on another host that it names
/// with `--ssh`, through the system's ssh, or the socket that it names, or
/// else `socket`, the path of the socket that cybrid listens on, which
/// cybri reads from its environment with [`socket_path_from_env`].
pub fn endpoint(
  command: &Command,
  socket: Result<PathBuf, SocketPathError>,
) -> Result<Endpoint, UsageError> {
  if let Some(ssh) = &command.ssh {
    return Ok(Endpoint::Ssh(ssh.clone()));
  }
  match &command.socket {
    Some(path) => Ok(Endpoint::Socket(path.clone())),
    None => socket.map(Endpoint::Socket).map_err(UsageError::Socket),
  }
}

/// The file at `path`, opened to append, and made if it is not there: the one
/// way that cybri opens a file of its own, eg a trace, or `cybri mcp`'s log
/// of tool calls.
pub(crate) fn append(path: &Path) -> io::Result<fs::File> {
  OpenOptions::new().create(true).append(true).open(path)
}

/// The trace of a command: its file, opened to append, when the command
/// names one. So each run adds its session to the end of the file.
pub fn trace(command: &Command) -> Result<Option<Trace>, UsageError> {
  let Some(path) = &command.trace else {
    return Ok(None);
  };
  append(path)
    .map(|file| Some(Trace::to(file)))
    .map_err(|error| UsageError::TraceFile {
      path: path.clone(),
      why: error.to_string(),
    })
}

/// Connects to the endpoint as cybri, with the trace when there is one.
pub fn connect(endpoint: &Endpoint, trace: Option<Trace>) -> Result<Client, ClientError> {
  match trace {
    Some(trace) => Client::connect_traced(endpoint, &peer(), trace),
    None => Client::connect(endpoint, &peer()),
  }
}

/// Runs a command: reads a submit's work, connects to the endpoint with
/// `connect`, makes the verb's one call, and gives the report. `input` is
/// stdin, for `--work -`. A work that cannot be read ends the run before it
/// connects.
pub fn run(
  command: &Command,
  endpoint: &Endpoint,
  connect: impl FnOnce(&Endpoint) -> Result<Client, ClientError>,
  input: &mut dyn Read,
) -> Report {
  let call = match Call::of(&command.verb, input) {
    Ok(call) => call,
    Err(error) => return Report::usage(&error),
  };
  // Only the methods that the human alone reaches, the approvals, let ssh
  // ask the human for the key's passphrase (hv's decision 96), and the key
  // that signs a grant is that key.
  let human = command
    .verb
    .method()
    .is_some_and(|method| method.reach() == Reach::Human);
  let endpoint = if human {
    endpoint.for_approver()
  } else {
    endpoint.clone()
  };
  let key = match &endpoint {
    Endpoint::Ssh(ssh) => Some(ssh.key.as_path()),
    Endpoint::Socket(_) => None,
  };
  connect(&endpoint)
    .and_then(|mut client| call.make(&mut client, key))
    .unwrap_or_else(|error| Report::failure(&error))
}

/// Runs cybri on its arguments, without `argv[0]`, and gives its exit code.
/// `cybri mcp` runs the MCP server of [`crate::mcp`] until stdin ends.
pub fn main(args: &[OsString]) -> ExitCode {
  if let Some((first, rest)) = args.split_first()
    && first == MCP
  {
    return crate::mcp::main(rest);
  }
  let report = match parse(args).and_then(|command| {
    let opened = opened(&command)?;
    Ok((command, opened))
  }) {
    Err(error) => Report::usage(&error),
    Ok((command, (endpoint, trace))) => run(
      &command,
      &endpoint,
      |endpoint| connect(endpoint, trace),
      &mut io::stdin().lock(),
    ),
  };
  ExitCode::from(print(&report).code())
}

/// The endpoint of a command, with the environment's state directory and
/// home directory, and its trace.
fn opened(command: &Command) -> Result<(Endpoint, Option<Trace>), UsageError> {
  let endpoint = endpoint(command, socket_path_from_env())?;
  Ok((endpoint, trace(command)?))
}

/// Writes a report's lines, and gives how the run ends. A line that its
/// stream does not take ends the run as failed.
fn print(report: &Report) -> Exit {
  let written = put(&mut io::stdout().lock(), report.out.as_deref())
    .and_then(|()| put(&mut io::stderr().lock(), report.err.as_deref()));
  match written {
    Ok(()) => report.exit,
    Err(_) => Exit::Failed,
  }
}

/// Writes a line, if there is one, and flushes the stream.
fn put(stream: &mut dyn Write, line: Option<&str>) -> io::Result<()> {
  match line {
    Some(line) => {
      stream.write_all(line.as_bytes())?;
      stream.flush()
    }
    None => Ok(()),
  }
}

/// One call, with its params in hand: the work of a submit is read.
enum Call<'c> {
  Facts,
  Config,
  Submit(Submit),
  Wait {
    wait: &'c Wait,
    budget: Option<Budget>,
  },
  Status(&'c JobView),
  Result(&'c JobView),
  Logs {
    logs: &'c LogsOf,
    window: Asked,
    budget: Option<Budget>,
  },
  Cancel(&'c JobRef),
  Jobs(&'c JobsOf),
  ApprovalsList,
  ApprovalsGrant {
    job: &'c JobId,
    digest: &'c WorkDigest,
    host: &'c HostName,
  },
  Send {
    repo: &'c RepoName,
    rev: &'c Rev,
    clone: &'c Path,
  },
}

impl<'c> Call<'c> {
  /// The call of a verb. A submit reads its work here.
  fn of(verb: &'c Verb, input: &mut dyn Read) -> Result<Call<'c>, UsageError> {
    Ok(match verb {
      Verb::Facts => Call::Facts,
      Verb::Config => Call::Config,
      Verb::Submit { request, work } => Call::Submit(Submit {
        request: request.clone(),
        work: read_work(work, input)?,
      }),
      Verb::Wait { wait, budget } => Call::Wait {
        wait,
        budget: *budget,
      },
      Verb::Status(view) => Call::Status(view),
      Verb::Result(view) => Call::Result(view),
      Verb::Logs {
        logs,
        window,
        budget,
      } => Call::Logs {
        logs,
        window: *window,
        budget: *budget,
      },
      Verb::Cancel(job) => Call::Cancel(job),
      Verb::Jobs(asked) => Call::Jobs(asked),
      Verb::ApprovalsList => Call::ApprovalsList,
      Verb::ApprovalsGrant { job, digest, host } => Call::ApprovalsGrant { job, digest, host },
      Verb::Send { repo, rev, clone } => Call::Send {
        repo,
        rev,
        clone: clone.as_path(),
      },
    })
  }

  /// Makes the call, and gives the report of its answer.
  fn make(&self, client: &mut Client, key: Option<&Path>) -> Result<Report, ClientError> {
    match self {
      Call::Facts => {
        let facts: Facts = client.call_bare(Method::Facts)?;
        answered(&facts, Exit::Answered)
      }
      Call::Config => {
        let config: Config = client.call_bare(Method::Config)?;
        answered(&config, Exit::Answered)
      }
      Call::Submit(submit) => {
        let submitted: Submitted = client.call(Method::Submit, submit)?;
        answered(&submitted, Exit::Answered)
      }
      Call::Wait { wait, budget } => {
        let budget = budget.unwrap_or_else(|| default_budget(wait.jobs.len()));
        match wait_end(client, wait, budget) {
          Ok(end) => {
            let exit = if end.bound_passed {
              Exit::NotYet
            } else {
              Exit::Answered
            };
            answered(&end, exit)
          }
          Err(WaitEndError::Client(error)) => Err(error),
          Err(WaitEndError::End(error)) => Ok(Report::end_failure(&error)),
        }
      }
      Call::Status(view) => {
        let status: JobStatus = client.call(Method::Status, view)?;
        answered(&status, Exit::Answered)
      }
      Call::Result(view) => {
        let result: JobResult = client.call(Method::Result, view)?;
        answered(&result, verdict_exit(result.verdict))
      }
      Call::Logs {
        logs,
        window,
        budget,
      } => {
        let budget = budget.unwrap_or_else(default_window_budget);
        let view = logs_window(client, logs, *window, budget)?;
        answered(&view, Exit::Answered)
      }
      Call::Cancel(job) => {
        let cancelled: Cancelled = client.call(Method::Cancel, job)?;
        answered(&cancelled, Exit::Answered)
      }
      Call::Jobs(asked) => {
        let jobs: Jobs = client.call(Method::Jobs, asked)?;
        answered(&jobs, Exit::Answered)
      }
      Call::ApprovalsList => {
        let approvals: Approvals = client.call_bare(Method::ApprovalsList)?;
        // A list that is not that of its works is not shown.
        match parked::listed(&approvals) {
          Ok(()) => answered(&approvals, Exit::Answered),
          Err(error) => Ok(Report::parked_failure(&error)),
        }
      }
      Call::ApprovalsGrant { job, digest, host } => {
        // Signed only once hello names the method, so the human gives no
        // passphrase and no touch for a call that the host would refuse.
        client.check_served(Method::ApprovalsGrant)?;
        let key = key.ok_or(ClientError::NotServed(Method::ApprovalsGrant))?;
        // The job that the host shows now must have the digest that the
        // human names, or nothing is signed.
        let approvals: Approvals = client.call_bare(Method::ApprovalsList)?;
        if let Err(error) = parked::grantable(&approvals, job, **digest) {
          return Ok(Report::parked_failure(&error));
        }
        let text = grant_text(host, job, digest);
        match sign(Path::new(SIGNER), key, GRANT_NAMESPACE, text.as_bytes()) {
          Ok(signature) => {
            let grant = ApprovalGrant {
              job: (**job).clone(),
              digest: **digest,
              signature,
            };
            let now: JobNow = client.call(Method::ApprovalsGrant, &grant)?;
            answered(&now, Exit::Answered)
          }
          Err(error) => Ok(Report::sign_failure(&error)),
        }
      }
      Call::Send { repo, rev, clone } => match send(client, repo, rev, clone) {
        Ok(sent) => answered(&sent, Exit::Answered),
        Err(error) => Ok(Report::send_failure(&error)),
      },
    }
  }
}

/// How `result` ends, by the job's verdict. A job with no verdict has not
/// ended.
fn verdict_exit(verdict: Option<Verdict>) -> Exit {
  match verdict {
    None => Exit::NotYet,
    Some(Verdict::Pass) => Exit::Answered,
    Some(Verdict::Fail) => Exit::Fail,
    Some(Verdict::Incomplete) => Exit::Incomplete,
    Some(Verdict::Error) => Exit::Error,
  }
}

/// The report of an answer: its result as one line of JSON on stdout.
fn answered<R: Serialize>(result: &R, exit: Exit) -> Result<Report, ClientError> {
  let line = serde_json::to_string(result).map_err(ClientError::Shape)?;
  Ok(Report {
    exit,
    out: Some(line + "\n"),
    err: None,
  })
}

/// Reads the work of a submit from its source, as a host reads a work that a
/// client sends: [`Work::read_sent`], which the MCP server calls too.
fn read_work(source: &Source, input: &mut dyn Read) -> Result<Work, UsageError> {
  let (from, bytes) = match source {
    Source::Stdin => {
      let mut bytes = Vec::new();
      (
        "stdin".to_owned(),
        input.read_to_end(&mut bytes).map(|_| bytes),
      )
    }
    Source::File(path) => (path.display().to_string(), fs::read(path)),
  };
  let unread = |why: String| UsageError::Work {
    from: from.clone(),
    why,
  };
  let bytes = bytes.map_err(|error| unread(error.to_string()))?;
  let sent: Value = serde_json::from_slice(&bytes).map_err(|error| unread(error.to_string()))?;
  Work::read_sent(&sent).map_err(|error| unread(error.to_string()))
}

/// An argument as text.
fn text(arg: &OsStr) -> Result<&str, UsageError> {
  arg
    .to_str()
    .ok_or_else(|| UsageError::NotText(arg.to_owned()))
}

/// Puts `value` as the value of `flag`, which takes one value and comes at
/// most once: the one rule of each flag of cybri's arguments, before the
/// verb, after it, and after `cybri mcp`.
fn set_once<'a>(
  flags: &mut BTreeMap<&'static str, &'a OsStr>,
  flag: &'static str,
  value: Option<&'a OsString>,
) -> Result<(), UsageError> {
  let value = value.ok_or(UsageError::NoValue { flag })?;
  if flags.insert(flag, value.as_os_str()).is_some() {
    return Err(UsageError::Twice { flag });
  }
  Ok(())
}

/// The arguments of one verb: its words in order, and the value of each
/// flag that it takes.
pub(crate) struct Words<'a> {
  /// The verb.
  verb: &'static str,
  /// The words that are not flags, in order.
  words: Vec<&'a str>,
  /// The value of each flag that came.
  flags: BTreeMap<&'static str, &'a OsStr>,
}

impl<'a> Words<'a> {
  /// Reads the arguments of the verb of `method`: see [`Words::of`].
  fn read(
    method: Method,
    args: &'a [OsString],
    takes: &[&'static str],
  ) -> Result<Words<'a>, UsageError> {
    Words::of(method.as_str(), args, takes)
  }

  /// Reads the arguments of the verb `verb`, which takes the flags in
  /// `takes`. Each flag takes one value, and comes at most once. `cybri mcp`
  /// reads its flags here too, and refuses each word with [`Words::none`].
  pub(crate) fn of(
    verb: &'static str,
    args: &'a [OsString],
    takes: &[&'static str],
  ) -> Result<Words<'a>, UsageError> {
    let mut words = Vec::new();
    let mut flags = BTreeMap::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
      match arg.to_str() {
        Some(flag) if flag.starts_with("--") => {
          let known = takes.iter().copied().find(|known| *known == flag);
          let Some(known) = known else {
            return Err(UsageError::Unknown {
              verb,
              argument: flag.to_owned(),
            });
          };
          set_once(&mut flags, known, args.next())?;
        }
        _ => words.push(text(arg)?),
      }
    }
    Ok(Words { verb, words, flags })
  }

  /// Refuses any word.
  pub(crate) fn none(&self) -> Result<(), UsageError> {
    match self.words.first() {
      None => Ok(()),
      Some(word) => Err(self.unknown(word)),
    }
  }

  /// The one word, which is `what`.
  fn one(&self, what: &'static str) -> Result<&'a str, UsageError> {
    match self.words.as_slice() {
      [word] => Ok(word),
      [] => Err(self.missing(what)),
      [_, extra, ..] => Err(self.unknown(extra)),
    }
  }

  /// The two words, which are `first` and `second`.
  fn two(
    &self,
    first: &'static str,
    second: &'static str,
  ) -> Result<(&'a str, &'a str), UsageError> {
    match self.words.as_slice() {
      [one, two] => Ok((*one, *two)),
      [] => Err(self.missing(first)),
      [_] => Err(self.missing(second)),
      [_, _, extra, ..] => Err(self.unknown(extra)),
    }
  }

  /// The words, at least one, each of them `what`.
  fn some(&self, what: &'static str) -> Result<&[&'a str], UsageError> {
    if self.words.is_empty() {
      Err(self.missing(what))
    } else {
      Ok(&self.words)
    }
  }

  /// The value of a flag, as a path, if it came.
  pub(crate) fn path(&self, flag: &'static str) -> Option<PathBuf> {
    self.flags.get(flag).copied().map(PathBuf::from)
  }

  /// The value of a flag, as text, if it came.
  fn text(&self, flag: &'static str) -> Result<Option<&'a str>, UsageError> {
    self.flags.get(flag).copied().map(text).transpose()
  }

  /// The value of a flag that the verb needs, as text.
  fn needed(&self, flag: &'static str) -> Result<&'a str, UsageError> {
    self.text(flag)?.ok_or_else(|| self.missing(flag))
  }

  /// The value of a flag, as a whole number, if it came.
  fn number(&self, flag: &'static str) -> Result<Option<u64>, UsageError> {
    self
      .text(flag)?
      .map(|value| {
        value.parse::<u64>().map_err(|_| UsageError::NotANumber {
          flag,
          value: value.to_owned(),
        })
      })
      .transpose()
  }

  /// The error for an argument that the verb does not take.
  fn unknown(&self, argument: &str) -> UsageError {
    UsageError::Unknown {
      verb: self.verb,
      argument: argument.to_owned(),
    }
  }

  /// The error for an argument that the verb needs.
  fn missing(&self, what: &'static str) -> UsageError {
    UsageError::Missing {
      verb: self.verb,
      what,
    }
  }
}

/// A value of the shape `T`, read from JSON as the wire reads it.
fn wire<T: DeserializeOwned>(verb: &'static str, value: Value) -> Result<T, UsageError> {
  serde_json::from_value(value).map_err(|error| UsageError::Params {
    verb,
    why: error.to_string(),
  })
}

/// `submit --request <id> --work <file, or ->`.
fn submit(args: &[OsString]) -> Result<Verb, UsageError> {
  let words = Words::read(Method::Submit, args, &["--request", "--work"])?;
  words.none()?;
  let request = wire(words.verb, Value::from(words.needed("--request")?))?;
  let work = match words.flags.get("--work") {
    Some(value) if *value == "-" => Source::Stdin,
    Some(value) => Source::File(PathBuf::from(value)),
    None => return Err(words.missing("--work")),
  };
  Ok(Verb::Submit { request, work })
}

/// `wait <job>... --bound <seconds> [--until <until>] [--budget <bytes>]`,
/// with a name of [`Until`] as `<until>`. The budget is that of the end,
/// which the client makes, so it is not a param of the method. With no
/// `--until`, the wait ends when each job has ended.
fn wait(args: &[OsString]) -> Result<Verb, UsageError> {
  let words = Words::read(Method::Wait, args, &["--bound", "--until", "--budget"])?;
  let jobs = words
    .some("a job")?
    .iter()
    .map(|job| wire(words.verb, Value::from(*job)))
    .collect::<Result<Vec<JobId>, UsageError>>()?;
  let bound = number_of(&words, "--bound")?.ok_or_else(|| words.missing("--bound"))?;
  let until = text_of(&words, "--until")?.unwrap_or(Until::All);
  let wait = checked(words.verb, &Wait { jobs, until, bound })?;
  let budget = number_of(&words, "--budget")?;
  Ok(Verb::Wait { wait, budget })
}

/// `status <job> [--budget <bytes>]`, and the same for `result`.
fn job_view(method: Method, args: &[OsString]) -> Result<JobView, UsageError> {
  let words = Words::read(method, args, &["--budget"])?;
  let job = wire(words.verb, Value::from(words.one("a job")?))?;
  let budget = number_of(&words, "--budget")?.unwrap_or_default();
  checked(words.verb, &JobView { job, budget })
}

/// `logs <job> --task <path> [--stream <stream>] [--lens <name>]
/// [--from <side>] [--lines <count>] [--budget <bytes>]`, with a name of
/// [`Stream`] as `<stream>` and of [`Side`] as `<side>`. The side, the
/// count of lines, and the budget are the client's words, which fatline's
/// window puts in the call, so the params here hold the wire's defaults for
/// them.
fn logs(args: &[OsString]) -> Result<Verb, UsageError> {
  let takes = [
    "--task", "--stream", "--lens", "--from", "--lines", "--budget",
  ];
  let words = Words::read(Method::Logs, args, &takes)?;
  let logs = LogsOf {
    job: wire(words.verb, Value::from(words.one("a job")?))?,
    task: wire(words.verb, Value::from(words.needed("--task")?))?,
    stream: text_of(&words, "--stream")?.unwrap_or_default(),
    lens: text_of(&words, "--lens")?,
    from: Side::default(),
    lines: None,
    budget: Budget::default(),
  };
  let window = Asked {
    from: text_of(&words, "--from")?.unwrap_or_default(),
    lines: number_of(&words, "--lines")?,
  };
  Ok(Verb::Logs {
    logs: checked(words.verb, &logs)?,
    window,
    budget: number_of(&words, "--budget")?,
  })
}

/// `approvals.grant <job> --digest <sha256> --host <name>`: the parked job,
/// its work's digest, and the host's name in its policy, which the signature
/// covers. The client signs this name, and never one that a host gives.
fn grant(args: &[OsString]) -> Result<Verb, UsageError> {
  let words = Words::read(
    Method::ApprovalsGrant,
    args,
    &["--digest", APPROVER_HOST_FLAG],
  )?;
  Ok(Verb::ApprovalsGrant {
    job: wire(words.verb, Value::from(words.one("a job")?))?,
    digest: wire(words.verb, Value::from(words.needed("--digest")?))?,
    host: wire(words.verb, Value::from(words.needed(APPROVER_HOST_FLAG)?))?,
  })
}

/// `cancel <job>`.
fn cancel(args: &[OsString]) -> Result<JobRef, UsageError> {
  let words = Words::read(Method::Cancel, args, &[])?;
  let job = wire(words.verb, Value::from(words.one("a job")?))?;
  checked(words.verb, &JobRef { job })
}

/// `jobs [--ended <count>] [--cpu true|false] [--budget <bytes>]`. The
/// value of `--cpu` is read as JSON, so the wire's own read of a boolean
/// refuses any other word.
fn jobs(args: &[OsString]) -> Result<JobsOf, UsageError> {
  let words = Words::read(Method::Jobs, args, &["--ended", "--cpu", "--budget"])?;
  words.none()?;
  let cpu = match words.text("--cpu")? {
    Some(text) => {
      let value = serde_json::from_str(text).unwrap_or_else(|_| Value::from(text));
      wire(words.verb, value)?
    }
    None => false,
  };
  let asked = JobsOf {
    ended: number_of(&words, "--ended")?.unwrap_or_default(),
    cpu,
    budget: number_of(&words, "--budget")?.unwrap_or_default(),
  };
  checked(words.verb, &asked)
}

/// `send <repo> <rev> --clone <dir>`.
fn send_verb(args: &[OsString]) -> Result<Verb, UsageError> {
  let words = Words::of(SEND, args, &["--clone"])?;
  let (repo, rev) = words.two("a repo", "a revision")?;
  let clone = words
    .flags
    .get("--clone")
    .copied()
    .map(PathBuf::from)
    .ok_or_else(|| words.missing("--clone"))?;
  Ok(Verb::Send {
    repo: wire(words.verb, Value::from(repo))?,
    rev: wire(words.verb, Value::from(rev))?,
    clone,
  })
}

/// The value of the flag `flag`, read from its text as the wire reads a
/// value of its type, if it came.
fn text_of<T: DeserializeOwned>(
  words: &Words<'_>,
  flag: &'static str,
) -> Result<Option<T>, UsageError> {
  words
    .text(flag)?
    .map(|text| wire(words.verb, Value::from(text)))
    .transpose()
}

/// The value of the flag `flag`, read from its whole number as the wire
/// reads a value of its type, if it came.
fn number_of<T: DeserializeOwned>(
  words: &Words<'_>,
  flag: &'static str,
) -> Result<Option<T>, UsageError> {
  words
    .number(flag)?
    .map(|number| wire(words.verb, Value::from(number)))
    .transpose()
}

/// `params`, which the command line built in their own type, checked as the
/// wire reads them: written, and read again, so each rule of the type's own
/// read holds, eg a wait that names at least one job.
fn checked<T: Serialize + DeserializeOwned>(
  verb: &'static str,
  params: &T,
) -> Result<T, UsageError> {
  let value = serde_json::to_value(params).map_err(|error| UsageError::Params {
    verb,
    why: error.to_string(),
  })?;
  wire(verb, value)
}

#[cfg(test)]
mod tests;
