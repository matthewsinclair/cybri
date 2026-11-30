//! cybrid: the daemon, one for each host. A mode of it runs each job.
//!
//! The binary is thin. It gives its arguments to [`main`], which reads them
//! with [`parse`] and runs the mode with [`run`]. Each mode calls cybrisvcs.
//!
//! - `cybrid serve <policy file>` is the daemon. It runs in the foreground,
//!   and launchd or systemd puts it in the background. It reads the host's
//!   policy from the file, holds the state directory, listens on the socket
//!   that `wire::socket::socket_path` names, opens the host, and serves the
//!   facade on the socket. At SIGTERM or SIGINT it stops in order, as
//!   `cybrisvcs::fatline::serve::Stop` says: it takes no new connection,
//!   each call in progress gets its answer, each wait in progress ends with
//!   `host_stopping`, and then it exits with 0. A second signal while it
//!   stops ends it at once, with exit 1. A job goes on when its cybrid
//!   stops, and the next cybrid on the same state directory finds it.
//! - `cybrid job <dir>` runs the job in `dir`. cybrid starts this mode for
//!   each job, by its own path, so cymgr is the name of the process for
//!   each job: by `argv[0]` `cymgr` with the session launcher, and by the
//!   unit `cymgr-<job id>` when the policy's `jobs_run_in` is systemd_user.
//! - `cybrid bridge --identity <name>` is the forced command of an agent's
//!   ssh key. It relays protocol lines between its stdio and the local
//!   cybrid's socket, and each call through it carries that identity: see
//!   `cybrisvcs::fatline::bridge`, which reads and refuses its arguments.
//! - `cybrid cases [--os linux|macos] <policy file> <cases file>` answers a
//!   file of expected decisions of the policy, as
//!   `cybrisvcs::host::cases` says, and serves nothing. It reads the policy
//!   with serve's own read, so it refuses each policy that serve refuses.
//!   `--os` changes one input of that read alone: the system of the host,
//!   because only a Linux host takes `jobs_run_in` systemd_user. With no
//!   `--os`, it reads for this host. It prints one line for each case, then
//!   the count of the cases that hold and the system that it read for. It
//!   exits with 0 when each case holds, with [`CASES_MISS`] when a case
//!   does not, and with [`CASES_UNREAD`], and one line on stderr, when it
//!   cannot read the policy file or the cases file, or the cases file has
//!   no case.
//! - `cybrid running <policy file>` prints the jobs of the policy's state
//!   directory that a cymgr runs now, by their locks, one line each: the
//!   job's id, and a tab and the job's unit when the policy's
//!   `jobs_run_in` is systemd_user. It serves nothing.
//! - `cybrid places <policy file>` prints the places of an install, one
//!   line each: its name, a tab, and its path, for the state directory, its
//!   jobs, its secrets, and the socket. It serves nothing.
//! - `cybrid names <name>...` checks each name as the name of an identity
//!   of the policy: the form of an identity's name ([`IdentityName`]), and
//!   not [`LOCAL`], which stands for the host's own user. It serves nothing
//!   and reads no policy. It exits with 0 and no output when each name
//!   holds, and with [`FAILED`] and one line on stderr for each name that it
//!   refuses, in their order.
//!
//! The scripts that install, probe, and remove a host read running and
//! places, so that they take each place and each running job from Rust's
//! own rules. Each of the two exits with 0 and its lines, and with
//! [`FAILED`], and one line on stderr, when it cannot give each line, so
//! that a list with no line always means that there is none. The scripts
//! check each name with names before a name goes into a policy or a key
//! line, so that the rule of a name is Rust's alone.
//!
//! cybrid owns its socket: its path, its modes, and its listener.

use std::env;
use std::ffi::{OsString, c_int};
use std::fs::{self, File, Permissions};
use std::io::{self, Write};
use std::iter;
use std::mem;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{self, ExitCode};
use std::thread;
use std::time::Duration;

use cybrisvcs::facade::Facade;
use cybrisvcs::fatline::bridge::{self, BridgeError};
use cybrisvcs::fatline::serve::{self, ServeError, Stop};
use cybrisvcs::host::cases::{Cases, CasesError, Checked, LineError, report};
use cybrisvcs::host::launch::{self, JobsRunIn, Launcher, RunningError, Session, UserUnit};
use cybrisvcs::host::mirror::HostMirror;
use cybrisvcs::host::policy::{self, FileError, HostOs};
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::host::{Config, Host, HostError, VERSION};
use cybrisvcs::job::files::JobDir;
use cybrisvcs::job::run::{LockError, own_session, run_dir, take_lock};
use cybrisvcs::model::calls::LOCAL;
use cybrisvcs::model::ids::IdentityName;
use cybrisvcs::wire::hello::Peer;
use cybrisvcs::wire::socket::{SOCKET_DIR_MODE, SOCKET_MODE, SocketPathError, socket_path};
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

/// How cybrid is used. The names of the options, of the systems, and of the
/// way that needs Linux come from their one homes.
pub fn usage() -> String {
  let identity = bridge::IDENTITY;
  let systems = systems("|");
  let units = JobsRunIn::SystemdUser.as_str();
  let linux = HostOs::Linux.as_str();
  format!(
    "usage: cybrid serve <policy-file> | cybrid job <job-dir> | cybrid bridge {identity} <name> | cybrid cases [{OS_OPTION} {systems}] <policy-file> <cases-file> | cybrid running <policy-file> | cybrid places <policy-file> | cybrid names <name>...
  cases, running, places, and names serve nothing. {OS_OPTION} changes only the read's check of the host's system: {units} needs {linux}."
  )
}

/// The names of the systems that `--os` takes, with `between` between two.
fn systems(between: &str) -> String {
  HostOs::ALL.map(HostOs::as_str).join(between)
}

/// The exit code when cybrid's arguments ask for no mode that it has.
pub const USAGE_CODE: u8 = 2;

/// The exit code when the mode could not run to its end.
pub const FAILED: u8 = 1;

/// The exit code of cybrid cases when a case does not hold.
pub const CASES_MISS: u8 = 1;

/// The exit code of cybrid cases when it cannot read the policy file or
/// the cases file, or the cases file has no case.
pub const CASES_UNREAD: u8 = 2;

/// The option of cybrid cases that names the system of the host that the
/// policy is read for.
pub const OS_OPTION: &str = "--os";

/// The name that cybrid gives itself at `hello`.
pub const NAME: &str = "cybrid";

/// What cybrid's arguments ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
  /// Serve the host, as its policy file says.
  Serve {
    /// The policy file.
    policy: PathBuf,
  },
  /// Run the job in this directory.
  Job {
    /// The job's directory.
    dir: PathBuf,
  },
  /// Relay an agent's session, as the forced command of its ssh key.
  Bridge {
    /// The bridge's own arguments, which the bridge reads and refuses
    /// itself, with its error line on stdout.
    args: Vec<OsString>,
  },
  /// Answer a file of expected decisions of the policy, with no serve.
  Cases {
    /// The system of the host that the policy is read for, or `None` for
    /// this host's.
    os: Option<HostOs>,
    /// The policy file.
    policy: PathBuf,
    /// The cases file.
    cases: PathBuf,
  },
  /// Print the jobs that a cymgr runs now, with no serve.
  Running {
    /// The policy file.
    policy: PathBuf,
  },
  /// Print the places of an install, with no serve.
  Places {
    /// The policy file.
    policy: PathBuf,
  },
  /// Check each name as the name of an identity of the policy, with no
  /// serve and no policy.
  Names {
    /// The names, at least one.
    names: Vec<OsString>,
  },
}

/// Why cybrid's arguments ask for no mode that it has.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UsageError {
  /// No mode is named.
  #[error("no mode is named")]
  NoMode,
  /// cybrid has no mode of this name.
  #[error("cybrid has no mode {0:?}")]
  UnknownMode(OsString),
  /// The serve mode takes one argument, the policy file, and this many
  /// came.
  #[error("the serve mode takes one policy file, and {0} arguments came")]
  ServeArgs(usize),
  /// The job mode takes one argument, the job's directory, and this many
  /// came.
  #[error("the job mode takes one job directory, and {0} arguments came")]
  JobArgs(usize),
  /// The cases mode takes a policy file and a cases file, after its
  /// option, and this many came.
  #[error("the cases mode takes a policy file and a cases file, and {0} arguments came")]
  CasesArgs(usize),
  /// The running mode takes one argument, the policy file, and this many
  /// came.
  #[error("the running mode takes one policy file, and {0} arguments came")]
  RunningArgs(usize),
  /// The places mode takes one argument, the policy file, and this many
  /// came.
  #[error("the places mode takes one policy file, and {0} arguments came")]
  PlacesArgs(usize),
  /// The names mode takes at least one name, and none came.
  #[error("the names mode takes one name or more, and none came")]
  NoNames,
  /// `--os` came with no system after it.
  #[error("{} takes {}, and no system came", OS_OPTION, systems(" or "))]
  OsMissing,
  /// `--os` names a system that cybrid does not know.
  #[error("{OS_OPTION} takes {systems}, and {0:?} came", systems = systems(" or "))]
  OsUnknown(OsString),
  /// `--os` came twice.
  #[error("{} comes at most once", OS_OPTION)]
  OsTwice,
}

/// Why cybrid cases could not answer its cases.
#[derive(Debug, thiserror::Error)]
pub enum CasesRunError {
  /// The policy file cannot be read, or it is not a policy.
  #[error(transparent)]
  Policy(#[from] FileError),
  /// The cases file cannot be read.
  #[error("cannot read the cases file {}: {source}", .path.display())]
  Read {
    /// The cases file.
    path: PathBuf,
    /// Why the read failed.
    #[source]
    source: io::Error,
  },
  /// The cases file is not a file of cases, or it has no case.
  #[error("the cases file {}: {source}", .path.display())]
  Cases {
    /// The cases file.
    path: PathBuf,
    /// Why it is not a file of cases.
    #[source]
    source: CasesError,
  },
  /// A case's line could not be made.
  #[error(transparent)]
  Line(#[from] LineError),
  /// The lines could not be written.
  #[error("cannot write the lines of the cases: {0}")]
  Write(#[source] io::Error),
}

/// Why cybrid running or cybrid places printed no list.
#[derive(Debug, thiserror::Error)]
pub enum ListError {
  /// The policy file cannot be read, or it is not a policy.
  #[error(transparent)]
  Policy(#[from] FileError),
  /// The jobs that run cannot be found.
  #[error(transparent)]
  Running(#[from] RunningError),
  /// The environment gives no path for the socket.
  #[error(transparent)]
  Socket(#[from] SocketPathError),
  /// A place's path cannot go on one line of text: it is not UTF-8, or it
  /// holds a tab or a newline.
  #[error("the path of the place {name} cannot go on one line: {}", .path.display())]
  Path {
    /// The place.
    name: &'static str,
    /// Its path.
    path: PathBuf,
  },
  /// The lines could not be written.
  #[error("cannot write the lines: {0}")]
  Write(#[source] io::Error),
}

/// Why the daemon stopped, or could not start.
#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
  /// The policy file cannot be read, or it is not a policy.
  #[error(transparent)]
  Policy(#[from] FileError),
  /// The environment gives no path for the socket.
  #[error(transparent)]
  Socket(#[from] SocketPathError),
  /// Another cybrid holds the state directory.
  #[error("another cybrid holds the state directory {}", .path.display())]
  StateHeld {
    /// The state directory.
    path: PathBuf,
  },
  /// Another cybrid listens on the socket.
  #[error("another cybrid listens on {}", .path.display())]
  Listening {
    /// The socket.
    path: PathBuf,
  },
  /// A file of the daemon cannot be made or read.
  #[error("cannot {what} {}: {source}", .path.display())]
  Io {
    /// What the daemon was to do.
    what: &'static str,
    /// The path.
    path: PathBuf,
    /// Why it failed.
    #[source]
    source: io::Error,
  },
  /// The host cannot open on its state directory.
  #[error(transparent)]
  Host(#[from] HostError),
  /// The listener failed, so serve stopped.
  #[error("the socket's listener failed: {0}")]
  Listener(#[source] io::Error),
  /// cybrid cannot catch SIGTERM and SIGINT, so it could not stop in order.
  #[error("cannot catch SIGTERM and SIGINT: {0}")]
  Signals(#[source] io::Error),
}

/// Reads cybrid's arguments, without `argv[0]`.
pub fn parse(args: &[OsString]) -> Result<Mode, UsageError> {
  let Some((mode, rest)) = args.split_first() else {
    return Err(UsageError::NoMode);
  };
  if mode == "serve" {
    return match rest {
      [policy] => Ok(Mode::Serve {
        policy: PathBuf::from(policy),
      }),
      _ => Err(UsageError::ServeArgs(rest.len())),
    };
  }
  if mode == "bridge" {
    return Ok(Mode::Bridge {
      args: rest.to_vec(),
    });
  }
  if mode == "cases" {
    return cases_mode(rest);
  }
  if mode == "running" {
    return match rest {
      [policy] => Ok(Mode::Running {
        policy: PathBuf::from(policy),
      }),
      _ => Err(UsageError::RunningArgs(rest.len())),
    };
  }
  if mode == "places" {
    return match rest {
      [policy] => Ok(Mode::Places {
        policy: PathBuf::from(policy),
      }),
      _ => Err(UsageError::PlacesArgs(rest.len())),
    };
  }
  if mode == "names" {
    return if rest.is_empty() {
      Err(UsageError::NoNames)
    } else {
      Ok(Mode::Names {
        names: rest.to_vec(),
      })
    };
  }
  if mode != launch::JOB_MODE {
    return Err(UsageError::UnknownMode(mode.clone()));
  }
  match rest {
    [dir] => Ok(Mode::Job {
      dir: PathBuf::from(dir),
    }),
    _ => Err(UsageError::JobArgs(rest.len())),
  }
}

/// Reads the arguments of the cases mode: `--os <system>` first, if it
/// comes, and then the policy file and the cases file.
fn cases_mode(args: &[OsString]) -> Result<Mode, UsageError> {
  let (os, files) = match args {
    [flag, rest @ ..] if flag == OS_OPTION => {
      let Some((name, files)) = rest.split_first() else {
        return Err(UsageError::OsMissing);
      };
      let os = name
        .to_str()
        .and_then(HostOs::parse)
        .ok_or_else(|| UsageError::OsUnknown(name.clone()))?;
      (Some(os), files)
    }
    files => (None, files),
  };
  match files {
    [flag, ..] if flag == OS_OPTION => Err(UsageError::OsTwice),
    [policy, cases] => Ok(Mode::Cases {
      os,
      policy: PathBuf::from(policy),
      cases: PathBuf::from(cases),
    }),
    _ => Err(UsageError::CasesArgs(files.len())),
  }
}

/// Runs cybrid on its arguments, without `argv[0]`, and gives its exit code.
pub fn main(args: &[OsString]) -> ExitCode {
  match parse(args) {
    Ok(mode) => run(&mode),
    Err(error) => {
      eprintln!("cybrid: {error}\n{}", usage());
      ExitCode::from(USAGE_CODE)
    }
  }
}

/// Runs a mode, and gives its exit code.
///
/// The job mode exits with 0 when the job ran to its end, whatever the
/// verdict: the verdict is in the job's comlog. The serve mode runs until
/// SIGTERM or SIGINT, stops in order, and exits with 0. It exits with
/// [`FAILED`] when it cannot start, when its listener fails, or at a second
/// signal while it stops.
pub fn run(mode: &Mode) -> ExitCode {
  match mode {
    Mode::Serve { policy } => match daemon(policy) {
      Ok(()) => ExitCode::SUCCESS,
      Err(error) => {
        eprintln!("cybrid: {error}");
        ExitCode::from(FAILED)
      }
    },
    Mode::Job { dir } => {
      if let Err(errno) = own_session() {
        eprintln!("cymgr: cannot start a session of its own: {errno}");
        return ExitCode::from(FAILED);
      }
      match run_dir(&JobDir::new(dir)) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
          eprintln!("cymgr: {error}");
          ExitCode::from(FAILED)
        }
      }
    }
    Mode::Bridge { args } => {
      match bridge::run(args, &bridge::Env::read(), io::stdin(), io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        // The bridge wrote its error object on stdout, for the client.
        Err(BridgeError::Refused(_)) => ExitCode::from(FAILED),
        Err(error) => {
          eprintln!("cybrid bridge: {error}");
          ExitCode::from(FAILED)
        }
      }
    }
    Mode::Cases { os, policy, cases } => {
      let os = os.unwrap_or_else(HostOs::this);
      match answer_cases(os, policy, cases, &mut io::stdout().lock()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(CASES_MISS),
        Err(error) => {
          eprintln!("cybrid cases: {}", one_line(&error.to_string()));
          ExitCode::from(CASES_UNREAD)
        }
      }
    }
    Mode::Running { policy } => listed(
      "cybrid running",
      print_running(policy, &mut io::stdout().lock()),
    ),
    Mode::Places { policy } => listed(
      "cybrid places",
      print_places(policy, &mut io::stdout().lock()),
    ),
    Mode::Names { names } => {
      let refused = refused_names(names);
      for line in &refused {
        eprintln!("cybrid names: {line}");
      }
      if refused.is_empty() {
        ExitCode::SUCCESS
      } else {
        ExitCode::from(FAILED)
      }
    }
  }
}

/// cybrid names: the line of each name of `names` that cannot be the name of
/// an identity of the policy, in their order, with why. It breaks the form
/// of an identity's name, or it is [`LOCAL`], which stands for the host's
/// own user. The line holds the name in Rust's quotes, so no control
/// character of a name reaches a terminal.
fn refused_names(names: &[OsString]) -> Vec<String> {
  names
    .iter()
    .filter_map(|name| {
      let why = match name.to_str().map(IdentityName::parse) {
        None => "it is not UTF-8".to_owned(),
        Some(Err(error)) => error.to_string(),
        Some(Ok(identity)) if identity.is_local() => {
          format!("{LOCAL} stands for the host's own user")
        }
        Some(Ok(_)) => return None,
      };
      Some(format!("{name:?}: {why}"))
    })
    .collect()
}

/// The exit code of a mode that prints a list: 0 when it printed each line,
/// and [`FAILED`], with one line on stderr, when it could not.
fn listed(mode: &str, printed: Result<(), ListError>) -> ExitCode {
  match printed {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => {
      eprintln!("{mode}: {}", one_line(&error.to_string()));
      ExitCode::from(FAILED)
    }
  }
}

/// cybrid running: reads the policy file as serve reads it, and writes to
/// `out` one line for each job of its state directory that a cymgr runs
/// now: the job's id, and a tab and the job's unit when the jobs run in
/// units of the user's systemd.
fn print_running(policy_file: &Path, out: &mut impl Write) -> Result<(), ListError> {
  let file = policy::read(policy_file)?;
  for each in launch::running(&StateDir::new(&file.state_dir), file.jobs_run_in)? {
    match each.unit {
      Some(unit) => writeln!(out, "{}\t{unit}", each.job),
      None => writeln!(out, "{}", each.job),
    }
    .map_err(ListError::Write)?;
  }
  out.flush().map_err(ListError::Write)
}

/// cybrid places: reads the policy file as serve reads it, and writes to
/// `out` one line for each place of the install: its name, a tab, and its
/// path. The places come in this order: the state directory, its jobs, its
/// secrets, and the socket that serve listens on, from this environment.
fn print_places(policy_file: &Path, out: &mut impl Write) -> Result<(), ListError> {
  let file = policy::read(policy_file)?;
  let state = StateDir::new(&file.state_dir);
  let places = [
    ("state", state.root().to_owned()),
    ("jobs", state.jobs()),
    ("secrets", state.secrets()),
    ("socket", socket_from_env()?),
  ];
  for (name, path) in places {
    let text = path
      .to_str()
      .filter(|text| !text.contains(['\t', '\n']))
      .ok_or_else(|| ListError::Path {
        name,
        path: path.clone(),
      })?;
    writeln!(out, "{name}\t{text}").map_err(ListError::Write)?;
  }
  out.flush().map_err(ListError::Write)
}

/// The path of cybrid's socket, from the environment, as serve listens on
/// it and as cybrid places prints it.
fn socket_from_env() -> Result<PathBuf, SocketPathError> {
  socket_path(
    env::var_os("XDG_STATE_HOME").as_deref(),
    env::var_os("HOME").as_deref(),
  )
}

/// cybrid cases: reads the policy file as serve reads it on a host of `os`,
/// reads the cases file, and writes the line of each case and the count of
/// the cases that hold to `out`. It gives true when each case holds.
fn answer_cases(
  os: HostOs,
  policy_file: &Path,
  cases_file: &Path,
  out: &mut impl Write,
) -> Result<bool, CasesRunError> {
  let file = policy::read_for(policy_file, os)?;
  let text = fs::read_to_string(cases_file).map_err(|source| CasesRunError::Read {
    path: cases_file.to_owned(),
    source,
  })?;
  let cases = Cases::parse(&text).map_err(|source| CasesRunError::Cases {
    path: cases_file.to_owned(),
    source,
  })?;
  let checked = cases.check(&file.policy);
  for line in report(&checked, os)? {
    writeln!(out, "{line}").map_err(CasesRunError::Write)?;
  }
  out.flush().map_err(CasesRunError::Write)?;
  Ok(checked.iter().all(Checked::holds))
}

/// `text` on one line: each control character in it becomes its escape, eg
/// `\n`.
fn one_line(text: &str) -> String {
  text
    .chars()
    .map(|c| {
      if c.is_control() {
        c.escape_default().to_string()
      } else {
        c.to_string()
      }
    })
    .collect()
}

/// The daemon: it reads the policy, holds the state directory, listens on
/// the socket, opens the host, and serves the facade until SIGTERM or
/// SIGINT. Each job's cymgr is this program, started by its own path.
fn daemon(policy_file: &Path) -> Result<(), DaemonError> {
  let file = policy::read(policy_file)?;
  let state = StateDir::new(&file.state_dir);
  let held = hold(&state)?;
  let socket = socket_from_env()?;
  // cybrid catches the signals before its socket takes a connection, so
  // each signal that comes once a client can connect stops it in order.
  let mut signals = Signals::new([SIGTERM, SIGINT]).map_err(DaemonError::Signals)?;
  let listener = listen(&socket)?;
  let cybrid = env::current_exe().map_err(|source| DaemonError::Io {
    what: "find the path of",
    path: PathBuf::from(NAME),
    source,
  })?;
  let transfers = state.transfers();
  let mirror =
    HostMirror::open(file.policy.clone(), file.repos.clone(), &transfers).map_err(|source| {
      DaemonError::Io {
        what: "make the directory of the transfers",
        path: transfers,
        source,
      }
    })?;
  let launcher: Box<dyn Launcher> = match file.jobs_run_in {
    JobsRunIn::Session => Box::new(Session::new(cybrid)),
    JobsRunIn::SystemdUser => Box::new(UserUnit::new(cybrid)),
  };
  let host = Host::open(Config {
    state,
    policy: file.policy,
    launcher,
    workspaces: Box::new(file.repos),
  })?;
  let facade = Facade::new(host, file.about).with_mirror(mirror);
  let config = serve::Config {
    host: Peer {
      name: NAME.to_owned(),
      version: VERSION.to_owned(),
    },
    max_connections: file.max_connections,
  };
  eprintln!("cybrid: serves on {}", socket.display());
  let served = serve_until_signal(&mut signals, listener, &socket, &facade, &config);
  // The lock goes when the process ends, and not before: until then, a
  // thread of the host can still act on a job, so no second cybrid may
  // take the state directory.
  mem::forget(held);
  served.map_err(DaemonError::Listener)
}

/// Serves the facade on the listener until the graceful stop. A thread of
/// its own reads the signals, as [`on_signals`] says. The accepts own the
/// listener, so it closes when serve drops them at the stop.
fn serve_until_signal(
  signals: &mut Signals,
  listener: UnixListener,
  socket: &Path,
  facade: &Facade,
  config: &serve::Config,
) -> io::Result<()> {
  let accepts = iter::repeat_with(move || listener.accept().map(|(stream, _)| stream));
  let incoming = accepts.filter(|accepted| match accepted {
    Err(error) if passing(error) => {
      eprintln!("cybrid: a connection failed at its accept: {error}");
      false
    }
    _ => true,
  });
  let report = |error: ServeError| eprintln!("cybrid: {error}");
  let stop = Stop::new();
  let signals_end = signals.handle();
  thread::scope(|scope| {
    scope.spawn(|| {
      on_signals(
        signals.forever(),
        |signal| stopping(signal, &stop, facade, socket, &report),
        ends_now,
      );
    });
    let served = serve::serve_until(incoming, facade, config, &report, &stop);
    // With no signal, the thread of the signals ends here.
    signals_end.close();
    served
  })
}

/// What cybrid does at each signal that it catches: the first begins the
/// graceful stop, and a second ends cybrid at once. So a stop that a client
/// holds open, eg a client that does not read its answers, ends at a second
/// ctrl-c, as cybrid ended at the first one before it stopped in order.
fn on_signals(
  signals: impl IntoIterator<Item = c_int>,
  stop: impl FnOnce(c_int),
  end: impl FnOnce(c_int),
) {
  let mut signals = signals.into_iter();
  if let Some(first) = signals.next() {
    stop(first);
    if let Some(second) = signals.next() {
      end(second);
    }
  }
}

/// Ends cybrid at once, at a second signal while it stops, with [`FAILED`].
/// Each job goes on, as at each end of cybrid, and the lock goes with the
/// process.
fn ends_now(signal: c_int) {
  eprintln!(
    "cybrid: {} came while cybrid stops, so cybrid ends now",
    signal_name(signal)
  );
  process::exit(i32::from(FAILED));
}

/// The graceful stop, at the first SIGTERM or SIGINT. serve takes no new
/// call, and each wait in progress ends. A connection of cybrid's own then
/// wakes serve's accept, so serve returns when each connection has closed.
fn stopping(
  signal: c_int,
  stop: &Stop,
  facade: &Facade,
  socket: &Path,
  report: &(dyn Fn(ServeError) + Sync),
) {
  eprintln!("cybrid: {} came, so cybrid stops", signal_name(signal));
  stop.begin(report);
  facade.stop();
  if let Err(error) = UnixStream::connect(socket) {
    eprintln!(
      "cybrid: cannot wake the listener on {} for the stop: {error}",
      socket.display()
    );
  }
}

/// The name of a signal that cybrid catches.
fn signal_name(signal: c_int) -> &'static str {
  match signal {
    SIGTERM => "SIGTERM",
    SIGINT => "SIGINT",
    _ => "a signal",
  }
}

/// True for an error of an accept that ends that connection only, so the
/// listener goes on.
fn passing(error: &io::Error) -> bool {
  matches!(
    error.kind(),
    io::ErrorKind::ConnectionAborted | io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
  )
}

/// Makes the state directory if it is not there, and holds its lock for as
/// long as the file stays open, so that no second cybrid takes its jobs. A
/// lock that another cybrid holds is refused at once.
fn hold(state: &StateDir) -> Result<File, DaemonError> {
  let root = state.root();
  fs::create_dir_all(root).map_err(|source| DaemonError::Io {
    what: "make the state directory",
    path: root.to_owned(),
    source,
  })?;
  let path = state.lock();
  take_lock(&path, Duration::ZERO).map_err(|error| match error {
    LockError::Held => DaemonError::StateHeld {
      path: root.to_owned(),
    },
    LockError::Io(source) => DaemonError::Io {
      what: "take the lock",
      path,
      source,
    },
  })
}

/// Listens on the socket. It makes the socket's directory with mode
/// `SOCKET_DIR_MODE`, removes a socket that no cybrid listens on, and makes
/// the socket with mode `SOCKET_MODE`. A socket that a cybrid listens on is
/// [`DaemonError::Listening`].
fn listen(socket: &Path) -> Result<UnixListener, DaemonError> {
  let io_error = |what: &'static str, path: &Path| {
    let path = path.to_owned();
    move |source| DaemonError::Io { what, path, source }
  };
  if let Some(dir) = socket.parent() {
    fs::create_dir_all(dir).map_err(io_error("make the socket's directory", dir))?;
    fs::set_permissions(dir, Permissions::from_mode(SOCKET_DIR_MODE))
      .map_err(io_error("set the mode of", dir))?;
  }
  match UnixStream::connect(socket) {
    Ok(_) => {
      return Err(DaemonError::Listening {
        path: socket.to_owned(),
      });
    }
    Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
      fs::remove_file(socket).map_err(io_error("remove the old socket", socket))?;
    }
    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
    Err(source) => return Err(io_error("look for a cybrid on", socket)(source)),
  }
  let listener = UnixListener::bind(socket).map_err(io_error("listen on", socket))?;
  fs::set_permissions(socket, Permissions::from_mode(SOCKET_MODE))
    .map_err(io_error("set the mode of", socket))?;
  Ok(listener)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn args(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
  }

  #[test]
  fn job_and_a_directory_ask_for_the_job_mode() {
    let dir = "/var/cybri/jobs/j1";
    assert_eq!(
      parse(&args(&[launch::JOB_MODE, dir])),
      Ok(Mode::Job {
        dir: PathBuf::from(dir)
      })
    );
  }

  #[test]
  fn serve_and_a_policy_file_ask_for_the_daemon() {
    let policy = "/etc/cybri/policy.json";
    assert_eq!(
      parse(&args(&["serve", policy])),
      Ok(Mode::Serve {
        policy: PathBuf::from(policy)
      })
    );
  }

  #[test]
  fn no_mode_or_another_mode_is_refused() {
    assert_eq!(parse(&args(&[])), Err(UsageError::NoMode));
    assert_eq!(
      parse(&args(&["shell"])),
      Err(UsageError::UnknownMode(OsString::from("shell")))
    );
  }

  #[test]
  fn the_bridge_mode_takes_its_own_arguments_as_they_came() {
    let words = ["--identity", "agent-1"];
    assert_eq!(
      parse(&args(&["bridge", words[0], words[1]])),
      Ok(Mode::Bridge { args: args(&words) })
    );
    assert_eq!(
      parse(&args(&["bridge"])),
      Ok(Mode::Bridge { args: Vec::new() })
    );
  }

  // AT-81f8306a.20: the cases mode takes `--os <system>` before its two
  // files, with the facts' names of the systems, and refuses another
  // system, a second `--os`, and each other count of files (C27).
  #[test]
  fn cases_takes_os_before_its_two_files_and_refuses_each_other_form() {
    let (policy, cases) = ("policy.json", "cases.json");
    assert_eq!(
      parse(&args(&["cases", policy, cases])),
      Ok(Mode::Cases {
        os: None,
        policy: PathBuf::from(policy),
        cases: PathBuf::from(cases),
      })
    );
    for os in HostOs::ALL {
      assert_eq!(
        parse(&args(&["cases", OS_OPTION, os.as_str(), policy, cases])),
        Ok(Mode::Cases {
          os: Some(os),
          policy: PathBuf::from(policy),
          cases: PathBuf::from(cases),
        })
      );
    }
    assert_eq!(
      parse(&args(&["cases", OS_OPTION])),
      Err(UsageError::OsMissing)
    );
    assert_eq!(
      parse(&args(&["cases", OS_OPTION, "windows", policy, cases])),
      Err(UsageError::OsUnknown(OsString::from("windows")))
    );
    assert_eq!(
      parse(&args(&[
        "cases", OS_OPTION, "linux", OS_OPTION, "linux", policy, cases
      ])),
      Err(UsageError::OsTwice)
    );
    for files in [&[][..], &[policy][..], &[policy, cases, cases][..]] {
      let mut words = vec!["cases"];
      words.extend_from_slice(files);
      assert_eq!(
        parse(&args(&words)),
        Err(UsageError::CasesArgs(files.len()))
      );
    }
    let after = [policy, cases, OS_OPTION, "linux"];
    let mut words = vec!["cases"];
    words.extend_from_slice(&after);
    assert_eq!(
      parse(&args(&words)),
      Err(UsageError::CasesArgs(after.len())),
      "--os comes before the files"
    );
  }

  // AT-81f8306a.20: the reason that cybrid cases prints is one line, so
  // each control character in it becomes its escape (C27).
  #[test]
  fn a_reason_with_a_control_character_is_one_line() {
    assert_eq!(
      one_line("two\nlines\tand\u{1b}[31m"),
      "two\\nlines\\tand\\u{1b}[31m"
    );
    assert_eq!(one_line("one line"), "one line");
  }

  #[test]
  fn the_first_signal_stops_cybrid_in_order_and_a_second_one_ends_it_at_once() {
    for (came, stopped, ended) in [
      (vec![], vec![], vec![]),
      (vec![SIGTERM], vec![SIGTERM], vec![]),
      (vec![SIGINT, SIGTERM], vec![SIGINT], vec![SIGTERM]),
    ] {
      let (mut stops, mut ends) = (Vec::new(), Vec::new());
      on_signals(
        came.clone(),
        |signal| stops.push(signal),
        |signal| ends.push(signal),
      );
      assert_eq!((stops, ends), (stopped, ended), "{came:?}");
    }
  }

  #[test]
  fn each_mode_takes_exactly_one_path() {
    for (mode, error) in [
      (
        launch::JOB_MODE,
        UsageError::JobArgs as fn(usize) -> UsageError,
      ),
      ("serve", UsageError::ServeArgs),
      ("running", UsageError::RunningArgs),
      ("places", UsageError::PlacesArgs),
    ] {
      let none = [mode];
      assert_eq!(parse(&args(&none)), Err(error(none.len() - 1)));
      let two = [mode, "a", "b"];
      assert_eq!(parse(&args(&two)), Err(error(two.len() - 1)));
    }
  }
}
