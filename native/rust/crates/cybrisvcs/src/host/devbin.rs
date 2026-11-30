//! The pin of devbin's runtime at a revision: the host bank's package 6.
//!
//! A project whose surface is `bin/devbin` takes the seal lens only at a
//! revision whose devbin the policy accepts. devbin's install and upgrade
//! write [`MANIFEST`] into the project: comment lines, which say where the
//! bytes came from, then one line for each file that devbin owns,
//! `<sha256>  <path>`. The comments differ between an install and an upgrade
//! of one release, so the pin is the SHA-256 of the file lines alone
//! ([`digest`]): each line that is not empty and does not start with `#`,
//! with its LF, as
//! `grep -v -e '^#' -e '^$' bin/.devbin/manifest.sha256 | shasum -a 256`
//! gives it.
//!
//! A revision with no manifest, or with one that the policy does not accept,
//! takes the policy's lens ([`Pin::Policy`]). A revision whose manifest the
//! policy accepts takes the seal lens when each listed file is a regular file
//! of the revision with its sum, and else gets `manifest_mismatch`. The host
//! reads the files of the revision from its repository, never from a work
//! tree, so a change that is not committed does not count.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Component, Path};
use std::process::Stdio;
use std::thread;

use crate::host::workspace::{self, WorkspaceError};
use crate::model::ids::{Rev, Sha256};

/// The manifest's path in a project.
pub const MANIFEST: &str = "bin/.devbin/manifest.sha256";

/// The most bytes of a manifest that the host reads. A larger one is not one
/// that devbin wrote, so the policy's lens applies.
pub const MANIFEST_MAX: u64 = 64 * 1024;

/// The most file lines of a manifest that the host checks. Each line past it
/// differs.
pub const LINES_MAX: usize = 512;

/// The most bytes of all the listed files together that the host reads. A
/// file that would pass it differs, because the host cannot check it.
pub const FILES_MAX: u64 = 16 * 1024 * 1024;

/// What the pin makes of a revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pin {
  /// The policy accepts the revision's manifest, and each listed file has
  /// its sum: the seal lens applies.
  Seal,
  /// No manifest that the policy accepts: the policy's lens applies.
  Policy,
  /// The policy accepts the manifest, and files differ from it.
  Mismatch {
    /// The path of the first file that differs, in the manifest's order, or
    /// the whole line when that line is not a file's line or comes after
    /// [`LINES_MAX`] lines.
    file: String,
    /// How many files differ.
    files: u64,
  },
}

/// The file lines of a manifest: each line that is not empty and does not
/// start with `#`.
fn file_lines(manifest: &[u8]) -> impl Iterator<Item = &[u8]> {
  manifest
    .split(|&byte| byte == b'\n')
    .filter(|line| !line.is_empty() && !line.starts_with(b"#"))
}

/// The digest that the policy's `devbin.manifests` lists for a manifest: the
/// SHA-256 of its file lines, each with its LF.
pub fn digest(manifest: &[u8]) -> Sha256 {
  let mut lines = Vec::with_capacity(manifest.len());
  for line in file_lines(manifest) {
    lines.extend_from_slice(line);
    lines.push(b'\n');
  }
  Sha256::of(&lines)
}

/// One file line: the file's sum, and its path in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed {
  sum: Sha256,
  path: String,
}

/// What separates a file line's sum from its path: two spaces, as
/// sha256sum writes it.
const SEPARATOR: &str = "  ";

/// A file line of a manifest as devbin writes it, with its LF: the SHA-256
/// of `bytes`, then the path in the tree. [`listed`] reads it.
#[cfg(any(test, feature = "testing"))]
pub fn file_line(path: &str, bytes: &[u8]) -> String {
  format!("{}{SEPARATOR}{path}\n", Sha256::of(bytes))
}

/// A file line as devbin writes it, `<sha256>  <path>` ([`SEPARATOR`]), with
/// a path in the tree of names alone, with no `.` or `..`. `None` for
/// another line.
fn listed(line: &[u8]) -> Option<Listed> {
  let text = std::str::from_utf8(line).ok()?;
  let (sum, path) = text.split_once(SEPARATOR)?;
  let sum = Sha256::try_from(sum.to_owned()).ok()?;
  let in_tree = !path.is_empty()
    && !path.contains('\0')
    && Path::new(path)
      .components()
      .all(|part| matches!(part, Component::Normal(_)));
  in_tree.then(|| Listed {
    sum,
    path: path.to_owned(),
  })
}

/// One entry of a revision's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
  /// True for a regular file, executable or not: not a link, a directory,
  /// or a submodule.
  file: bool,
  object: String,
  size: u64,
}

/// What the pin makes of the revision `rev` of the repository at `repo`, by
/// the digests of the manifests that the policy accepts.
pub fn pin(repo: &Path, rev: &Rev, accepted: &BTreeSet<Sha256>) -> Result<Pin, WorkspaceError> {
  let found = entries(repo, rev, [MANIFEST])?;
  let Some(entry) = found
    .get(MANIFEST)
    .filter(|entry| entry.file && entry.size <= MANIFEST_MAX)
  else {
    return Ok(Pin::Policy);
  };
  let Some(manifest) = contents(repo, &[entry])?.pop() else {
    return Ok(Pin::Policy);
  };
  // A manifest with no file line is not one that devbin wrote, whatever the
  // policy accepts: the digest of nothing must pin nothing.
  if file_lines(&manifest).next().is_none() || !accepted.contains(&digest(&manifest)) {
    return Ok(Pin::Policy);
  }
  check(repo, rev, &manifest)
}

/// Checks each file of an accepted manifest against the revision. A line
/// that is not a file line differs, named by its own text.
fn check(repo: &Path, rev: &Rev, manifest: &[u8]) -> Result<Pin, WorkspaceError> {
  let lines: Vec<(&[u8], Option<Listed>)> = file_lines(manifest)
    .enumerate()
    .map(|(at, line)| (line, listed(line).filter(|_| at < LINES_MAX)))
    .collect();
  let paths = lines.iter().filter_map(|(_, file)| file.as_ref());
  let tree = entries(repo, rev, paths.map(|file| file.path.as_str()))?;
  let mut room = FILES_MAX;
  let read: Vec<Option<&Entry>> = lines
    .iter()
    .map(|(_, file)| {
      let entry = tree.get(&file.as_ref()?.path).filter(|entry| entry.file)?;
      room = room.checked_sub(entry.size)?;
      Some(entry)
    })
    .collect();
  let wanted: Vec<&Entry> = read.iter().flatten().copied().collect();
  let mut bytes = contents(repo, &wanted)?.into_iter();
  let mut first = None;
  let mut files = 0;
  for ((line, file), entry) in lines.iter().zip(&read) {
    let same = match (file, entry) {
      (Some(file), Some(_)) => bytes
        .next()
        .is_some_and(|held| Sha256::of(&held) == file.sum),
      _ => false,
    };
    if !same {
      files += 1;
      first.get_or_insert_with(|| match file {
        Some(file) => file.path.clone(),
        None => String::from_utf8_lossy(line).into_owned(),
      });
    }
  }
  Ok(match first {
    Some(file) => Pin::Mismatch { file, files },
    None => Pin::Seal,
  })
}

/// The entries of the revision's tree at `paths`, by path, with each one's
/// size. A path with no entry is not in the map.
fn entries<'a>(
  repo: &Path,
  rev: &Rev,
  paths: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, Entry>, WorkspaceError> {
  let mut command = workspace::git(repo)?;
  command
    .args([
      "--literal-pathspecs",
      "ls-tree",
      "--full-tree",
      "-l",
      "-z",
      rev.as_str(),
      "--",
    ])
    .args(paths);
  let stdout = workspace::run(&mut command, LIST)?;
  let mut found = BTreeMap::new();
  for record in stdout.split(|&byte| byte == 0) {
    if record.is_empty() {
      continue;
    }
    let (path, entry) = entry(record).ok_or_else(|| unexpected(LIST))?;
    found.insert(path, entry);
  }
  Ok(found)
}

/// What a listing of the tree does, for its errors.
const LIST: &str = "list the revision's devbin files";

/// What a read of the objects does, for its errors.
const READ: &str = "read the revision's devbin files";

/// One record of `ls-tree -l`: `<mode> <type> <object> <size>\t<path>`.
fn entry(record: &[u8]) -> Option<(String, Entry)> {
  let tab = record.iter().position(|&byte| byte == b'\t')?;
  let (fields, path) = record.split_at(tab);
  let mut words = std::str::from_utf8(fields).ok()?.split_ascii_whitespace();
  let mode = words.next()?;
  let kind = words.next()?;
  let object = words.next()?.to_owned();
  let size = words.next()?;
  let file = kind == "blob" && (mode == "100644" || mode == "100755");
  let size = if file { size.parse().ok()? } else { 0 };
  let path = String::from_utf8_lossy(path.get(1..)?).into_owned();
  Some((path, Entry { file, object, size }))
}

/// The contents of each entry's object, in order, by one `cat-file --batch`.
fn contents(repo: &Path, wanted: &[&Entry]) -> Result<Vec<Vec<u8>>, WorkspaceError> {
  if wanted.is_empty() {
    return Ok(Vec::new());
  }
  let mut command = workspace::git(repo)?;
  command
    .args(["cat-file", "--batch"])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
  let failed = |source: io::Error| WorkspaceError::Io { what: READ, source };
  let mut child = command.spawn().map_err(failed)?;
  let mut stdin = child.stdin.take().ok_or_else(|| unexpected(READ))?;
  let names: String = wanted
    .iter()
    .map(|entry| format!("{}\n", entry.object))
    .collect();
  // A thread of its own writes the names, so a git that writes its answers
  // before it has read them all cannot stall the write.
  let output = thread::scope(|scope| {
    let writer = scope.spawn(move || stdin.write_all(names.as_bytes()));
    let output = child.wait_with_output();
    writer.join().map(|written| written.and(output))
  })
  .map_err(|_| unexpected(READ))?
  .map_err(failed)?;
  let stdout = workspace::stdout_of(READ, output)?;
  let mut rest = stdout.as_slice();
  wanted
    .iter()
    .map(|entry| {
      let (object, tail) = answer(rest, entry).ok_or_else(|| unexpected(READ))?;
      rest = tail;
      Ok(object.to_vec())
    })
    .collect()
}

/// One answer of `cat-file --batch`, `<object> blob <size>\n<bytes>\n`: the
/// bytes, and what comes after them.
fn answer<'a>(output: &'a [u8], entry: &Entry) -> Option<(&'a [u8], &'a [u8])> {
  let end = output.iter().position(|&byte| byte == b'\n')?;
  let header = std::str::from_utf8(output.get(..end)?).ok()?;
  let size = usize::try_from(entry.size).ok()?;
  (header == format!("{} blob {size}", entry.object)).then_some(())?;
  let bytes = output.get(end + 1..)?;
  let (object, rest) = bytes.split_at_checked(size)?;
  Some((object, rest.strip_prefix(b"\n")?))
}

/// A git that answered in a form that the host does not know.
fn unexpected(what: &'static str) -> WorkspaceError {
  WorkspaceError::Io {
    what,
    source: io::Error::other("git gave an answer in a form that the host does not know"),
  }
}

#[cfg(test)]
mod tests;
