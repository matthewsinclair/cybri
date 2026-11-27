//! The sweep: testkit's checks, run over every member crate of the workspace.
//!
//! The first test checks what the sweep finds, so that a sweep that finds no
//! crate fails. Each other test runs one check over the crates that it finds.
//!
//! A known limit: the checks read lines, and they do not parse Rust. So a
//! `#[path]` line and its `mod` item inside a block comment still declare a
//! member, though rustc compiles neither.

use std::path::Path;

#[test]
fn the_sweep_finds_every_member_crate() {
  let members = testkit::member_dirs();
  let this_crate = Path::new(env!("CARGO_MANIFEST_DIR"));
  assert!(
    members.iter().any(|dir| dir == this_crate),
    "the sweep did not find testkit among the members {members:?}"
  );
  let mut listed = members;
  listed.sort();
  assert_eq!(
    listed,
    testkit::crate_dirs_on_disk(),
    "the members list and the crates under crates/ differ"
  );
}

#[test]
fn every_crate_turns_off_test_discovery() {
  for dir in testkit::member_dirs() {
    testkit::assert_autotests_off(&dir);
  }
}

#[test]
fn every_test_file_is_compiled() {
  for dir in testkit::member_dirs() {
    testkit::assert_no_orphan_suite_members(&dir);
  }
}

#[test]
fn every_binary_is_thin() {
  for dir in testkit::member_dirs() {
    testkit::assert_bins_hold_no_tests(&dir);
  }
}
