//! Fatline: the transport, which carries the protocol's lines on a
//! connection.
//!
//! - [`lines`]: one line in and one line out, within the line limit.
//! - [`serve`]: the server's side of cybrid's local socket, over the trait
//!   that the facade implements.
//!
//! Fatline does the I/O of a connection. The [`wire`](crate::wire) gives the
//! shape of each line, and the [`model`](crate::model) gives what each call
//! means. cybrid owns the socket: its path, its modes, and its listener.

pub mod lines;
pub mod serve;
