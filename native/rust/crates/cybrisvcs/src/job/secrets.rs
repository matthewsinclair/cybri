//! The secrets that a task gets: their values, each from a file of its own in
//! cybrid's state directory, and the form in which cymgr hands them to cywkr
//! on a pipe (the host bank's package 16, hv's decision 91).
//!
//! A value never goes in a process's arguments, which each user of a host can
//! read, and no message of the host holds one: an error names the secret
//! alone.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{CWD, Mode, OFlags, openat};

use crate::model::ids::SecretName;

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
}

/// The value of the secret `name`, from its file in `dir`: the file's bytes
/// less one last newline.
pub fn read(dir: &Path, name: &SecretName) -> Result<Vec<u8>, SecretError> {
  let open = |source: io::Error| SecretError::Open {
    name: name.clone(),
    source,
  };
  // NONBLOCK, so a pipe in the file's place cannot hold the open.
  let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
  let file = openat(CWD, dir.join(name.as_str()), flags, Mode::empty())
    .map(File::from)
    .map_err(|errno| open(errno.into()))?;
  let found = file.metadata().map_err(open)?;
  let own = found.uid() == rustix::process::geteuid().as_raw();
  if !found.is_file() || !own || found.mode() & 0o077 != 0 {
    return Err(SecretError::Mode { name: name.clone() });
  }
  let mut value = Vec::new();
  let most = u64::try_from(VALUE_MAX + 2).unwrap_or(u64::MAX);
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

/// The variables of a task that carry secrets, each with its value, as cywkr
/// reads them from its stdin: `NAME`, a NUL, the value, and a NUL, for each.
pub fn pipe(dir: &Path, carried: &BTreeMap<String, SecretName>) -> Result<Vec<u8>, SecretError> {
  let mut bytes = Vec::new();
  for (variable, name) in carried {
    bytes.extend_from_slice(variable.as_bytes());
    bytes.push(0);
    bytes.extend(read(dir, name)?);
    bytes.push(0);
  }
  Ok(bytes)
}

#[cfg(test)]
mod tests;
