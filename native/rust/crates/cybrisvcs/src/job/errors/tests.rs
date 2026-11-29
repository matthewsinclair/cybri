//! The tests of the copies of the `.errors` files: each path that a seal
//! line can name, in a workspace that the test makes.

use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

use super::*;
use crate::job::testdir::TestDir;

// AT-81f8306a.40: the host keeps a copy of a seal line's .errors file only
// when it opens inside the workspace, with no link, as a regular file of at
// most ERRORS_MAX bytes. Each other path says why it is not kept: outside,
// link, not_file, too_large, or missing (C10).
#[test]
fn an_errors_file_is_kept_only_as_a_regular_file_inside_the_workspace() {
  let dir = TestDir::new("errors-copy");
  let workspace = dir.path().join("workspace");
  let run = workspace.join("tmp/test");
  fs::create_dir_all(&run).unwrap();
  let text = b"not ok 1 - a test\n";
  fs::write(run.join("a.errors"), text).unwrap();
  let outer = dir.path().join("outer.errors");
  fs::write(&outer, text).unwrap();
  symlink(run.join("a.errors"), run.join("linked.errors")).unwrap();
  symlink(&run, workspace.join("through")).unwrap();
  fs::create_dir(run.join("dir.errors")).unwrap();
  let made = Command::new("mkfifo")
    .arg(run.join("pipe.errors"))
    .status()
    .unwrap();
  assert!(made.success());
  let most = usize::try_from(ERRORS_MAX).unwrap();
  fs::write(run.join("full.errors"), vec![b'x'; most]).unwrap();
  fs::write(run.join("over.errors"), vec![b'x'; most + 1]).unwrap();

  let to = dir.path().join("copy");
  assert_eq!(
    keep(&workspace, "tmp/test/a.errors", &to, None),
    ErrorsFile::Kept
  );
  assert_eq!(fs::read(&to).unwrap(), text);
  assert_eq!(
    keep(&workspace, "tmp/test/full.errors", &to, None),
    ErrorsFile::Kept
  );

  let absolute = outer.display().to_string();
  for (path, why) in [
    ("../outer.errors", ErrorsFile::Outside),
    (absolute.as_str(), ErrorsFile::Outside),
    ("tmp/test/./a.errors", ErrorsFile::Outside),
    ("tmp/test/", ErrorsFile::Outside),
    ("", ErrorsFile::Outside),
    ("tmp/test/linked.errors", ErrorsFile::Link),
    ("through/a.errors", ErrorsFile::Link),
    ("tmp/test/dir.errors", ErrorsFile::NotFile),
    ("tmp/test/pipe.errors", ErrorsFile::NotFile),
    ("tmp/test/over.errors", ErrorsFile::TooLarge),
    ("tmp/test/none.errors", ErrorsFile::Missing),
    ("tmp/none/a.errors", ErrorsFile::Missing),
    ("tmp/test/a.errors/x", ErrorsFile::Missing),
  ] {
    let refused = dir.path().join("refused");
    assert_eq!(keep(&workspace, path, &refused, None), why, "{path:?}");
    assert!(!refused.exists(), "{path:?}: no copy");
  }
}
