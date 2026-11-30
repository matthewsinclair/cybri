//! The registry and the log store: one directory for each job, under `jobs/`
//! in cybrid's state directory.
//!
//! A job's id is the time of its submit in milliseconds, and a count. The
//! host makes the job's directory to take the id, so two jobs never share
//! an id, after a restart too, while their directories are kept.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::host::restart::{Acceptance, accepted};
use crate::job::comlog::{self, ComlogError, Entry, Torn};
use crate::job::files::{JobDir, JobSpec};
use crate::job::run::write_durably;
use crate::model::event::Timestamp;
use crate::model::ids::{IdError, JobId};
use crate::model::work::{PlannedTask, WorkError};

/// Why the registry cannot read or write a job's directory.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
  /// An I/O call failed.
  #[error("cannot {what} {path}: {source}")]
  Io {
    /// What the call was for.
    what: &'static str,
    /// The path.
    path: PathBuf,
    /// The error of the call.
    #[source]
    source: io::Error,
  },
  /// A name under `jobs/` is not a job's id.
  #[error("{path} is not the directory of a job: {source}")]
  NotAJob {
    /// The path.
    path: PathBuf,
    /// Why its name is not an id.
    #[source]
    source: IdError,
  },
  /// A job's spec is not a spec.
  #[error("the job's spec {path} is not a spec: {source}")]
  Spec {
    /// The spec.
    path: PathBuf,
    /// Why it is not a spec.
    #[source]
    source: serde_json::Error,
  },
  /// A job's spec cannot be written as JSON.
  #[error("cannot write the job's spec as JSON: {0}")]
  Encode(#[source] serde_json::Error),
  /// A job's comlog has an entry, and the job has no spec. The host writes
  /// the spec first, so this job's directory was changed by another hand.
  #[error("the job in {path} has a comlog, and no spec")]
  NoSpec {
    /// The job's directory.
    path: PathBuf,
  },
  /// A job's comlog cannot be read.
  #[error(transparent)]
  Comlog(#[from] ComlogError),
}

/// What a job's directory holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
  /// The job.
  pub id: JobId,
  /// cymgr's spec, which holds the work.
  pub spec: JobSpec,
  /// The comlog's entries, in order.
  pub entries: Vec<Entry>,
  /// The torn last line of the comlog, which a crash left.
  pub torn: Option<Torn>,
}

/// Why a job's record cannot give its plan or its acceptance: the one error
/// of a record, for the host and for each view of a job.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
  /// The job's work cannot be planned.
  #[error("the work of job {job} cannot be planned: {source}")]
  Plan {
    /// The job.
    job: JobId,
    /// Why.
    #[source]
    source: WorkError,
  },
  /// The job's comlog does not start with its `Accepted` entry.
  #[error("the comlog of job {job} does not start with its Accepted entry")]
  NotAccepted {
    /// The job.
    job: JobId,
  },
}

impl Record {
  /// The tasks of the job's work, in the order of the work.
  pub fn plan(&self) -> Result<Vec<PlannedTask<'_>>, RecordError> {
    self.spec.work.plan().map_err(|source| RecordError::Plan {
      job: self.id.clone(),
      source,
    })
  }

  /// The job's `Accepted` entry, which must be the first entry of its
  /// comlog ([`accepted`]).
  pub fn accepted(&self) -> Result<Acceptance, RecordError> {
    accepted(&self.entries).ok_or_else(|| RecordError::NotAccepted {
      job: self.id.clone(),
    })
  }
}

/// cybrid's state directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDir {
  root: PathBuf,
}

impl StateDir {
  /// The state directory at `root`.
  pub fn new(root: impl Into<PathBuf>) -> Self {
    Self { root: root.into() }
  }

  /// The directory.
  pub fn root(&self) -> &Path {
    &self.root
  }

  /// The directory that holds each job's directory.
  pub fn jobs(&self) -> PathBuf {
    self.root.join("jobs")
  }

  /// The directory that holds the file of each secret, by its name, which hv
  /// writes by hand (hv's decision 91). The host reads it and writes nothing
  /// in it.
  pub fn secrets(&self) -> PathBuf {
    self.root.join("secrets")
  }

  /// The directory that holds the bytes of each transfer of a bundle that
  /// the host's mirror takes (`host::mirror`).
  pub fn transfers(&self) -> PathBuf {
    self.root.join("transfers")
  }

  /// The lock that a cybrid holds while it runs, so that no second cybrid
  /// takes the same jobs ([`take_lock`](crate::job::run::take_lock)).
  pub fn lock(&self) -> PathBuf {
    self.root.join("cybrid.lock")
  }

  /// The directory of the job `id`.
  pub fn job(&self, id: &JobId) -> JobDir {
    JobDir::new(self.jobs().join(id.as_str()))
  }

  /// Gives a new job its id, and makes the job's directory. The id is the
  /// milliseconds of `at`, and a count from 1 that goes up until the
  /// directory is new.
  pub fn claim(&self, at: Timestamp) -> Result<(JobId, JobDir), RegistryError> {
    let jobs = self.jobs();
    fs::create_dir_all(&jobs).map_err(|source| io_error("make", &jobs, source))?;
    let ms = at.unix_ms.max(0);
    let mut count: u64 = 1;
    loop {
      let name = format!("{ms}-{count}");
      let id = JobId::parse(&name).map_err(|source| RegistryError::NotAJob {
        path: jobs.join(&name),
        source,
      })?;
      let dir = self.job(&id);
      match fs::create_dir(dir.root()) {
        Ok(()) => return Ok((id, dir)),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
          count = count.saturating_add(1);
        }
        Err(source) => return Err(io_error("make", dir.root(), source)),
      }
    }
  }

  /// The id of each job, in the order in which the host took the ids. A name
  /// that starts with `.` is not a job's, eg a file that a file browser made.
  pub fn ids(&self) -> Result<Vec<JobId>, RegistryError> {
    let jobs = self.jobs();
    let listing = match fs::read_dir(&jobs) {
      Ok(listing) => listing,
      Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
      Err(source) => return Err(io_error("read", &jobs, source)),
    };
    let mut ids = Vec::new();
    for item in listing {
      let item = item.map_err(|source| io_error("read", &jobs, source))?;
      let name = item.file_name();
      let name = name.to_string_lossy();
      if name.starts_with('.') {
        continue;
      }
      let id = JobId::parse(&name).map_err(|source| RegistryError::NotAJob {
        path: item.path(),
        source,
      })?;
      ids.push(id);
    }
    ids.sort_by_key(order);
    Ok(ids)
  }

  /// Reads the directory of the job `id`. A job whose comlog has no whole
  /// entry is not a job yet: its submit did not end, so no client has its
  /// id. It gives `None`.
  pub fn read(&self, id: &JobId) -> Result<Option<Record>, RegistryError> {
    let dir = self.job(id);
    let comlog::Contents { entries, torn } = comlog::read(&dir.comlog())?;
    if entries.is_empty() {
      return Ok(None);
    }
    let path = dir.spec();
    let text = match fs::read(&path) {
      Ok(text) => text,
      Err(error) if error.kind() == io::ErrorKind::NotFound => {
        return Err(RegistryError::NoSpec {
          path: dir.root().to_owned(),
        });
      }
      Err(source) => return Err(io_error("read", &path, source)),
    };
    let spec =
      serde_json::from_slice(&text).map_err(|source| RegistryError::Spec { path, source })?;
    Ok(Some(Record {
      id: id.clone(),
      spec,
      entries,
      torn,
    }))
  }
}

/// Writes the job's spec in its directory, and returns when it is on disk.
/// The host writes it before the job's first event.
pub fn write_spec(dir: &JobDir, spec: &JobSpec) -> Result<(), RegistryError> {
  let path = dir.spec();
  let bytes = serde_json::to_vec(spec).map_err(RegistryError::Encode)?;
  write_durably(&path, &bytes).map_err(|source| io_error("write", &path, source))
}

/// The place of an id in the order in which the host took the ids: its
/// milliseconds, then its count. An id of another form comes after them.
fn order(id: &JobId) -> (u64, u64, String) {
  let text = id.as_str();
  let taken = text
    .split_once('-')
    .and_then(|(ms, count)| Some((ms.parse().ok()?, count.parse().ok()?)));
  let (ms, count) = taken.unwrap_or((u64::MAX, u64::MAX));
  (ms, count, text.to_owned())
}

fn io_error(what: &'static str, path: &Path, source: io::Error) -> RegistryError {
  RegistryError::Io {
    what,
    path: path.to_owned(),
    source,
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::job::comlog::Comlog;
  use crate::job::testdir::{TestDir, spec, step};
  use crate::model::event::EventKind;
  use crate::model::ids::IdentityName;

  const AT: Timestamp = Timestamp {
    unix_ms: 1_764_259_200_000,
  };

  #[test]
  fn a_claim_never_gives_an_id_twice_and_a_restart_goes_on_from_the_ids_on_disk() {
    let dir = TestDir::new("registry-claim");
    let state = StateDir::new(dir.path());
    let (first, first_dir) = state.claim(AT).unwrap();
    let (second, _) = state.claim(AT).unwrap();
    assert_ne!(first, second);
    assert!(first_dir.root().is_dir());

    let again = StateDir::new(dir.path());
    let (third, _) = again.claim(AT).unwrap();

    let taken = [first, second, third];
    assert_eq!(again.ids().unwrap(), taken);
  }

  #[test]
  fn ids_come_in_the_order_taken_and_a_dot_name_is_not_a_job() {
    let dir = TestDir::new("registry-order");
    let state = StateDir::new(dir.path());
    // More claims at one time than one digit can count, so an order by the
    // ids' text would put the tenth before the second.
    let ids: Vec<JobId> = (0..11).map(|_| state.claim(AT).unwrap().0).collect();
    fs::write(state.jobs().join(".DS_Store"), "").unwrap();

    assert_eq!(state.ids().unwrap(), ids);
  }

  #[test]
  fn a_directory_under_jobs_whose_name_is_not_an_id_is_refused() {
    let dir = TestDir::new("registry-not-a-job");
    let state = StateDir::new(dir.path());
    fs::create_dir_all(state.jobs().join("not an id")).unwrap();

    let listed = state.ids();

    assert!(
      matches!(listed, Err(RegistryError::NotAJob { .. })),
      "{listed:?}"
    );
  }

  #[test]
  fn a_job_is_read_back_once_its_comlog_has_an_entry() {
    let dir = TestDir::new("registry-read");
    let state = StateDir::new(dir.path());
    let (id, job) = state.claim(AT).unwrap();
    assert_eq!(state.read(&id).unwrap(), None);

    let spec = spec(&dir, vec![step("true", &[], None)]);
    write_spec(&job, &spec).unwrap();
    assert_eq!(state.read(&id).unwrap(), None);

    let (mut log, _) = Comlog::open(&job.comlog()).unwrap();
    let cancel = EventKind::CancelAsked {
      by: IdentityName::parse("core").unwrap(),
    };
    log.append(AT, cancel.clone()).unwrap();

    let record = state.read(&id).unwrap().unwrap();
    assert_eq!(record.id, id);
    assert_eq!(record.spec, spec);
    let kinds: Vec<EventKind> = record.entries.into_iter().map(|entry| entry.kind).collect();
    assert_eq!(kinds, [cancel]);
    assert_eq!(record.torn, None);
  }

  #[test]
  fn a_job_with_a_comlog_and_no_spec_is_an_error() {
    let dir = TestDir::new("registry-no-spec");
    let state = StateDir::new(dir.path());
    let (id, job) = state.claim(AT).unwrap();
    let (mut log, _) = Comlog::open(&job.comlog()).unwrap();
    log
      .append(
        AT,
        EventKind::CancelAsked {
          by: IdentityName::parse("core").unwrap(),
        },
      )
      .unwrap();

    let read = state.read(&id);

    assert!(
      matches!(read, Err(RegistryError::NoSpec { .. })),
      "{read:?}"
    );
  }
}
