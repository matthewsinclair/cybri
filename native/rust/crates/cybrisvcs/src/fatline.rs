//! Fatline: the transport, which carries the protocol's lines on a
//! connection.
//!
//! - [`lines`]: one line in and one line out, within the line limit.
//! - [`serve`]: the server's side of cybrid's local socket, over the trait
//!   that the facade implements.
//! - [`client`]: the client's side, which reaches a cybrid, says `hello`, and
//!   calls one method at a time, over the local socket or over ssh.
//! - [`bridge`]: `cybrid bridge`, the forced command of an agent's ssh key,
//!   which relays lines between its stdio and the local socket.
//! - [`trace`]: a copy of each line of a client's session, in the order that
//!   the lines passed, for a reader of the session.
//! - [`send`]: the client's send, which puts a revision of a local git
//!   repository into a host's mirror, through a client at any endpoint.
//! - [`end`]: the client's end of a wait, which gives where each job of a
//!   wait stands and the end of each one that has ended, in one answer
//!   within one budget, through a client at any endpoint.
//! - [`window`]: the window of a task's log, its first or its last lines
//!   that fit an answer's budget, as cybri's caller asks the host for it.
//! - [`parked`]: the client's check of the parked jobs that
//!   `approvals.list` shows, against their works.
//! - [`sign`]: the approver's signature of a grant, made with ssh-keygen.
//! - [`hosts`]: the host list that a person writes, which cybri mcp and
//!   cybri-top read: each host's name and endpoint, and each project's
//!   clone.
//! - [`swarm`]: the graph of cybri-top, the view of the swarm, and its
//!   render, as pure functions.
//! - `testing`, for tests only: a fake of the facade, and serve on a thread
//!   of its own. Another crate's tests have it through the feature
//!   `testing`.
//!
//! Fatline does the I/O of a connection. The [`wire`](crate::wire) gives the
//! shape of each line, and the [`model`](crate::model) gives what each call
//! means. cybrid owns the socket: its path, its modes, and its listener.

pub mod bridge;
pub mod client;
pub mod end;
pub mod hosts;
pub mod lines;
pub mod parked;
pub mod send;
pub mod serve;
pub mod sign;
pub mod swarm;
pub mod trace;
pub mod window;

#[cfg(any(test, feature = "testing"))]
pub mod testing;
