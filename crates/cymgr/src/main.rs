//! The cymgr binary. It is a placeholder until its unit lands.

use std::process::ExitCode;

fn main() -> ExitCode {
  eprintln!("cymgr {}: not built yet", env!("CARGO_PKG_VERSION"));
  ExitCode::from(3)
}
