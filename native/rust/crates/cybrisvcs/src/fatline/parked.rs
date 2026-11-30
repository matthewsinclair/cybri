//! The client's check of the parked jobs that `approvals.list` shows (hv's
//! decision 95, AC-81f8306a.32). A task on a host can stand in for its
//! cybrid, so the command line shows a list only when each job's digest,
//! repo, rev, and tasks are those of the whole work that the host sends with
//! it, and signs a grant only when that work digests to the digest that the
//! human names. A job's identity and parked_at, its lane and surface, and
//! each verb's class stay the host's word, which no digest covers.

use crate::model::calls::{Approvals, ParkedJob, ParkedTask};
use crate::model::event::WorkDigest;
use crate::model::ids::JobId;
use crate::model::work::WorkError;
use crate::wire::line::EncodeError;

/// Why the client does not show a list, or does not sign a grant.
#[derive(Debug, thiserror::Error)]
pub enum ParkedError {
  /// The host's digest of a job is not that of the work that it shows.
  #[error(
    "the host gives job {job} the digest {}, and the work that it shows has the digest {}: grant nothing on this host",
    .shown.0,
    .computed.0
  )]
  Digest {
    /// The job.
    job: JobId,
    /// The host's digest.
    shown: WorkDigest,
    /// The digest of the work that the host shows.
    computed: WorkDigest,
  },
  /// A job's repo or rev is not that of the work that the host shows.
  #[error(
    "the repo and the rev that the host gives job {job} are not those of the work that it shows: grant nothing on this host"
  )]
  Workspace {
    /// The job.
    job: JobId,
  },
  /// A job's tasks are not those of the work that the host shows.
  #[error(
    "the tasks that the host gives job {job} are not those of the work that it shows: grant nothing on this host"
  )]
  Tasks {
    /// The job.
    job: JobId,
  },
  /// The work that the host shows cannot be planned.
  #[error("the work that the host shows for job {job} cannot be planned: {why}")]
  Plan {
    /// The job.
    job: JobId,
    /// Why it cannot.
    why: WorkError,
  },
  /// The work that the host shows cannot be digested.
  #[error("the work that the host shows for job {job} cannot be digested: {why}")]
  Encode {
    /// The job.
    job: JobId,
    /// Why it cannot.
    why: EncodeError,
  },
  /// The list does not show the job of a grant.
  #[error("the host's list shows no parked job {job}, so nothing is signed")]
  Absent {
    /// The job.
    job: JobId,
  },
  /// The host cut its list before the job of a grant, so the client cannot
  /// read its work.
  #[error(
    "the host's list is cut at {shown} of {total} parked jobs, and does not show job {job}, so nothing is signed: cancel an older parked job first"
  )]
  Cut {
    /// The job.
    job: JobId,
    /// The jobs that the list shows.
    shown: u64,
    /// The jobs that are parked.
    total: u64,
  },
  /// The work of a grant's job does not have the digest that it names.
  #[error(
    "the work of job {job} has the digest {}, not that of --digest, so nothing is signed",
    .computed.0
  )]
  Other {
    /// The job.
    job: JobId,
    /// The digest of the job's work.
    computed: WorkDigest,
  },
}

/// The digest of a parked job's work, once the job's digest, repo, rev, and
/// tasks are those of its work.
fn checked(parked: &ParkedJob) -> Result<WorkDigest, ParkedError> {
  let job = || parked.job.clone();
  let computed =
    WorkDigest::of(&parked.work).map_err(|why| ParkedError::Encode { job: job(), why })?;
  if parked.digest != computed {
    return Err(ParkedError::Digest {
      job: job(),
      shown: parked.digest,
      computed,
    });
  }
  let workspace = &parked.work.workspace;
  if parked.repo != workspace.repo || parked.rev != workspace.rev {
    return Err(ParkedError::Workspace { job: job() });
  }
  let planned = parked
    .work
    .plan()
    .map_err(|why| ParkedError::Plan { job: job(), why })?;
  // Each row is made again from its planned task by the host's own
  // ParkedTask::of, with the row's own class, and compared whole, so a field
  // that the work gives a row is never left unchecked.
  let same = planned.len() == parked.tasks.len()
    && planned
      .iter()
      .zip(&parked.tasks)
      .all(|(want, shown)| ParkedTask::of(want, shown.class) == *shown);
  if !same {
    return Err(ParkedError::Tasks { job: job() });
  }
  Ok(computed)
}

/// Whether the client shows the list: each of its jobs passes the check.
pub fn listed(approvals: &Approvals) -> Result<(), ParkedError> {
  approvals
    .jobs
    .items()
    .iter()
    .try_for_each(|parked| checked(parked).map(drop))
}

/// Whether the client signs a grant of `job` with `digest`: the list
/// passes the check, it shows the job, and the job's work has that digest. A
/// job that is not as its work, the named one or another, shows that the host
/// cannot be believed, so nothing is signed there.
pub fn grantable(
  approvals: &Approvals,
  job: &JobId,
  digest: WorkDigest,
) -> Result<(), ParkedError> {
  listed(approvals)?;
  let jobs = &approvals.jobs;
  let Some(parked) = jobs.items().iter().find(|parked| parked.job == *job) else {
    let job = job.clone();
    return Err(if jobs.is_whole() {
      ParkedError::Absent { job }
    } else {
      ParkedError::Cut {
        job,
        shown: jobs.shown(),
        total: jobs.total(),
      }
    });
  };
  let computed = checked(parked)?;
  if computed != digest {
    return Err(ParkedError::Other {
      job: job.clone(),
      computed,
    });
  }
  Ok(())
}

#[cfg(test)]
mod tests;
