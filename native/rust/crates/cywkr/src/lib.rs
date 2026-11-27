//! cywkr: the task process, one for each task.
//!
//! cymgr starts one cywkr for each task, as `cywkr K=V... program args`.
//! cywkr has the contract of `env -i`. It clears its environment, sets each
//! pair, and becomes the program, with the program's arguments. No shell
//! reads them. Later, cywkr also sets the task's limits and sandbox and
//! takes its secrets, before it becomes the program.
//!
//! The exit codes are those of `env`: [`USAGE`] when cywkr cannot read its
//! arguments, [`NOT_FOUND`] when there is no such program, and
//! [`CANNOT_RUN`] when the program cannot run.

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::os::unix::ffi::OsStrExt;

/// The exit code when cywkr cannot read its arguments.
pub const USAGE: u8 = 125;
/// The exit code when the program is there but cannot run.
pub const CANNOT_RUN: u8 = 126;
/// The exit code when there is no such program.
pub const NOT_FOUND: u8 = 127;

/// What cywkr runs: a program, its arguments, and its whole environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exec {
  /// The program's environment, and nothing else, in the order given. A
  /// later pair for a name replaces an earlier one.
  pub env: Vec<(OsString, OsString)>,
  /// The program. When it has no `/`, the `PATH` of its environment finds
  /// it.
  pub program: OsString,
  /// The program's arguments.
  pub args: Vec<OsString>,
}

/// Why cywkr cannot read its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
  /// No program follows the pairs.
  NoProgram,
  /// A pair has no name before its `=`.
  NoName {
    /// The pair.
    pair: OsString,
  },
}

impl fmt::Display for ParseError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      ParseError::NoProgram => f.write_str("no program follows the pairs"),
      ParseError::NoName { pair } => write!(f, "the pair {pair:?} has no name"),
    }
  }
}

impl Error for ParseError {}

/// Reads cywkr's arguments, without its own name. As `env` reads them, each
/// argument up to the first one with no `=` is a pair, and the first one
/// with no `=` is the program.
pub fn parse(args: &[OsString]) -> Result<Exec, ParseError> {
  let at = args
    .iter()
    .position(|arg| !arg.as_bytes().contains(&b'='))
    .ok_or(ParseError::NoProgram)?;
  let (pairs, rest) = args.split_at(at);
  let env = pairs
    .iter()
    .map(|pair| split(pair))
    .collect::<Result<_, _>>()?;
  let (program, args) = rest.split_first().ok_or(ParseError::NoProgram)?;
  Ok(Exec {
    env,
    program: program.clone(),
    args: args.to_vec(),
  })
}

/// Splits a pair at its first `=`.
fn split(pair: &OsStr) -> Result<(OsString, OsString), ParseError> {
  let bytes = pair.as_bytes();
  match bytes.iter().position(|&byte| byte == b'=') {
    Some(at) if at > 0 => Ok((
      OsStr::from_bytes(&bytes[..at]).to_owned(),
      OsStr::from_bytes(&bytes[at + 1..]).to_owned(),
    )),
    _ => Err(ParseError::NoName {
      pair: pair.to_owned(),
    }),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn args(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
  }

  fn pair(name: &str, value: &str) -> (OsString, OsString) {
    (OsString::from(name), OsString::from(value))
  }

  #[test]
  fn the_pairs_come_first_then_the_program_and_its_arguments() {
    let exec = parse(&args(&[
      "PATH=/usr/bin",
      "TMPDIR=/t",
      "bin/devbin",
      "test",
      "x=1",
    ]))
    .unwrap();
    assert_eq!(
      exec,
      Exec {
        env: vec![pair("PATH", "/usr/bin"), pair("TMPDIR", "/t")],
        program: OsString::from("bin/devbin"),
        args: args(&["test", "x=1"]),
      }
    );
  }

  #[test]
  fn a_value_keeps_each_equals_sign_after_the_first() {
    let exec = parse(&args(&["A=b=c", "true"])).unwrap();
    assert_eq!(exec.env, [pair("A", "b=c")]);
  }

  #[test]
  fn a_program_with_no_pairs_runs_with_no_environment() {
    let exec = parse(&args(&["true"])).unwrap();
    assert!(exec.env.is_empty(), "{exec:?}");
    assert!(exec.args.is_empty(), "{exec:?}");
  }

  #[test]
  fn arguments_with_no_program_are_refused() {
    assert_eq!(parse(&[]), Err(ParseError::NoProgram));
    assert_eq!(parse(&args(&["A=b"])), Err(ParseError::NoProgram));
  }

  #[test]
  fn a_pair_with_no_name_is_refused() {
    assert_eq!(
      parse(&args(&["=b", "true"])),
      Err(ParseError::NoName {
        pair: OsString::from("=b")
      })
    );
  }
}
