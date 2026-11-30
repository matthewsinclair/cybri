//! The pin's tests, on real repositories: each revision is a commit whose
//! files and manifest the test writes.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use super::*;
use crate::job::testdir::{TestDir, git_ok};

/// The files of a small devbin: its entry and two of its own files.
const FILES: [(&str, &[u8]); 3] = [
  ("bin/devbin", b"#!/bin/sh\n"),
  ("bin/.devbin/lib/run", b"run\n"),
  ("bin/.devbin/lib/log", b"log\n"),
];

/// A manifest as devbin writes it: comment lines that say where it came
/// from, then a line for each file with its sum.
fn manifest(source: &str, files: &[(&str, &[u8])]) -> String {
  let mut text = format!("# devbin manifest\n# source: {source}\n\n");
  for (path, bytes) in files {
    text.push_str(&file_line(path, bytes));
  }
  text
}

/// Writes each of `files` in the work tree at `root`, an entry executable.
fn write(root: &Path, files: &[(&str, &[u8])]) {
  for (path, bytes) in files {
    let at = root.join(path);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(&at, bytes).unwrap();
    if *path == "bin/devbin" {
      fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
    }
  }
}

/// Commits the whole work tree at `root`, and gives the commit.
fn commit_all(root: &Path) -> Rev {
  git_ok(root, &["add", "--all"]);
  git_ok(root, &["commit", "--quiet", "--message", "files"]);
  Rev::parse(&git_ok(root, &["rev-parse", "HEAD"])).unwrap()
}

// AT-81f8306a.37: the pin's digest is that of the manifest's file lines
// alone: the comment lines, which say where devbin came from, and the empty
// lines change nothing, and each file line changes it (C9).
#[test]
fn the_digest_is_that_of_the_file_lines_alone() {
  let installed = manifest("install", &FILES);
  assert_eq!(
    digest(installed.as_bytes()),
    digest(manifest("checkout", &FILES).as_bytes())
  );
  let lines: String = installed
    .lines()
    .filter(|line| !line.is_empty() && !line.starts_with('#'))
    .map(|line| format!("{line}\n"))
    .collect();
  assert_eq!(digest(installed.as_bytes()), Sha256::of(lines.as_bytes()));
  assert_ne!(
    digest(installed.as_bytes()),
    digest(manifest("install", &FILES[..1]).as_bytes())
  );
}

// AT-81f8306a.38: a revision takes the seal lens only when the policy
// accepts its manifest's file lines and each listed file is a regular file
// of the revision with its sum. A revision with no manifest, with one that
// is not accepted, or with one of no file line keeps the policy's lens. A
// file that differs, is gone, or is a link, and a line that is no file line
// in the tree, give a mismatch that names the first in the manifest's order
// and counts each of them (C9).
#[test]
fn the_pin_takes_an_accepted_devbin_only_when_each_file_is_as_its_manifest_says() {
  let dir = TestDir::new("devbin-pin");
  let root = dir.path().join("repo");
  fs::create_dir_all(&root).unwrap();
  git_ok(&root, &["init", "--quiet"]);
  let listed = manifest("install", &FILES);
  let accepted = BTreeSet::from([digest(listed.as_bytes())]);

  write(&root, &FILES);
  let bare = commit_all(&root);
  assert_eq!(pin(&root, &bare, &accepted).unwrap(), Pin::Policy);

  write(&root, &[(MANIFEST, listed.as_bytes())]);
  let pinned = commit_all(&root);
  assert_eq!(pin(&root, &pinned, &accepted).unwrap(), Pin::Seal);
  let others = BTreeSet::from([Sha256::of(b"another release")]);
  assert_eq!(pin(&root, &pinned, &others).unwrap(), Pin::Policy);

  fs::remove_file(root.join("bin/devbin")).unwrap();
  symlink(".devbin/lib/run", root.join("bin/devbin")).unwrap();
  write(&root, &[("bin/.devbin/lib/run", b"changed\n")]);
  fs::remove_file(root.join("bin/.devbin/lib/log")).unwrap();
  assert_eq!(
    pin(&root, &pinned, &accepted).unwrap(),
    Pin::Seal,
    "the pin reads the revision, never the work tree"
  );
  let differs = commit_all(&root);
  assert_eq!(
    pin(&root, &differs, &accepted).unwrap(),
    Pin::Mismatch {
      file: FILES[0].0.to_owned(),
      files: u64::try_from(FILES.len()).unwrap(),
    }
  );

  fs::remove_file(root.join("bin/devbin")).unwrap();
  write(&root, &FILES);
  let line = file_line("../escape", b"");
  let outside = [line.trim_end_matches('\n').to_owned()];
  let odd = format!("{listed}{line}");
  write(&root, &[(MANIFEST, odd.as_bytes())]);
  let with_odd = commit_all(&root);
  assert_eq!(
    pin(&root, &with_odd, &BTreeSet::from([digest(odd.as_bytes())])).unwrap(),
    Pin::Mismatch {
      file: outside[0].clone(),
      files: u64::try_from(outside.len()).unwrap(),
    }
  );

  let nothing = "# devbin manifest\n";
  write(&root, &[(MANIFEST, nothing.as_bytes())]);
  let empty = commit_all(&root);
  let of_nothing = BTreeSet::from([digest(nothing.as_bytes())]);
  assert_eq!(pin(&root, &empty, &of_nothing).unwrap(), Pin::Policy);
}
