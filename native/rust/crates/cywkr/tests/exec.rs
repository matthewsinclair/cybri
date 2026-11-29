//! Runs the cywkr binary, as cymgr does.

use std::io::{self, Write};
use std::process::{Command, Output, Stdio};

const CYWKR: &str = env!("CARGO_BIN_EXE_cywkr");

/// Runs cywkr with a variable in its own environment, which the program
/// must not get.
fn cywkr(args: &[&str]) -> io::Result<Output> {
  Command::new(CYWKR)
    .args(args)
    .env("CYBRI_FROM_THE_PARENT", "leaked")
    .output()
}

#[test]
fn the_program_has_the_pairs_and_nothing_else_as_its_environment() {
  let pairs = ["CYBRI_A=1", "CYBRI_B=x=y"];
  let args: Vec<&str> = pairs.iter().copied().chain(["/usr/bin/env"]).collect();

  let out = cywkr(&args).unwrap();

  assert!(out.status.success(), "{out:?}");
  let mut got: Vec<String> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(str::to_owned)
    .collect();
  got.sort();
  let mut want: Vec<String> = pairs.iter().map(|pair| (*pair).to_owned()).collect();
  want.sort();
  assert_eq!(got, want);
}

#[test]
fn no_shell_reads_the_program_s_arguments() {
  let words = ["$HOME", "a;b", "*", "`id`"];
  let args: Vec<&str> = ["PATH=/usr/bin:/bin", "echo"]
    .into_iter()
    .chain(words)
    .collect();

  let out = cywkr(&args).unwrap();

  assert!(out.status.success(), "{out:?}");
  assert_eq!(
    String::from_utf8(out.stdout).unwrap(),
    format!("{}\n", words.join(" "))
  );
}

#[test]
fn the_exit_codes_are_those_of_env() {
  let no_program = cywkr(&["CYBRI_A=1"]).unwrap();
  assert_eq!(no_program.status.code(), Some(i32::from(cywkr::USAGE)));

  let missing = cywkr(&["/no/such/program"]).unwrap();
  assert_eq!(missing.status.code(), Some(i32::from(cywkr::NOT_FOUND)));

  let not_a_program = cywkr(&["/"]).unwrap();
  assert_eq!(
    not_a_program.status.code(),
    Some(i32::from(cywkr::CANNOT_RUN))
  );
}

// AT-81f8306a.96: with --secrets, cywkr reads each secret's variable and
// value from its stdin and gives them to the program, which gets no stdin.
// No value is among the program's arguments or cywkr's (C20).
#[test]
fn the_program_gets_the_secrets_from_stdin_and_no_stdin() {
  let mut child = Command::new(CYWKR)
    .args([cywkr::SECRETS, "PATH=/usr/bin:/bin", "sh", "-c"])
    .arg("printf '%s|' \"$CYBRI_KEY\"; cat")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()
    .unwrap();
  let value = "a value that no argument holds";
  let mut stdin = child.stdin.take().unwrap();
  stdin
    .write_all(format!("CYBRI_KEY\0{value}\0").as_bytes())
    .unwrap();
  drop(stdin);

  let out = child.wait_with_output().unwrap();

  assert!(out.status.success(), "{out:?}");
  assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("{value}|"));
}
