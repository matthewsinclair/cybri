//! Admission: cybrid is the one arbiter of what runs on its host.
//!
//! The book keeps one job for each caller and request id, each job's owner
//! and state, and a queue and a limit for each lane. It does no I/O, so the
//! host rebuilds it from the comlogs at each start.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::model::calls::Caller;
use crate::model::event::WorkDigest;
use crate::model::ids::{IdError, IdentityName, JobId, LaneName, RequestId};
use crate::model::state::JobState;

/// The name that stands for the host's own user ([`Caller::Local`]) in a
/// comlog. The host's policy refuses an identity of this name.
pub const LOCAL: &str = "local";

/// The name of a caller in a comlog: an agent's or the approver's
/// identity, or [`LOCAL`].
pub fn name_of(caller: &Caller) -> Result<IdentityName, IdError> {
  match caller {
    Caller::Agent(identity) | Caller::Approver(identity) => Ok(identity.clone()),
    Caller::Local => IdentityName::parse(LOCAL),
  }
}

/// The caller that a name in a comlog stands for.
pub fn caller_of(name: IdentityName) -> Caller {
  if name.as_str() == LOCAL {
    Caller::Local
  } else {
    Caller::Agent(name)
  }
}

/// What the book holds for a request id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
  /// The caller has not used the request id.
  New,
  /// The caller sent this work with this request id before: this job runs
  /// it.
  Again(JobId),
  /// The caller used this request id for other work: this job.
  Conflict(JobId),
}

/// What a cancel does with a job, by where the job stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
  /// The job has ended, so the cancel changes nothing.
  Ended,
  /// The job waited in its lane's queue. The book has taken it out, and the
  /// host ends it now.
  Dequeued,
  /// A thread of the host holds the job, which is in this state. The job's
  /// thread ends it before its cymgr starts, or its cymgr reads the cancel
  /// file.
  Held(JobState),
}

/// What a job's thread does when the job's cymgr could start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
  /// Start the job's cymgr: the job is `Running` now.
  Go,
  /// Start no cymgr. This identity asked to cancel the job, so the thread
  /// ends it.
  Cancelled(IdentityName),
}

/// The host's book of requests, jobs, and lanes.
#[derive(Debug, Default)]
pub struct Book {
  requests: HashMap<(Caller, RequestId), (JobId, WorkDigest)>,
  jobs: BTreeMap<JobId, Job>,
  lanes: BTreeMap<LaneName, Lane>,
}

#[derive(Debug)]
struct Job {
  owner: Caller,
  state: JobState,
  lane: Option<LaneName>,
  /// The identity that asked to cancel the job, if one did.
  cancel: Option<IdentityName>,
}

#[derive(Debug, Default)]
struct Lane {
  queue: VecDeque<JobId>,
  running: BTreeSet<JobId>,
}

impl Book {
  /// What the book holds for the caller's request id `request`, with the
  /// work whose digest is `work`.
  pub fn seen(&self, caller: &Caller, request: &RequestId, work: &WorkDigest) -> Seen {
    match self.requests.get(&(caller.clone(), request.clone())) {
      None => Seen::New,
      Some((job, held)) if held == work => Seen::Again(job.clone()),
      Some((job, _)) => Seen::Conflict(job.clone()),
    }
  }

  /// Takes a new job: the caller's request `request`, for the work whose
  /// digest is `work`. The job is in no lane yet.
  pub fn accept(&mut self, caller: Caller, request: RequestId, work: WorkDigest, job: JobId) {
    self
      .requests
      .insert((caller.clone(), request), (job.clone(), work));
    self.jobs.insert(
      job,
      Job {
        owner: caller,
        state: JobState::Queued,
        lane: None,
        cancel: None,
      },
    );
  }

  /// Puts the job at the end of the queue of `lane`.
  pub fn queue(&mut self, job: &JobId, lane: LaneName) {
    if let Some(held) = self.jobs.get_mut(job) {
      held.state = JobState::Queued;
      held.lane = Some(lane.clone());
      self
        .lanes
        .entry(lane)
        .or_default()
        .queue
        .push_back(job.clone());
    }
  }

  /// Gives the job a place in `lane`, in the state `state`. A job that had
  /// its lane before a restart keeps it.
  pub fn hold(&mut self, job: &JobId, lane: LaneName, state: JobState) {
    if let Some(held) = self.jobs.get_mut(job) {
      held.state = state;
      held.lane = Some(lane.clone());
      self
        .lanes
        .entry(lane)
        .or_default()
        .running
        .insert(job.clone());
    }
  }

  /// Takes each queued job that has room in its lane, in the order of the
  /// queue, and gives it its place. `limits` says how many jobs each lane
  /// runs at one time. Each job taken is `Preparing`.
  pub fn admit(&mut self, limits: &BTreeMap<LaneName, u32>) -> Vec<(JobId, LaneName)> {
    let mut taken = Vec::new();
    for (lane, held) in &mut self.lanes {
      let limit = limits
        .get(lane)
        .map_or(0, |&limit| usize::try_from(limit).unwrap_or(usize::MAX));
      while held.running.len() < limit {
        let Some(job) = held.queue.pop_front() else {
          break;
        };
        held.running.insert(job.clone());
        taken.push((job, lane.clone()));
      }
    }
    for (job, _) in &taken {
      self.set(job, JobState::Preparing);
    }
    taken
  }

  /// Sets the state of the job.
  pub fn set(&mut self, job: &JobId, state: JobState) {
    if let Some(held) = self.jobs.get_mut(job) {
      held.state = state;
    }
  }

  /// The job has ended: it leaves its lane, and its state is `Ended`.
  pub fn end(&mut self, job: &JobId) {
    if let Some(held) = self.jobs.get_mut(job) {
      held.state = JobState::Ended;
      if let Some(lane) = held.lane.as_ref().and_then(|lane| self.lanes.get_mut(lane)) {
        lane.running.remove(job);
        lane.queue.retain(|queued| queued != job);
      }
    }
  }

  /// The state of the job, if the caller can see it. The host's own user
  /// sees each job. An agent sees only the jobs that it submitted.
  pub fn state(&self, caller: &Caller, job: &JobId) -> Option<JobState> {
    let held = self.jobs.get(job)?;
    (*caller == Caller::Local || held.owner == *caller).then_some(held.state)
  }

  /// The job waits for the human's grant: it is in no lane, and no thread
  /// takes it.
  pub fn park(&mut self, job: &JobId) {
    self.set(job, JobState::Parked);
  }

  /// Each parked job, in the order of their ids, which is the order in which
  /// the host took them.
  pub fn parked(&self) -> Vec<JobId> {
    self
      .jobs
      .iter()
      .filter(|(_, held)| held.state == JobState::Parked && held.cancel.is_none())
      .map(|(job, _)| job.clone())
      .collect()
  }

  /// Where the job stands for a grant, whoever submitted it. A parked job
  /// whose cancel was taken is ending, so it stands as ended.
  pub fn stands(&self, job: &JobId) -> Option<JobState> {
    self
      .jobs
      .get(job)
      .map(|held| match (held.state, &held.cancel) {
        (JobState::Parked, Some(_)) => JobState::Ended,
        (state, _) => state,
      })
  }

  /// Takes the cancel that `by` asks for, if the caller can see the job, and
  /// says what the host does next. A parked job has no thread, so its first
  /// cancel ends it. A queued job leaves its queue, and no thread takes it
  /// after this. Only the first cancel of a queued job gets
  /// `Dequeued`, so one caller alone ends it: a queued job whose cancel was
  /// taken is that caller's to end, and a later cancel gets `Held`.
  pub fn cancel(&mut self, caller: &Caller, job: &JobId, by: IdentityName) -> Option<Asked> {
    let state = self.state(caller, job)?;
    let held = self.jobs.get_mut(job)?;
    if state == JobState::Ended {
      return Some(Asked::Ended);
    }
    if !matches!(state, JobState::Queued | JobState::Parked) || held.cancel.is_some() {
      held.cancel.get_or_insert(by);
      return Some(Asked::Held(state));
    }
    held.cancel = Some(by);
    if let Some(lane) = held.lane.as_ref().and_then(|lane| self.lanes.get_mut(lane)) {
      lane.queue.retain(|queued| queued != job);
    }
    Some(Asked::Dequeued)
  }

  /// Says if the job's thread may start its cymgr. If no cancel was asked,
  /// the job is `Running` from now on, and a later cancel goes to its cymgr
  /// through the cancel file.
  pub fn launch(&mut self, job: &JobId) -> Launch {
    // INVARIANT: a thread drives only a job that the book holds, because
    // the host puts each job in the book before it starts the job's thread.
    // So a job that the book does not hold cannot come here.
    let Some(held) = self.jobs.get_mut(job) else {
      return Launch::Go;
    };
    if let Some(by) = &held.cancel {
      return Launch::Cancelled(by.clone());
    }
    held.state = JobState::Running;
    Launch::Go
  }

  /// How many jobs each lane holds now: those that are being prepared, and
  /// those that run.
  pub fn in_use(&self) -> BTreeMap<LaneName, usize> {
    self
      .lanes
      .iter()
      .map(|(name, lane)| (name.clone(), lane.running.len()))
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::ids::Sha256;

  fn agent(text: &str) -> Caller {
    Caller::Agent(IdentityName::parse(text).unwrap())
  }

  fn job(text: &str) -> JobId {
    JobId::parse(text).unwrap()
  }

  fn request(text: &str) -> RequestId {
    RequestId::parse(text).unwrap()
  }

  fn lane(text: &str) -> LaneName {
    LaneName::parse(text).unwrap()
  }

  fn digest(text: &str) -> WorkDigest {
    WorkDigest(Sha256::of(text.as_bytes()))
  }

  #[test]
  fn local_names_the_host_s_own_user_in_a_comlog_and_back() {
    let local = name_of(&Caller::Local).unwrap();
    assert_eq!(local.as_str(), LOCAL);
    assert_eq!(caller_of(local), Caller::Local);
    let core = agent("core");
    assert_eq!(caller_of(name_of(&core).unwrap()), core);
  }

  #[test]
  fn a_request_id_gives_its_job_again_for_the_same_work_and_a_conflict_for_other_work() {
    let mut book = Book::default();
    let core = agent("core");
    assert_eq!(book.seen(&core, &request("r1"), &digest("a")), Seen::New);
    book.accept(core.clone(), request("r1"), digest("a"), job("j1"));

    assert_eq!(
      book.seen(&core, &request("r1"), &digest("a")),
      Seen::Again(job("j1"))
    );
    assert_eq!(
      book.seen(&core, &request("r1"), &digest("b")),
      Seen::Conflict(job("j1"))
    );
    assert_eq!(
      book.seen(&agent("other"), &request("r1"), &digest("a")),
      Seen::New
    );
  }

  #[test]
  fn a_lane_admits_no_more_jobs_than_its_limit_in_the_order_of_its_queue() {
    let mut book = Book::default();
    let cargo = lane("cargo");
    let ids: Vec<JobId> = ["j1", "j2", "j3"].into_iter().map(job).collect();
    let limit = ids.len() - 1;
    for (n, id) in ids.iter().enumerate() {
      book.accept(
        agent("core"),
        request(&format!("r{n}")),
        digest("a"),
        id.clone(),
      );
      book.queue(id, cargo.clone());
    }
    let limits = BTreeMap::from([(cargo.clone(), u32::try_from(limit).unwrap())]);

    let first = book.admit(&limits);
    let want: Vec<(JobId, LaneName)> = ids
      .iter()
      .take(limit)
      .map(|id| (id.clone(), cargo.clone()))
      .collect();
    assert_eq!(first, want);
    assert_eq!(book.admit(&limits), []);
    let last = &ids[limit];
    assert_eq!(book.state(&Caller::Local, last), Some(JobState::Queued));

    book.end(&ids[0]);
    assert_eq!(book.admit(&limits), [(last.clone(), cargo)]);
    assert_eq!(book.state(&Caller::Local, &ids[0]), Some(JobState::Ended));
    assert_eq!(book.state(&Caller::Local, last), Some(JobState::Preparing));
  }

  #[test]
  fn a_lane_that_the_policy_does_not_have_admits_nothing() {
    let mut book = Book::default();
    book.accept(agent("core"), request("r1"), digest("a"), job("j1"));
    book.queue(&job("j1"), lane("gone"));

    assert_eq!(book.admit(&BTreeMap::new()), []);
  }

  #[test]
  fn an_agent_sees_only_its_own_jobs_and_the_host_s_own_user_sees_each_job() {
    let mut book = Book::default();
    book.accept(agent("core"), request("r1"), digest("a"), job("j1"));

    assert_eq!(
      book.state(&agent("core"), &job("j1")),
      Some(JobState::Queued)
    );
    assert_eq!(book.state(&agent("other"), &job("j1")), None);
    assert_eq!(
      book.state(&Caller::Local, &job("j1")),
      Some(JobState::Queued)
    );
    assert_eq!(book.state(&Caller::Local, &job("j2")), None);
  }

  #[test]
  fn a_cancel_takes_a_queued_job_out_of_its_queue_and_marks_a_held_one() {
    let mut book = Book::default();
    let cargo = lane("cargo");
    let core = agent("core");
    for (n, id) in ["j1", "j2"].into_iter().enumerate() {
      book.accept(
        core.clone(),
        request(&format!("r{n}")),
        digest("a"),
        job(id),
      );
      book.queue(&job(id), cargo.clone());
    }
    let limits = BTreeMap::from([(cargo.clone(), 1)]);
    assert_eq!(book.admit(&limits), [(job("j1"), cargo.clone())]);
    let by = IdentityName::parse("core").unwrap();

    assert_eq!(book.cancel(&agent("other"), &job("j2"), by.clone()), None);
    assert_eq!(
      book.cancel(&core, &job("j2"), by.clone()),
      Some(Asked::Dequeued)
    );
    assert_eq!(
      book.cancel(&core, &job("j2"), by.clone()),
      Some(Asked::Held(JobState::Queued)),
      "only the first cancel of a queued job ends it"
    );
    assert_eq!(
      book.cancel(&core, &job("j1"), by.clone()),
      Some(Asked::Held(JobState::Preparing))
    );
    assert_eq!(book.launch(&job("j1")), Launch::Cancelled(by.clone()));

    book.end(&job("j1"));
    assert_eq!(
      book.admit(&limits),
      [],
      "the lane has room, and the cancelled job is not in its queue"
    );
    book.end(&job("j2"));
    assert_eq!(book.cancel(&core, &job("j1"), by), Some(Asked::Ended));
  }

  #[test]
  fn a_job_that_no_cancel_asked_for_launches_and_holds_its_place_until_its_end() {
    let mut book = Book::default();
    let cargo = lane("cargo");
    book.accept(agent("core"), request("r1"), digest("a"), job("j1"));
    book.queue(&job("j1"), cargo.clone());
    let admitted = book.admit(&BTreeMap::from([(cargo.clone(), 1)]));

    assert_eq!(
      book.in_use(),
      BTreeMap::from([(cargo.clone(), admitted.len())])
    );
    assert_eq!(book.launch(&job("j1")), Launch::Go);
    assert_eq!(
      book.state(&Caller::Local, &job("j1")),
      Some(JobState::Running)
    );
    book.end(&job("j1"));
    assert_eq!(book.in_use(), BTreeMap::from([(cargo, 0)]));
  }
}
