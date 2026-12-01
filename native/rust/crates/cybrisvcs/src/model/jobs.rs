//! Jobs: the params and the answer of `jobs`, which lists the jobs that the
//! caller may see on a host, each with what it and its tasks use, and what
//! the host and cybrid use. `cybri-top`, the view of the swarm, reads it
//! (STaeb93a7).
//!
//! cc owns what each value means, and ic owns its shape on the wire. Each
//! value carries its unit in its name, and each sample carries its own time.
//! A CPU value is a counter, never a rate: the client makes a rate from two
//! samples. A value that the host did not read is absent, never 0, and the
//! sample says why. `facts` does not change: its shape refuses a field that
//! it does not know, so the use values are here.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::event::{Millis, Timestamp};
use crate::model::ids::{IdentityName, JobId, RepoName, RequestId, TaskPath, VerbName};
use crate::model::state::{JobState, TaskEnd, TaskState};
use crate::wire::{Budget, Shown};

/// The params of `jobs`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobsOf {
  /// How many of the host's most recent ended jobs the answer gives too,
  /// after its live jobs. With none, it gives no ended job. The budget is
  /// the only limit on them.
  #[serde(default)]
  pub ended: u32,
  /// True to read the CPU time of each row. With false, the host reads no
  /// CPU counter, and the answer has no CPU value.
  #[serde(default)]
  pub cpu: bool,
  /// The most bytes that the answer takes. With none, it is
  /// [`Budget::DEFAULT`].
  #[serde(default)]
  pub budget: Budget,
}

/// What `jobs` returns: the host's use, cybrid's use, and the jobs that the
/// caller may see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Jobs {
  /// When the host read the jobs, by its own clock.
  pub at: Timestamp,
  /// What the whole host uses.
  pub host: HostUse,
  /// What cybrid's own process uses.
  pub cybrid: ProcUse,
  /// Each live job that the caller may see, in the order of its id, and
  /// then at most the asked count of the most recent ended jobs, newest
  /// first, cut to the budget. A job is never cut in half.
  pub jobs: Shown<JobRow>,
}

/// What the whole host uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HostUse {
  /// The host's monotonic time of the sample, in nanoseconds. Only the
  /// difference of two samples of one host has a meaning.
  pub at_ns: u64,
  /// The host's memory.
  pub memory: HostMemory,
  /// The host's CPU time, when the call asked for CPU, and none when it did
  /// not. A macOS host that is asked gives no counter, with `unread`
  /// not_served: its load is in `facts`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cpu: Option<HostCpu>,
}

/// The host's memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HostMemory {
  /// The host's memory, in bytes.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub total_bytes: Option<u64>,
  /// The bytes in use, by the measure that `used_source` names.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub used_bytes: Option<u64>,
  /// How the host measured `used_bytes`. The two systems' measures differ,
  /// so a view never compares two hosts on it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub used_source: Option<UsedSource>,
  /// Why a value is absent, when one is.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unread: Option<Unread>,
}

/// How a host measures the memory in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UsedSource {
  /// Linux: MemTotal less MemAvailable, from /proc/meminfo.
  LinuxMeminfo,
  /// macOS: the active, wired, and compressed pages, from vm_stat.
  MacosVm,
}

/// The host's CPU time, as counters since the host started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HostCpu {
  /// The CPU time of all cores that was not idle, in nanoseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub busy_ns: Option<u64>,
  /// The CPU time of all cores, in nanoseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub total_ns: Option<u64>,
  /// Why a value is absent, when one is.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unread: Option<Unread>,
}

/// What a set of processes uses: one process, or each process of a task's
/// process group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcUse {
  /// The host's monotonic time of the sample, in nanoseconds.
  pub at_ns: u64,
  /// The user and system CPU time that the processes alive at the sample
  /// used since each started, in nanoseconds, when the call asked for CPU.
  /// The time of a process that ended is not in it, so a group's sum can
  /// go down when a member ends.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cpu_ns: Option<u64>,
  /// The bytes in RAM that the processes use now: Pss on Linux, so a page
  /// that they share counts once, and the footprint on macOS.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub memory_bytes: Option<u64>,
  /// How many processes the sample counts.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub processes: Option<u32>,
  /// Why a value is absent, when one is.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unread: Option<Unread>,
}

/// What a whole job uses: the unit's cgroup where the job has one, and the
/// sum of its process groups where it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobUse {
  /// The host's monotonic time of the sample, in nanoseconds.
  pub at_ns: u64,
  /// The CPU time that the job used, in nanoseconds, when the call asked
  /// for CPU.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cpu_ns: Option<u64>,
  /// The bytes in RAM that the job uses: anon and shmem of the cgroup, or
  /// the sum of its process groups. A mark that a job is near its limit
  /// compares this value with `limit_bytes`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub memory_bytes: Option<u64>,
  /// The bytes that the kernel charges to the job's cgroup, page cache and
  /// kernel memory included. A job with no cgroup gives none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub charged_bytes: Option<u64>,
  /// The memory limit of the job's lane, in bytes. A job with no limit
  /// gives none, never 0.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub limit_bytes: Option<u64>,
  /// True when the job has no cgroup, so the values are the sum of its
  /// tasks' process groups: a child that left its task's group is not
  /// counted.
  pub groups_only: bool,
  /// Why a value is absent, when one is.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub unread: Option<Unread>,
}

/// Why the host gives no value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Unread {
  /// The process ended between the list and the read.
  Gone,
  /// The host does not serve this value, eg the host's CPU on macOS.
  NotServed,
  /// The host could not read the value.
  Fault {
    /// The host's own words on the fault, eg that hw.tbfrequency is 0. They
    /// hold no path and no text from a job.
    detail: String,
  },
}

/// One job that the caller may see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobRow {
  /// The job.
  pub job: JobId,
  /// Where it stands.
  pub state: JobState,
  /// The identity that submitted it, or null for the host's own user.
  pub identity: Option<IdentityName>,
  /// The request id of its submit.
  pub request: RequestId,
  /// The project.
  pub repo: RepoName,
  /// When the host accepted it.
  pub accepted: Timestamp,
  /// What the whole job uses. An ended job gives none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub usage: Option<JobUse>,
  /// What the job's cymgr alone uses: Cybri's own cost for each job. An
  /// ended job gives none.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub own: Option<ProcUse>,
  /// Each task of a live job, in the order of the work. An ended job gives
  /// none.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub tasks: Vec<JobTask>,
}

/// One task of a live job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobTask {
  /// The task.
  pub task: TaskPath,
  /// Its verb.
  pub verb: VerbName,
  /// Where it stands.
  pub state: TaskState,
  /// How it ended, once it has ended.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub end: Option<TaskEnd>,
  /// How long it ran, once it has ended.
  #[serde(rename = "took_ms", default, skip_serializing_if = "Option::is_none")]
  pub took: Option<Millis>,
  /// What each process of the task's process group uses, while it runs.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub usage: Option<ProcUse>,
}

#[cfg(test)]
mod tests;
