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

impl Drop for TestDir {
  fn drop(&mut self) {
    if let Err(error) = fs::remove_dir_all(&self.0) {
      eprintln!("cannot remove {}: {error}", self.0.display());
    }
  }
}
