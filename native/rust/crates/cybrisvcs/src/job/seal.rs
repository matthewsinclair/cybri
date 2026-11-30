//! The seal of a log: its size, its lines, and its SHA-256.
//!
//! A seal is made once, when every process that could write the log is
//! gone. A later read of the log can check it against the seal. Each read
//! of a whole log, for its seal or for its lens, goes through
//! [`for_each_chunk`].

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use crate::model::event::LogSeal;
use crate::model::ids::Sha256Hasher;
use crate::model::lines::Splitter;

/// The size of each read of a log.
const CHUNK: usize = 64 * 1024;

/// Makes the seal of a log from its bytes, given in chunks of any size.
pub struct Sealer {
  hasher: Sha256Hasher,
  bytes: u64,
  /// The log's lines, by the one rule of a line ([`Splitter`]). The seal
  /// counts them and keeps none of their bytes, so the cap is 0.
  split: Splitter,
  lines: u64,
}

impl Default for Sealer {
  fn default() -> Sealer {
    Sealer {
      hasher: Sha256Hasher::default(),
      bytes: 0,
      split: Splitter::new(0),
      lines: 0,
    }
  }
}

impl Sealer {
  /// Takes the next bytes of the log.
  pub fn update(&mut self, chunk: &[u8]) {
    self.hasher.update(chunk);
    self.bytes = self.bytes.saturating_add(count(chunk.len()));
    self
      .split
      .feed(chunk, |_| self.lines = self.lines.saturating_add(1));
  }

  /// The seal of every byte given. A last line with no newline at its end
  /// is a line too.
  pub fn finish(mut self) -> LogSeal {
    self
      .split
      .finish(|_| self.lines = self.lines.saturating_add(1));
    LogSeal {
      bytes: self.bytes,
      lines: self.lines,
      sha256: self.hasher.finish(),
    }
  }
}

/// Seals the file at `path`.
pub fn seal_file(path: &Path) -> io::Result<LogSeal> {
  let mut sealer = Sealer::default();
  for_each_chunk(path, |chunk| sealer.update(chunk))?;
  Ok(sealer.finish())
}

/// Reads the file at `path` from its start to its end, and gives each chunk
/// to `each`, in order.
pub fn for_each_chunk(path: &Path, mut each: impl FnMut(&[u8])) -> io::Result<()> {
  let mut file = File::open(path)?;
  let mut buffer = vec![0; CHUNK];
  loop {
    match file.read(&mut buffer) {
      Ok(0) => return Ok(()),
      Ok(n) => each(&buffer[..n]),
      Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
      Err(error) => return Err(error),
    }
  }
}

fn count(n: usize) -> u64 {
  u64::try_from(n).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
  use std::fs;

  use super::*;
  use crate::job::testdir::TestDir;
  use crate::model::ids::Sha256;
  use sha2::Digest;

  const TEXTS: [&str; 6] = ["", "\n", "one", "one\n", "one\ntwo", "one\n\ntwo\n"];

  fn sealed(chunks: &[&[u8]]) -> LogSeal {
    let mut sealer = Sealer::default();
    for chunk in chunks {
      sealer.update(chunk);
    }
    sealer.finish()
  }

  #[test]
  fn a_seal_counts_the_bytes_and_the_lines_and_hashes_the_bytes() {
    for text in TEXTS {
      let seal = sealed(&[text.as_bytes()]);
      assert_eq!(seal.bytes, u64::try_from(text.len()).unwrap(), "{text:?}");
      assert_eq!(
        seal.lines,
        u64::try_from(text.lines().count()).unwrap(),
        "{text:?}"
      );
      let digest: [u8; 32] = sha2::Sha256::digest(text.as_bytes()).into();
      assert_eq!(seal.sha256, Sha256(digest), "{text:?}");
    }
  }

  #[test]
  fn where_the_chunks_split_the_log_does_not_change_its_seal() {
    for text in TEXTS {
      let whole = sealed(&[text.as_bytes()]);
      for size in 1..=text.len().max(1) {
        let chunks: Vec<&[u8]> = text.as_bytes().chunks(size).collect();
        assert_eq!(sealed(&chunks), whole, "{text:?} in chunks of {size}");
      }
    }
  }

  #[test]
  fn a_file_has_the_seal_of_its_bytes() {
    let dir = TestDir::new("seal-file");
    let path = dir.path().join("stdout");
    let text = "ok 1\nok 2\nnot ok 3";
    fs::write(&path, text).unwrap();

    assert_eq!(seal_file(&path).unwrap(), sealed(&[text.as_bytes()]));
  }
}
