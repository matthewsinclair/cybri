//! The cybri-top binary. It gives its arguments to the library, which reads
//! the swarm and prints it.

use std::env;
use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
  let args: Vec<OsString> = env::args_os().skip(1).collect();
  cybri_top::main(&args)
}
