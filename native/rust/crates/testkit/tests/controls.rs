//! `AT-cd852ce1.1` / `AC-cd852ce1.1`: the controls for the sweep's checks.
//! Each test plants a small crate in cargo's temporary directory for this
//! target, runs one check on it, and asserts the exact list that the check
//! finds.

use std::fs;
use std::path::{Path, PathBuf};

/// The manifest of each planted crate: discovery off, and one declared suite.
const MANIFEST: &str = r#"
[package]
name = "planted"
autotests = false

[[test]]
name = "suite"
path = "tests/suite.rs"
"#;

/// A new crate in a directory of its own, named for the control. It holds the
/// manifest, and each file given by its path in the crate and its text.
fn planted(control: &str, files: &[(&str, &str)]) -> PathBuf {
  let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
    .join("controls")
    .join(control);
  if dir.exists() {
    fs::remove_dir_all(&dir).expect("remove the crate that an earlier run planted");
  }
  write(&dir.join("Cargo.toml"), MANIFEST);
  for (path, text) in files {
    write(&dir.join(path), text);
  }
  dir
}

/// Write the text to the path, and make the directories above it first. A
/// failure fails the control.
fn write(path: &Path, text: &str) {
  if let Some(parent) = path.parent() {
    fs::create_dir_all(parent).expect("make the directories of a planted file");
  }
  fs::write(path, text).expect("write a planted file");
}

#[test]
fn a_path_line_with_no_mod_item_after_it_is_an_orphan() {
  let suite = "#[path = \"stray.rs\"]\nfn stray() {}\n";
  let files = [("tests/suite.rs", suite), ("tests/stray.rs", "")];
  let dir = planted("path-without-mod", &files);
  assert_eq!(
    testkit::orphan_test_files(&dir),
    ["stray.rs"].map(String::from)
  );
}

#[test]
fn a_main_in_a_test_directory_that_nothing_declares_is_an_orphan() {
  let files = [("tests/suite.rs", ""), ("tests/cli/main.rs", "")];
  let dir = planted("undeclared-main", &files);
  assert_eq!(
    testkit::orphan_test_files(&dir),
    ["cli/main.rs"].map(String::from)
  );
}

#[test]
fn a_main_in_a_test_directory_that_the_suite_declares_is_compiled() {
  let suite = "#[path = \"cli/main.rs\"]\nmod cli;\n";
  let files = [("tests/suite.rs", suite), ("tests/cli/main.rs", "")];
  let dir = planted("declared-main", &files);
  assert_eq!(testkit::orphan_test_files(&dir), Vec::<String>::new());
}
