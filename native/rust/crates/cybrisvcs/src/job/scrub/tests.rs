//! The scrubber's tests: each form of a value, across chunks of any size.

use std::fs;

use super::*;
use crate::job::testdir::TestDir;

/// A value with bytes that each form writes in its own way.
const VALUE: &str = "p@ss w0rd/\"quoted\" & more=than+thirty-two";

/// The forms of `value` that the scrubber's page names, each in a sentence.
fn printed(value: &str) -> Vec<String> {
  let json_once = in_json(value);
  let mut forms = vec![
    value.to_owned(),
    value[..PREFIX_MIN].to_owned(),
    in_json(&json_once),
    json_once,
    in_url(value.as_bytes(), "%20", true),
    in_url(value.as_bytes(), "+", false),
  ];
  for head in ["", "x", "xy"] {
    let longer = format!("{head}{value}tail");
    forms.push(STANDARD_NO_PAD.encode(&longer));
    forms.push(URL_SAFE_NO_PAD.encode(&longer));
  }
  forms
}

fn scrubber() -> Scrubber {
  let name = SecretName::parse("api").unwrap();
  Scrubber::new([(&name, VALUE.as_bytes())])
}

/// True if a part of `text` of at least [`VALUE_MIN`] bytes is a form.
fn holds_a_form(scrubber: &Scrubber, text: &str) -> bool {
  scrubber
    .forms
    .iter()
    .any(|(form, _)| text.as_bytes().windows(form.len()).any(|at| at == form))
}

// AT-81f8306a.99: the scrubber takes each form of a value out of a task's
// output: its bytes, a long start of it, its JSON forms, its URL forms, and
// its base64 in both alphabets at each offset. A match crosses chunks, and
// each one is marked with its secret's name (C21).
#[test]
fn each_form_of_a_value_is_marked_with_its_name_across_chunks_of_any_size() {
  let scrubber = scrubber();
  let text = printed(VALUE)
    .iter()
    .map(|form| format!("printed {form} here\n"))
    .collect::<String>();
  let scrubbed = String::from_utf8(scrubber.scrub(text.as_bytes())).unwrap();
  assert!(!holds_a_form(&scrubber, &scrubbed), "{scrubbed}");
  assert!(!scrubbed.contains(VALUE), "{scrubbed}");
  assert!(
    scrubbed.contains("printed [secret api] here\n"),
    "{scrubbed}"
  );
  assert!(holds_a_form(&scrubber, &text), "the text holds forms");

  let dir = TestDir::new("scrub-chunks");
  let log = dir.path().join("stdout");
  let long = format!("{}{VALUE}\nshort {VALUE}", "y".repeat(64 * 1024 - 3));
  fs::write(&log, &long).unwrap();
  let mut read = Vec::new();
  scrubber
    .read_growing(&log, |piece| read.extend_from_slice(piece))
    .unwrap();
  assert_eq!(read, scrubber.scrub(long.as_bytes()));
  assert!(!String::from_utf8(read).unwrap().contains(VALUE));
  let half = &VALUE[..VALUE.len() / 2];
  fs::write(&log, format!("so far {half}")).unwrap();
  let mut growing = Vec::new();
  scrubber
    .read_growing(&log, |piece| growing.extend_from_slice(piece))
    .unwrap();
  assert_eq!(growing, b"so far ", "half a value is held back");
  fs::write(&log, &long).unwrap();

  scrubber.rewrite(&log).unwrap();
  assert_eq!(fs::read(&log).unwrap(), scrubber.scrub(long.as_bytes()));
}
