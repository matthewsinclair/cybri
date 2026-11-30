//! The wire: the shape of the protocol on a connection.
//!
//! Every message is one JSON-RPC 2.0 object on one line of UTF-8: see
//! [`mod@line`] and [`envelope`]. The first call on a connection is `hello`,
//! which carries each side's [`version`]. Every error names its kind and the
//! step to take next: see [`error`]. A list that a budget cuts says what it
//! left out: see [`Shown`]. Text from a run is [`Untrusted`]. Bytes go as
//! base64: see [`mod@base64`]. While the major version is 0, every shape
//! refuses fields it does not know.

pub mod base64;
pub mod budget;
pub(crate) mod decimal;
pub mod envelope;
pub mod error;
pub mod hello;
pub mod line;
pub mod method;
pub mod rfc3339;
pub mod schema;
pub mod shown;
pub mod socket;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod unique;
pub mod untrusted;
pub mod version;
pub(crate) mod wire_names;

pub use budget::Budget;
pub use envelope::{Message, Notification, Request, Response};
pub use error::{ErrorKind, ErrorObject};
pub use method::{Method, Reach};
pub use shown::Shown;
pub use untrusted::Untrusted;
pub use version::ProtoVersion;

/// A length, eg of a list or of a text, as the wire's `u64`. A length that
/// a `u64` cannot hold saturates.
pub fn count(length: usize) -> u64 {
  u64::try_from(length).unwrap_or(u64::MAX)
}
