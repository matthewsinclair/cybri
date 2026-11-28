//! cybrisvcs: the services that Cybri's binaries share.
//!
//! - [`model`]: what the protocol means.
//! - [`wire`]: the shape of the protocol on a connection.
//! - [`lens`]: the log filters, which make views of a run's raw log.
//! - [`job`]: cymgr's code, which runs one job: `cybrid job <dir>`.
//! - [`host`]: cybrid's code, which keeps each job in a directory of its
//!   own, makes its workspace, starts its cymgr, and finds each job again
//!   after a restart.
//! - [`fatline`]: the transport, which carries the protocol's lines on a
//!   connection.
//! - [`facade`]: the one surface that each binary calls. It answers each
//!   call of the protocol over the host.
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
//! code does not use the model. cc owns the job's code and the host's: they
//! do the I/O of a job and of its host, and only they read and write a job's
//! directory and its comlog. ic owns fatline: it does the I/O of a
//! connection. Its trait for the facade is a contract of both: cc signs what
//! each function and refusal means, and ic signs its shape and its
//! transport.

pub mod facade;
pub mod fatline;
pub mod host;
pub mod job;
pub mod lens;
pub mod model;
pub mod wire;
