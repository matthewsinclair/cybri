//! The cybri binary. It gives its arguments to the library, which makes the
//! one call that they ask for.

use std::env;
use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
  let args: Vec<OsString> = env::args_os().skip(1).collect();
  cybri::cli::main(&args)
}
