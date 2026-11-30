//! The comlog: the events of one job, one JSON object to a line.
//!
//! cybrid writes a job's first events, from its acceptance to its
//! workspace, and its grant. cymgr adds the rest, and it begins a job only
//! when its comlog holds the workspace's entry ([`workspace_ready`]). cybrid
//! also writes the ends of a job that no cymgr runs: a cancel's events,
//! `CancelAsked` and the ends that the job machine gives, the ends of a job
//! whose cymgr is gone, and the ends of a job whose unit the memory limit
//! stopped. Each entry is on disk before the next act, so a crash loses at
//! most the act that was in progress. A crash of cybrid while it writes a
//! cancel's ends can leave a task's end with no job's end, and a restart
//! then ends the job as lost, not as cancelled (`host::restart`).
//!
//! An entry is in the comlog when its newline is on disk. A crash in the
//! middle of an append can leave a torn last line: bytes after the last
//! newline. [`read`] gives the whole entries and reports the torn line.
//! [`Comlog::open`] cuts the torn line off, and gives it back to its caller
//! with the entries, so that the caller can say so.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::event::{EventKind, Millis, Timestamp};
use crate::model::ids::TaskPath;
use crate::model::verdict::{Outcome, Verdict};
use crate::wire::count;

/// One line of a job's comlog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
  /// The entry's place in the comlog: 1 for the first entry, then 1 more
  /// for each entry.
  pub seq: u64,
  /// When the entry was written.
  pub at: Timestamp,
  /// What happened.
  pub kind: EventKind,
}

/// What a comlog holds: its whole entries, and a torn last line, if a crash
/// left one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contents {
  /// Each whole entry, in order.
  pub entries: Vec<Entry>,
  /// The bytes after the last newline, if there are any. They are not an
  /// entry.
  pub torn: Option<Torn>,
}

/// A torn last line of a comlog: the bytes after its last newline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Torn {
  /// Where the torn line begins, in bytes from the start of the comlog. It
  /// is also the length of the comlog's whole entries.
  pub at: u64,
  /// How many bytes the torn line has.
  pub bytes: u64,
}

/// Why a comlog cannot be read or written.
#[derive(Debug, thiserror::Error)]
pub enum ComlogError {
  /// An I/O call on the comlog failed.
  #[error("cannot {what} the comlog {path}: {source}")]
  Io {
    /// What the call was for.
    what: &'static str,
    /// The comlog.
    path: PathBuf,
    /// The error of the call.
    #[source]
    source: io::Error,
  },
  /// A line is not an entry.
  #[error("line {line} of the comlog {path} is not an entry: {source}")]
  NotAnEntry {
    /// The comlog.
    path: PathBuf,
    /// The line, from 1.
    line: u64,
    /// Why the line is not an entry.
    #[source]
    source: serde_json::Error,
  },
  /// An entry is not in its place.
  #[error("line {line} of the comlog {path} has seq {seq}, so an entry is missing or out of order")]
  OutOfOrder {
    /// The comlog.
    path: PathBuf,
    /// The line, from 1.
    line: u64,
    /// The seq that the entry has.
    seq: u64,
  },
  /// An entry cannot be written as JSON.
  #[error("cannot write an entry of the comlog as JSON: {0}")]
  Encode(#[source] serde_json::Error),
}

/// A job's comlog, open to add entries at its end.
#[derive(Debug)]
pub struct Comlog {
  path: PathBuf,
  file: File,
  next: u64,
}

impl Comlog {
  /// Opens the comlog at `path`, or makes it, and gives what it held: its
  /// whole entries, and its torn last line, if a crash left one. Each entry
  /// that is there already must be whole and in its place.
  ///
  /// A torn last line is cut off, and the cut is on disk before `open`
  /// returns. `open` gives the torn line back, so that the caller can say
  /// that a crash left it.
  pub fn open(path: &Path) -> Result<(Self, Contents), ComlogError> {
    let contents = read(path)?;
    let file = OpenOptions::new()
      .create(true)
      .append(true)
      .open(path)
      .map_err(|source| io_error("open", path, source))?;
    if let Some(torn) = contents.torn {
      file
        .set_len(torn.at)
        .map_err(|source| io_error("cut the torn last line of", path, source))?;
      file
        .sync_all()
        .map_err(|source| io_error("sync", path, source))?;
    }
    let comlog = Self {
      path: path.to_owned(),
      file,
      next: count(contents.entries.len()).saturating_add(1),
    };
    Ok((comlog, contents))
  }

  /// Adds one entry at the end of the comlog. It returns when the entry is
  /// on disk.
  pub fn append(&mut self, at: Timestamp, kind: EventKind) -> Result<(), ComlogError> {
    let entry = Entry {
      seq: self.next,
      at,
      kind,
    };
    let mut line = serde_json::to_vec(&entry).map_err(ComlogError::Encode)?;
    line.push(b'\n');
    self
      .file
      .write_all(&line)
      .map_err(|source| io_error("write", &self.path, source))?;
    self
      .file
      .sync_data()
      .map_err(|source| io_error("sync", &self.path, source))?;
    self.next = self.next.saturating_add(1);
    Ok(())
  }
}

/// Reads each whole entry of the comlog at `path`, in order, and reports a
/// torn last line. A comlog that does not exist has no entries.
pub fn read(path: &Path) -> Result<Contents, ComlogError> {
  let bytes = match fs::read(path) {
    Ok(bytes) => bytes,
    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Contents::default()),
    Err(source) => return Err(io_error("read", path, source)),
  };
  let whole = bytes
    .iter()
    .rposition(|&byte| byte == b'\n')
    .map_or(0, |last| last + 1);
  let (body, rest) = bytes.split_at(whole);
  let lines = body
    .strip_suffix(b"\n")
    .map(|text| text.split(|&byte| byte == b'\n'));
  let mut entries = Vec::new();
  for (place, line) in (1..).zip(lines.into_iter().flatten()) {
    let entry: Entry = serde_json::from_slice(line).map_err(|source| ComlogError::NotAnEntry {
      path: path.to_owned(),
      line: place,
      source,
    })?;
    if entry.seq != place {
      return Err(ComlogError::OutOfOrder {
        path: path.to_owned(),
        line: place,
        seq: entry.seq,
      });
    }
    entries.push(entry);
  }
  let torn = (!rest.is_empty()).then(|| Torn {
    at: count(whole),
    bytes: count(rest.len()),
  });
  Ok(Contents { entries, torn })
}

/// True if the entries hold the host's `WorkspaceReady` entry. The host
/// writes it only after it made the job's workspace, so it is the one rule
/// that the workspace is ready: cymgr begins a job only on it, and a
/// restart starts the job's cymgr only on it. A directory at the
/// workspace's path is not enough, because a make that failed can leave
/// one.
pub fn workspace_ready(entries: &[Entry]) -> bool {
  entries
    .iter()
    .any(|entry| matches!(entry.kind, EventKind::WorkspaceReady { .. }))
}

/// True if the entries show that the job began: a task's start, a task's
/// end, or the seal of a log. cymgr writes these, and cybrid writes a task's
/// end only for a job that no cymgr runs: one that a cancel ends, one whose
/// cymgr is gone, or one whose unit the memory limit stopped.
pub fn began(entries: &[Entry]) -> bool {
  entries.iter().any(|entry| {
    matches!(
      entry.kind,
      EventKind::TaskStarted { .. } | EventKind::TaskEnded { .. } | EventKind::LogSealed { .. }
    )
  })
}

/// Each task's end that the entries hold, by task, with how long the task
/// took. This is the one place that says which end is a task's: the last
/// one. The fold reads these through [`ends`], and the status of a job reads
/// them whole.
pub fn task_ends(entries: &[Entry]) -> BTreeMap<TaskPath, (Outcome, Millis)> {
  entries
    .iter()
    .filter_map(|entry| match &entry.kind {
      EventKind::TaskEnded {
        task,
        end,
        took,
        counts,
        seal,
      } => Some((
        *task,
        (
          Outcome {
            end: end.clone(),
            counts: *counts,
            seal: seal.clone(),
          },
          *took,
        ),
      )),
      _ => None,
    })
    .collect()
}

/// Each task's end that the entries hold, by task, as [`task_ends`] gives
/// it. The fold of a job reads these.
pub fn ends(entries: &[Entry]) -> BTreeMap<TaskPath, Outcome> {
  task_ends(entries)
    .into_iter()
    .map(|(task, (outcome, _))| (task, outcome))
    .collect()
}

/// The job's verdict, if the entries hold the job's end.
pub fn verdict(entries: &[Entry]) -> Option<Verdict> {
  entries.iter().find_map(|entry| match entry.kind {
    EventKind::JobEnded { verdict } => Some(verdict),
    _ => None,
  })
}

fn io_error(what: &'static str, path: &Path, source: io::Error) -> ComlogError {
  ComlogError::Io {
    what,
    path: path.to_owned(),
    source,
  }
}

#[cfg(test)]
mod tests {
  use std::fs;

  use crate::model::event::Millis;
  use crate::model::ids::{IdentityName, TaskPath};
  use crate::model::state::{NotRun, TaskEnd};

  use super::*;
  use crate::job::testdir::TestDir;

  fn kinds() -> Vec<EventKind> {
    vec![
      EventKind::TaskStarted {
        task: TaskPath::Step { step: 0 },
      },
      EventKind::CancelAsked {
        by: IdentityName::parse("core").unwrap(),
      },
    ]
  }

  const AT: Timestamp = Timestamp {
    unix_ms: 1_764_259_200_000,
  };

  #[test]
  fn a_comlog_that_does_not_exist_has_no_entries() {
    let dir = TestDir::new("comlog-none");
    assert_eq!(
      read(&dir.path().join("comlog.jsonl")).unwrap(),
      Contents::default()
    );
  }

  /// Entries of the kinds given, with seqs from 1.
  fn entries(kinds: Vec<EventKind>) -> Vec<Entry> {
    (1..)
      .zip(kinds)
      .map(|(seq, kind)| Entry { seq, at: AT, kind })
      .collect()
  }

  #[test]
  fn a_comlog_says_if_cymgr_began_the_job_and_what_the_job_s_verdict_is() {
    let begun = entries(kinds());
    assert!(began(&begun));
    assert_eq!(verdict(&begun), None);

    let task = TaskPath::Step { step: 0 };
    let ended_task = entries(vec![EventKind::TaskEnded {
      task,
      end: TaskEnd::NotRun {
        why: NotRun::JobCancelled,
      },
      took: Millis(0),
      counts: None,
      seal: None,
    }]);
    assert!(began(&ended_task));

    let asked = entries(vec![EventKind::CancelAsked {
      by: IdentityName::parse("core").unwrap(),
    }]);
    assert!(!began(&asked));
    assert_eq!(verdict(&asked), None);

    let ended = entries(vec![EventKind::JobEnded {
      verdict: Verdict::Fail,
    }]);
    assert!(!began(&ended));
    assert_eq!(verdict(&ended), Some(Verdict::Fail));
  }

  #[test]
  fn entries_come_back_in_order_with_seqs_from_1() {
    let dir = TestDir::new("comlog-order");
    let path = dir.path().join("comlog.jsonl");
    let (mut comlog, opened) = Comlog::open(&path).unwrap();
    assert_eq!(opened, Contents::default());
    for kind in kinds() {
      comlog.append(AT, kind).unwrap();
    }

    let contents = read(&path).unwrap();
    assert_eq!(contents.torn, None);
    let got: Vec<_> = contents.entries.iter().map(|e| e.kind.clone()).collect();
    assert_eq!(got, kinds());
    let seqs: Vec<u64> = contents.entries.iter().map(|e| e.seq).collect();
    let want: Vec<u64> = (1..=count(kinds().len())).collect();
    assert_eq!(seqs, want);
  }

  #[test]
  fn a_comlog_opened_again_goes_on_from_its_last_entry() {
    let dir = TestDir::new("comlog-again");
    let path = dir.path().join("comlog.jsonl");
    for kind in kinds() {
      Comlog::open(&path).unwrap().0.append(AT, kind).unwrap();
    }

    let entries = read(&path).unwrap().entries;
    let seqs: Vec<u64> = entries.iter().map(|e| e.seq).collect();
    let want: Vec<u64> = (1..=count(kinds().len())).collect();
    assert_eq!(seqs, want);
  }

  #[test]
  fn a_torn_last_line_is_reported_and_open_cuts_it() {
    let dir = TestDir::new("comlog-torn");
    let path = dir.path().join("comlog.jsonl");
    let (mut comlog, _) = Comlog::open(&path).unwrap();
    for kind in kinds() {
      comlog.append(AT, kind).unwrap();
    }
    drop(comlog);
    let whole = fs::read(&path).unwrap();
    let first = whole.split(|&byte| byte == b'\n').next().unwrap();
    let torn = &first[..first.len() / 2];
    fs::write(&path, [whole.as_slice(), torn].concat()).unwrap();
    let want = Torn {
      at: count(whole.len()),
      bytes: count(torn.len()),
    };

    let contents = read(&path).unwrap();
    assert_eq!(contents.torn, Some(want));
    assert_eq!(contents.entries.len(), kinds().len());

    let (mut comlog, opened) = Comlog::open(&path).unwrap();
    assert_eq!(opened, contents);
    assert_eq!(fs::read(&path).unwrap(), whole);
    comlog.append(AT, kinds()[0].clone()).unwrap();
    let after = read(&path).unwrap();
    assert_eq!(after.torn, None);
    let seqs: Vec<u64> = after.entries.iter().map(|e| e.seq).collect();
    let want: Vec<u64> = (1..=count(kinds().len()) + 1).collect();
    assert_eq!(seqs, want);
  }

  #[test]
  fn a_comlog_with_an_entry_out_of_its_place_is_refused() {
    let dir = TestDir::new("comlog-gap");
    let path = dir.path().join("comlog.jsonl");
    let (mut comlog, _) = Comlog::open(&path).unwrap();
    for kind in kinds() {
      comlog.append(AT, kind).unwrap();
    }
    let text = fs::read_to_string(&path).unwrap();
    let first = text.lines().next().unwrap();
    fs::write(&path, format!("{text}{first}\n")).unwrap();

    let line = count(kinds().len()) + 1;
    assert!(matches!(
      Comlog::open(&path),
      Err(ComlogError::OutOfOrder { line: l, seq: 1, .. }) if l == line
    ));
  }

  #[test]
  fn a_line_that_is_not_an_entry_is_refused() {
    let dir = TestDir::new("comlog-junk");
    let path = dir.path().join("comlog.jsonl");
    fs::write(&path, "{\"seq\":1}\n").unwrap();
    assert!(matches!(
      read(&path),
      Err(ComlogError::NotAnEntry { line: 1, .. })
    ));
  }
}
