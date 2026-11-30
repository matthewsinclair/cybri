//! A time's one text form on the wire: RFC 3339 in UTC, with exactly three
//! fraction digits and a Z, eg [`EXAMPLE`]. The Core reads it as it is, and
//! it sorts as text. A time has no other text form, so each instant has one
//! text.
//!
//! The form holds the years of `YEARS`. A time outside them is never
//! written, and no text reads as one. Unix time has no leap second, so
//! `:60` is refused.

use std::ops::RangeInclusive;

/// A time in its one text form.
pub const EXAMPLE: &str = "2026-11-27T16:54:29.552Z";

/// The years that the form holds: four digits each.
pub(crate) const YEARS: RangeInclusive<i64> = 0..=9999;

const MS_PER_SECOND: i64 = 1000;
const MS_PER_MINUTE: i64 = 60 * MS_PER_SECOND;
const MS_PER_HOUR: i64 = 60 * MS_PER_MINUTE;
const MS_PER_DAY: i64 = 24 * MS_PER_HOUR;

/// The text of a time, given as milliseconds since 1970-01-01 00:00:00 UTC.
/// `None` when its year is outside [`YEARS`].
pub(crate) fn format(unix_ms: i64) -> Option<String> {
  let (year, month, day) = civil_from_days(unix_ms.div_euclid(MS_PER_DAY));
  if !YEARS.contains(&year) {
    return None;
  }
  let in_day = unix_ms.rem_euclid(MS_PER_DAY);
  let hour = in_day / MS_PER_HOUR;
  let minute = in_day % MS_PER_HOUR / MS_PER_MINUTE;
  let second = in_day % MS_PER_MINUTE / MS_PER_SECOND;
  let milli = in_day % MS_PER_SECOND;
  Some(format!(
    "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}Z"
  ))
}

/// The milliseconds since 1970-01-01 00:00:00 UTC of a time in its one text
/// form. `None` for any other text.
pub(crate) fn parse(text: &str) -> Option<i64> {
  let bytes = text.as_bytes();
  if bytes.len() != EXAMPLE.len() {
    return None;
  }
  // The separators stand where they stand in the example.
  let separators_match = EXAMPLE
    .bytes()
    .zip(bytes)
    .all(|(want, &got)| want.is_ascii_digit() || want == got);
  if !separators_match {
    return None;
  }
  let year = digits(bytes, 0, 4)?;
  let month = digits(bytes, 5, 2)?;
  let day = digits(bytes, 8, 2)?;
  let hour = digits(bytes, 11, 2)?;
  let minute = digits(bytes, 14, 2)?;
  let second = digits(bytes, 17, 2)?;
  let milli = digits(bytes, 20, 3)?;
  let valid = (1..=12).contains(&month)
    && (1..=days_in_month(year, month)).contains(&day)
    && hour < 24
    && minute < 60
    && second < 60;
  if !valid {
    return None;
  }
  Some(
    days_from_civil(year, month, day) * MS_PER_DAY
      + hour * MS_PER_HOUR
      + minute * MS_PER_MINUTE
      + second * MS_PER_SECOND
      + milli,
  )
}

/// The number written in `len` decimal digits from `start`, if they are all
/// digits.
fn digits(bytes: &[u8], start: usize, len: usize) -> Option<i64> {
  bytes
    .get(start..start + len)?
    .iter()
    .try_fold(0, |number, &b| {
      b.is_ascii_digit()
        .then(|| number * 10 + i64::from(b - b'0'))
    })
}

fn is_leap(year: i64) -> bool {
  year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
  match month {
    1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
    4 | 6 | 9 | 11 => 30,
    2 if is_leap(year) => 29,
    2 => 28,
    _ => 0,
  }
}

// The two functions below are Howard Hinnant's days_from_civil and
// civil_from_days, for the proleptic Gregorian calendar. An era is 400
// years, which is 146097 days, and 1970-01-01 is day 719468 from 0000-03-01.
const DAYS_PER_ERA: i64 = 146_097;
const EPOCH_FROM_0000_03_01: i64 = 719_468;

/// The days since 1970-01-01 of a date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
  let year = if month <= 2 { year - 1 } else { year };
  let era = year.div_euclid(400);
  let year_of_era = year.rem_euclid(400);
  let month_from_march = if month > 2 { month - 3 } else { month + 9 };
  let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
  let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
  era * DAYS_PER_ERA + day_of_era - EPOCH_FROM_0000_03_01
}

/// The date of a number of days since 1970-01-01, as year, month, and day.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
  let days = days + EPOCH_FROM_0000_03_01;
  let era = days.div_euclid(DAYS_PER_ERA);
  let day_of_era = days.rem_euclid(DAYS_PER_ERA);
  let year_of_era =
    (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
  let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
  let month_from_march = (5 * day_of_year + 2) / 153;
  let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
  let month = if month_from_march < 10 {
    month_from_march + 3
  } else {
    month_from_march - 9
  };
  let year = year_of_era + era * 400 + i64::from(month <= 2);
  (year, month, day)
}

#[cfg(test)]
mod tests {
  use super::*;

  const FIRST: &str = "0000-01-01T00:00:00.000Z";
  const LAST: &str = "9999-12-31T23:59:59.999Z";

  #[test]
  fn the_epoch_and_the_example_read_and_write_back() {
    assert_eq!(parse("1970-01-01T00:00:00.000Z"), Some(0));
    assert_eq!(format(0).as_deref(), Some("1970-01-01T00:00:00.000Z"));
    assert_eq!(
      format(-1).as_deref(),
      Some("1969-12-31T23:59:59.999Z"),
      "a time before 1970 is wrong"
    );
    let example = parse(EXAMPLE).unwrap();
    assert_eq!(format(example).as_deref(), Some(EXAMPLE));
  }

  #[test]
  fn every_time_in_range_writes_and_reads_back() {
    let first = parse(FIRST).unwrap();
    let last = parse(LAST).unwrap();
    assert_eq!(format(first).as_deref(), Some(FIRST));
    assert_eq!(format(last).as_deref(), Some(LAST));
    // A step that is not a whole number of days or seconds, so that the
    // sweep falls on many days, months, and times of day. Leap days have a
    // test of their own.
    let step = MS_PER_DAY * 29 + MS_PER_HOUR * 5 + MS_PER_MINUTE * 3 + MS_PER_SECOND * 7 + 1;
    let mut unix_ms = first;
    while unix_ms <= last {
      let text = format(unix_ms).unwrap();
      assert_eq!(parse(&text), Some(unix_ms), "{text}");
      unix_ms += step;
    }
  }

  #[test]
  fn a_time_outside_the_years_of_the_form_is_never_written() {
    assert_eq!(format(parse(FIRST).unwrap() - 1), None);
    assert_eq!(format(parse(LAST).unwrap() + 1), None);
    assert_eq!(format(i64::MIN), None);
    assert_eq!(format(i64::MAX), None);
  }

  #[test]
  fn leap_days_are_kept_and_false_ones_are_refused() {
    for good in ["2024-02-29T12:00:00.000Z", "2000-02-29T00:00:00.000Z"] {
      let unix_ms = parse(good).unwrap();
      assert_eq!(format(unix_ms).as_deref(), Some(good));
    }
    for bad in ["2023-02-29T12:00:00.000Z", "1900-02-29T12:00:00.000Z"] {
      assert_eq!(parse(bad), None, "{bad} was taken");
    }
  }

  #[test]
  fn every_other_form_is_refused() {
    let bad = [
      "2016-12-31T23:59:60.000Z",
      "2026-11-27T16:54:29Z",
      "2026-11-27T16:54:29.55Z",
      "2026-11-27T16:54:29.552000Z",
      "2026-11-27T16:54:29.552+00:00",
      "2026-11-27T16:54:29.552z",
      "2026-11-27t16:54:29.552Z",
      "2026-11-27 16:54:29.552Z",
      "2026-13-27T16:54:29.552Z",
      "2026-11-31T16:54:29.552Z",
      "2026-11-27T24:00:00.000Z",
      "2026-11-27T16:60:29.552Z",
      "+2026-11-27T16:54:29.552Z",
      "2026-1-27T16:54:29.5520Z",
      " 2026-11-27T16:54:29.552Z",
      "",
    ];
    for text in bad {
      assert_eq!(parse(text), None, "{text:?} was taken");
    }
  }
}
