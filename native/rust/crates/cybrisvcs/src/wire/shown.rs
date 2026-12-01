//! A list cut to fit, which says what it left out: "shown 3 of 41".
//!
//! An answer whose lists share one budget measures itself with each list
//! empty ([`free`]). Then each list, in the order of the answer, gets the
//! bytes that are still free ([`take`]). So an answer never takes more than
//! its budget, and each list says what it left out.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::wire::budget::Budget;
use crate::wire::line::EncodeError;

/// The first part of a list, and the length of the whole list. A result is
/// never cut without saying so: `shown` items are here, of `total`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown<T> {
  items: Vec<T>,
  total: u64,
}

/// Why a `Shown` was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShownError {
  /// More items than the whole list has.
  #[error("{shown} items cannot be shown of a total of {total}")]
  MoreThanTotal {
    /// The items given.
    shown: u64,
    /// The length of the whole list.
    total: u64,
  },
  /// The count on the wire does not match the items it carries.
  #[error("the wire says {said} are shown, and it carries {carried}")]
  CountMismatch {
    /// The count on the wire.
    said: u64,
    /// The items on the wire.
    carried: u64,
  },
}

impl<T> Shown<T> {
  /// The whole list.
  pub fn all(items: Vec<T>) -> Self {
    let total = items.len() as u64;
    Shown { items, total }
  }

  /// The first `items` of a list of `total`.
  pub fn cut(items: Vec<T>, total: u64) -> Result<Self, ShownError> {
    let shown = items.len() as u64;
    if shown > total {
      return Err(ShownError::MoreThanTotal { shown, total });
    }
    Ok(Shown { items, total })
  }

  /// The items shown.
  pub fn items(&self) -> &[T] {
    &self.items
  }

  /// The items shown, taken out.
  pub fn into_items(self) -> Vec<T> {
    self.items
  }

  /// How many items are shown.
  pub fn shown(&self) -> u64 {
    self.items.len() as u64
  }

  /// How many items the whole list has.
  pub fn total(&self) -> u64 {
    self.total
  }

  /// True when the whole list has no item, so the answer left none out.
  pub fn is_empty(&self) -> bool {
    self.total == 0
  }

  /// How many items were left out.
  pub fn omitted(&self) -> u64 {
    // INVARIANT: every constructor keeps shown <= total.
    self.total.saturating_sub(self.shown())
  }

  /// Whether nothing was left out.
  pub fn is_whole(&self) -> bool {
    self.omitted() == 0
  }
}

impl<T> Default for Shown<T> {
  fn default() -> Self {
    Shown::all(Vec::new())
  }
}

impl<T: Serialize> Serialize for Shown<T> {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    let mut state = serializer.serialize_struct("Shown", 3)?;
    state.serialize_field("shown", &self.shown())?;
    state.serialize_field("total", &self.total)?;
    state.serialize_field("items", &self.items)?;
    state.end()
  }
}

/// A list on the wire: its first items that fit the budget, and the length
/// of the whole list. Its schema is the schema of a [`Shown`], so the
/// words on a field of a tool's answer come from one home.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct WireShown<T> {
  /// How many items are shown.
  shown: u64,
  /// How many items the whole list has. When it is more than shown, the
  /// rest were left out to fit the budget.
  total: u64,
  /// The items shown, from the front of the list.
  items: Vec<T>,
}

impl<T: JsonSchema> JsonSchema for Shown<T> {
  fn schema_name() -> Cow<'static, str> {
    WireShown::<T>::schema_name()
  }

  fn json_schema(generator: &mut SchemaGenerator) -> Schema {
    WireShown::<T>::json_schema(generator)
  }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Shown<T> {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let wire = WireShown::<T>::deserialize(deserializer)?;
    let carried = wire.items.len() as u64;
    if wire.shown != carried {
      return Err(serde::de::Error::custom(ShownError::CountMismatch {
        said: wire.shown,
        carried,
      }));
    }
    Shown::cut(wire.items, wire.total).map_err(serde::de::Error::custom)
  }
}

/// Why a list could not be fit to a budget.
#[derive(Debug, thiserror::Error)]
pub enum FitError {
  /// An item could not be put on the wire.
  #[error(transparent)]
  Encode(#[from] EncodeError),
  /// The list has more items than its total.
  #[error(transparent)]
  Shown(#[from] ShownError),
  /// The bytes given leave no room for the list's frame.
  #[error("{bytes} bytes leave no room for the frame of a list, which takes {frame}")]
  NoRoom {
    /// The bytes given.
    bytes: usize,
    /// The bytes that the frame takes.
    frame: usize,
  },
  /// The answer, with its lists empty, does not fit the budget.
  #[error("the answer with no items takes {frame} bytes, and the budget is {budget}")]
  AnswerNoRoom {
    /// The bytes that the answer takes with its lists empty.
    frame: usize,
    /// The budget's bytes.
    budget: usize,
  },
}

/// Takes items from the front of the list while the `Shown`'s JSON stays
/// within the budget. What does not fit is left out, and `total` counts it.
pub fn fit<T: Serialize>(items: Vec<T>, budget: Budget) -> Result<Shown<T>, FitError> {
  let total = items.len() as u64;
  fit_within(items, total, budget.room())
}

/// The bytes that the JSON of a `Shown` with no items takes, for a list of
/// `total`. `shown` is measured as wide as `total`, because it is never
/// more, so the frame is never smaller than it will be.
pub fn frame_len(total: u64) -> usize {
  format!("{{\"shown\":{total},\"total\":{total},\"items\":[]}}").len()
}

/// Takes items from the front of `items`, the first of a list of `total`,
/// while the `Shown`'s JSON, its frame included, stays within `bytes`. What
/// does not fit is left out, and `total` counts it. An answer whose lists
/// share its budget gives each list the bytes that are left. Bytes below
/// the frame get [`FitError::NoRoom`], never a `Shown` over its bytes.
pub fn fit_within<T: Serialize>(
  items: Vec<T>,
  total: u64,
  bytes: usize,
) -> Result<Shown<T>, FitError> {
  let shown = items.len() as u64;
  if shown > total {
    return Err(ShownError::MoreThanTotal { shown, total }.into());
  }
  let frame = frame_len(total);
  if bytes < frame {
    return Err(FitError::NoRoom { bytes, frame });
  }
  let room = bytes - frame;
  let mut list = ListBytes::default();
  let mut taken = Vec::new();
  for item in items {
    let len = size(&item)?;
    if list.with(len) > room {
      break;
    }
    list.push(len);
    taken.push(item);
  }
  // INVARIANT: `taken` is a prefix of the items, and the caller gives at most
  // `total` items, so it holds at most `total`.
  Ok(Shown {
    items: taken,
    total,
  })
}

/// The bytes that the items of a JSON list take on the wire, with a comma
/// between each two, as items come in or go. It is the one count of a
/// list's items: [`fit_within`], a view's lines (`model::lines`), and the
/// host's list of several parts each count with it, so they agree on what
/// fits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListBytes {
  /// How many items the list holds.
  count: usize,
  /// The bytes of the items, with no comma.
  sum: usize,
}

impl ListBytes {
  /// The count of a list of items of `sizes` bytes.
  pub fn of(sizes: &[usize]) -> ListBytes {
    sizes.iter().fold(ListBytes::default(), |mut list, &size| {
      list.push(size);
      list
    })
  }

  /// The bytes that the items take, with their commas.
  pub fn bytes(self) -> usize {
    self.sum.saturating_add(self.count.saturating_sub(1))
  }

  /// The bytes that the items would take with one more item of `size`
  /// bytes at either end: a comma comes with it after the first item.
  pub fn with(self, size: usize) -> usize {
    let comma = usize::from(self.count > 0);
    self.bytes().saturating_add(comma).saturating_add(size)
  }

  /// Adds an item of `size` bytes.
  pub fn push(&mut self, size: usize) {
    self.count = self.count.saturating_add(1);
    self.sum = self.sum.saturating_add(size);
  }

  /// Takes out an item of `size` bytes.
  pub fn pop(&mut self, size: usize) {
    self.count = self.count.saturating_sub(1);
    self.sum = self.sum.saturating_sub(size);
  }
}

/// The bytes that the value takes on the wire, as compact JSON.
pub fn size<T: Serialize>(value: &T) -> Result<usize, EncodeError> {
  Ok(serde_json::to_vec(value).map_err(EncodeError::from)?.len())
}

/// The bytes that the budget leaves after the answer with its lists empty.
/// A frame over the budget gets [`FitError::AnswerNoRoom`].
pub fn free<T: Serialize>(answer: &T, budget: Budget) -> Result<usize, FitError> {
  let frame = size(answer)?;
  let budget = budget.room();
  budget
    .checked_sub(frame)
    .ok_or(FitError::AnswerNoRoom { frame, budget })
}

/// The first of `items`, of a list of `total`, that fit the list's place in
/// the answer and the bytes that are free. The answer was measured with this
/// list empty, so the list may take that place and the free bytes, and the
/// bytes that it takes are no longer free. A list that gets no room shows
/// none of its items, and says how many it has.
pub fn take<T: Serialize>(
  items: Vec<T>,
  total: u64,
  free: &mut usize,
) -> Result<Shown<T>, FitError> {
  let empty = Shown::<T>::cut(Vec::new(), total)?;
  let place = size(&empty)?.saturating_add(*free);
  let shown = match fit_within(items, total, place) {
    Ok(shown) => shown,
    Err(FitError::NoRoom { .. }) => empty,
    Err(error) => return Err(error),
  };
  *free = place.saturating_sub(size(&shown)?);
  Ok(shown)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn all_shows_the_whole_list() {
    let items = vec![1u64, 2, 3];
    let shown = Shown::all(items.clone());
    assert_eq!(shown.shown(), items.len() as u64);
    assert_eq!(shown.total(), items.len() as u64);
    assert!(shown.is_whole());
  }

  #[test]
  fn cut_refuses_more_items_than_the_total() {
    let items = vec![1u64, 2, 3];
    let total = items.len() as u64 - 1;
    assert!(matches!(
      Shown::cut(items, total),
      Err(ShownError::MoreThanTotal { .. })
    ));
  }

  #[test]
  fn the_wire_says_shown_and_total_first() {
    let items = vec![7u64];
    let total = 3;
    let shown = Shown::cut(items.clone(), total).unwrap();
    let json = serde_json::to_string(&shown).unwrap();
    assert_eq!(json, r#"{"shown":1,"total":3,"items":[7]}"#);
    let back: Shown<u64> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, shown);
    assert_eq!(back.omitted(), total - items.len() as u64);
  }

  #[test]
  fn a_wire_shown_that_does_not_add_up_is_refused() {
    let bad = [
      r#"{"shown":2,"total":3,"items":[7]}"#,
      r#"{"shown":1,"total":0,"items":[7]}"#,
      r#"{"shown":1,"total":3,"items":[7],"more":true}"#,
      r#"{"total":3,"items":[7]}"#,
    ];
    for wire in bad {
      assert!(
        serde_json::from_str::<Shown<u64>>(wire).is_err(),
        "{wire} was taken"
      );
    }
  }

  #[test]
  fn fit_never_goes_over_the_budget_and_never_hides_a_cut() {
    let items: Vec<String> = (0..500).map(|n| "x".repeat(n % 37)).collect();
    let budgets = [
      Budget::MIN,
      Budget::DEFAULT,
      Budget::new(Budget::DEFAULT.bytes() * 3).unwrap(),
    ];
    for budget in budgets {
      let shown = fit(items.clone(), budget).unwrap();
      let len = serde_json::to_vec(&shown).unwrap().len();
      assert!(
        len <= budget.bytes() as usize,
        "{len} bytes went over a budget of {}",
        budget.bytes()
      );
      assert_eq!(shown.total(), items.len() as u64, "the cut was hidden");
      assert_eq!(
        shown.items(),
        &items[..shown.items().len()],
        "the items shown are not the first ones"
      );
      assert!(
        !shown.is_whole(),
        "the test list should not fit {} bytes",
        budget.bytes()
      );
    }
  }

  #[test]
  fn fit_takes_every_item_that_fits_to_the_last_byte() {
    // Fewer than 10 items, so `shown` is as wide as `total`, and the frame
    // that fit counts is the frame on the wire. Each item is a part of the
    // smallest budget, so the first counts give budgets below it, and the
    // later ones budgets in range.
    let step = Budget::MIN.bytes() as usize / 4;
    let items: Vec<String> = (1..10).map(|n| "x".repeat(n * step)).collect();
    let total = items.len() as u64;
    let mut tried = 0;
    for count in 1..=items.len() {
      let exact = Shown::cut(items[..count].to_vec(), total).unwrap();
      let bytes = serde_json::to_vec(&exact).unwrap().len();
      let Ok(budget) = Budget::new(u32::try_from(bytes).unwrap()) else {
        continue;
      };
      let shown = fit(items.clone(), budget).unwrap();
      assert_eq!(
        shown.items().len(),
        count,
        "a budget of exactly {bytes} bytes did not take {count} items"
      );
      tried += 1;
    }
    assert!(
      tried > 0,
      "no count gave a budget in range, so nothing was tried"
    );
  }

  #[test]
  fn fit_keeps_a_list_that_fits_whole() {
    let items = vec![1u64, 2, 3];
    let shown = fit(items.clone(), Budget::DEFAULT).unwrap();
    assert!(shown.is_whole());
    assert_eq!(shown.into_items(), items);
  }

  #[test]
  fn fit_within_stays_within_its_bytes_when_the_total_is_wider() {
    // One long item, then short ones, of a far longer list. Each limit is
    // the exact size of a view of the first items, so a frame measured with
    // the count of the items, not the real total, would go over it.
    let mut items = vec!["x".repeat(Budget::MIN.bytes() as usize)];
    items.extend(std::iter::repeat_n("x".to_owned(), 8));
    let total = u64::from(u32::MAX);
    for count in 1..=items.len() {
      let exact = Shown::cut(items[..count].to_vec(), total).unwrap();
      let bytes = serde_json::to_vec(&exact).unwrap().len();
      let shown = fit_within(items.clone(), total, bytes).unwrap();
      let len = serde_json::to_vec(&shown).unwrap().len();
      assert!(len <= bytes, "{len} bytes went over a limit of {bytes}");
      assert_eq!(shown.total(), total, "the real total was lost");
      assert_eq!(shown.items(), &items[..shown.items().len()]);
    }
  }

  #[test]
  fn fit_within_refuses_more_items_than_the_total() {
    let items = vec![1u64, 2, 3];
    let total = items.len() as u64 - 1;
    assert!(matches!(
      fit_within(items, total, usize::MAX),
      Err(FitError::Shown(ShownError::MoreThanTotal { .. }))
    ));
  }

  #[test]
  fn fit_within_counts_its_frame_and_refuses_bytes_below_it() {
    let items = vec![1u64, 2, 3];
    let total = items.len() as u64;
    let frame = frame_len(total);
    assert!(matches!(
      fit_within(items.clone(), total, frame - 1),
      Err(FitError::NoRoom { .. })
    ));

    let none = fit_within(items.clone(), total, frame).unwrap();
    assert_eq!(none.shown(), 0);
    assert!(serde_json::to_vec(&none).unwrap().len() <= frame);

    let whole = serde_json::to_vec(&Shown::all(items.clone()))
      .unwrap()
      .len();
    let all = fit_within(items.clone(), total, whole).unwrap();
    assert!(all.is_whole());
    let short = fit_within(items, total, whole - 1).unwrap();
    assert!(!short.is_whole());
  }

  #[test]
  fn an_item_larger_than_the_budget_is_counted_and_not_shown() {
    let big = "x".repeat(Budget::MIN.bytes() as usize);
    let shown = fit(vec![big], Budget::MIN).unwrap();
    assert_eq!(shown.shown(), 0);
    assert_eq!(shown.omitted(), shown.total());
  }

  // AT-81f8306a.159: ListBytes is the one count of a list's items (I064ab33
  // and I25b57ab): each item's bytes and a comma between each two, as items
  // come in or go, which is what the list's JSON takes.
  #[test]
  fn a_list_s_items_take_their_bytes_and_a_comma_between_each_two() {
    let items = ["a", "bb", "ccc"];
    let sizes: Vec<usize> = items.iter().map(|item| size(item).unwrap()).collect();
    let json = |count: usize| serde_json::to_vec(&items[..count]).unwrap().len() - "[]".len();
    let mut list = ListBytes::default();
    assert_eq!(list.bytes(), json(0));
    for (count, &item) in sizes.iter().enumerate() {
      assert_eq!(list.with(item), json(count + 1));
      list.push(item);
      assert_eq!(list.bytes(), json(count + 1));
    }
    assert_eq!(ListBytes::of(&sizes), list);
    list.pop(sizes[2]);
    assert_eq!(list.bytes(), json(2));
  }

  /// The acceptance test AT-0d4c4793.4, for AC-0d4c4793.1 (Id5e5e97):
  /// a list's schema names the fields that its wire form has, in
  /// the same order, each with a description, so a tool's words on a list
  /// say what the wire gives.
  #[test]
  fn a_list_s_schema_names_the_fields_of_its_wire_form_in_order() {
    let wire = serde_json::to_value(Shown::cut(vec![1u64], 2).unwrap()).unwrap();
    let schema = crate::wire::schema::schema_of::<Shown<u64>>();
    let fields = schema["properties"].as_object().unwrap();
    let named: Vec<&String> = fields.keys().collect();
    let given: Vec<&String> = wire.as_object().unwrap().keys().collect();
    assert_eq!(named, given);
    for (name, field) in fields {
      let doc = field["description"].as_str().unwrap_or_default();
      assert!(!doc.is_empty(), "{name} has no description");
    }
  }
}
