//! The model: what the protocol means.
//!
//! The Core is the LLM far away. It sends work to the Voice on a host, which
//! is `cybrid`. The Voice runs each job in a templar, which is `cymgr`, and
//! each task of a job in an erg, which is `cywkr`. Fatline carries the
//! protocol. The comlog is the log of each job's events.
//!
//! - Work goes down the tree. A job runs one [`work::Work`]: a workspace and
//!   a list of steps. A step runs one verb once, or once for each item of a
//!   list.
//! - Authority narrows down the tree. A [`grant::Grant`] says what a worker
//!   can do. A worker can give its own workers less than it holds, never more.
//! - Results fold up the tree. Each task ends with a [`state::TaskEnd`] and,
//!   from a test lens, its counts. The fold makes one [`verdict::Verdict`]
//!   from them, with the reasons it rests on.
//! - Calls cross the protocol. `hello` fixes the [`calls::Caller`] of a
//!   connection, and [`calls`] holds the params and results that no other
//!   type gives. A [`refusal::Refusal`] says why the host does not do what a
//!   call asks.
//! - Trees go to a host. [`tree`] holds the shapes of `tree.have`, which
//!   says which revisions the host's mirror holds, and of `tree.put`, which
//!   sends a git bundle to the mirror in chunks.

pub mod calls;
pub mod counts;
pub mod event;
pub mod facts;
pub mod grant;
pub mod ids;
pub mod lens;
pub mod refusal;
pub mod result;
pub mod state;
pub mod tree;
pub mod verdict;
pub mod work;

pub use counts::TestCounts;
pub use lens::LensName;
