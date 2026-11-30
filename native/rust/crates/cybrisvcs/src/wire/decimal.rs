//! Whole numbers in text, each in its one form: decimal digits, with no sign
//! and no leading zero. A task path's indexes and a version's numbers use it.

/// Why text is not a whole number in its one form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecimalError {
  /// The text is empty, has a character that is not a decimal digit, or has
  /// a leading zero.
  NotCanonical,
  /// The number is larger than the type that reads it can hold.
  TooLarge,
}

/// Reads a whole number in its one form, so that each number has one text.
pub(crate) fn parse_u64(text: &str) -> Result<u64, DecimalError> {
  let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
  if !digits || (text.len() > 1 && text.starts_with('0')) {
    return Err(DecimalError::NotCanonical);
  }
  // INVARIANT: the text is digits only, so the parse fails only when the
  // number does not fit.
  text.parse().map_err(|_| DecimalError::TooLarge)
}

/// Reads a whole number in its one form ([`parse_u64`]) that a `u32` holds.
pub(crate) fn parse_u32(text: &str) -> Result<u32, DecimalError> {
  u32::try_from(parse_u64(text)?).map_err(|_| DecimalError::TooLarge)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn each_number_reads_from_its_one_form() {
    for number in [0, 1, 9, 10, 4096, u32::MAX] {
      assert_eq!(parse_u32(&number.to_string()), Ok(number));
    }
  }

  #[test]
  fn other_forms_are_refused() {
    for text in ["", "00", "01", "+1", "-1", " 1", "1 ", "1.0", "x"] {
      assert_eq!(
        parse_u32(text),
        Err(DecimalError::NotCanonical),
        "{text:?} was not refused"
      );
    }
    let over = (u64::from(u32::MAX) + 1).to_string();
    assert_eq!(parse_u32(&over), Err(DecimalError::TooLarge));
  }
}
