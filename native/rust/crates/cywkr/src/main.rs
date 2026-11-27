//! The cywkr binary: `cywkr K=V... program args`, with the contract of
//! `env -i`.

use std::env;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};

use cywkr::{CANNOT_RUN, NOT_FOUND, USAGE, parse};

fn main() -> ExitCode {
  let args: Vec<OsString> = env::args_os().skip(1).collect();
  let exec = match parse(&args) {
    Ok(exec) => exec,
    Err(error) => {
      eprintln!("cywkr: {error}");
      eprintln!("usage: cywkr [NAME=VALUE]... PROGRAM [ARG]...");
      return ExitCode::from(USAGE);
    }
  };
  // `exec` returns only when the program cannot run.
  let error = Command::new(&exec.program)
    .args(&exec.args)
    .env_clear()
    .envs(exec.env.iter().map(|(name, value)| (name, value)))
    .exec();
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
