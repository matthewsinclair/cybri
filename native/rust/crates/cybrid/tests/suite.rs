//! cybrid's one integration-test target (IN-RS-TEST-003).
//!
//! Each file under `tests/` is a module of this target, declared here by
//! `#[path]`. With `autotests = false`, cargo makes no target for a file by
//! itself, so a file that is not declared here is never compiled. testkit's
//! sweep fails on such a file.

#[path = "bridge.rs"]
mod bridge;
#[path = "cases.rs"]
mod cases;
#[path = "cli.rs"]
mod cli;
#[path = "daemon.rs"]
mod daemon;
#[path = "facade.rs"]
mod facade;
#[path = "job.rs"]
mod job;
#[path = "jobs.rs"]
mod jobs;
#[path = "lists.rs"]
mod lists;
#[path = "mcp.rs"]
mod mcp;
#[path = "restart.rs"]
mod restart;
#[path = "send.rs"]
mod send;
#[path = "soe.rs"]
mod soe;
#[path = "stop.rs"]
mod stop;
#[path = "support.rs"]
mod support;
