//! The tests of the approver's signature, with keys that ssh-keygen makes for
//! each test: what sign gives verifies with ssh-keygen against the key's
//! public half, over its text and in its namespace.

use std::fs;

use testkit::dir::TestDir;

use super::*;

/// The principal that the allowed signers' file names.
const SIGNER: &str = "hv";

/// The namespace of the signatures in these tests.
const NAMESPACE: &str = "cybri-grant";

/// A new ed25519 key in `dir` with no passphrase, made for one test.
fn key_in(dir: &Path) -> PathBuf {
  let key = dir.join("approver.key");
  let made = Command::new(SSH_KEYGEN)
    .args(["-q", "-t", "ed25519", "-N", "", "-f"])
    .arg(&key)
    .status()
    .unwrap();
  assert!(made.success(), "ssh-keygen made no key");
  key
}

/// Whether ssh-keygen verifies `signature` of `text` in `namespace` against
/// the public half of `key`.
fn verifies(key: &Path, namespace: &str, text: &[u8], signature: &str) -> bool {
  let dir = key.parent().unwrap();
  let mut public = key.as_os_str().to_owned();
  public.push(".pub");
  let public = fs::read_to_string(public).unwrap();
  let allowed = dir.join("allowed_signers");
  fs::write(&allowed, format!("{SIGNER} {public}")).unwrap();
  let file = dir.join("signature");
  fs::write(&file, signature).unwrap();
  let mut child = Command::new(SSH_KEYGEN)
    .args(["-Y", "verify", "-I", SIGNER, "-n", namespace, "-f"])
    .arg(&allowed)
    .arg("-s")
    .arg(&file)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .unwrap();
  child.stdin.take().unwrap().write_all(text).unwrap();
  child.wait().unwrap().success()
}

/// The acceptance test AT-81f8306a.65, for AC-81f8306a.17: the signature that
/// sign gives verifies against the key's public half, over its text and in
/// its namespace, and over no other text and in no other namespace.
#[test]
fn a_signature_verifies_over_its_text_in_its_namespace_alone() {
  let dir = TestDir::new("sign-verify");
  let key = key_in(dir.path());
  let text = b"cybri-grant/1\nkovacs\nj1\n00\n";
  let signature = sign(Path::new(SSH_KEYGEN), &key, NAMESPACE, text).unwrap();
  assert!(verifies(&key, NAMESPACE, text, &signature));
  assert!(!verifies(&key, NAMESPACE, b"cybri-grant/1\nother\n", &signature));
  assert!(!verifies(&key, "file", text, &signature));
}

/// The acceptance test AT-81f8306a.66, for AC-81f8306a.17: a key that
/// ssh-keygen cannot sign with is an error that names the key.
#[test]
fn a_key_that_cannot_sign_is_an_error_that_names_it() {
  let dir = TestDir::new("sign-no-key");
  let key = dir.path().join("absent.key");
  let error = sign(Path::new(SSH_KEYGEN), &key, NAMESPACE, b"text\n").unwrap_err();
  assert!(matches!(error, SignError::Failed { .. }), "{error}");
  assert!(error.to_string().contains("absent.key"), "{error}");
}
