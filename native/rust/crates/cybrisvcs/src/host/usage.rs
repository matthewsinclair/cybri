//! What the host, cybrid, each job, and each task use, for `jobs`
//! (STaeb93a7, by cc's meaning of 2026-12-01).
//!
//! Each value is a sample that the host reads at the call, with the host's
//! monotonic time of the read. A CPU value is a counter in nanoseconds: the
//! client makes a rate from two samples. A value that the host cannot read
//! is absent, never 0, and its sample says why ([`Unread`]).
//!
//! - Linux: a process's CPU time is `utime` plus `stime` of its `stat` in
//!   `/proc`, in clock ticks. Its memory is the `Pss` of its
//!   `smaps_rollup`, so a page that processes share counts once in their
//!   sum. A task's process group is each process whose `stat` gives the
//!   group. A job in a unit of its own is the unit's cgroup: `usage_usec`
//!   of `cpu.stat`, `anon` plus `shmem` of `memory.stat`, and
//!   `memory.current`. The host is the `cpu` line of `/proc/stat`, and
//!   `MemTotal` and `MemAvailable` of `/proc/meminfo`.
//! - macOS: a process's CPU time and its footprint come from
//!   `proc_pid_rusage` (libproc), and a group's processes from
//!   `proc_listpids` by the group. The CPU time is in ticks of the Mach
//!   timebase, whose frequency the host reads once, at its start. The host's
//!   memory is `hw.memsize`, and the pages in use are the active, wired, and
//!   compressed pages of `vm_stat`. The host's CPU is not served: its load
//!   is in `facts` (decision 116).
//!
//! The Linux reads take the roots of `/proc` and of cgroup v2 as values, so
//! each one is tested on a fixture tree on any host (hv's decision 125).
//! What each system gives is read by pure functions.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rustix::time::{ClockId, clock_gettime};

use crate::host::system::{meminfo_bytes, meminfo_field};
use crate::job::peak::{CGROUP_ROOT, unit_cgroup};
use crate::model::ids::JobId;
use crate::model::jobs::{HostCpu, HostMemory, HostUse, JobUse, ProcUse, Unread, UsedSource};

/// Where Linux mounts the files of its processes.
const PROC_ROOT: &str = "/proc";

/// The nanoseconds in a second.
const NS_PER_S: u128 = 1_000_000_000;

/// The nanoseconds in a microsecond, the unit of a cgroup's CPU time.
const NS_PER_US: u64 = 1_000;

/// The bytes in a kB of `/proc`.
const KIB: u64 = 1_024;

/// How the host reads what its processes use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Usage {
  /// Linux, from `proc` and `cgroups`, the roots of `/proc` and of cgroup
  /// v2, with `ticks_per_s` clock ticks in a second of CPU time.
  Linux {
    /// The root of `/proc`.
    proc: PathBuf,
    /// The root of cgroup v2.
    cgroups: PathBuf,
    /// The clock ticks in a second, from `sysconf(_SC_CLK_TCK)`.
    ticks_per_s: u64,
  },
  /// macOS, with the frequency of the Mach timebase, or why the host has
  /// none.
  Macos {
    /// The ticks of the Mach timebase in a second, as `hw.tbfrequency`
    /// gave it at the host's start, or why the host has no frequency.
    ticks_per_s: Result<u64, Unread>,
  },
}

impl Usage {
  /// The reads of this host. On macOS, it reads the timebase's frequency
  /// once, here. A frequency of 0, or one that the host cannot read, is a
  /// fault of each CPU value.
  pub fn this() -> Usage {
    #[cfg(target_os = "macos")]
    {
      Usage::Macos {
        ticks_per_s: macos::timebase(),
      }
    }
    #[cfg(not(target_os = "macos"))]
    {
      Usage::linux()
    }
  }

  /// The reads of a Linux host, at `/proc` and the root of cgroup v2.
  pub fn linux() -> Usage {
    Usage::Linux {
      proc: PathBuf::from(PROC_ROOT),
      cgroups: PathBuf::from(CGROUP_ROOT),
      ticks_per_s: rustix::param::clock_ticks_per_second(),
    }
  }

  /// What the whole host uses. With `cpu` false, it reads no CPU counter.
  /// `total_bytes` is the memory that `facts` gives.
  pub fn host(&self, cpu: bool) -> HostUse {
    match self {
      Usage::Linux {
        proc, ticks_per_s, ..
      } => linux_host(proc, *ticks_per_s, cpu),
      Usage::Macos { .. } => macos_host(cpu),
    }
  }

  /// What the one process `pid` uses, eg cybrid's or a cymgr's.
  pub fn process(&self, pid: u32, cpu: bool) -> ProcUse {
    self.processes(Members::One(pid), cpu)
  }

  /// What each process of the process group `pgid` uses, eg a task's.
  pub fn group(&self, pgid: u32, cpu: bool) -> ProcUse {
    self.processes(Members::Group(pgid), cpu)
  }

  /// What the unit of the job `job` uses, from the cgroup of its cymgr
  /// `cymgr`, when the job runs in a unit of its own on Linux. Nothing for
  /// a job with no unit: the caller then sums the job's process groups.
  /// The answer has no limit: the job's lane gives it.
  pub fn unit(&self, job: &JobId, cymgr: u32, cpu: bool) -> Option<JobUse> {
    let Usage::Linux { proc, cgroups, .. } = self else {
      return None;
    };
    let own = fs::read_to_string(proc.join(cymgr.to_string()).join("cgroup")).ok()?;
    let unit = unit_cgroup(&own, cgroups, job)?;
    Some(read_unit(&unit, cpu))
  }

  /// What `members` use, read now.
  fn processes(&self, members: Members, cpu: bool) -> ProcUse {
    match self {
      Usage::Linux {
        proc, ticks_per_s, ..
      } => linux_processes(proc, members, cpu.then_some(*ticks_per_s)),
      Usage::Macos { ticks_per_s } => {
        let ticks = cpu.then(|| ticks_per_s.clone());
        macos_processes(members, ticks)
      }
    }
  }
}

/// The processes of a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Members {
  /// One process.
  One(u32),
  /// Each process of a process group.
  Group(u32),
}

/// The host's monotonic time now, in nanoseconds. Only the difference of
/// two times of one host has a meaning.
pub fn now_ns() -> u64 {
  let now = clock_gettime(ClockId::Monotonic);
  let secs = u128::try_from(now.tv_sec).unwrap_or(0);
  let nanos = u128::try_from(now.tv_nsec).unwrap_or(0);
  u64::try_from(secs * NS_PER_S + nanos).unwrap_or(u64::MAX)
}

/// `ticks` of a clock with `per_s` ticks in a second, in nanoseconds, by
/// u128 so that no product overflows. Nothing for a clock with no ticks,
/// or for a time that u64 cannot hold.
pub fn ticks_to_ns(ticks: u64, per_s: u64) -> Option<u64> {
  if per_s == 0 {
    return None;
  }
  u64::try_from(u128::from(ticks) * NS_PER_S / u128::from(per_s)).ok()
}

/// What a sum of processes gives: their count, and the sums of what each
/// gave.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Sum {
  processes: u32,
  ticks: u64,
  bytes: u64,
}

impl Sum {
  fn add(&mut self, ticks: u64, bytes: u64) {
    self.processes += 1;
    self.ticks = self.ticks.saturating_add(ticks);
    self.bytes = self.bytes.saturating_add(bytes);
  }

  /// The sample of the sum at `at_ns`, with its CPU time in nanoseconds by
  /// `per_s` ticks in a second when the call asked for CPU. No process
  /// gives no value: the processes ended between the list and the read.
  fn to_use(self, at_ns: u64, per_s: Option<Result<u64, Unread>>) -> ProcUse {
    if self.processes == 0 {
      return unread_proc(at_ns, Unread::Gone);
    }
    let (cpu_ns, unread) = match per_s {
      None => (None, None),
      Some(Ok(per_s)) => match ticks_to_ns(self.ticks, per_s) {
        Some(ns) => (Some(ns), None),
        None => (
          None,
          Some(fault("the CPU time does not fit the clock's ticks")),
        ),
      },
      Some(Err(why)) => (None, Some(why)),
    };
    ProcUse {
      at_ns,
      cpu_ns,
      memory_bytes: Some(self.bytes),
      processes: Some(self.processes),
      unread,
    }
  }
}

/// A sample at `at_ns` with no value, because of `why`.
fn unread_proc(at_ns: u64, why: Unread) -> ProcUse {
  ProcUse {
    at_ns,
    cpu_ns: None,
    memory_bytes: None,
    processes: None,
    unread: Some(why),
  }
}

/// A fault in the host's own words.
fn fault(detail: &str) -> Unread {
  Unread::Fault {
    detail: detail.to_owned(),
  }
}

/// The parts of a process's `stat` in `/proc` that the host reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcStat {
  /// The process group.
  pub pgrp: u32,
  /// `utime` plus `stime`, in clock ticks.
  pub ticks: u64,
}

/// The parts of `text`, a process's `stat` in `/proc`, that the host reads.
/// The fields after the command's `)`, which can hold any byte, are the
/// state, the parent, the group, and on, with `utime` and `stime` the 14th
/// and the 15th of the whole line.
pub fn proc_stat(text: &str) -> Option<ProcStat> {
  let (_, rest) = text.rsplit_once(')')?;
  let fields: Vec<&str> = rest.split_whitespace().collect();
  let number = |at: usize| fields.get(at)?.parse::<u64>().ok();
  Some(ProcStat {
    pgrp: fields.get(2)?.parse().ok()?,
    ticks: number(11)?.checked_add(number(12)?)?,
  })
}

/// The `Pss` of `text`, a process's `smaps_rollup`, in bytes.
pub fn smaps_pss(text: &str) -> Option<u64> {
  let line = text.lines().find(|line| line.starts_with("Pss:"))?;
  let mut words = line.split_whitespace().skip(1);
  let kib: u64 = words.next()?.parse().ok()?;
  (words.next()? == "kB").then_some(kib)?.checked_mul(KIB)
}

/// The fields of the `cpu` line of `/proc/stat` that make its total.
const CPU_FIELDS: usize = 8;

/// The place of idle on the `cpu` line, after its name.
const IDLE: usize = 3;

/// The place of iowait on the `cpu` line, after its name.
const IOWAIT: usize = 4;

/// The busy and the total ticks of all cores, from the `cpu` line of
/// `/proc/stat`. The total is user, nice, system, idle, iowait, irq,
/// softirq, and steal: guest time is in user already. Busy is the total
/// less idle and iowait.
pub fn proc_stat_cpu(text: &str) -> Option<(u64, u64)> {
  let line = text.lines().find(|line| line.starts_with("cpu "))?;
  let ticks: Vec<u64> = line
    .split_whitespace()
    .skip(1)
    .take(CPU_FIELDS)
    .map(str::parse)
    .collect::<Result<_, _>>()
    .ok()?;
  if ticks.len() < CPU_FIELDS {
    return None;
  }
  let total = ticks
    .iter()
    .try_fold(0_u64, |sum, &each| sum.checked_add(each))?;
  let idle = ticks.get(IDLE)?.checked_add(*ticks.get(IOWAIT)?)?;
  Some((total.checked_sub(idle)?, total))
}

/// The value of the line `key` of `text`, a cgroup's flat keyed file, eg
/// `usage_usec` of `cpu.stat`.
pub fn keyed(text: &str, key: &str) -> Option<u64> {
  text.lines().find_map(|line| {
    let (name, value) = line.split_once(' ')?;
    (name == key).then(|| value.trim().parse().ok())?
  })
}

/// The bytes that a job's processes use, from its cgroup's `memory.stat`:
/// `anon` plus `shmem`. Page cache, which the kernel takes back at the
/// limit, is not in it.
pub fn resident_bytes(memory_stat: &str) -> Option<u64> {
  keyed(memory_stat, "anon")?.checked_add(keyed(memory_stat, "shmem")?)
}

/// The bytes in use from `text`, the output of `vm_stat`: the active, the
/// wired, and the compressed pages, by the page size on its first line.
pub fn vm_stat_used(text: &str) -> Option<u64> {
  let size: u64 = text
    .lines()
    .next()?
    .split_once("page size of ")?
    .1
    .split_whitespace()
    .next()?
    .parse()
    .ok()?;
  let pages = |key: &str| -> Option<u64> {
    let value = text.lines().find_map(|line| line.strip_prefix(key))?;
    value.trim().trim_end_matches('.').parse().ok()
  };
  let used = pages("Pages active:")?
    .checked_add(pages("Pages wired down:")?)?
    .checked_add(pages("Pages occupied by compressor:")?)?;
  used.checked_mul(size)
}

/// What the host uses on Linux, from `/proc` at `proc`. The CPU counters
/// come first, next to the clock, because a rate needs the time of their
/// read.
fn linux_host(proc: &Path, ticks_per_s: u64, cpu: bool) -> HostUse {
  let at_ns = now_ns();
  let cpu = cpu.then(|| {
    let ticks = fs::read_to_string(proc.join("stat"))
      .ok()
      .and_then(|text| proc_stat_cpu(&text));
    let ns = ticks.and_then(|(busy, total)| {
      Some((
        ticks_to_ns(busy, ticks_per_s)?,
        ticks_to_ns(total, ticks_per_s)?,
      ))
    });
    match ns {
      Some((busy, total)) => HostCpu {
        busy_ns: Some(busy),
        total_ns: Some(total),
        unread: None,
      },
      None => no_cpu(fault("cannot read the cpu line of /proc/stat")),
    }
  });
  let memory = match fs::read_to_string(proc.join("meminfo")) {
    Ok(text) => {
      let total = meminfo_bytes(&text);
      let available = meminfo_field(&text, "MemAvailable");
      let used = total.zip(available).and_then(|(t, a)| t.checked_sub(a));
      HostMemory {
        total_bytes: total,
        used_bytes: used,
        used_source: Some(UsedSource::LinuxMeminfo),
        unread: (total.is_none() || used.is_none()).then(|| fault("/proc/meminfo's form")),
      }
    }
    Err(_) => no_memory(fault("cannot read /proc/meminfo")),
  };
  HostUse { at_ns, memory, cpu }
}

/// A host's memory with no value, because of `why`.
fn no_memory(why: Unread) -> HostMemory {
  HostMemory {
    total_bytes: None,
    used_bytes: None,
    used_source: None,
    unread: Some(why),
  }
}

/// A host's CPU with no value, because of `why`.
fn no_cpu(why: Unread) -> HostCpu {
  HostCpu {
    busy_ns: None,
    total_ns: None,
    unread: Some(why),
  }
}

/// What `members` use on Linux, from `/proc` at `proc`, with CPU time when
/// `ticks_per_s` is there. The clock's read comes after the list of the
/// group, next to the CPU counters, because a rate needs the time of their
/// read. A process that ends while the host reads it is not in the sum.
fn linux_processes(proc: &Path, members: Members, ticks_per_s: Option<u64>) -> ProcUse {
  let pids = match members {
    Members::One(pid) => vec![pid],
    Members::Group(pgid) => match linux_group(proc, pgid) {
      Ok(pids) => pids,
      Err(_) => return unread_proc(now_ns(), fault("cannot list /proc")),
    },
  };
  let at_ns = now_ns();
  let mut sum = Sum::default();
  for pid in pids {
    let dir = proc.join(pid.to_string());
    let stat = fs::read_to_string(dir.join("stat"));
    let rollup = fs::read_to_string(dir.join("smaps_rollup"));
    if let (Ok(stat), Ok(rollup)) = (stat, rollup)
      && let (Some(stat), Some(pss)) = (proc_stat(&stat), smaps_pss(&rollup))
    {
      sum.add(stat.ticks, pss);
    }
  }
  sum.to_use(at_ns, ticks_per_s.map(Ok))
}

/// The pids of each process in `/proc` at `proc` whose group is `pgid`.
fn linux_group(proc: &Path, pgid: u32) -> io::Result<Vec<u32>> {
  let mut pids = Vec::new();
  for entry in fs::read_dir(proc)? {
    let entry = entry?;
    let Some(pid) = entry
      .file_name()
      .to_str()
      .and_then(|name| name.parse::<u32>().ok())
    else {
      continue;
    };
    let stat = fs::read_to_string(entry.path().join("stat"));
    if stat
      .ok()
      .and_then(|text| proc_stat(&text))
      .is_some_and(|stat| stat.pgrp == pgid)
    {
      pids.push(pid);
    }
  }
  pids.sort_unstable();
  Ok(pids)
}

/// The pid in the file at `path`, eg a task's or a cymgr's `pid` in its
/// job's directory. Nothing for a file that is not there or not a pid.
pub fn pid_in(path: &Path) -> Option<u32> {
  fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// What a job with no cgroup uses: the sum of `parts`, its cymgr's own
/// sample and each running task's group, from the same samples as their
/// rows, so the job's values equal the sum of its rows'. A part with no
/// value adds nothing. `groups_only` is true: a child that left its task's
/// group is not counted. The answer has no limit: the job's lane gives it.
pub fn job_sum(parts: &[&ProcUse]) -> JobUse {
  let at_ns = parts
    .iter()
    .map(|part| part.at_ns)
    .max()
    .unwrap_or_else(now_ns);
  let sum = |value: fn(&ProcUse) -> Option<u64>| {
    let values: Vec<u64> = parts.iter().filter_map(|part| value(part)).collect();
    (!values.is_empty()).then(|| {
      values
        .iter()
        .fold(0_u64, |total, &each| total.saturating_add(each))
    })
  };
  let memory_bytes = sum(|part| part.memory_bytes);
  JobUse {
    at_ns,
    cpu_ns: sum(|part| part.cpu_ns),
    memory_bytes,
    charged_bytes: None,
    limit_bytes: None,
    groups_only: true,
    unread: memory_bytes.is_none().then_some(Unread::Gone),
  }
}

/// What the job's unit, whose cgroup is at `unit`, uses now. The limit is
/// not in it, and `groups_only` is false.
fn read_unit(unit: &Path, cpu: bool) -> JobUse {
  let at_ns = now_ns();
  let read = |name: &str| fs::read_to_string(unit.join(name)).ok();
  let cpu_ns = cpu.then(|| {
    read("cpu.stat")
      .and_then(|text| keyed(&text, "usage_usec"))
      .and_then(|us| us.checked_mul(NS_PER_US))
  });
  let memory_bytes = read("memory.stat").and_then(|text| resident_bytes(&text));
  let charged_bytes = read("memory.current").and_then(|text| text.trim().parse().ok());
  let missing = cpu_ns == Some(None) || memory_bytes.is_none() || charged_bytes.is_none();
  JobUse {
    at_ns,
    cpu_ns: cpu_ns.flatten(),
    memory_bytes,
    charged_bytes,
    limit_bytes: None,
    groups_only: false,
    unread: missing.then(|| fault("cannot read the job's cgroup")),
  }
}

/// What the host uses on macOS. Its CPU is not served (decision 116).
fn macos_host(cpu: bool) -> HostUse {
  let at_ns = now_ns();
  HostUse {
    at_ns,
    memory: macos::memory(),
    cpu: cpu.then(|| no_cpu(Unread::NotServed)),
  }
}

/// What `members` use on macOS, with CPU time when `ticks_per_s` is there.
fn macos_processes(members: Members, ticks_per_s: Option<Result<u64, Unread>>) -> ProcUse {
  let at_ns = now_ns();
  match macos::sum(members) {
    Ok(sum) => sum.to_use(at_ns, ticks_per_s),
    Err(why) => unread_proc(at_ns, why),
  }
}

/// The reads that only macOS has: libproc, `sysctl`, and `vm_stat`.
#[cfg(target_os = "macos")]
mod macos {
  use libproc::pid_rusage::{RUsageInfoV2, pidrusage};
  use libproc::processes::{ProcFilter, pids_by_type};

  use super::{Members, Sum, fault, no_memory, vm_stat_used};
  use crate::host::system::{figures, run_bare, sysctl};
  use crate::model::jobs::{HostMemory, Unread, UsedSource};

  /// The path of `vm_stat`.
  const VM_STAT: &str = "/usr/bin/vm_stat";

  /// The frequency of the Mach timebase, from `hw.tbfrequency`.
  pub(super) fn timebase() -> Result<u64, Unread> {
    let text = sysctl(&["hw.tbfrequency"]).map_err(|_| fault("cannot read hw.tbfrequency"))?;
    match text.trim().parse::<u64>() {
      Ok(0) => Err(fault("hw.tbfrequency is 0")),
      Ok(per_s) => Ok(per_s),
      Err(_) => Err(fault("hw.tbfrequency is not a count")),
    }
  }

  /// The host's memory: `hw.memsize`, as `facts` gives it, and the pages
  /// in use from `vm_stat`.
  pub(super) fn memory() -> HostMemory {
    let Ok(figures) = figures() else {
      return no_memory(fault("cannot read hw.memsize"));
    };
    let used = run_bare("vm_stat", VM_STAT, &[])
      .ok()
      .and_then(|text| vm_stat_used(&text));
    HostMemory {
      total_bytes: Some(figures.memory_bytes),
      used_bytes: used,
      used_source: Some(UsedSource::MacosVm),
      unread: used.is_none().then(|| fault("cannot read vm_stat")),
    }
  }

  /// The sum of what `members` use. A process that ends while the host
  /// reads it is not in the sum.
  pub(super) fn sum(members: Members) -> Result<Sum, Unread> {
    let pids = match members {
      Members::One(pid) => vec![pid],
      Members::Group(pgrpid) => pids_by_type(ProcFilter::ByProgramGroup { pgrpid })
        .map_err(|_| fault("cannot list the process group"))?,
    };
    let mut sum = Sum::default();
    for pid in pids {
      let Ok(pid) = i32::try_from(pid) else {
        continue;
      };
      if let Ok(info) = pidrusage::<RUsageInfoV2>(pid) {
        let ticks = info.ri_user_time.saturating_add(info.ri_system_time);
        sum.add(ticks, info.ri_phys_footprint);
      }
    }
    Ok(sum)
  }
}

/// macOS's reads on a host that is not macOS: each one is not served.
#[cfg(not(target_os = "macos"))]
mod macos {
  use super::{Members, Sum, no_memory};
  use crate::model::jobs::{HostMemory, Unread};

  pub(super) fn memory() -> HostMemory {
    no_memory(Unread::NotServed)
  }

  pub(super) fn sum(_: Members) -> Result<Sum, Unread> {
    Err(Unread::NotServed)
  }
}

#[cfg(test)]
mod tests;
