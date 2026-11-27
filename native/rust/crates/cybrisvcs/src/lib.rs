//! cybrisvcs: the services that Cybri's binaries share.
//!
//! - [`model`]: what the protocol means.
//! - [`wire`]: the shape of the protocol on a connection.
//! - [`lens`]: the log filters, which make views of a run's raw log.
//! - [`job`]: cymgr's code, which runs one job: `cybrid job <dir>`.
//! - [`host`]: what cybrid does on its host for a job, eg its workspace.
//! - [`fatline`]: the transport, which carries the protocol's lines on a
//!   connection.
//!
//! # Who owns what
//!
//! cc owns what each type means: the names and ids, work, grants, states,
//! events, verdicts, results, facts, calls, and refusals, in [`model`]. ic
//! owns the shape on the wire: the envelope, the method names, the versions,
//! the errors, the budgets, [`Shown`](wire::Shown), and the mark on
//! [`Untrusted`](wire::Untrusted) text, in [`wire`]. A change to either needs
//! both.
//!
//! Neither module does I/O. The model uses the wire's types, and the wire's
//! code does not use the model. cc owns the job's code: it does the I/O of
//! a job, and it reads and writes the job's directory and its comlog. ic
//! owns fatline: it does the I/O of a connection. Its trait for the
//! facade is a contract of both: cc signs what each function and refusal
//! means, and ic signs its shape and its transport.

pub mod fatline;
pub mod host;
pub mod job;
pub mod lens;
pub mod model;
pub mod wire;
