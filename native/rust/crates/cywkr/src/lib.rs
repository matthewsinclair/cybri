//! cywkr: the task process, one for each task.
//!
//! cymgr starts one cywkr for each task, as `cywkr K=V... program args`.
//! cywkr has the contract of `env -i`. It clears its environment, sets each
//! pair, and becomes the program, with the program's arguments. No shell
//! reads them. With [`SECRETS`] as its first argument, it first reads the
//! variables that carry the task's secrets from its stdin ([`secrets`]),
//! because a process's arguments are open to each user of the host. It gives
//! the program those variables too, and no stdin. cywkr sets no limit and no
//! sandbox for the task yet: that is a plan for a later step.
//!
//! The exit codes are those of `env`: [`USAGE`] when cywkr cannot read its
//! arguments, [`NOT_FOUND`] when there is no such program, and
//! [`CANNOT_RUN`] when the program cannot run.

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;

/// The first argument of a task that gets secrets: cywkr reads their
/// variables from its stdin. cymgr takes it from here: cybrisvcs links this
/// library, which links no part of cybrisvcs (hv's decision 22).
pub const SECRETS: &str = "--secrets";

/// The most bytes of the secrets on stdin. cywkr refuses more whole, and
/// never cuts them ([`secrets`]), and cymgr refuses to start a task whose
/// secrets take more ([`secrets_pipe`]).
pub const SECRETS_MAX: u64 = 1024 * 1024;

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
  /// The secrets on stdin are not a name, a NUL, a value, and a NUL, for
  /// each one. The error holds no part of them.
  Secrets,
  /// The secrets on stdin are longer than [`SECRETS_MAX`] bytes. cywkr
  /// refuses them whole, so that no cut of them drops a secret.
  SecretsLong,
}

impl fmt::Display for ParseError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      ParseError::NoProgram => f.write_str("no program follows the pairs"),
      ParseError::NoName { pair } => write!(f, "the pair {pair:?} has no name"),
      ParseError::Secrets => f.write_str("the secrets on stdin are not in their form"),
      ParseError::SecretsLong => write!(
        f,
        "the secrets on stdin are longer than {SECRETS_MAX} bytes"
      ),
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

/// The bytes that hand a task's secrets to cywkr on its stdin, which cymgr
/// writes and [`secrets`] reads: each variable's name, a NUL, its value, and
/// a NUL. cymgr refuses to start a task whose bytes are more than
/// [`SECRETS_MAX`], because cywkr would refuse them whole.
pub fn secrets_pipe<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Vec<u8> {
  let mut bytes = Vec::new();
  for (name, value) in pairs {
    bytes.extend_from_slice(name.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(value);
    bytes.push(0);
  }
  bytes
}

/// The bytes of the secrets on `input`, cywkr's stdin: at most one byte more
/// than [`SECRETS_MAX`], so that [`secrets`] can refuse longer secrets whole.
pub fn secrets_input(input: impl Read) -> io::Result<Vec<u8>> {
  let mut bytes = Vec::new();
  input
    .take(SECRETS_MAX.saturating_add(1))
    .read_to_end(&mut bytes)?;
  Ok(bytes)
}

/// The variables that carry secrets, from the bytes that cymgr writes on
/// stdin ([`secrets_input`]): `NAME`, a NUL, the value, and a NUL, for each.
/// More than [`SECRETS_MAX`] bytes are refused whole.
pub fn secrets(input: &[u8]) -> Result<Vec<(OsString, OsString)>, ParseError> {
  if !u64::try_from(input.len()).is_ok_and(|len| len <= SECRETS_MAX) {
    return Err(ParseError::SecretsLong);
  }
  if input.is_empty() {
    return Ok(Vec::new());
  }
  let body = input.strip_suffix(&[0]).ok_or(ParseError::Secrets)?;
  let parts: Vec<&[u8]> = body.split(|&byte| byte == 0).collect();
  let (pairs, rest) = parts.as_chunks::<2>();
  if !rest.is_empty() {
    return Err(ParseError::Secrets);
  }
  pairs
    .iter()
    .map(|[name, value]| {
      if name.is_empty() || name.contains(&b'=') {
        return Err(ParseError::Secrets);
      }
      Ok((
        OsStr::from_bytes(name).to_owned(),
        OsStr::from_bytes(value).to_owned(),
      ))
    })
    .collect()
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
  fn the_secrets_on_stdin_are_names_and_values_ended_by_nuls() {
    assert_eq!(
      secrets(b"A=b"),
      Err(ParseError::Secrets),
      "no NUL at the end"
    );
    assert_eq!(secrets(b""), Ok(vec![]));
    let piped = secrets_pipe([("A", &b"x=y"[..]), ("B", &b"two words"[..])]);
    assert_eq!(piped, b"A\0x=y\0B\0two words\0");
    assert_eq!(
      secrets(&piped),
      Ok(vec![pair("A", "x=y"), pair("B", "two words")])
    );
    for odd in [&b"A\0"[..], b"=\0v\0", b"\0v\0"] {
      assert_eq!(secrets(odd), Err(ParseError::Secrets), "{odd:?}");
    }
  }

  // AT-81f8306a.201: cywkr takes secrets of SECRETS_MAX bytes, and refuses
  // longer secrets whole, also when a cut at SECRETS_MAX ends after a NUL,
  // so that a program never runs with only the first secrets (I2bb1210).
  #[test]
  fn secrets_longer_than_the_most_are_refused_whole_and_never_cut() {
    let most = usize::try_from(SECRETS_MAX).unwrap();
    let value = "v".repeat(most - "A\0\0".len());
    let mut input = format!("A\0{value}\0").into_bytes();
    assert_eq!(input.len(), most);
    let whole = secrets_input(input.as_slice()).unwrap();
    assert_eq!(secrets(&whole), Ok(vec![pair("A", &value)]));

    input.extend_from_slice(b"B\0a second value\0");
    let longer = secrets_input(input.as_slice()).unwrap();
    assert_eq!(secrets(&longer), Err(ParseError::SecretsLong));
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
