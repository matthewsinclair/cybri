//! The host: what cybrid does on its own host for each job.
//!
//! - [`workspace`] checks, makes, and removes the workspace of a job: a git
//!   repository of its own, at the job's revision, made from the host's
//!   repository of the project.

pub mod workspace;
