//! Bytes on the wire: one string in base64, in the standard alphabet of RFC
//! 4648, with its padding, and with no line breaks.
//!
//! A field of bytes names this module with `#[serde(with = ...)]`. A string
//! that is not base64 in that form is refused at the shape of its params.

use ::base64::Engine;
use ::base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer, Serializer};

/// Puts the bytes on the wire as one string in base64.
pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
  serializer.serialize_str(&STANDARD.encode(bytes))
}

/// Reads one string in base64 as the bytes that it holds.
pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
  let text = String::deserialize(deserializer)?;
  STANDARD
    .decode(text.as_bytes())
    .map_err(|error| serde::de::Error::custom(format!("the string is not base64: {error}")))
}

#[cfg(test)]
mod tests {
  use serde::{Deserialize, Serialize};
  use serde_json::json;

  /// A value with one field of bytes.
  #[derive(Debug, PartialEq, Serialize, Deserialize)]
  struct Bytes {
    #[serde(with = "super")]
    data: Vec<u8>,
  }

  #[test]
  fn each_byte_goes_on_the_wire_as_base64_and_comes_back() {
    let every: Vec<u8> = (0..=u8::MAX).collect();
    for len in 0..=every.len() {
      let bytes = Bytes {
        data: every[..len].to_vec(),
      };
      let wire = serde_json::to_value(&bytes).unwrap();
      let back: Bytes = serde_json::from_value(wire).unwrap();
      assert_eq!(back, bytes, "{len} bytes");
    }
  }

  #[test]
  fn the_string_is_the_standard_alphabet_with_its_padding() {
    let wire = serde_json::to_value(Bytes {
      data: b"\xfb\xff".to_vec(),
    })
    .unwrap();
    assert_eq!(wire, json!({ "data": "+/8=" }));
  }

  #[test]
  fn a_string_that_is_not_base64_in_that_form_is_refused() {
    let refused = [
      // Not the alphabet.
      "a b=",
      // The URL alphabet.
      "-_8=",
      // No padding.
      "+/8",
      // A line break.
      "+/8=\n+/8=",
    ];
    for text in refused {
      let wire = json!({ "data": text });
      assert!(
        serde_json::from_value::<Bytes>(wire).is_err(),
        "{text:?} was taken"
      );
    }
  }
}
