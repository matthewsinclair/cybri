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

/// A shape of the tests of the walk: `--jobs` takes a count of 1 to 64,
/// `--mode` fast or slow, and `--verbose` no value, and one or two values
/// are files.
fn walk_shape() -> ArgsShape {
  let option =
    |name: &str, value: Option<ArgType>| (OptionName::parse(name).unwrap(), OptionShape { value });
  ArgsShape {
    options: BTreeMap::from([
      option("--jobs", Some(ArgType::Count(1, 64))),
      option(
        "--mode",
        Some(ArgType::Choice(BTreeSet::from([
          "fast".to_owned(),
          "slow".to_owned(),
        ]))),
      ),
      option("--verbose", None),
    ]),
    values: Some(ValuesShape {
      kind: ArgType::File(()),
      min: 1,
      max: 2,
    }),
  }
}

/// The arguments, as a task gets them.
fn args(words: &[&str]) -> Vec<String> {
  words.iter().map(|word| (*word).to_owned()).collect()
}

// AT-81f8306a.27: the walk of a task's arguments takes each option and each
// value that fits the verb's shape, and gives the first that does not, at
// its index, with why: an argument with - first that is not exactly an
// option, an option whose value is missing or starts with -, a value that
// does not fit its type, a value past the most, and too few values, at the
// count of the arguments (C19).
#[test]
fn the_walk_takes_each_argument_that_fits_and_gives_the_first_that_does_not() {
  let shape = walk_shape();
  for fits in [
    args(&["a.bats"]),
    args(&[
      "--verbose",
      "--verbose",
      "--jobs",
      "4",
      "a.bats",
      "tests/b.bats",
    ]),
    args(&["--mode", "slow", "--jobs", "64", "a.bats"]),
    args(&["--jobs", "1", "a.bats", "--jobs", "10"]),
  ] {
    assert_eq!(shape.admit(&fits), Ok(()), "{fits:?}");
  }

  let misfit = |at, why| Err(ArgsMisfit { at, why });
  for (words, want) in [
    (
      args(&["--x=1", "a.bats"]),
      misfit(0, ArgsWhy::OptionUnknown),
    ),
    (args(&["--", "a.bats"]), misfit(0, ArgsWhy::OptionUnknown)),
    (args(&["-v", "a.bats"]), misfit(0, ArgsWhy::OptionUnknown)),
    (args(&["--x", "--jobs"]), misfit(0, ArgsWhy::OptionUnknown)),
    (
      args(&["a.bats", "--jobs"]),
      misfit(1, ArgsWhy::ValueMissing),
    ),
    (args(&["--jobs", "-4", "a.bats"]), misfit(1, ArgsWhy::Dash)),
    (
      args(&["--jobs", "0", "a.bats"]),
      misfit(1, ArgsWhy::ValueType),
    ),
    (
      args(&["--jobs", "65", "a.bats"]),
      misfit(1, ArgsWhy::ValueType),
    ),
    (
      args(&["--jobs", "065", "a.bats"]),
      misfit(1, ArgsWhy::ValueType),
    ),
    (
      args(&["--jobs", "+4", "a.bats"]),
      misfit(1, ArgsWhy::ValueType),
    ),
    (
      args(&["--mode", "medium", "a.bats"]),
      misfit(1, ArgsWhy::ValueType),
    ),
    (
      args(&["a.bats", "b.bats", "c.bats"]),
      misfit(2, ArgsWhy::TooManyValues),
    ),
  ] {
    assert_eq!(shape.admit(&words), want, "{words:?}");
  }
  for path in [
    "../a.bats",
    "/etc/passwd",
    "a//b.bats",
    "./a.bats",
    "a/",
    "a\tb",
  ] {
    assert_eq!(
      shape.admit(&args(&[path])),
      misfit(0, ArgsWhy::ValueType),
      "{path:?}"
    );
  }
  for words in [args(&[]), args(&["--verbose"]), args(&["--jobs", "2"])] {
    assert_eq!(
      shape.admit(&words),
      misfit(words.len(), ArgsWhy::TooFewValues),
      "{words:?}"
    );
  }

  let none = ArgsShape {
    options: BTreeMap::new(),
    values: None,
  };
  assert_eq!(none.admit(&[]), Ok(()));
  assert_eq!(
    none.admit(&args(&["x"])),
    misfit(0, ArgsWhy::TooManyValues),
    "a verb with no values"
  );
  let text = ArgsShape {
    options: BTreeMap::new(),
    values: Some(ValuesShape {
      kind: ArgType::Text(4),
      min: 0,
      max: 1,
    }),
  };
  assert_eq!(text.admit(&args(&["abcd"])), Ok(()));
  assert_eq!(text.admit(&args(&["abcde"])), misfit(0, ArgsWhy::ValueType));
  assert_eq!(
    serde_json::to_value(ArgsWhy::TooFewValues).unwrap(),
    json!("too_few_values")
  );
}
