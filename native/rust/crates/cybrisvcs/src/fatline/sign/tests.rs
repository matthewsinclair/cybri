//! The tests of the approver's signature, with keys that ssh-keygen makes for
//! each test: what sign gives verifies with ssh-keygen against the key's
//! public half, over its text and in its namespace.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;

use testkit::dir::TestDir;

use super::*;
use crate::fatline::testing::{job, make_key, verifies, work};
use crate::model::calls::{GRANT_NAMESPACE, grant_text};
use crate::model::event::WorkDigest;
use crate::model::ids::HostName;

/// The acceptance test AT-81f8306a.65, for AC-81f8306a.31: the signature that
/// sign gives verifies against the key's public half, over its text and in
/// its namespace, and over no other text and in no other namespace. The text
/// and the namespace come from the model. The check is the test's own, by
/// ssh-keygen: see [`verifies`].
#[test]
fn a_signature_verifies_over_its_text_in_its_namespace_alone() {
  let dir = TestDir::new("sign-verify");
  let key = dir.path().join("approver.key");
  let public = make_key(&key);
  let digest = WorkDigest::of(&work()).unwrap();
  let text = grant_text(&HostName::parse("kovacs").unwrap(), &job(), &digest);
  let signature = sign(Path::new(SIGNER), &key, GRANT_NAMESPACE, text.as_bytes()).unwrap();
  let check = |namespace: &str, text: &str| {
    verifies(dir.path(), &public, namespace, text.as_bytes(), &signature)
  };
  assert!(check(GRANT_NAMESPACE, &text));
  let other = grant_text(&HostName::parse("another").unwrap(), &job(), &digest);
  assert!(!check(GRANT_NAMESPACE, &other));
  assert!(!check("file", &text));
}

/// The acceptance test AT-81f8306a.66, for AC-81f8306a.31: a key that
/// ssh-keygen cannot sign with is an error that names the key.
#[test]
fn a_key_that_cannot_sign_is_an_error_that_names_it() {
  let dir = TestDir::new("sign-no-key");
  let key = dir.path().join("absent.key");
  let error = sign(Path::new(SIGNER), &key, GRANT_NAMESPACE, b"text\n").unwrap_err();
  assert!(matches!(error, SignError::Failed { .. }), "{error}");
  assert!(error.to_string().contains("absent.key"), "{error}");
}

/// The acceptance test AT-81f8306a.128, for AC-81f8306a.31: the signer takes
/// no agent and no askpass, as the ssh transport takes no agent. A script in
/// the place of ssh-keygen prints what it sees.
#[test]
fn the_signer_takes_no_agent_and_no_askpass() {
  let dir = TestDir::new("sign-env");
  let fake = dir.path().join("keygen");
  let script = "#!/bin/sh\nprintf 'askpass=%s agent=%s\\n' \"$SSH_ASKPASS_REQUIRE\" \"${SSH_AUTH_SOCK:-none}\"\n";
  fs::write(&fake, script).unwrap();
  fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
  let seen = sign(&fake, &dir.path().join("key"), GRANT_NAMESPACE, b"text\n").unwrap();
  assert_eq!(seen, "askpass=never agent=none\n");
}

/// The acceptance test AT-81f8306a.145, for I8c8ed1c: the signer's
/// ssh-keygen runs with the variable of an ssh agent taken out of its
/// environment, and with no askpass.
#[test]
fn the_signer_runs_with_no_agent_and_no_askpass_in_its_environment() {
  let signer = command(
    Path::new(SIGNER),
    Path::new("approver.key"),
    GRANT_NAMESPACE,
  );
  let envs: Vec<(&OsStr, Option<&OsStr>)> = signer.get_envs().collect();
  let (asking, never) = NO_ASKPASS;
  assert!(envs.contains(&(OsStr::new(NO_AGENT), None)), "{envs:?}");
  assert!(
    envs.contains(&(OsStr::new(asking), Some(OsStr::new(never)))),
    "{envs:?}"
  );
}
