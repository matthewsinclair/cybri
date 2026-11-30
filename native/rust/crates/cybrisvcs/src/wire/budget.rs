//! A budget: the most bytes a result may take on the wire.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use crate::wire::line::MAX_LINE_BYTES;

/// The room a line keeps for the envelope around a result or a chunk.
pub const ENVELOPE_ROOM: u32 = 4096;

/// The most bytes a result may take, as compact JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Budget(u32);

/// Why a budget was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BudgetError {
  /// Below the smallest budget.
  #[error("a budget of {0} bytes is below the smallest, {min}", min = Budget::MIN.0)]
  TooSmall(u32),
  /// Above the largest budget.
  #[error("a budget of {0} bytes is above the largest, {max}", max = Budget::MAX.0)]
  TooLarge(u32),
}

impl Budget {
  /// The budget of a result the caller did not size: 2 KiB.
  pub const DEFAULT: Budget = Budget(2048);
  /// The smallest budget a host takes: 2 KiB, the power of two that holds
  /// the largest frame of each answer that takes a budget, with each of its
  /// lists empty. A test of the host's views measures those frames.
  pub const MIN: Budget = Budget(2048);
  /// The largest budget: a whole line, less the envelope's room.
  pub const MAX: Budget = Budget(MAX_LINE_BYTES as u32 - ENVELOPE_ROOM);

  /// A budget of this many bytes, if it is in range.
  pub fn new(bytes: u32) -> Result<Budget, BudgetError> {
    if bytes < Budget::MIN.0 {
      Err(BudgetError::TooSmall(bytes))
    } else if bytes > Budget::MAX.0 {
      Err(BudgetError::TooLarge(bytes))
    } else {
      Ok(Budget(bytes))
    }
  }

  /// The budget in bytes.
  pub const fn bytes(self) -> u32 {
    self.0
  }

  /// The budget in bytes as a `usize`: the most bytes that a view of the
  /// budget can show, eg the lines of a window.
  pub fn room(self) -> usize {
    usize::try_from(self.0).unwrap_or(usize::MAX)
  }
}

impl Default for Budget {
  fn default() -> Self {
    Budget::DEFAULT
  }
}

// A budget's schema gives its range and its default, so an agent asks for
// no budget that a host refuses.
impl JsonSchema for Budget {
  fn schema_name() -> Cow<'static, str> {
    Cow::Borrowed("Budget")
  }

  fn json_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
      "type": "integer",
      "minimum": Budget::MIN.0,
      "maximum": Budget::MAX.0,
      "default": Budget::DEFAULT.0
    })
  }
}

impl TryFrom<u32> for Budget {
  type Error = BudgetError;

  fn try_from(bytes: u32) -> Result<Self, Self::Error> {
    Budget::new(bytes)
  }
}

impl From<Budget> for u32 {
  fn from(budget: Budget) -> u32 {
    budget.0
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_default_is_in_range() {
    assert!(Budget::MIN <= Budget::DEFAULT && Budget::DEFAULT <= Budget::MAX);
    assert_eq!(Budget::new(Budget::DEFAULT.bytes()), Ok(Budget::DEFAULT));
  }

  #[test]
  fn a_budget_out_of_range_is_refused() {
    assert_eq!(
      Budget::new(Budget::MIN.bytes() - 1),
      Err(BudgetError::TooSmall(Budget::MIN.bytes() - 1))
    );
    assert_eq!(
      Budget::new(Budget::MAX.bytes() + 1),
      Err(BudgetError::TooLarge(Budget::MAX.bytes() + 1))
    );
  }

  #[test]
  fn it_is_a_number_on_the_wire_and_the_range_holds_there_too() {
    assert_eq!(
      serde_json::to_string(&Budget::DEFAULT).unwrap(),
      Budget::DEFAULT.bytes().to_string()
    );
    let default = Budget::DEFAULT.bytes().to_string();
    assert_eq!(
      serde_json::from_str::<Budget>(&default).unwrap(),
      Budget::DEFAULT
    );
    let below = (Budget::MIN.bytes() - 1).to_string();
    assert!(serde_json::from_str::<Budget>(&below).is_err());
    let above = (Budget::MAX.bytes() + 1).to_string();
    assert!(serde_json::from_str::<Budget>(&above).is_err());
  }
}
