//! The job: cymgr's code, which runs one job.
//!
//! cybrid starts one cymgr for each job, as `cybrid job <dir>` by its own
//! path, and gives it the job's directory. Its `argv[0]` is `cymgr` when the
//! jobs run in sessions, and cybrid's path when they run in units of the
//! user's systemd (`host::launch`). cymgr runs
//! the job's tasks, each in its own process group and under its bound. It
//! keeps each task's logs and exit status on disk, and writes each event of
//! the job to the job's comlog. It runs in a session of its own, so it
//! outlives a restart of cybrid.
//!
//! - [`machine`] is the pure core: the rules of a job's run.
//! - [`files`] names the job's files: what cybrid gives cymgr, and where
//!   cymgr writes.
//! - [`comlog`] reads and writes the job's events.
//! - [`seal`] seals a log.
//! - [`peak`] reads the memory peak of a job's unit at cymgr's end.
//! - [`run`] is the coordinator. It feeds the machine and does what the
//!   machine says.

pub mod comlog;
pub mod errors;
pub mod files;
pub mod machine;
pub mod peak;
pub mod run;
pub mod scrub;
pub mod seal;
pub mod secrets;

#[cfg(test)]
pub(crate) mod testdir;
