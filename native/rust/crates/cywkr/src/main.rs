//! The cywkr binary: `cywkr [--secrets] K=V... program args`, with the
//! contract of `env -i`.

use std::env;
use std::ffi::OsString;
use std::io::{self, ErrorKind, Read};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode, Stdio};

use cywkr::{CANNOT_RUN, NOT_FOUND, SECRETS, SECRETS_MAX, USAGE, parse, secrets};

fn main() -> ExitCode {
  let args: Vec<OsString> = env::args_os().skip(1).collect();
  let (secret, args) = match args.split_first() {
    Some((first, rest)) if first == SECRETS => (true, rest),
    _ => (false, &args[..]),
  };
  let exec = match parse(args) {
    Ok(exec) => exec,
    Err(error) => {
      eprintln!("cywkr: {error}");
      eprintln!("usage: cywkr [{SECRETS}] [NAME=VALUE]... PROGRAM [ARG]...");
      return ExitCode::from(USAGE);
    }
  };
  let mut command = Command::new(&exec.program);
  command
    .args(&exec.args)
    .env_clear()
    .envs(exec.env.iter().map(|(name, value)| (name, value)));
  if secret {
    let mut input = Vec::new();
    let read = io::stdin().take(SECRETS_MAX).read_to_end(&mut input);
    let carried = match read.map(|_| secrets(&input)) {
      Ok(Ok(carried)) => carried,
      Ok(Err(error)) => {
        eprintln!("cywkr: {error}");
        return ExitCode::from(USAGE);
      }
      Err(error) => {
        eprintln!("cywkr: cannot read the secrets: {error}");
        return ExitCode::from(USAGE);
      }
    };
    command.envs(carried).stdin(Stdio::null());
  }
  // `exec` returns only when the program cannot run.
  let error = command.exec();
  eprintln!(
    "cywkr: cannot run {}: {error}",
    exec.program.to_string_lossy()
  );
  ExitCode::from(if error.kind() == ErrorKind::NotFound {
    NOT_FOUND
  } else {
    CANNOT_RUN
  })
}
