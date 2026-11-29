//! The `.errors` files that seal lines name: the host bank's package 7.
//!
//! A path that a seal line names is the project's own text, so the host opens
//! it only inside the task's workspace: a relative path of names alone, each
//! part opened with no follow of a link, to a regular file of at most
//! [`ERRORS_MAX`] bytes. It keeps a copy in the task's directory, because the
//! workspace goes at the job's end. What it cannot open changes no verdict:
//! the gate's row says why ([`ErrorsFile`]).

use std::fs::File;
use std::io::Read;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{AtFlags, CWD, FileType, Mode, OFlags, openat, statat};
use rustix::io::Errno;

use crate::job::run::write_durably;
use crate::job::scrub::Scrubber;
use crate::model::seal::{ERRORS_MAX, ErrorsFile};

/// Copies the file that a seal line names, at `path` in the workspace at
/// `workspace`, to `to`, with the task's secrets taken out by `scrubber`, and
/// says what became of it. A copy that the host cannot write goes on stderr,
/// which is cymgr's log.
pub fn keep(workspace: &Path, path: &str, to: &Path, scrubber: Option<&Scrubber>) -> ErrorsFile {
  let kept = read(workspace, path).map(|bytes| match scrubber {
    Some(scrubber) => scrubber.scrub(&bytes),
    None => bytes,
  });
  match kept {
    Ok(bytes) => match write_durably(to, &bytes) {
      Ok(()) => ErrorsFile::Kept,
      Err(error) => {
        eprintln!(
          "cymgr: cannot keep a gate's errors file at {}: {error}",
          to.display()
        );
        ErrorsFile::Unread
      }
    },
    Err(why) => why,
  }
}

/// The bytes of the file at `path` in the workspace, or why the host does not
/// keep it.
fn read(workspace: &Path, path: &str) -> Result<Vec<u8>, ErrorsFile> {
  let parts = names(path).ok_or(ErrorsFile::Outside)?;
  let (name, above) = parts.split_last().ok_or(ErrorsFile::Outside)?;
  let mut dir = open(CWD, workspace, OFlags::DIRECTORY)?;
  for part in above {
    match kind(&dir, part)? {
      FileType::Directory => dir = open(&dir, *part, OFlags::DIRECTORY | OFlags::NOFOLLOW)?,
      FileType::Symlink => return Err(ErrorsFile::Link),
      _ => return Err(ErrorsFile::Missing),
    }
  }
  match kind(&dir, name)? {
    FileType::RegularFile => {}
    FileType::Symlink => return Err(ErrorsFile::Link),
    _ => return Err(ErrorsFile::NotFile),
  }
  // NONBLOCK, so a pipe that took the file's place cannot hold the open.
  let file = File::from(open(&dir, *name, OFlags::NOFOLLOW | OFlags::NONBLOCK)?);
  let found = file.metadata().map_err(|_| ErrorsFile::Unread)?;
  if !found.is_file() {
    return Err(ErrorsFile::NotFile);
  }
  if found.len() > ERRORS_MAX {
    return Err(ErrorsFile::TooLarge);
  }
  let mut bytes = Vec::new();
  file
    .take(ERRORS_MAX + 1)
    .read_to_end(&mut bytes)
    .map_err(|_| ErrorsFile::Unread)?;
  match u64::try_from(bytes.len()) {
    Ok(len) if len <= ERRORS_MAX => Ok(bytes),
    _ => Err(ErrorsFile::TooLarge),
  }
}

/// The names of a plain relative path, or `None` for a path that is not one:
/// an empty one, an absolute one, or one with an empty part, `.`, `..`, or a
/// NUL.
fn names(path: &str) -> Option<Vec<&str>> {
  if path.contains('\0') {
    return None;
  }
  path
    .split('/')
    .map(|part| (!matches!(part, "" | "." | "..")).then_some(part))
    .collect()
}

/// The kind of the entry `name` in the directory `dir`, a link as itself.
fn kind(dir: &OwnedFd, name: &str) -> Result<FileType, ErrorsFile> {
  statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)
    .map(|found| FileType::from_raw_mode(found.st_mode))
    .map_err(why)
}

/// Opens `path` under `dir` for reading, with `flags`.
fn open<Fd: std::os::fd::AsFd, P: rustix::path::Arg>(
  dir: Fd,
  path: P,
  flags: OFlags,
) -> Result<OwnedFd, ErrorsFile> {
  openat(
    dir,
    path,
    flags | OFlags::RDONLY | OFlags::CLOEXEC,
    Mode::empty(),
  )
  .map_err(why)
}

/// Why the host does not keep a file whose open or look failed.
fn why(errno: Errno) -> ErrorsFile {
  match errno {
    Errno::NOENT | Errno::NOTDIR => ErrorsFile::Missing,
    Errno::LOOP => ErrorsFile::Link,
    _ => ErrorsFile::Unread,
  }
}

#[cfg(test)]
mod tests;
