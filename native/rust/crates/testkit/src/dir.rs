//! A directory of its own for each test, removed when the test ends.
//!
//! Its name starts with `cymgr-`, so a look for a process that a test left
//! can find each one by its working directory.

use std::fs;
use std::path::{Path, PathBuf};

/// A new, empty directory for one test. It is removed when the test ends.
pub struct TestDir(PathBuf);

impl TestDir {
  /// The directory for the test named. Each test gives its own name, so
  /// tests that run at the same time do not share a directory.
  pub fn new(name: &str) -> Self {
    let path = std::env::temp_dir().join(format!("cymgr-{name}-{}", std::process::id()));
    if path.exists() {
      fs::remove_dir_all(&path)
        .unwrap_or_else(|error| panic!("cannot remove {}: {error}", path.display()));
    }
    fs::create_dir_all(&path)
      .unwrap_or_else(|error| panic!("cannot make {}: {error}", path.display()));
    Self(path)
  }

  /// The directory.
  pub fn path(&self) -> &Path {
    &self.0
  }
}

/// Writes the text to the path, and makes the directories above it first.
/// It is the one helper that plants a file for a test, and a failure fails
/// the test.
pub fn write(path: &Path, text: &str) {
  if let Some(parent) = path.parent() {
    fs::create_dir_all(parent)
      .unwrap_or_else(|error| panic!("cannot make {}: {error}", parent.display()));
  }
  fs::write(path, text).unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
}

impl Drop for TestDir {
  fn drop(&mut self) {
    if let Err(error) = fs::remove_dir_all(&self.0) {
      eprintln!("cannot remove {}: {error}", self.0.display());
    }
  }
}
