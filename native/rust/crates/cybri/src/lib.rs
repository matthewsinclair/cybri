//! cybri: the client, a command line and an MCP server.
//!
//! The binary is thin. It gives its arguments to [`cli::main`], which reads
//! them, makes the calls of one verb to a cybrid through fatline's client,
//! and prints the answer. `cybri mcp` is the MCP server of [`mcp`], whose
//! tools are the methods of the facade that an agent calls.

pub mod cli;
pub mod mcp;
