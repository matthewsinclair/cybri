use serde_json::json;

use super::*;

// AT-81f8306a.11: an option's name, each type of argument, and a value keep
// their rules, and each type has its form on the wire (C1, C19).
#[test]
fn an_option_s_name_each_type_and_a_value_keep_their_rules_and_their_forms() {
  for name in ["-v", "--jobs", "--filter-tags", "-x1", "--2nd"] {
    assert_eq!(OptionName::parse(name).unwrap().as_str(), name);
  }
  let long = format!("--{}", "x".repeat(OptionName::MAX - 1));
  for name in [
    "",
    "-",
    "--",
    "---x",
    "x",
    "--x=1",
    "--x y",
    "--x_y",
    long.as_str(),
  ] {
    assert!(OptionName::parse(name).is_err(), "{name:?}");
  }

  let choice = |values: &[&str]| ArgType::Choice(values.iter().map(|v| (*v).to_owned()).collect());
  for fits in [
    choice(&["unit", "smoke"]),
    ArgType::Text(1),
    ArgType::Count(1, 1),
    ArgType::File(()),
  ] {
    assert_eq!(fits.check(), Ok(()), "{fits:?}");
  }
  assert_eq!(choice(&[]).check(), Err(ShapeError::ChoiceEmpty));
  assert_eq!(
    choice(&["-a"]).check(),
    Err(ShapeError::ChoiceValue {
      value: "-a".to_owned(),
    })
  );
  assert_eq!(ArgType::Text(0).check(), Err(ShapeError::TextZero));
  assert_eq!(
    ArgType::Count(2, 1).check(),
    Err(ShapeError::CountRange { lo: 2, hi: 1 })
  );

  for (kind, wire) in [
    (choice(&["b", "a"]), json!({"choice": ["a", "b"]})),
    (ArgType::Text(64), json!({"text": 64})),
    (ArgType::Count(1, 64), json!({"count": [1, 64]})),
    (ArgType::File(()), json!({"file": null})),
  ] {
    assert_eq!(serde_json::to_value(&kind).unwrap(), wire);
    assert_eq!(serde_json::from_value::<ArgType>(wire).unwrap(), kind);
  }

  let over = "x".repeat(CHOICE_MAX + 1);
  for value in ["unit", "src/lib.rs", "a b"] {
    assert!(is_value(value, CHOICE_MAX), "{value:?}");
  }
  for value in [
    "",
    "-x",
    "a\nb",
    "a\tb",
    "a\u{202e}b",
    "a\u{1b}[31mb",
    over.as_str(),
  ] {
    assert!(!is_value(value, CHOICE_MAX), "{value:?}");
  }
}
