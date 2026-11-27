//! The cybrid binary. It gives its arguments to the library, which runs the
//! mode that they ask for.

use std::env;
use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
  let args: Vec<OsString> = env::args_os().skip(1).collect();
  cybrid::main(&args)
}
