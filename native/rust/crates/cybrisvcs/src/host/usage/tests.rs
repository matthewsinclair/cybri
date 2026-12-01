use std::process;

use testkit::dir::write;

use super::*;
use crate::host::system::figures;
use crate::job::files::unit_name;
use crate::job::testdir::TestDir;

/// Clock ticks in a second of a fixture host.
const TICKS_PER_S: u64 = 100;

/// The nanoseconds of one tick of a fixture host.
const NS_PER_TICK: u64 = 1_000_000_000 / TICKS_PER_S;

/// A process's `stat` in `/proc` with the command `command`, the group
/// `pgrp`, and `utime` and `stime`.
fn stat_line(pid: u32, command: &str, pgrp: u32, utime: u64, stime: u64) -> String {
  format!("{pid} ({command}) S 1 {pgrp} {pgrp} 0 -1 4194304 10 0 0 0 {utime} {stime} 0 0 20 0 1 0")
}

/// A process's `smaps_rollup` with `pss_kib` kB of Pss.
fn rollup(pss_kib: u64) -> String {
  format!("55d0-7ffd ---p 00000000 00:00 0  [rollup]\nRss: {pss_kib} kB\nPss: {pss_kib} kB\n")
}

/// Plants the process `pid` in the fixture `/proc` at `proc`.
fn plant(proc: &Path, pid: u32, pgrp: u32, ticks: (u64, u64), pss_kib: u64) {
  let dir = proc.join(pid.to_string());
  write(
    &dir.join("stat"),
    &stat_line(pid, "sh -c (x)", pgrp, ticks.0, ticks.1),
  );
  write(&dir.join("smaps_rollup"), &rollup(pss_kib));
}

/// The reads of a Linux host whose `/proc` and cgroup v2 are in `dir`.
fn fixture(dir: &TestDir) -> Usage {
  Usage::Linux {
    proc: dir.path().join("proc"),
    cgroups: dir.path().join("cgroup"),
    ticks_per_s: TICKS_PER_S,
  }
}

// AT-0.51 (STaeb93a7, AC-0.9): a process's stat gives its group and its
// utime plus stime, after the last `)`, so a command that holds `)` or a
// space does not move the fields. A line with too few fields gives nothing.
#[test]
fn a_process_s_stat_gives_its_group_and_its_cpu_ticks_whatever_its_command() {
  let line = stat_line(42, "sh -c (a) b", 40, 7, 5);
  let want = ProcStat {
    pgrp: 40,
    ticks: 7 + 5,
  };
  assert_eq!(proc_stat(&line), Some(want));
  for text in ["", "42 (sh) S 1 40", "42 sh S 1 40 40 0 -1 0 0 0 0 0 7 5"] {
    assert_eq!(proc_stat(text), None, "{text:?}");
  }
}

// AT-0.52 (STaeb93a7, AC-0.9): each form that a system gives reads as cc's
// meaning says, and a form that the host cannot read gives nothing, never
// 0. A tick count converts by u128: at macOS's 24 MHz timebase, a product
// in u64 overflows after 768 s of CPU time.
#[test]
fn each_system_form_reads_by_cc_s_meaning_and_an_unread_form_gives_nothing() {
  assert_eq!(smaps_pss(&rollup(3)), Some(3 * KIB));
  assert_eq!(smaps_pss("Pss: 3 MB\n"), None);

  let stat = "cpu  10 1 4 80 5 0 0 0 9 0\ncpu0 10 1 4 80 5 0 0 0 9 0\n";
  let total = 10 + 1 + 4 + 80 + 5;
  assert_eq!(proc_stat_cpu(stat), Some((total - 80 - 5, total)));
  assert_eq!(proc_stat_cpu("cpu  10 1 4\n"), None);

  let memory_stat = "anon 4096\nfile 8192\nshmem 1024\n";
  assert_eq!(resident_bytes(memory_stat), Some(4096 + 1024));
  assert_eq!(resident_bytes("file 8192\n"), None);
  assert_eq!(
    keyed("usage_usec 250\nuser_usec 200\n", "usage_usec"),
    Some(250)
  );

  let page = 16_384;
  let vm = format!(
    "Mach Virtual Memory Statistics: (page size of {page} bytes)\nPages free: 9.\n\
     Pages active: 3.\nPages inactive: 8.\nPages wired down: 2.\n\
     Pages occupied by compressor: 1.\n"
  );
  assert_eq!(vm_stat_used(&vm), Some((3 + 2 + 1) * page));
  assert_eq!(vm_stat_used("Pages active: 3.\n"), None);

  let timebase = 24_000_000;
  let cpu_s = 1_000;
  assert!(
    u64::MAX / timebase < cpu_s * 1_000_000_000,
    "the product overflows u64"
  );
  assert_eq!(
    ticks_to_ns(cpu_s * timebase, timebase),
    Some(cpu_s * 1_000_000_000)
  );
  assert_eq!(ticks_to_ns(1, 0), None);
}

// AT-0.53 (STaeb93a7, AC-0.9): on a Linux host, a process gives its Pss and
// its CPU time, and a group is the sum of each process whose stat names the
// group, each process once. A process or a group that is gone gives no
// value and says so. With no CPU asked, no CPU value is read. The host gives
// MemTotal, MemTotal less MemAvailable, and its busy and total CPU time.
#[test]
fn a_linux_host_reads_processes_groups_and_itself_from_proc() {
  let dir = TestDir::new("usage-linux");
  let usage = fixture(&dir);
  let proc = dir.path().join("proc");
  plant(&proc, 40, 40, (3, 1), 100);
  plant(&proc, 41, 40, (5, 2), 50);
  plant(&proc, 50, 50, (9, 9), 70);
  write(&proc.join("self").join("stat"), "not a process");

  let one = usage.process(41, true);
  assert_eq!(one.processes, Some(1));
  assert_eq!(one.memory_bytes, Some(50 * KIB));
  assert_eq!(one.cpu_ns, Some((5 + 2) * NS_PER_TICK));
  assert_eq!(one.unread, None);

  let group = usage.group(40, true);
  assert_eq!(group.processes, Some(2));
  assert_eq!(group.memory_bytes, Some((100 + 50) * KIB));
  assert_eq!(group.cpu_ns, Some((3 + 1 + 5 + 2) * NS_PER_TICK));
  assert_eq!(usage.group(40, false).cpu_ns, None);

  for gone in [usage.process(99, true), usage.group(99, true)] {
    assert_eq!(gone.memory_bytes, None);
    assert_eq!(gone.cpu_ns, None);
    assert_eq!(gone.unread, Some(Unread::Gone));
  }

  write(
    &proc.join("meminfo"),
    "MemTotal: 1000 kB\nMemFree: 100 kB\nMemAvailable: 400 kB\n",
  );
  write(&proc.join("stat"), "cpu  10 1 4 80 5 0 0 0 0 0\n");
  let host = usage.host(true);
  assert_eq!(host.memory.total_bytes, Some(1000 * KIB));
  assert_eq!(host.memory.used_bytes, Some((1000 - 400) * KIB));
  assert_eq!(host.memory.used_source, Some(UsedSource::LinuxMeminfo));
  let cpu = host.cpu.unwrap();
  assert_eq!(cpu.total_ns, Some((10 + 1 + 4 + 80 + 5) * NS_PER_TICK));
  assert_eq!(cpu.busy_ns, Some((10 + 1 + 4) * NS_PER_TICK));
  assert_eq!(usage.host(false).cpu, None);
}

// AT-0.54 (STaeb93a7, AC-0.9): a job in a unit of its own gives its unit's
// cgroup, found by its cymgr's cgroup: anon plus shmem as its memory, its
// charged bytes, and its CPU time. A cymgr in another cgroup gives no
// unit, so the caller sums the job's groups.
#[test]
fn a_job_in_its_own_unit_gives_its_cgroup_and_a_job_with_none_gives_nothing() {
  let dir = TestDir::new("usage-unit");
  let usage = fixture(&dir);
  let job = JobId::parse("1764300000000-1").unwrap();
  let slice = "/user.slice/user-1000.slice/user@1000.service/app.slice";
  let cgroup = format!("{slice}/{}.service", unit_name(&job));
  let unit = dir
    .path()
    .join("cgroup")
    .join(cgroup.trim_start_matches('/'));
  write(&unit.join("cpu.stat"), "usage_usec 250\nuser_usec 200\n");
  write(
    &unit.join("memory.stat"),
    "anon 4096\nfile 8192\nshmem 1024\n",
  );
  write(&unit.join("memory.current"), "16384\n");
  let proc = dir.path().join("proc");
  write(&proc.join("40").join("cgroup"), &format!("0::{cgroup}\n"));
  write(
    &proc.join("50").join("cgroup"),
    &format!("0::{slice}/cybri.service\n"),
  );

  let used = usage.unit(&job, 40, true).unwrap();
  assert_eq!(used.cpu_ns, Some(250 * NS_PER_US));
  assert_eq!(used.memory_bytes, Some(4096 + 1024));
  assert_eq!(used.charged_bytes, Some(16384));
  assert_eq!(used.limit_bytes, None);
  assert!(!used.groups_only);
  assert_eq!(used.unread, None);
  assert_eq!(usage.unit(&job, 40, false).unwrap().cpu_ns, None);
  assert_eq!(usage.unit(&job, 50, true), None);
  assert_eq!(usage.unit(&job, 99, true), None);
}

// AT-0.55 (STaeb93a7, AC-0.9): on this host, the test's own process gives
// one process, its memory above 0, and a CPU time that does not go down.
// The host's total memory is the memory that `facts` gives.
#[test]
fn this_host_reads_its_own_process_and_its_memory_as_facts_gives_it() {
  let usage = Usage::this();
  let first = usage.process(process::id(), true);
  let second = usage.process(process::id(), true);
  assert_eq!(first.processes, Some(1), "{first:?}");
  assert!(
    first.memory_bytes.is_some_and(|bytes| bytes > 0),
    "{first:?}"
  );
  assert!(second.at_ns >= first.at_ns);
  assert!(second.cpu_ns >= first.cpu_ns, "{first:?} {second:?}");
  assert!(first.cpu_ns.is_some(), "{first:?}");

  let host = usage.host(true);
  assert_eq!(
    host.memory.total_bytes,
    Some(figures().unwrap().memory_bytes)
  );
  assert!(host.memory.used_bytes.is_some(), "{host:?}");
  assert!(host.memory.used_bytes <= host.memory.total_bytes);
}
