//! testkit: the test helpers that the crates' tests share, and the checks that
//! hold the workspace's test layout.
//!
//! [`dir::TestDir`] gives each test a directory of its own, and
//! [`dir::write`] plants a file in it.
//!
//! [`shape`] is the guard of the shape's rules (design section 20): what
//! cybrisvcs's modules model, wire, and lens may name, what counts as I/O in
//! model and wire, and what cywkr's manifest may hold.
//!
//! Each crate turns off cargo's discovery of test targets (`autotests = false`,
//! IN-RS-TEST-003). So a file under `tests/` that no target declares is never
//! compiled, and it says nothing. Each thin binary sets `test = false`, so a
//! test in its source runs nowhere. The checks here make both loud.
//!
//! This crate's suite runs the checks over every member of the workspace, so
//! no other crate needs a call site of its own. The crate is for tests only,
//! and it is never published.

// A check fails by panic, as a test does. So this crate alone allows the panic
// lint that the workspace's `panics` gate denies.
#![allow(clippy::panic)]

pub mod dir;
pub mod shape;

use std::fs;
use std::path::{Path, PathBuf};

/// The text that opens the members array in a workspace manifest.
const MEMBERS_KEY: &str = "members = [";

/// One binary target, as a crate's manifest declares it.
#[derive(Debug, PartialEq, Eq)]
pub struct Bin {
  /// The source of the binary, from its `path` key, when the key is there.
  pub path: Option<String>,
  /// Whether cargo builds a test executable for it. Only `test = false` stops it.
  pub test: bool,
}

/// The directory of the cargo workspace: the nearest directory above this
/// crate whose `Cargo.toml` holds a `[workspace]` table.
pub fn workspace_dir() -> PathBuf {
  let start = Path::new(env!("CARGO_MANIFEST_DIR"));
  for dir in start.ancestors().skip(1) {
    let manifest = dir.join("Cargo.toml");
    if manifest.is_file() && is_workspace_manifest(&read(&manifest)) {
      return dir.to_path_buf();
    }
  }
  panic!("no workspace manifest above {}", start.display());
}

/// The directory of each member crate, in the order that the workspace
/// manifest lists them.
pub fn member_dirs() -> Vec<PathBuf> {
  let root = workspace_dir();
  match members_of(&read(&root.join("Cargo.toml"))) {
    Ok(members) => members.iter().map(|member| root.join(member)).collect(),
    Err(why) => panic!("the workspace manifest in {}: {why}", root.display()),
  }
}

/// Each directory under the workspace's `crates/` that holds a `Cargo.toml`,
/// sorted.
pub fn crate_dirs_on_disk() -> Vec<PathBuf> {
  let mut dirs: Vec<PathBuf> = entries(&workspace_dir().join("crates"))
    .into_iter()
    .filter(|dir| dir.join("Cargo.toml").is_file())
    .collect();
  dirs.sort();
  dirs
}

/// The crate in `crate_dir` turns off cargo's discovery of test targets.
pub fn assert_autotests_off(crate_dir: &Path) {
  let manifest = read(&crate_dir.join("Cargo.toml"));
  assert!(
    autotests_off(&manifest),
    "{} does not set autotests = false (IN-RS-TEST-003)",
    crate_dir.display()
  );
}

/// The test sources under the crate's `tests/` that nothing compiles, sorted.
///
/// The test sources are the files that cargo's discovery would take: each
/// `.rs` file in `tests/`, and each `main.rs` one level down. An orphan is not
/// the root of a test target that the manifest declares, and `tests/suite.rs`
/// does not declare it as a member.
pub fn orphan_test_files(crate_dir: &Path) -> Vec<String> {
  let tests = crate_dir.join("tests");
  if !tests.is_dir() {
    return Vec::new();
  }
  let roots = declared_test_paths(&read(&crate_dir.join("Cargo.toml")));
  let suite_file = tests.join("suite.rs");
  let suite = if suite_file.is_file() {
    read(&suite_file)
  } else {
    String::new()
  };
  orphans(&target_sources(&tests), &roots, &suite)
}

/// Each test source under the crate's `tests/` is compiled. It is the root of
/// a test target that the manifest declares, or a member that `tests/suite.rs`
/// declares with `#[path]`.
pub fn assert_no_orphan_suite_members(crate_dir: &Path) {
  let orphans = orphan_test_files(crate_dir);
  assert!(
    orphans.is_empty(),
    "{}: nothing compiles {orphans:?}. Declare each one in tests/suite.rs, by a \
     #[path] line with a mod item after it, or as the path of a [[test]] target",
    crate_dir.display()
  );
}

/// Each binary of the crate is thin. Its manifest declares it with
/// `test = false`, and its source holds no test and no module.
pub fn assert_bins_hold_no_tests(crate_dir: &Path) {
  let bins = declared_bins(&read(&crate_dir.join("Cargo.toml")));
  for source in bin_sources(crate_dir) {
    let declared = bins
      .iter()
      .find(|bin| bin.path.as_deref() == Some(source.as_str()));
    match declared {
      None => panic!(
        "{}: no [[bin]] with test = false declares the binary {source}",
        crate_dir.display()
      ),
      Some(bin) => assert!(
        !bin.test,
        "{}: the binary {source} must set test = false",
        crate_dir.display()
      ),
    }
    let breaches = thin_breaches(&read(&crate_dir.join(&source)));
    assert!(
      breaches.is_empty(),
      "{}: {source} holds a test or a module, which would run nowhere: {breaches:?}",
      crate_dir.display()
    );
  }
}

/// The sources that cargo takes as binaries of the crate: `src/main.rs`, and
/// the target sources under `src/bin/`. Each path is relative to the crate.
fn bin_sources(crate_dir: &Path) -> Vec<String> {
  let mut sources = Vec::new();
  if crate_dir.join("src/main.rs").is_file() {
    sources.push("src/main.rs".to_string());
  }
  let bin_dir = crate_dir.join("src/bin");
  if bin_dir.is_dir() {
    for name in target_sources(&bin_dir) {
      sources.push(format!("src/bin/{name}"));
    }
  }
  sources.sort();
  sources
}

/// The sources that cargo's discovery takes as targets in a directory such as
/// `src/bin/` or `tests/`: each `.rs` file in it, and each `main.rs` one level
/// down. Each name is relative to the directory, and the list is sorted.
fn target_sources(dir: &Path) -> Vec<String> {
  let mut sources: Vec<String> = entries(dir)
    .iter()
    .filter_map(|path| rust_file_name(path).or_else(|| main_source(path)))
    .collect();
  sources.sort();
  sources
}

/// The name `<dir>/main.rs` for the directory at `path`, when the directory
/// holds a `main.rs`.
fn main_source(path: &Path) -> Option<String> {
  if !path.join("main.rs").is_file() {
    return None;
  }
  let dir = path.file_name()?.to_string_lossy();
  Some(format!("{dir}/main.rs"))
}

/// Whether a manifest is a workspace manifest: one of its lines is `[workspace]`.
fn is_workspace_manifest(manifest: &str) -> bool {
  manifest
    .lines()
    .any(|line| uncommented(line) == "[workspace]")
}

/// The line without its comment, trimmed.
fn uncommented(line: &str) -> &str {
  line.split('#').next().unwrap_or_default().trim()
}

/// The entries of the members array in a workspace manifest, each a path
/// relative to the workspace. Each entry is quoted, and none is a glob.
fn members_of(manifest: &str) -> Result<Vec<String>, String> {
  let mut lines = manifest.lines().map(uncommented);
  let first = lines
    .by_ref()
    .find(|line| line.starts_with(MEMBERS_KEY))
    .ok_or("it has no line that opens `members = [`")?;
  let mut text = first[MEMBERS_KEY.len()..].to_string();
  while !text.contains(']') {
    let next = lines.next().ok_or("its members array is not closed")?;
    text.push(',');
    text.push_str(next);
  }
  let body = text.split(']').next().unwrap_or_default();
  let listed = body
    .split(',')
    .map(str::trim)
    .filter(|entry| !entry.is_empty());
  let mut members = Vec::new();
  for entry in listed {
    let Some(member) = entry
      .strip_prefix('"')
      .and_then(|text| text.strip_suffix('"'))
    else {
      return Err(format!("its members entry {entry} is not a quoted path"));
    };
    if member.contains('*') {
      return Err(format!(
        "its member {member} is a glob, and each member is listed by name"
      ));
    }
    members.push(member.to_string());
  }
  if members.is_empty() {
    return Err("its members array is empty".to_string());
  }
  Ok(members)
}

/// The `path` of each `[[test]]` target that a crate's manifest declares.
fn declared_test_paths(manifest: &str) -> Vec<String> {
  tables(manifest, "[[test]]")
    .iter()
    .filter_map(|table| value_of(table, "path"))
    .collect()
}

/// Each binary target that a crate's manifest declares.
fn declared_bins(manifest: &str) -> Vec<Bin> {
  tables(manifest, "[[bin]]")
    .iter()
    .map(|table| Bin {
      path: value_of(table, "path"),
      test: value_of(table, "test").as_deref() != Some("false"),
    })
    .collect()
}

/// Whether the `[package]` table of a manifest sets `autotests = false`.
fn autotests_off(manifest: &str) -> bool {
  tables(manifest, "[package]")
    .iter()
    .any(|table| value_of(table, "autotests").as_deref() == Some("false"))
}

/// A table's header in one form: its brackets, and the name inside them
/// with its spaces trimmed, eg `[ features ]` as `[features]` and
/// `[[ bin ]]` as `[[bin]]`. Nothing for a line that is no header.
fn header(line: &str) -> Option<String> {
  let line = uncommented(line);
  let (open, close) = if line.starts_with("[[") {
    ("[[", "]]")
  } else {
    ("[", "]")
  };
  let name = line.strip_prefix(open)?.strip_suffix(close)?.trim();
  Some(format!("{open}{name}{close}"))
}

/// Each table of a manifest, in order: its header, in the form that
/// [`header`] gives, and its lines, with comments removed. The lines before
/// the first header are in no table. It is the one walk of a manifest's
/// tables.
fn sections(manifest: &str) -> Vec<(String, Vec<&str>)> {
  let mut found: Vec<(String, Vec<&str>)> = Vec::new();
  for line in manifest.lines() {
    if let Some(name) = header(line) {
      found.push((name, Vec::new()));
    } else if let Some((_, lines)) = found.last_mut() {
      lines.push(uncommented(line));
    }
  }
  found
}

/// The lines of each table with the given header, with comments removed.
fn tables<'a>(manifest: &'a str, wanted: &str) -> Vec<Vec<&'a str>> {
  sections(manifest)
    .into_iter()
    .filter(|(name, _)| name == wanted)
    .map(|(_, lines)| lines)
    .collect()
}

/// The value of `key = value` among a table's lines, without its quotes.
fn value_of(table: &[&str], key: &str) -> Option<String> {
  table.iter().find_map(|line| {
    let (name, value) = line.split_once('=')?;
    (name.trim() == key).then(|| value.trim().trim_matches('"').to_string())
  })
}

/// The test sources that nothing compiles. No declared test target has the
/// source as its root, and the suite does not declare it as a member.
fn orphans(sources: &[String], roots: &[String], suite: &str) -> Vec<String> {
  sources
    .iter()
    .filter(|name| !roots.contains(&format!("tests/{name}")) && !declares_member(suite, name))
    .cloned()
    .collect()
}

/// Whether the suite declares the source `name` as a member: a line
/// `#[path = "<name>"]`, and after it a module item that ends in `;`. Blank
/// lines, comment lines, and other attribute lines can come between the two.
fn declares_member(suite: &str, name: &str) -> bool {
  let member = format!("#[path = \"{name}\"]");
  let lines: Vec<&str> = suite.lines().map(str::trim).collect();
  lines.iter().enumerate().any(|(index, line)| {
    *line == member && next_item(&lines[index + 1..]).is_some_and(is_module_item)
  })
}

/// The first line that is not blank, a comment, or an attribute. An attribute
/// above these lines applies to the item on that line.
fn next_item<'a>(lines: &[&'a str]) -> Option<&'a str> {
  lines.iter().find(|line| !is_between(line)).copied()
}

/// Whether a line can come between an attribute and its item: a blank line, a
/// comment, or another attribute.
fn is_between(line: &str) -> bool {
  line.is_empty() || line.starts_with("//") || line.starts_with("#[")
}

/// Whether a line declares a module whose source is a file: `mod <ident>;`,
/// with or without a visibility, and with or without a comment after it.
fn is_module_item(line: &str) -> bool {
  let code = line.split("//").next().unwrap_or_default().trim_end();
  is_module(code) && code.ends_with(';')
}

/// Each line of a binary's source that holds a test or a module, with its
/// number. A comment line is skipped.
fn thin_breaches(source: &str) -> Vec<String> {
  source
    .lines()
    .enumerate()
    .filter(|(_, line)| {
      let code = line.trim_start();
      !code.starts_with("//") && (is_test_attribute(code) || is_module(code))
    })
    .map(|(index, line)| format!("{}: {}", index + 1, line.trim()))
    .collect()
}

/// Whether a line is a test attribute: `#[test]`, the attribute of a test
/// macro such as `#[tokio::test]`, or a `cfg` that names `test`.
fn is_test_attribute(code: &str) -> bool {
  let attribute = code.starts_with("#[");
  let test_macro = code.trim_end().ends_with("test]");
  let test_cfg = code.starts_with("#[cfg") && code.contains("test");
  attribute && (test_macro || test_cfg)
}

/// Whether a line declares a module.
fn is_module(code: &str) -> bool {
  let code = code
    .strip_prefix("pub(crate) ")
    .or_else(|| code.strip_prefix("pub "))
    .unwrap_or(code);
  code.starts_with("mod ")
}

/// The text of a file. A file that cannot be read fails the check.
fn read(path: &Path) -> String {
  match fs::read_to_string(path) {
    Ok(text) => text,
    Err(err) => panic!("cannot read {}: {err}", path.display()),
  }
}

/// The entries of a directory. A directory that cannot be listed fails the
/// check.
fn entries(dir: &Path) -> Vec<PathBuf> {
  let listing = match fs::read_dir(dir) {
    Ok(listing) => listing,
    Err(err) => panic!("cannot list {}: {err}", dir.display()),
  };
  listing
    .map(|entry| match entry {
      Ok(entry) => entry.path(),
      Err(err) => panic!("cannot read an entry of {}: {err}", dir.display()),
    })
    .collect()
}

/// The file name of a `.rs` file, or nothing for any other entry.
fn rust_file_name(path: &Path) -> Option<String> {
  let is_rust = path.is_file() && path.extension().is_some_and(|ext| ext == "rs");
  let name = path.file_name()?.to_string_lossy().into_owned();
  is_rust.then_some(name)
}

#[cfg(test)]
mod tests {
  use super::*;

  const WORKSPACE: &str = r#"
[workspace]
resolver = "3"
# Each member is named.
members = [
  "crates/a",
  "crates/b", # the second
]
"#;

  const CRATE: &str = r#"
[package]
name = "a"
autotests = false

[[bin]]
name = "a"
path = "src/main.rs"
test = false

[[test]]
name = "suite"
path = "tests/suite.rs"
"#;

  #[test]
  fn the_members_come_from_the_array() {
    let expected = vec!["crates/a".to_string(), "crates/b".to_string()];
    assert_eq!(members_of(WORKSPACE), Ok(expected));
    assert_eq!(
      members_of("members = [\"crates/a\", \"crates/b\"]"),
      Ok(vec!["crates/a".to_string(), "crates/b".to_string()])
    );
  }

  #[test]
  fn a_glob_an_empty_array_or_no_array_is_refused() {
    assert!(members_of("[workspace]\nmembers = [\"crates/*\"]\n").is_err());
    assert!(members_of("[workspace]\nmembers = []\n").is_err());
    assert!(members_of("[workspace]\n").is_err());
    assert!(members_of("[workspace]\nmembers = [\n  \"crates/a\",\n").is_err());
  }

  #[test]
  fn a_workspace_manifest_is_known_by_its_table() {
    assert!(is_workspace_manifest(WORKSPACE));
    assert!(!is_workspace_manifest(CRATE));
  }

  #[test]
  fn the_tables_of_a_crate_manifest_are_read() {
    assert!(autotests_off(CRATE));
    assert_eq!(
      declared_test_paths(CRATE),
      vec!["tests/suite.rs".to_string()]
    );
    let thin = Bin {
      path: Some("src/main.rs".to_string()),
      test: false,
    };
    assert_eq!(declared_bins(CRATE), vec![thin]);
  }

  #[test]
  fn a_bin_with_no_test_key_builds_a_test_executable() {
    let manifest = "[[bin]]\nname = \"a\"\npath = \"src/main.rs\"\n";
    let default = Bin {
      path: Some("src/main.rs".to_string()),
      test: true,
    };
    assert_eq!(declared_bins(manifest), vec![default]);
    assert!(!autotests_off(manifest));
  }

  #[test]
  fn a_file_that_nothing_declares_is_an_orphan() {
    let files = [
      "suite.rs".to_string(),
      "exec.rs".to_string(),
      "stray.rs".to_string(),
    ];
    let roots = ["tests/suite.rs".to_string()];
    let suite = "#[path = \"exec.rs\"]\nmod exec;\n// #[path = \"stray.rs\"]\n";
    assert_eq!(orphans(&files, &roots, suite), vec!["stray.rs".to_string()]);
  }

  #[test]
  fn a_path_line_declares_a_member_only_when_a_module_item_follows() {
    let sources = [
      "suite.rs",
      "plain.rs",
      "stacked.rs",
      "noted.rs",
      "func.rs",
      "inline.rs",
      "last.rs",
    ]
    .map(String::from);
    let roots = ["tests/suite.rs".to_string()];
    let suite = [
      "#[path = \"plain.rs\"]",
      "mod plain;",
      "#[path = \"stacked.rs\"]",
      "#[cfg(unix)]",
      "mod stacked;",
      "#[path = \"noted.rs\"]",
      "",
      "/// A note.",
      "pub mod noted; // a note",
      "#[path = \"func.rs\"]",
      "fn func() {}",
      "#[path = \"inline.rs\"]",
      "mod inline {}",
      "#[path = \"last.rs\"]",
    ]
    .join("\n");
    assert_eq!(
      orphans(&sources, &roots, &suite),
      ["func.rs", "inline.rs", "last.rs"].map(String::from)
    );
  }

  #[test]
  fn a_thin_source_has_no_breach() {
    let source = "//! A thin main.\n\nfn main() {\n  // mod quiet;\n}\n";
    assert!(thin_breaches(source).is_empty());
  }

  #[test]
  fn a_test_or_a_module_in_a_binary_is_a_breach() {
    let source = "mod helpers;\n#[cfg(test)]\nmod tests {\n  #[test]\n  fn one() {}\n}\n";
    let expected = vec![
      "1: mod helpers;".to_string(),
      "2: #[cfg(test)]".to_string(),
      "3: mod tests {".to_string(),
      "4: #[test]".to_string(),
    ];
    assert_eq!(thin_breaches(source), expected);
  }
}
