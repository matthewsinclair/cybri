//! Maps and sets whose read refuses a key, or an item, that comes twice, and
//! fields that must be there and can be null.
//!
//! serde_json keeps the last value of a key that comes twice in an object,
//! and drops the first with no error. A file that a person writes, eg the
//! host's policy, must not lose a value that way. So each map of such a file
//! is read with [`map`], and each list that stands for a set is read with
//! [`set`]. A struct needs neither, because serde's derive refuses a field
//! that comes twice.
//!
//! serde's derive also reads an `Option` field that is not there as `None`.
//! So a field of such a file that must be there, and whose value can be
//! null, is read with [`nullable`], which refuses a field that is not there.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display};
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};

/// Reads an object into a map, and refuses a key that comes twice. A field
/// takes it with `#[serde(deserialize_with = "unique::map")]`.
pub fn map<'de, D, K, V>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
  D: Deserializer<'de>,
  K: Deserialize<'de> + Ord + Display,
  V: Deserialize<'de>,
{
  deserializer.deserialize_map(Keys(PhantomData))
}

/// Reads a list into a set, and refuses an item that comes twice. A field
/// takes it with `#[serde(deserialize_with = "unique::set")]`.
pub fn set<'de, D, T>(deserializer: D) -> Result<BTreeSet<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de> + Ord + Display,
{
  deserializer.deserialize_seq(Items(PhantomData))
}

/// Reads a field that must be there and whose value can be null. A field
/// takes it with `#[serde(deserialize_with = "unique::nullable")]`. With no
/// `default`, serde's derive then refuses the field when it is not there, in
/// place of reading it as `None`.
pub fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  Option::<T>::deserialize(deserializer)
}

/// The visitor of [`map`].
struct Keys<K, V>(PhantomData<(K, V)>);

impl<'de, K, V> Visitor<'de> for Keys<K, V>
where
  K: Deserialize<'de> + Ord + Display,
  V: Deserialize<'de>,
{
  type Value = BTreeMap<K, V>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an object in which no key comes twice")
  }

  fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
    let mut map = BTreeMap::new();
    while let Some(key) = access.next_key::<K>()? {
      match map.entry(key) {
        Entry::Occupied(slot) => {
          return Err(A::Error::custom(format_args!(
            "the key {} comes twice",
            slot.key()
          )));
        }
        Entry::Vacant(slot) => {
          slot.insert(access.next_value()?);
        }
      }
    }
    Ok(map)
  }
}

/// The visitor of [`set`].
struct Items<T>(PhantomData<T>);

impl<'de, T> Visitor<'de> for Items<T>
where
  T: Deserialize<'de> + Ord + Display,
{
  type Value = BTreeSet<T>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a list in which no item comes twice")
  }

  fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
    let mut set = BTreeSet::new();
    while let Some(item) = access.next_element::<T>()? {
      if let Some(again) = set.replace(item) {
        return Err(A::Error::custom(format_args!(
          "the item {again} comes twice"
        )));
      }
    }
    Ok(set)
  }
}

#[cfg(test)]
mod tests {
  use serde::Deserialize;

  use super::*;

  #[derive(Debug, Deserialize)]
  struct File {
    #[serde(deserialize_with = "map")]
    lanes: BTreeMap<String, u32>,
    #[serde(deserialize_with = "set")]
    verbs: BTreeSet<String>,
  }

  fn read(text: &str) -> Result<File, serde_json::Error> {
    serde_json::from_str(text)
  }

  #[test]
  fn a_map_and_a_set_with_no_repeat_are_read_whole() {
    let file = read(r#"{"lanes": {"bats": 1, "cargo": 2}, "verbs": ["test", "check"]}"#).unwrap();
    assert_eq!(
      file.lanes,
      BTreeMap::from([("bats".to_owned(), 1), ("cargo".to_owned(), 2)])
    );
    assert_eq!(
      file.verbs,
      BTreeSet::from(["check".to_owned(), "test".to_owned()])
    );
  }

  #[test]
  fn a_key_that_comes_twice_is_refused_by_its_name() {
    let error = read(r#"{"lanes": {"bats": 1, "bats": 2}, "verbs": []}"#).unwrap_err();
    assert!(
      error.to_string().contains("the key bats comes twice"),
      "{error}"
    );
  }

  #[test]
  fn an_item_that_comes_twice_is_refused_by_its_name() {
    let error = read(r#"{"lanes": {}, "verbs": ["test", "test"]}"#).unwrap_err();
    assert!(
      error.to_string().contains("the item test comes twice"),
      "{error}"
    );
  }

  #[test]
  fn a_map_or_a_set_of_another_type_is_refused() {
    assert!(read(r#"{"lanes": [], "verbs": []}"#).is_err());
    assert!(read(r#"{"lanes": {}, "verbs": {}}"#).is_err());
  }
}
