//! cybri-top: the view of the swarm (STaeb93a7, hv's decision 117). It
//! shows each host of a list, its cybrid, each live job, and each task of a
//! live job, with what each uses, as `top` does for one machine.
//!
//! It is a thin coordinator: it parses its flags ([`parse`]), reads the host
//! list, calls each host's cybrid on a connection of its own at the same
//! time ([`sample`]), and prints what fatline's swarm makes of the answers
//! (`cybrisvcs::fatline::swarm`). It writes nothing on any host: it calls
//! `hello`, `facts`, and `jobs`, which only read. With `--live`, it reads
//! and prints again each interval ([`live`]). With `--url`, it serves the
//! view to a browser on loopback alone ([`web`]).

use std::ffi::{OsStr, OsString};
use std::fmt::Display;
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, ScopedJoinHandle};
use std::time::Duration;

use cybrisvcs::fatline::client::{Client, ClientError, Endpoint, socket_path_from_env};
use cybrisvcs::fatline::hosts;
use cybrisvcs::fatline::swarm::{self, Fault, HostNode, Reached, SCHEMA, Shape, Swarm};
use cybrisvcs::job::run::wall_clock;
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::jobs::{Jobs, JobsOf};
use cybrisvcs::wire::hello::Peer;
use cybrisvcs::wire::{Budget, Method};

/// The program's name, which it gives in its hello.
pub const NAME: &str = "cybri-top";

/// The flag that names the host list.
pub const HOSTS: &str = "--hosts";
/// The flag that asks for at most this many ended jobs of each host.
pub const ENDED: &str = "--ended";
/// The flag that gives a row for each task and each job's own cymgr.
pub const WIDE: &str = "--wide";
/// The flag that names the budget of each host's answer.
pub const BUDGET: &str = "--budget";
/// The flag that asks for the CPU values.
pub const CPU: &str = "--cpu";
/// The flag that names the seconds between two samples.
pub const INTERVAL: &str = "--interval";
/// The flag that prints JSON in the place of the text view.
pub const JSON: &str = "--json";
/// The flag that reads and prints again each interval, until it is
/// stopped.
pub const LIVE: &str = "--live";
/// The flag that serves the view to a browser, on loopback alone, until it
/// is stopped.
pub const URL: &str = "--url";

/// The flags that take a value.
const VALUED: [&str; 4] = [HOSTS, ENDED, BUDGET, INTERVAL];

/// The flags that take none.
const SWITCHES: [&str; 5] = [WIDE, CPU, JSON, LIVE, URL];

/// The seconds between two samples when `--interval` names none.
pub const INTERVAL_DEFAULT_S: u64 = 2;

/// The fewest seconds that `--interval` takes.
pub const INTERVAL_MIN_S: u64 = 1;

/// The most seconds that `--interval` takes.
pub const INTERVAL_MAX_S: u64 = 60;

/// The name of the host when no list is named: the local cybrid.
pub const LOCAL: &str = "local";

/// The exit of a run whose arguments are refused.
const USAGE_EXIT: u8 = 2;

/// The exit of a run that could not read its host list.
const LIST_EXIT: u8 = 1;

/// A host's fault when the thread that read it stopped.
const STOPPED: &str = "read stopped";

/// What `--url` writes on stderr, under the URL that it prints on stdout.
const SERVING: &str = "open this URL in a local browser; Ctrl-C stops";

/// How cybri-top is used, with each flag from its one home.
pub fn usage() -> String {
  format!(
    "usage: {NAME} [{HOSTS} <file>] [{ENDED} <count>] [{WIDE}] [{BUDGET} <bytes>] [{CPU}] [{INTERVAL} <seconds>] [{JSON}] [{LIVE}] [{URL}]\n"
  )
}

/// What the arguments ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
  /// The host list, or none for the local cybrid.
  pub hosts: Option<PathBuf>,
  /// The params of each host's `jobs`.
  pub jobs: JobsOf,
  /// The shape of the text view.
  pub shape: Shape,
  /// The seconds between two samples, with `--cpu`, `--live`, or `--url`.
  pub interval_s: u64,
  /// JSON in the place of the text view.
  pub json: bool,
  /// A sample each interval, until it is stopped.
  pub live: bool,
  /// The view in a browser, with a sample each interval, until it is
  /// stopped.
  pub url: bool,
}

/// Why the arguments are refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UsageError {
  /// An argument that is no flag of cybri-top.
  #[error("{0} is not an argument of {NAME}")]
  Unknown(String),
  /// A flag that came twice.
  #[error("{0} comes twice")]
  Twice(&'static str),
  /// A flag with no value after it.
  #[error("{0} needs a value")]
  NoValue(&'static str),
  /// A value that the flag does not take.
  #[error("{flag} does not take {value}: {why}")]
  Value {
    /// The flag.
    flag: &'static str,
    /// The value.
    value: String,
    /// Why.
    why: String,
  },
  /// `--interval` with nothing that samples twice.
  #[error("{INTERVAL} needs {CPU}, {LIVE}, or {URL}")]
  IntervalUnused,
  /// `--url` with `--json` or `--live`, which are outputs of their own.
  #[error("{URL} takes neither {JSON} nor {LIVE}")]
  UrlAlone,
  /// `--live` with no `--json`, and no terminal on stdout.
  #[error("{LIVE} needs a terminal: add {JSON} for one JSON document a line, or drop {LIVE}")]
  NoTerminal,
}

/// Reads cybri-top's arguments, without `argv[0]`. Each flag comes at most
/// once, `--interval` comes only with `--cpu`, `--live`, or `--url`, and
/// `--url` comes with neither `--json` nor `--live`, so cybri-top takes no
/// flag that it does not use.
pub fn parse(args: &[OsString]) -> Result<Options, UsageError> {
  let mut valued: Vec<(&'static str, String)> = Vec::new();
  let mut switches: Vec<&'static str> = Vec::new();
  let mut args = args.iter();
  while let Some(arg) = args.next() {
    let arg = text(arg)?;
    if let Some(flag) = VALUED.into_iter().find(|flag| *flag == arg) {
      if valued.iter().any(|(given, _)| *given == flag) {
        return Err(UsageError::Twice(flag));
      }
      let value = args.next().ok_or(UsageError::NoValue(flag))?;
      valued.push((flag, text(value)?));
    } else if let Some(flag) = SWITCHES.into_iter().find(|flag| *flag == arg) {
      if switches.contains(&flag) {
        return Err(UsageError::Twice(flag));
      }
      switches.push(flag);
    } else {
      return Err(UsageError::Unknown(arg));
    }
  }
  let value = |flag: &str| value_of(&valued, flag);
  let cpu = switches.contains(&CPU);
  let json = switches.contains(&JSON);
  let live = switches.contains(&LIVE);
  let url = switches.contains(&URL);
  if value(INTERVAL).is_some() && !cpu && !live && !url {
    return Err(UsageError::IntervalUnused);
  }
  if url && (json || live) {
    return Err(UsageError::UrlAlone);
  }
  let interval_s = match value(INTERVAL) {
    Some(given) => interval(given)?,
    None => INTERVAL_DEFAULT_S,
  };
  Ok(Options {
    hosts: value(HOSTS).map(PathBuf::from),
    jobs: JobsOf {
      ended: number(ENDED, value(ENDED))?.unwrap_or_default(),
      cpu,
      budget: budget(value(BUDGET))?,
    },
    shape: Shape {
      wide: switches.contains(&WIDE),
      cpu,
    },
    interval_s,
    json,
    live,
    url,
  })
}

/// The value that came with `flag`, if it came.
fn value_of<'a>(valued: &'a [(&'static str, String)], flag: &str) -> Option<&'a str> {
  let found = valued.iter().find(|(given, _)| *given == flag);
  found.map(|(_, value)| value.as_str())
}

/// An argument as text.
fn text(arg: &OsStr) -> Result<String, UsageError> {
  arg
    .to_str()
    .map(str::to_owned)
    .ok_or_else(|| UsageError::Unknown(arg.to_string_lossy().into_owned()))
}

/// A whole number, as `flag` takes it.
fn number<T: FromStr>(flag: &'static str, given: Option<&str>) -> Result<Option<T>, UsageError>
where
  T::Err: Display,
{
  given
    .map(|given| {
      given.parse().map_err(|error: T::Err| UsageError::Value {
        flag,
        value: given.to_owned(),
        why: error.to_string(),
      })
    })
    .transpose()
}

/// The budget of `--budget`, which the wire's own rule checks, or the
/// default.
fn budget(given: Option<&str>) -> Result<Budget, UsageError> {
  let Some(bytes) = number::<u32>(BUDGET, given)? else {
    return Ok(Budget::default());
  };
  Budget::new(bytes).map_err(|error| UsageError::Value {
    flag: BUDGET,
    value: bytes.to_string(),
    why: error.to_string(),
  })
}

/// The seconds of `--interval`, from [`INTERVAL_MIN_S`] to
/// [`INTERVAL_MAX_S`].
fn interval(given: &str) -> Result<u64, UsageError> {
  let seconds = number::<u64>(INTERVAL, Some(given))?.unwrap_or(INTERVAL_DEFAULT_S);
  if (INTERVAL_MIN_S..=INTERVAL_MAX_S).contains(&seconds) {
    Ok(seconds)
  } else {
    Err(UsageError::Value {
      flag: INTERVAL,
      value: given.to_owned(),
      why: format!("it takes {INTERVAL_MIN_S} to {INTERVAL_MAX_S} seconds"),
    })
  }
}

/// cybri-top's peer in its hello.
pub fn peer() -> Peer {
  Peer {
    name: NAME.to_owned(),
    version: env!("CARGO_PKG_VERSION").to_owned(),
  }
}

/// Reads one sample of each host, each on a connection of its own, at the
/// same time, in the order of `hosts`. A host that cannot be reached, or
/// that refuses, is a node with its fault, and the other hosts' nodes are
/// whole.
pub fn sample(
  hosts: &[(String, Endpoint)],
  asked: &JobsOf,
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
) -> Vec<HostNode> {
  thread::scope(|scope| {
    let reads: Vec<_> = hosts
      .iter()
      .map(|(name, endpoint)| {
        scope.spawn(move || swarm::node(name, read(endpoint, asked, connect)))
      })
      .collect();
    reads
      .into_iter()
      .zip(hosts)
      .map(|(read, (name, _))| joined_node(read, name))
      .collect()
  })
}

/// The node of a host's read, or its fault when its thread stopped.
fn joined_node(read: ScopedJoinHandle<'_, HostNode>, name: &str) -> HostNode {
  match read.join() {
    Ok(node) => node,
    Err(_) => swarm::node(name, Err(Fault::Failed(STOPPED.to_owned()))),
  }
}

/// Reads one host: its hello, its facts, and its jobs when its hello names
/// them.
fn read(
  endpoint: &Endpoint,
  asked: &JobsOf,
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
) -> Result<Reached, Fault> {
  let mut client = connect(endpoint).map_err(|error| Fault::of(&error))?;
  let hello = client.host().clone();
  let facts: Result<Facts, Fault> = client
    .call_bare(Method::Facts)
    .map_err(|error| Fault::of(&error));
  let served = hello
    .methods
    .iter()
    .any(|name| name == Method::Jobs.as_str());
  let jobs = served.then(|| {
    let jobs: Result<Jobs, ClientError> = client.call(Method::Jobs, asked);
    jobs.map_err(|error| Fault::of(&error))
  });
  Ok(Reached { hello, facts, jobs })
}

/// One sample of the swarm, with its interval when it is one of two or
/// more.
pub fn take(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
) -> Swarm {
  let repeats = options.shape.cpu || options.live || options.url;
  Swarm {
    schema: SCHEMA,
    at: wall_clock(),
    interval_s: repeats.then_some(options.interval_s),
    hosts: sample(hosts, &options.jobs, connect),
  }
}

/// The swarm: one sample, or with `--cpu` two samples, the interval apart,
/// with the CPU percent of the second from both.
pub fn swarm(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
  wait: &dyn Fn(Duration),
) -> Swarm {
  let sampled = || take(options, hosts, connect);
  let first = sampled();
  if !options.shape.cpu {
    return first;
  }
  wait(Duration::from_secs(options.interval_s));
  let mut second = sampled();
  swarm::rates(&first, &mut second);
  second
}

/// The JSON document of a sample, on one line: the one form of the swarm
/// that `--json` and `--live --json` print, and that each frame of `--url`
/// holds.
pub fn document(swarm: &Swarm) -> serde_json::Result<String> {
  serde_json::to_string(swarm)
}

/// What cybri-top prints of a swarm: its JSON on one line, or the text
/// view.
pub fn printed(swarm: &Swarm, options: &Options) -> Result<String, serde_json::Error> {
  if options.json {
    Ok(document(swarm)? + "\n")
  } else {
    Ok(swarm::text(&swarm::table(swarm, options.shape)))
  }
}

/// Refuses `--live` with no `--json` when stdout is no terminal.
pub fn live_check(options: &Options, terminal: bool) -> Result<(), UsageError> {
  if options.live && !options.json && !terminal {
    return Err(UsageError::NoTerminal);
  }
  Ok(())
}

/// The hosts that the options name: each host of the list, or the local
/// cybrid.
fn hosts_of(options: &Options) -> Result<Vec<(String, Endpoint)>, String> {
  match &options.hosts {
    Some(path) => {
      let list = hosts::read(path)
        .map_err(|error| format!("cannot read host list {}: {error}", path.display()))?;
      Ok(list.hosts.into_iter().collect())
    }
    None => {
      let socket =
        socket_path_from_env().map_err(|error| format!("no local cybrid socket: {error}"))?;
      Ok(vec![(LOCAL.to_owned(), Endpoint::Socket(socket))])
    }
  }
}

/// Runs cybri-top: parses the arguments, reads the swarm, and prints it.
pub fn main(args: &[OsString]) -> ExitCode {
  let parsed = parse(args).and_then(|options| {
    live_check(&options, io::stdout().is_terminal())?;
    Ok(options)
  });
  let options = match parsed {
    Ok(options) => options,
    Err(error) => {
      eprint!("{NAME}: {error}\n{}", usage());
      return ExitCode::from(USAGE_EXIT);
    }
  };
  let hosts = match hosts_of(&options) {
    Ok(hosts) => hosts,
    Err(words) => {
      eprintln!("{NAME}: {words}");
      return ExitCode::from(LIST_EXIT);
    }
  };
  let connect = |endpoint: &Endpoint| Client::connect(endpoint, &peer());
  if options.live {
    return live_main(&options, &hosts, &connect);
  }
  if options.url {
    return url_main(&options, &hosts, &connect);
  }
  let swarm = swarm(&options, &hosts, &connect, &thread::sleep);
  match printed(&swarm, &options) {
    Ok(text) => {
      print!("{text}");
      ExitCode::SUCCESS
    }
    Err(error) => {
      eprintln!("{NAME}: cannot write JSON: {error}");
      ExitCode::FAILURE
    }
  }
}

/// Runs `--live` until a key, a signal, or a closed pipe stops it.
fn live_main(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
) -> ExitCode {
  let stop = match signal_stop() {
    Ok(stop) => stop,
    Err(exit) => return exit,
  };
  let ran = if options.json {
    let wait = |interval: Duration| live::waited(&stop, interval);
    live::stream(options, hosts, connect, &mut io::stdout().lock(), &wait)
  } else {
    live::screen(options, hosts, connect, &stop)
  };
  exit_of(ran)
}

/// What `--url` writes on stderr at its end. A terminal shows ^C when Ctrl-C
/// stops the run, and the shell's prompt would follow it on its line, so a
/// run that a signal stopped ends the line. With no terminal on stderr, or
/// with no stop, it writes nothing.
fn after_stop(stopped: bool, terminal: bool) -> &'static str {
  if stopped && terminal { "\n" } else { "" }
}

/// Runs `--url` until SIGINT or SIGTERM: prints the page's URL, with its
/// token, on stdout, and serves the page and its stream on loopback. At its
/// end it ends the terminal's line ([`after_stop`]).
fn url_main(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
) -> ExitCode {
  let stop = match signal_stop() {
    Ok(stop) => stop,
    Err(exit) => return exit,
  };
  let announce = |url: &str| {
    println!("{url}");
    eprintln!("{NAME}: {SERVING}");
  };
  let ran = web::run(options, hosts, connect, &stop, &announce);
  let stopped = stop.load(Ordering::SeqCst);
  eprint!("{}", after_stop(stopped, io::stderr().is_terminal()));
  exit_of(ran)
}

/// A stop that SIGINT and SIGTERM set, or the exit of a run that cannot
/// take them.
fn signal_stop() -> Result<Arc<AtomicBool>, ExitCode> {
  let stop = Arc::new(AtomicBool::new(false));
  match live::on_signals(&stop) {
    Ok(()) => Ok(stop),
    Err(error) => {
      eprintln!("{NAME}: cannot take SIGINT and SIGTERM: {error}");
      Err(ExitCode::FAILURE)
    }
  }
}

/// The exit of a run that a signal ends: success, or failure with its error
/// on stderr.
fn exit_of(ran: io::Result<()>) -> ExitCode {
  match ran {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => {
      eprintln!("{NAME}: {error}");
      ExitCode::FAILURE
    }
  }
}

pub mod live;
pub mod web;

#[cfg(test)]
mod tests;
