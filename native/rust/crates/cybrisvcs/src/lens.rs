//! The log filters, which make views of a run's raw log.
//!
//! A lens reads a task's output and never changes it. A test lens also
//! counts the tests, and its counts are a part of the verdict. A lens uses
//! only the protocol's types, from [`model`](crate::model) and
//! [`wire`](crate::wire).

pub mod seal;
pub mod tap;

pub use seal::Seal;
pub use tap::Tap;
