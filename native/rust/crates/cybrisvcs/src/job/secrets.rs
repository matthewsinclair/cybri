//! The secrets that a task gets: their values, each from a file of its own in
//! cybrid's state directory, and the pipe on which cymgr hands them to cywkr,
//! in the form that cywkr's library gives (the host bank's package 16, hv's
//! decision 91).
//!
//! A value never goes in a process's arguments, which each user of a host can
//! read, and no message of the host holds one: an error names the secret
//! alone.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use cywkr::{SECRETS_MAX, secrets_pipe};
use rustix::fs::{CWD, Mode, OFlags, openat};

use crate::job::scrub::Scrubber;
use crate::model::ids::SecretName;
use crate::wire::count;

/// The fewest bytes of a value. A shorter one cannot be kept out of a log,
/// because it would match too much of it (insight 7).
pub const VALUE_MIN: usize = 8;

/// The most bytes of a value.
pub const VALUE_MAX: usize = 32 * 1024;

/// Why the host does not give a task a secret.
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
  /// The secret's file cannot be opened, eg it is not there, or it is a
  /// link.
  #[error("cannot open the file of secret {name}: {source}")]
  Open {
    /// The secret.
    name: SecretName,
    /// The error of the open.
    #[source]
    source: io::Error,
  },
  /// The file is not a regular file of cybrid's own user that no other user
  /// can read.
  #[error(
    "the file of secret {name} must be a regular file of cybrid's own user that no other user can read"
  )]
  Mode {
    /// The secret.
    name: SecretName,
  },
  /// The value is too short to keep out of a log.
  #[error(
    "the value of secret {name} is shorter than {VALUE_MIN} bytes, so the host cannot keep it out of a log"
  )]
  Short {
    /// The secret.
    name: SecretName,
  },
  /// The value is too long.
  #[error("the value of secret {name} is longer than {VALUE_MAX} bytes")]
  Long {
    /// The secret.
    name: SecretName,
  },
  /// The value holds a NUL byte, which no variable can hold.
  #[error("the value of secret {name} holds a NUL byte, which no variable can hold")]
  Nul {
    /// The secret.
    name: SecretName,
  },
  /// The task's secrets take more bytes on the pipe than cywkr takes.
  #[error("the secrets of the task take {bytes} bytes on cywkr's stdin, more than {SECRETS_MAX}")]
  Total {
    /// The bytes that they take.
    bytes: u64,
  },
}

/// The file of the secret `name` in `dir`: the secret's own name, with no
/// other part.
pub fn file_of(dir: &Path, name: &SecretName) -> PathBuf {
  dir.join(name.as_str())
}

/// The value of the secret `name`, from its file in `dir` ([`file_of`]): the
/// file's bytes less one last newline.
pub fn read(dir: &Path, name: &SecretName) -> Result<Vec<u8>, SecretError> {
  let open = |source: io::Error| SecretError::Open {
    name: name.clone(),
    source,
  };
  // NONBLOCK, so a pipe in the file's place cannot hold the open.
  let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
  let file = openat(CWD, file_of(dir, name), flags, Mode::empty())
    .map(File::from)
    .map_err(|errno| open(errno.into()))?;
  let found = file.metadata().map_err(open)?;
  let own = found.uid() == rustix::process::geteuid().as_raw();
  if !found.is_file() || !own || found.mode() & 0o077 != 0 {
    return Err(SecretError::Mode { name: name.clone() });
  }
  let mut value = Vec::new();
  let most = count(VALUE_MAX + 2);
  file.take(most).read_to_end(&mut value).map_err(open)?;
  if value.last() == Some(&b'\n') {
    value.pop();
  }
  if value.len() < VALUE_MIN {
    Err(SecretError::Short { name: name.clone() })
  } else if value.len() > VALUE_MAX {
    Err(SecretError::Long { name: name.clone() })
  } else if value.contains(&0) {
    Err(SecretError::Nul { name: name.clone() })
  } else {
    Ok(value)
  }
}

/// A variable of a task that carries a secret, with the secret's value. It
/// has no `Debug`, so nothing prints it.
pub struct Carried {
  /// The variable that the policy names.
  pub variable: String,
  /// The secret.
  pub name: SecretName,
  value: Vec<u8>,
}

/// Each variable of a task that carries a secret, with its value read from
/// the secret's file in `dir`.
pub fn values(
  dir: &Path,
  carried: &BTreeMap<String, SecretName>,
) -> Result<Vec<Carried>, SecretError> {
  carried
    .iter()
    .map(|(variable, name)| {
      Ok(Carried {
        variable: variable.clone(),
        name: name.clone(),
        value: read(dir, name)?,
      })
    })
    .collect()
}

/// The variables as cywkr reads them from its stdin, in the form that
/// cywkr's library gives ([`secrets_pipe`]). More than cywkr's
/// [`SECRETS_MAX`] bytes are refused, because cywkr would refuse them whole.
pub fn pipe(values: &[Carried]) -> Result<Vec<u8>, SecretError> {
  let pairs = values
    .iter()
    .map(|carried| (carried.variable.as_str(), &carried.value[..]));
  let bytes = secrets_pipe(pairs);
  let total = count(bytes.len());
  if total > SECRETS_MAX {
    return Err(SecretError::Total { bytes: total });
  }
  Ok(bytes)
}

/// The scrubber of the values that a task's variables carry.
pub fn scrubber(values: &[Carried]) -> Scrubber {
  Scrubber::new(
    values
      .iter()
      .map(|carried| (&carried.name, carried.value.as_slice())),
  )
}

#[cfg(test)]
mod tests;
