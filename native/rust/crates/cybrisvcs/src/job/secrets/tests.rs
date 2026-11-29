//! The tests of a secret's file: the forms of a file that the host reads, and
//! each one that it refuses.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

use super::*;
use crate::job::testdir::TestDir;

/// Writes the file of secret `name` in `dir`, with `mode`.
fn write(dir: &Path, name: &str, bytes: &[u8], mode: u32) -> SecretName {
  let file = dir.join(name);
  fs::write(&file, bytes).unwrap();
  fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
  SecretName::parse(name).unwrap()
}

// AT-81f8306a.98: the host reads a secret only from a regular file of its own
// user that no other user can read, less one last newline, and refuses a
// value that is too short to keep out of a log, too long, or holds a NUL, and
// a file that is a link or is not there. No error holds the value (C20).
#[test]
fn a_secret_is_read_only_from_a_private_file_of_its_own_user() {
  let dir = TestDir::new("secret-files");
  let root = dir.path();
  let value = b"a-value-of-test";

  let held = write(root, "held", b"a-value-of-test\n", 0o600);
  assert_eq!(read(root, &held).unwrap(), value);
  let shared = write(root, "shared", value, 0o640);
  assert!(matches!(read(root, &shared), Err(SecretError::Mode { .. })));
  let short = write(root, "short", &value[..VALUE_MIN - 1], 0o600);
  assert!(matches!(read(root, &short), Err(SecretError::Short { .. })));
  let long = write(root, "long", &vec![b'x'; VALUE_MAX + 1], 0o600);
  assert!(matches!(read(root, &long), Err(SecretError::Long { .. })));
  let nul = write(root, "nul", b"a-value\0of-test", 0o600);
  assert!(matches!(read(root, &nul), Err(SecretError::Nul { .. })));
  symlink(root.join("held"), root.join("linked")).unwrap();
  let linked = SecretName::parse("linked").unwrap();
  let none = SecretName::parse("none").unwrap();
  for name in [linked, none] {
    let refused = read(root, &name).unwrap_err();
    assert!(matches!(refused, SecretError::Open { .. }), "{refused}");
  }
  let carried = BTreeMap::from([("KEY".to_owned(), held)]);
  let read_values = values(root, &carried).unwrap();
  assert_eq!(pipe(&read_values), b"KEY\0a-value-of-test\0");
  let refused = read(root, &shared).unwrap_err().to_string();
  assert!(!refused.contains("a-value-of-test"), "{refused}");
}
