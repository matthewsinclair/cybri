//! The approver's signature of a grant (hv's decision 94): [`sign`] has
//! ssh-keygen sign the grant's text with the approver's private key, and the
//! host checks it with `ssh-keygen -Y verify` against the approver's public
//! key in its policy. Only the command line signs a grant, because no MCP
//! tool grants one.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use crate::fatline::client::{NO_AGENT, NO_ASKPASS};

/// The program that signs a grant on the human's machine: ssh-keygen, which
/// the human's `PATH` finds, so the human's own OpenSSH signs with the
/// approver's key. It differs on purpose from the program that a host runs
/// to check a grant, `host::approval::SSH_KEYGEN_PATH`, a full path, so
/// that no `PATH` of a task can stand in for the host's check.
pub const SIGNER: &str = "ssh-keygen";

/// Why [`sign`] gives no signature.
#[derive(Debug, thiserror::Error)]
pub enum SignError {
  /// The client could not start ssh-keygen.
  #[error("cannot start {}: {error}", .program.display())]
  Spawn {
    /// The program.
    program: PathBuf,
    /// Why it could not start.
    #[source]
    error: io::Error,
  },
  /// The text did not reach ssh-keygen, or its answer could not be read.
  #[error("cannot give the grant's text to ssh-keygen, or read its signature: {0}")]
  Io(#[source] io::Error),
  /// ssh-keygen did not sign. Its own words are on stderr.
  #[error("ssh-keygen did not sign with {} ({status}), and its words are on stderr", .key.display())]
  Failed {
    /// The key that it was to sign with.
    key: PathBuf,
    /// How ssh-keygen ended.
    status: ExitStatus,
  },
  /// ssh-keygen's signature is not text.
  #[error("ssh-keygen gave a signature that is not text")]
  Unreadable,
}

/// The command that has `program`, ssh-keygen, sign in `namespace` with the
/// private key at `key`: its arguments and its environment, with no stdio
/// yet. It takes [`NO_AGENT`] out of the environment, and sets
/// [`NO_ASKPASS`].
fn command(program: &Path, key: &Path, namespace: &str) -> Command {
  let mut command = Command::new(program);
  command
    .args(["-q", "-Y", "sign", "-n", namespace, "-f"])
    .arg(key)
    .env_remove(NO_AGENT)
    .envs([NO_ASKPASS]);
  command
}

/// Has `program`, ssh-keygen, sign `text` in `namespace` with the private key
/// at `key`, and gives the signature as ssh-keygen writes it. As the ssh
/// transport, the signer takes no agent, and it takes no askpass: it signs
/// with the key file at `key` alone, and asks the human at the terminal for a
/// key's touch, or for the passphrase of an encrypted key.
pub fn sign(program: &Path, key: &Path, namespace: &str, text: &[u8]) -> Result<String, SignError> {
  let mut child = command(program, key, namespace)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()
    .map_err(|error| SignError::Spawn {
      program: program.to_owned(),
      error,
    })?;
  // The text is short, so the write cannot wait for a read of the output.
  // ssh-keygen's end says more than a broken pipe would, so it comes first.
  let written = child.stdin.take().map(|mut stdin| stdin.write_all(text));
  let output = child.wait_with_output().map_err(SignError::Io)?;
  if !output.status.success() {
    return Err(SignError::Failed {
      key: key.to_owned(),
      status: output.status,
    });
  }
  if let Some(Err(error)) = written {
    return Err(SignError::Io(error));
  }
  String::from_utf8(output.stdout).map_err(|_| SignError::Unreadable)
}

#[cfg(test)]
mod tests;
