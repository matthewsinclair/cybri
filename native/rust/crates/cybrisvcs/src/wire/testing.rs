//! What the tests of the wire, of fatline, and of fatline's callers share:
//! the two peers of a connection in a test. fatline::testing gives them on,
//! so the tests of the wire need nothing above the wire.
//!
//! cybrisvcs's own tests have this module. Another crate's tests have it
//! through the feature `testing`, which only a dev-dependency turns on, so
//! no binary links it.

use crate::wire::hello::Peer;

/// The version that each peer of a test names.
const VERSION: &str = "0.1.0";

/// The program that a test's client names in its `hello`.
pub fn client_peer() -> Peer {
  Peer {
    name: "cybri".to_owned(),
    version: VERSION.to_owned(),
  }
}

/// The program that a test's host names in its answer to `hello`.
pub fn host_peer() -> Peer {
  Peer {
    name: "cybrid".to_owned(),
    version: VERSION.to_owned(),
  }
}
