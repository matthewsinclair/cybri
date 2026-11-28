//! cybri: the client, a command line and an MCP server.
//!
//! The binary is thin. It gives its arguments to [`cli::main`], which reads
//! them, makes one call to a cybrid through fatline's client, and prints the
//! answer. The MCP server is not built yet.

pub mod cli;
