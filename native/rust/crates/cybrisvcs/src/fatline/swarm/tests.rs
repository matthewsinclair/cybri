//! The tests of the swarm's pure functions, for the view of the swarm,
//! STaeb93a7. They are its acceptance tests AT-0.10 to AT-0.13, of ic's
//! range.

use std::collections::BTreeMap;

use super::*;
use crate::model::ids::{HostName, JobId, RepoName, RequestId, TaskPath, VerbName};
use crate::model::jobs::{HostMemory, HostUse, JobTask, UsedSource};
use crate::model::state::JobState;
use crate::wire::hello::Peer;
use crate::wire::version::CURRENT;
use crate::wire::{Method, Shown};

/// A count of nanoseconds that each sample of a test adds to its clock.
const STEP_NS: u64 = 1_000_000_000;

/// A host's hello that names `methods`.
fn hello(methods: &[&str]) -> HelloOk {
  HelloOk {
    proto: CURRENT,
    peer: Peer {
      name: "cybrid".to_owned(),
      version: "0.1.0".to_owned(),
    },
    methods: methods.iter().map(|name| (*name).to_owned()).collect(),
  }
}

/// A host's facts.
fn facts() -> Facts {
  Facts {
    host: HostName::parse("host-1").unwrap(),
    at: Timestamp { unix_ms: 0 },
    os: "linux".to_owned(),
    arch: "aarch64".to_owned(),
    cores: 1,
    memory_bytes: 1 << 30,
    load: [0.0; 3],
    disks: Vec::new(),
    lanes: Vec::new(),
    tools: BTreeMap::new(),
    lenses: Vec::new(),
    cybrid: "0.1.0".to_owned(),
    soe: None,
  }
}

/// A set of processes' use at `at_ns`, with `cpu_ns` of CPU.
fn usage(at_ns: u64, cpu_ns: u64) -> ProcUse {
  ProcUse {
    at_ns,
    cpu_ns: Some(cpu_ns),
    memory_bytes: Some(1),
    processes: Some(1),
    unread: None,
  }
}

/// A host's jobs at `at_ns`: one running job of one running task, whose
/// CPU counters are `cpu_ns`.
fn jobs(at_ns: u64, cpu_ns: u64) -> Jobs {
  let task = JobTask {
    task: TaskPath::Step { step: 0 },
    verb: VerbName::parse("lint").unwrap(),
    state: TaskState::Running,
    end: None,
    took: None,
    usage: Some(usage(at_ns, cpu_ns)),
  };
  let row = JobRow {
    job: JobId::parse("j1").unwrap(),
    state: JobState::Running,
    identity: None,
    request: RequestId::parse("r1").unwrap(),
    repo: RepoName::parse("devbin").unwrap(),
    accepted: Timestamp { unix_ms: 0 },
    usage: Some(JobUse {
      at_ns,
      cpu_ns: Some(cpu_ns),
      memory_bytes: Some(1),
      charged_bytes: None,
      limit_bytes: None,
      groups_only: true,
      unread: None,
    }),
    own: Some(usage(at_ns, cpu_ns)),
    tasks: vec![task],
  };
  Jobs {
    at: Timestamp { unix_ms: 0 },
    host: HostUse {
      at_ns,
      memory: HostMemory {
        total_bytes: Some(2),
        used_bytes: Some(1),
        used_source: Some(UsedSource::LinuxMeminfo),
        unread: None,
      },
      cpu: None,
    },
    cybrid: usage(at_ns, cpu_ns),
    jobs: Shown::all(vec![row]),
  }
}

/// A swarm of one host whose cybrid serves jobs, at one sample.
fn swarm_at(at_ns: u64, cpu_ns: u64) -> Swarm {
  let reached = Reached {
    hello: hello(&[Method::Facts.as_str(), Method::Jobs.as_str()]),
    facts: Ok(facts()),
    jobs: Some(Ok(jobs(at_ns, cpu_ns))),
  };
  Swarm {
    schema: SCHEMA,
    at: Timestamp { unix_ms: 0 },
    interval_s: None,
    hosts: vec![node("h1", Ok(reached))],
  }
}

/// The acceptance test AT-0.10 of STaeb93a7, for AC-0.10: the percent
/// comes from two samples by one pure function: the right percent for given
/// counters, no value for a counter that went back or for no time, and no
/// value for a value that only one sample has. Each value of the graph gets
/// its percent by its key.
#[test]
fn the_percent_comes_from_two_samples_and_a_counter_that_goes_back_has_none() {
  let half = STEP_NS / 2;
  assert_eq!(percent((0, 0), (half, STEP_NS)), Some(50.0));
  assert_eq!(percent((half, 0), (0, STEP_NS)), None);
  assert_eq!(percent((0, STEP_NS), (half, STEP_NS)), None);
  let before = swarm_at(STEP_NS, 0);
  let mut after = swarm_at(2 * STEP_NS, half);
  rates(&before, &mut after);
  let keys: Vec<&String> = after.hosts[0].cpu_pct.keys().collect();
  let job = "j1";
  let mut want = [
    CYBRID_KEY.to_owned(),
    job.to_owned(),
    format!("{job}{OWN_SUFFIX}"),
    format!("{job}/{}", TaskPath::Step { step: 0 }),
  ];
  want.sort();
  assert_eq!(keys, want.iter().collect::<Vec<_>>());
  assert!(after.hosts[0].cpu_pct.values().all(|pct| *pct == 50.0));
  let mut first = swarm_at(STEP_NS, 0);
  let empty = Swarm {
    hosts: Vec::new(),
    ..first.clone()
  };
  rates(&empty, &mut first);
  assert!(first.hosts[0].cpu_pct.is_empty(), "{first:?}");
}

/// The acceptance test AT-0.11 of STaeb93a7, for AC-0.8: a cybrid whose
/// hello does not name jobs shows its jobs and use as not served, and its
/// host's line from facts is whole.
#[test]
fn a_cybrid_that_does_not_serve_jobs_shows_them_as_not_served() {
  let reached = Reached {
    hello: hello(&[Method::Facts.as_str()]),
    facts: Ok(facts()),
    jobs: None,
  };
  let host = node("old", Ok(reached));
  assert_eq!(host.jobs, Some(Reading::NotServed));
  let swarm = Swarm {
    hosts: vec![host],
    ..swarm_at(STEP_NS, 0)
  };
  let shown = table(&swarm, Shape::default());
  let lines = &shown.header;
  assert!(lines.iter().any(|line| line.contains("old")), "{lines:?}");
  let row = &shown.rows[0];
  assert!(row.iter().any(|cell| cell == "jobs not served"), "{row:?}");
  let json = serde_json::to_value(&swarm).unwrap();
  assert_eq!(json["hosts"][0]["jobs"], "not_served");
}

/// The acceptance test AT-0.12 of STaeb93a7, for AC-0.6: each column's name
/// has one home, the table's columns are those names in their order, and
/// the CPU column is there only with CPU.
#[test]
fn the_table_s_columns_are_the_names_of_their_one_home() {
  for (place, column) in Column::ALL.into_iter().enumerate() {
    assert_eq!(column as usize, place, "{column:?}");
  }
  let swarm = swarm_at(STEP_NS, 0);
  let all: Vec<&str> = Column::ALL.into_iter().map(Column::name).collect();
  let cpu = Shape {
    cpu: true,
    ..Shape::default()
  };
  assert_eq!(table(&swarm, cpu).columns, all);
  let plain = table(&swarm, Shape::default());
  assert!(!plain.columns.contains(&Column::Cpu.name()), "{plain:?}");
  let width = plain.columns.len();
  assert!(plain.rows.iter().all(|row| row.len() == width));
}

/// The acceptance test AT-0.13 of STaeb93a7, for AC-0.1: the header's
/// counts equal the rows of the table, with a row for each job, and with
/// wide a row for each task and for each job's own cymgr.
#[test]
fn the_header_s_counts_equal_the_rows_of_the_table() {
  let swarm = swarm_at(STEP_NS, 0);
  let counted = counts(&swarm);
  let shown = table(&swarm, Shape::default());
  let (host, job) = (Column::Host as usize, Column::Job as usize);
  let job_rows = shown.rows.iter().filter(|row| !row[job].is_empty()).count();
  let host_rows = shown
    .rows
    .iter()
    .filter(|row| !row[host].is_empty())
    .count();
  assert_eq!(host_rows, counted.hosts);
  assert_eq!(job_rows, counted.live_jobs);
  let header = &shown.header[0];
  let (hosts, reachable) = (quantity(counted.hosts, "host"), counted.reachable);
  let live = quantity(counted.live_jobs, "job");
  let running = quantity(counted.running_tasks, "task");
  let said = format!("{hosts} ({reachable} reachable)  {live} live  {running} running");
  assert!(header.contains(&said), "{header}");
  let wide = Shape {
    wide: true,
    ..Shape::default()
  };
  let jobs = shown_jobs(&swarm.hosts[0]);
  let tasks: usize = jobs.iter().map(|job| job.tasks.len()).sum();
  let owns = jobs.iter().filter(|job| job.own.is_some()).count();
  let more = table(&swarm, wide).rows.len() - shown.rows.len();
  assert_eq!(more, tasks + owns);
}

/// The width of the narrow terminal in Ie2e0e7c's test.
const NARROW_SCREEN: usize = 80;

/// Ie2e0e7c: a host's fault, and a fault of a host's jobs, each go on a line
/// of their own under the host's row, so the columns keep their widths and
/// the columns' line fits a narrow screen. The JSON keeps the fault whole.
#[test]
fn a_host_s_fault_goes_under_its_row_and_the_columns_fit_a_narrow_screen() {
  let long = "x".repeat(NARROW_SCREEN);
  let down = Fault::Failed(long.clone());
  let jobs_down = Fault::Failed(long);
  let reached = Reached {
    hello: hello(&[Method::Facts.as_str(), Method::Jobs.as_str()]),
    facts: Ok(facts()),
    jobs: Some(Err(jobs_down.clone())),
  };
  let mut swarm = swarm_at(STEP_NS, 0);
  swarm.hosts.push(node("far", Err(down.clone())));
  swarm.hosts.push(node("half", Ok(reached)));
  let shown = table(&swarm, Shape::default());
  let (host, job) = (Column::Host as usize, Column::Job as usize);
  let place_of = |name: &str| shown.rows.iter().position(|row| row[host] == name).unwrap();
  let notes = [
    (place_of("far"), down.words()),
    (place_of("half"), format!("jobs {}", jobs_down.words())),
  ];
  assert_eq!(shown.notes, BTreeMap::from(notes.clone()));
  for (place, _) in &notes {
    assert!(
      shown.rows[*place][job].is_empty(),
      "{:?}",
      shown.rows[*place]
    );
  }
  let printed = text(&shown);
  let lines: Vec<&str> = printed.lines().collect();
  let columns = lines[shown.header.len()];
  assert!(columns.chars().count() <= NARROW_SCREEN, "{columns:?}");
  for name in &shown.columns {
    assert!(columns.contains(name), "{columns:?} has no {name}");
  }
  for (_, note) in &notes {
    let under = format!("{NOTE_INDENT}{note}");
    let at = lines.iter().position(|line| *line == under).unwrap();
    assert!(
      lines[at - 1].contains("far") || lines[at - 1].contains("half"),
      "{lines:?}"
    );
  }
  let json = serde_json::to_value(&swarm).unwrap();
  assert_eq!(
    json["hosts"][1]["fault"],
    serde_json::to_value(&down).unwrap()
  );
}

/// A count's noun is plural for each count but one, so the view says
/// "1 host" and never "1 hosts".
#[test]
fn a_count_s_noun_is_plural_for_each_count_but_one() {
  for (count, words) in [(0, "0 jobs"), (1, "1 job"), (2, "2 jobs")] {
    assert_eq!(quantity(count, "job"), words);
  }
}
