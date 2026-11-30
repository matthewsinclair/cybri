//! The approver: the identity that grants a parked job, and the public key
//! that each grant is checked against. The policy gives both. The local
//! socket takes the identity that a `hello` names, so the identity alone
//! proves nothing: a grant counts only with the approver key's signature over
//! the host, the job, and the digest of its work
//! ([`grant_text`](crate::model::calls::grant_text)), which ssh-keygen
//! checks.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use ::base64::Engine;
use ::base64::engine::general_purpose::STANDARD;

use crate::model::calls::GRANT_NAMESPACE;
use crate::model::ids::IdentityName;

/// The program that checks a grant's signature: the system's ssh-keygen, by
/// its fixed path on Linux and on macOS. The host runs it with an empty
/// environment, so no PATH chooses it. The approver's client signs with the
/// ssh-keygen that the human's PATH finds, which is a setting of its own.
const SSH_KEYGEN_PATH: &str = "/usr/bin/ssh-keygen";

/// The types of public key that the policy can give the approver, and the
/// one list of them: the install takes the approver's key through cybrid's
/// reader of the policy, which checks it against this list. This release
/// takes ssh-ed25519 alone (hv's decisions 95 and 103). A touch key needs a
/// later change, which adds its type here and makes [`check`] require the
/// touch.
pub const KEY_TYPES: &[&str] = &["ssh-ed25519"];

/// The most bytes of a signature that the host checks, far more than a
/// signature of a key of [`KEY_TYPES`] takes.
pub const SIGNATURE_MAX: usize = 16 * 1024;

/// The policy's approver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approver {
  /// The identity that the approver connects with.
  pub identity: IdentityName,
  /// The approver's public key.
  pub key: ApproverKey,
}

/// A public key: its type and its base64, as the line of a public key file
/// holds them, without the comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApproverKey(String);

/// Why a line is not a public key that the host takes. It never quotes the
/// line, which can be anything that someone put there by mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
  /// The line holds a control character, eg a newline.
  #[error("the approver's key is not one line of text")]
  NotOneLine,
  /// The line is not a type and its base64 with a space between them.
  #[error(
    "the approver's key is not a type and its base64, as a public key file's line holds them"
  )]
  Words,
  /// The host takes no key of the type.
  #[error("the approver's key is of a type that the host does not take: it takes {}", KEY_TYPES.join(", "))]
  Type,
  /// The base64 does not hold a public key of the type.
  #[error("the approver's key does not hold, in base64, a public key of its type")]
  Blob,
}

impl ApproverKey {
  /// Reads the line of a public key file: the type, a space, the base64, and
  /// then nothing or a space and a comment, which the host drops.
  pub fn parse(line: &str) -> Result<Self, KeyError> {
    if line.chars().any(char::is_control) {
      return Err(KeyError::NotOneLine);
    }
    let mut words = line.split(' ');
    let (Some(kind), Some(base64)) = (words.next(), words.next()) else {
      return Err(KeyError::Words);
    };
    if !KEY_TYPES.contains(&kind) {
      return Err(KeyError::Type);
    }
    let blob = STANDARD.decode(base64).map_err(|_| KeyError::Blob)?;
    if !holds(&blob, kind) {
      return Err(KeyError::Blob);
    }
    Ok(Self(format!("{kind} {base64}")))
  }

  /// The line of an allowed signers file that lets `identity` sign with this
  /// key.
  fn signer(&self, identity: &IdentityName) -> String {
    format!("{identity} {}\n", self.0)
  }
}

/// True when `blob` is a public key of the type `kind` in SSH's wire form:
/// fields, each a length and that many bytes, the first of them the type,
/// and at least one more.
fn holds(blob: &[u8], kind: &str) -> bool {
  let mut rest = blob;
  let mut fields = Vec::new();
  while !rest.is_empty() {
    let Some((length, after)) = rest.split_first_chunk::<4>() else {
      return false;
    };
    let Ok(length) = usize::try_from(u32::from_be_bytes(*length)) else {
      return false;
    };
    let Some((field, after)) = after.split_at_checked(length) else {
      return false;
    };
    fields.push(field);
    rest = after;
  }
  fields.len() > 1
    && fields
      .first()
      .is_some_and(|first| *first == kind.as_bytes())
}

/// What ssh-keygen says of a signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
  /// The approver's key signed the text, for a grant.
  Good,
  /// It did not, with why: what ssh-keygen said, or the host's own text for
  /// a signature too long to check, which ssh-keygen never reads.
  Bad(String),
}

/// Asks ssh-keygen whether `signature` is the approver's signature of `text`
/// in the grant's namespace. The two files that it reads go in `dir`, and go
/// when the check ends. A task that runs in cybrid's account can change them
/// in that time, as it can change cybrid's other files (T3 of the threat
/// model).
pub fn check(approver: &Approver, text: &str, signature: &str, dir: &Path) -> io::Result<Checked> {
  static CHECKS: AtomicU64 = AtomicU64::new(0);
  if signature.len() > SIGNATURE_MAX {
    return Ok(Checked::Bad(
      "the signature is longer than any that the host takes".to_owned(),
    ));
  }
  let name = format!(
    "grant.{}.{}",
    process::id(),
    CHECKS.fetch_add(1, Ordering::Relaxed)
  );
  let signers = Scratch::new(
    dir.join(format!("{name}.signers")),
    &approver.key.signer(&approver.identity),
  )?;
  let given = Scratch::new(dir.join(format!("{name}.sig")), signature)?;
  let mut child = Command::new(SSH_KEYGEN_PATH)
    .args(["-Y", "verify", "-n", GRANT_NAMESPACE])
    .args(["-I", approver.identity.as_str()])
    .arg("-f")
    .arg(&signers.0)
    .arg("-s")
    .arg(&given.0)
    .env_clear()
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::piped())
    .spawn()?;
  // The text is far smaller than a pipe holds, so the write cannot block.
  // ssh-keygen can end before it reads it, and its status then says why.
  let written = match child.stdin.take() {
    Some(mut stdin) => stdin.write_all(text.as_bytes()),
    None => Err(io::Error::other("ssh-keygen took no input")),
  };
  let output = child.wait_with_output()?;
  let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
  // ssh-keygen ends with 0 for a good signature, and with 255 for each that
  // it does not take. Any other end is a check that did not happen.
  match output.status.code() {
    Some(0) => written.map(|()| Checked::Good),
    Some(255) => Ok(Checked::Bad(said)),
    _ => Err(io::Error::other(format!(
      "ssh-keygen ended with {}: {said}",
      output.status
    ))),
  }
}

/// A new file that only cybrid's account reads, which goes when the value
/// drops.
struct Scratch(PathBuf);

impl Scratch {
  fn new(path: PathBuf, text: &str) -> io::Result<Self> {
    let mut file = OpenOptions::new()
      .write(true)
      .create_new(true)
      .mode(0o600)
      .open(&path)?;
    let held = Self(path);
    file.write_all(text.as_bytes())?;
    Ok(held)
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    if let Err(error) = fs::remove_file(&self.0) {
      eprintln!("cybrid: cannot remove {}: {error}", self.0.display());
    }
  }
}

#[cfg(test)]
pub(crate) mod tests;
