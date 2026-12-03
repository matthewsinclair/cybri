//! The method jobs on a host (STaeb93a7): which jobs a caller sees, in which
//! order, what a live job's row says it uses, and the budget's cut. The
//! helpers that the host's tests share are in `support`.

use std::fs;
use std::process::Command;
use std::thread;
use std::time::Duration;

use cybrisvcs::facade::Facade;
use cybrisvcs::fatline::serve::Answer;
use cybrisvcs::host::launch::Session;
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::host::system::{cores, figures};
use cybrisvcs::model::calls::{Caller, JobRef, Submit};
use cybrisvcs::model::ids::{IdentityName, JobId, RequestId, VerbName};
use cybrisvcs::model::jobs::{HostCpu, HostUse, JobRow, Jobs, JobsOf, ProcUse, Unread};
use cybrisvcs::model::state::{JobState, TaskState};
use cybrisvcs::model::work::{Does, Each, ITEM, OnFail, Run, Step};
use cybrisvcs::wire::budget::Budget;
use testkit::dir::TestDir;

use crate::support::{
  AGENT, CYBRID, Empty, Fallible, Gate, HELD, Job, each_ended, facade, holding, in_time, said,
  step, submit_of, wait_all, work,
};

/// The jobs that `caller` sees, with at most `ended` ended jobs, CPU when
/// `cpu` is true, and `budget`.
fn jobs(facade: &Facade, caller: &Caller, ended: u32, cpu: bool, budget: Budget) -> Fallible<Jobs> {
  let asked = JobsOf { ended, cpu, budget };
  Ok(facade.jobs(caller, asked)?)
}

/// The ids of the rows, in their order.
fn ids(jobs: &Jobs) -> Vec<JobId> {
  jobs
    .jobs
    .items()
    .iter()
    .map(|row| row.job.clone())
    .collect()
}

/// Submits the job as `caller` with the request id `request`, and gives
/// its id.
fn submit(facade: &Facade, caller: &Caller, request: &str, job: &Job) -> Fallible<JobId> {
  Ok(facade.submit(caller, submit_of(request, job)?)?.job)
}

/// Waits as `caller` until each of the jobs has ended.
fn ended(facade: &Facade, caller: &Caller, jobs: &[JobId]) -> Fallible<()> {
  each_ended(&facade.wait(caller, wait_all(jobs))?);
  Ok(())
}

/// A job that the test cancels when this drops, so a test that fails
/// leaves no task that runs, and its directory goes after the job's end.
struct Cancels<'a> {
  facade: &'a Facade,
  job: JobId,
}

impl Drop for Cancels<'_> {
  fn drop(&mut self) {
    if let Err(error) = stop(self.facade, &self.job) {
      eprintln!("cannot end job {}: {error}", self.job);
    }
  }
}

/// Cancels the job as the host's own user, and waits for its end. It
/// checks nothing that panics, so a drop can call it while a test unwinds.
fn stop(facade: &Facade, job: &JobId) -> Fallible<()> {
  facade.cancel(&Caller::Local, JobRef { job: job.clone() })?;
  let waited = facade.wait(&Caller::Local, wait_all(std::slice::from_ref(job)))?;
  if waited.bound_passed {
    return Err(format!("job {job} did not end").into());
  }
  Ok(())
}

/// Checks that the row of an ended job gives no use and no task.
fn assert_bare(row: &JobRow) {
  assert_eq!(row.state, JobState::Ended, "{row:?}");
  assert_eq!((&row.usage, &row.own), (&None, &None), "{row:?}");
  assert!(row.tasks.is_empty(), "{row:?}");
}

// AT-0.56 (STaeb93a7, AC-0.4): jobs gives the jobs that status lets the
// caller see: the host's own user each job, and an agent only its own. The
// live jobs come first, in the order of their ids, then at most the asked
// count of the newest ended jobs. A row names who submitted it, null for
// the host's own user, and an ended job's row gives no use and no task.
#[test]
fn jobs_gives_the_jobs_that_status_lets_the_caller_see_live_first_then_the_newest_ended() {
  let dir = TestDir::new("jobs-reach");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let agent = Caller::Agent(IdentityName::parse(AGENT).unwrap());
  let plain = Job::plain().unwrap();
  let local = submit(&facade, &Caller::Local, "r1", &plain).unwrap();
  let first = submit(&facade, &agent, "r1", &plain).unwrap();
  let second = submit(&facade, &agent, "r2", &plain).unwrap();
  ended(
    &facade,
    &Caller::Local,
    &[local.clone(), first.clone(), second.clone()],
  )
  .unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let live = submit(&facade, &Caller::Local, "r2", &Job::held(&gate).unwrap()).unwrap();
  holding(&state, &live).unwrap();

  let all = u32::MAX;
  let seen = jobs(&facade, &Caller::Local, all, false, Budget::MAX).unwrap();
  let newest_first = [second.clone(), first.clone(), local.clone()];
  assert_eq!(
    ids(&seen),
    [&[live.clone()][..], &newest_first[..]].concat()
  );
  assert!(seen.jobs.is_whole(), "{seen:?}");
  let rows = seen.jobs.items();
  assert_eq!(rows[0].state, JobState::Running);
  for row in &rows[1..] {
    assert_bare(row);
  }
  let identity = |row: &JobRow| row.identity.clone().map(Caller::Agent);
  assert_eq!(identity(&rows[1]), Some(agent.clone()));
  assert_eq!(identity(&rows[3]), None, "the host's own user");

  let own = jobs(&facade, &agent, all, false, Budget::MAX).unwrap();
  assert_eq!(ids(&own), [second.clone(), first.clone()]);
  let one = jobs(&facade, &Caller::Local, 1, false, Budget::MAX).unwrap();
  assert_eq!(ids(&one), [live.clone(), second.clone()]);
  let none = jobs(&facade, &Caller::Local, 0, false, Budget::MAX).unwrap();
  assert_eq!(ids(&none), std::slice::from_ref(&live));

  gate.open();
  ended(&facade, &Caller::Local, &[live]).unwrap();
}

// AT-0.57 (STaeb93a7, AC-0.9): while a job runs, its row gives each task as
// status does, the use of each running task's process group, and its
// cymgr's own use, one process. A job with no cgroup sums its rows: its
// memory, and with CPU its CPU time, equal the sum of `own`'s and each
// running task's, from the same samples, and it says the sum is of its
// groups alone. A job whose lane has no limit gives none.
#[test]
fn a_running_job_s_row_gives_its_tasks_its_cymgr_and_the_sum_of_their_use() {
  let dir = TestDir::new("jobs-use");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let held = Job::held(&gate).unwrap();
  let id = submit(&facade, &Caller::Local, "r1", &held).unwrap();
  let _cancels = Cancels {
    facade: &facade,
    job: id.clone(),
  };
  holding(&state, &id).unwrap();

  for cpu in [false, true] {
    let seen = jobs(&facade, &Caller::Local, 0, cpu, Budget::MAX).unwrap();
    let row = &seen.jobs.items()[0];
    assert_eq!(row.tasks.len(), held.steps.len(), "{row:?}");
    let states: Vec<TaskState> = row.tasks.iter().map(|task| task.state).collect();
    assert_eq!(states, [TaskState::Running, TaskState::Planned], "{row:?}");
    let task = row.tasks[0].usage.as_ref().unwrap();
    assert!(
      row.tasks[1].usage.is_none(),
      "a planned task has no use: {row:?}"
    );
    let own = row.own.as_ref().unwrap();
    assert_eq!(own.processes, Some(1), "{own:?}");
    for part in [own, task] {
      assert!(part.memory_bytes.is_some_and(|bytes| bytes > 0), "{part:?}");
      assert_eq!(part.cpu_ns.is_some(), cpu, "{part:?}");
    }

    let whole = row.usage.as_ref().unwrap();
    assert!(whole.groups_only, "{whole:?}");
    assert_eq!(whole.charged_bytes, None);
    assert_eq!(whole.limit_bytes, None);
    let sum = |value: fn(&ProcUse) -> Option<u64>| value(own).zip(value(task)).map(|(a, b)| a + b);
    assert_eq!(whole.memory_bytes, sum(|part| part.memory_bytes));
    assert_eq!(whole.cpu_ns, sum(|part| part.cpu_ns));
    assert_eq!(seen.cybrid.processes, Some(1));
    assert_eq!(seen.host.cpu.is_some(), cpu);
  }

  gate.open();
  ended(&facade, &Caller::Local, &[id]).unwrap();
}

// AT-0.58 (STaeb93a7, AC-0.4): the answer fits its budget, and a row goes
// whole or not at all: the answer cuts the rows that do not fit, and says
// how many rows there are. The count of jobs comes from the size of one
// ended row, so that their rows pass the smallest budget.
#[test]
fn jobs_cuts_whole_rows_to_its_budget_and_says_how_many_there_are() {
  let dir = TestDir::new("jobs-budget");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let plain = Job::plain().unwrap();
  let first = submit(&facade, &Caller::Local, "r0", &plain).unwrap();
  ended(&facade, &Caller::Local, &[first]).unwrap();
  let all = u32::MAX;
  let one = jobs(&facade, &Caller::Local, all, false, Budget::MAX).unwrap();
  let row = serde_json::to_vec(&one.jobs.items()[0]).unwrap().len();
  let count = Budget::MIN.room() / row + 1;
  let mut submitted = Vec::new();
  for n in 1..count {
    submitted.push(submit(&facade, &Caller::Local, &format!("r{n}"), &plain).unwrap());
  }
  ended(&facade, &Caller::Local, &submitted).unwrap();

  let cut = jobs(&facade, &Caller::Local, all, false, Budget::MIN).unwrap();
  assert_eq!(cut.jobs.total(), u64::try_from(count).unwrap());
  assert!(cut.jobs.shown() < cut.jobs.total(), "{cut:?}");
  assert!(serde_json::to_vec(&cut).unwrap().len() <= Budget::MIN.room());
  let whole = jobs(&facade, &Caller::Local, all, false, Budget::MAX).unwrap();
  let shown = usize::try_from(cut.jobs.shown()).unwrap();
  assert_eq!(cut.jobs.items(), &whole.jobs.items()[..shown]);
}

/// The bytes that the N-byte task touches. It is under 32 MiB, Linux's most
/// bytes for one read of /dev/urandom, so one read fills a block of dd. It
/// is the only value of AC-0.9's tests that is written by hand.
const N: u64 = 16 << 20;

/// What the N-byte task says once it holds its N bytes.
const FULL: &str = "full";

/// The words that set `dd` to the program that the N-byte task's two dds
/// run. On Linux, it is a copy of the host's dd at `$4`, which no other
/// process maps. Pss gives each process that maps a page of a program's
/// file its part of the page, and uutils's dd is one program with the cat
/// that other tests' held tasks run. macOS's footprint counts no such page,
/// and macOS kills a copy of its dd.
const OWN_DD: &str = if cfg!(target_os = "macos") {
  "dd=dd"
} else {
  r#"dd=$4; cp "$(command -v dd)" "$dd""#
};

/// How long the tasks run between a test's two samples.
const WINDOW: Duration = Duration::from_millis(500);

/// The nanoseconds in a second.
const NS_PER_S: u64 = 1_000_000_000;

/// The nanoseconds of one tick of the clock that counts a process's CPU
/// time, from `getconf CLK_TCK`.
fn tick_ns() -> Fallible<u64> {
  let output = Command::new("getconf").arg("CLK_TCK").output()?;
  let per_s: u64 = String::from_utf8(output.stdout)?.trim().parse()?;
  Ok(NS_PER_S / per_s)
}

/// Submits `steps` as the host's own user, with the request id `request`.
fn submit_steps(facade: &Facade, request: &str, steps: Vec<Step>) -> Fallible<JobId> {
  let submit = Submit {
    request: RequestId::parse(request)?,
    work: work(steps)?,
  };
  Ok(facade.submit(&Caller::Local, submit)?.job)
}

/// A step that runs `script` for sh once for each of `items`, all at once,
/// with the item as `$1` and the gate's path as `$2`.
fn each(script: &str, items: &[&str], gate: &Gate) -> Fallible<Step> {
  Ok(Step {
    does: Does::Each(Each {
      items: items.iter().map(|item| (*item).to_owned()).collect(),
      at_once: u32::try_from(items.len())?,
      run: Run {
        verb: VerbName::parse("sh")?,
        args: ["-c", script, "sh", ITEM, gate.path()]
          .map(str::to_owned)
          .into(),
        bound: None,
        lens: None,
      },
    }),
    on_fail: OnFail::Go,
  })
}

/// The row of the job `job`, with CPU.
fn row_of(facade: &Facade, job: &JobId) -> Fallible<JobRow> {
  let seen = jobs(facade, &Caller::Local, 0, true, Budget::MAX)?;
  let found = seen
    .jobs
    .items()
    .iter()
    .find(|row| row.job == *job)
    .cloned();
  found.ok_or_else(|| format!("no row of job {job}").into())
}

/// The use of the task at `at` in the row.
fn task_use(row: &JobRow, at: usize) -> Fallible<&ProcUse> {
  let task = row.tasks.get(at).ok_or("no such task")?;
  task
    .usage
    .as_ref()
    .ok_or_else(|| format!("task {} gives no use", task.task).into())
}

/// The row of the job `job` once each of its tasks runs and gives its use.
fn all_running(facade: &Facade, job: &JobId) -> Fallible<JobRow> {
  let found = in_time(|| {
    let row = row_of(facade, job)?;
    let runs = |at: usize| task_use(&row, at).is_ok_and(|used| used.processes.is_some());
    Ok((!row.tasks.is_empty() && (0..row.tasks.len()).all(runs)).then_some(row.clone()))
  })?;
  found.ok_or_else(|| format!("the tasks of job {job} do not all run").into())
}

/// The rise of a CPU counter from `first` to `second`, and the time
/// between the two samples, W. A counter that goes down is an error.
fn rise(first: &ProcUse, second: &ProcUse) -> Fallible<(u64, u64)> {
  let (Some(before), Some(after)) = (first.cpu_ns, second.cpu_ns) else {
    return Err(format!("no CPU time: {first:?} {second:?}").into());
  };
  let delta = after.checked_sub(before).ok_or("cpu_ns went down")?;
  Ok((delta, second.at_ns.saturating_sub(first.at_ns)))
}

// AT-0.59 (STaeb93a7, AC-0.9): two tasks run at once. In the spinner, a
// grandchild in the task's process group spins, so it counts in the task's
// row. Over the window W between two samples, the spinner's CPU time rises
// by more than 0 and at most W on one core and one tick. The sleeper's
// rises by at most one tick, and less than the spinner's. No counter goes
// down. Each bound comes from W and the clock's tick alone.
#[test]
fn a_spinning_group_and_a_sleeping_task_give_cpu_time_within_cc_s_bounds() {
  let dir = TestDir::new("jobs-cpu");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let script = concat!(
    r#"exec 3<"$2"; if [ "$1" = spin ]; then ( while :; do :; done ) & fi; "#,
    "exec cat <&3",
  );
  let step = each(script, &["spin", "sleep"], &gate).unwrap();
  let id = submit_steps(&facade, "r1", vec![step]).unwrap();
  let _cancels = Cancels {
    facade: &facade,
    job: id.clone(),
  };
  let first = all_running(&facade, &id).unwrap();
  thread::sleep(WINDOW);
  let second = row_of(&facade, &id).unwrap();
  let tick = tick_ns().unwrap();

  let at = |row: &JobRow, task| task_use(row, task).unwrap().clone();
  let (spin, w) = rise(&at(&first, 0), &at(&second, 0)).unwrap();
  let (sleep, _) = rise(&at(&first, 1), &at(&second, 1)).unwrap();
  assert!(spin > 0, "the spinner used no CPU time");
  assert!(spin <= w + tick, "{spin} ns in a window of {w} ns");
  assert!(sleep <= tick, "the sleeper used {sleep} ns");
  assert!(spin > sleep, "{spin} ns against {sleep} ns");

  stop(&facade, &id).unwrap();
}

// AT-0.60 (STaeb93a7, AC-0.9): a task's row gives the bytes in RAM of its
// process group. First, a dd fills a FIFO with small blocks, and waits
// there with its next one (m1). Then a second dd reads N bytes of
// /dev/urandom into one block, and holds them while it waits to write them
// to another FIFO (m2). The task takes one byte of each FIFO before it says
// so, and then that FIFO's dd holds a whole block. m1 < N, and
// N <= m2 - m1 <= N + m1. The upper bound holds while the second dd's own
// bytes, less its block, are no more than sh's and the first dd's, which m1
// counts. The two dds are one program, so m1 is the margin, and no fraction
// of N is chosen.
#[test]
fn a_task_that_touches_n_bytes_grows_its_row_by_n_bytes_within_cc_s_bounds() {
  let dir = TestDir::new("jobs-memory");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let gate = Gate::new(dir.path()).unwrap();
  let fifo = |name: &str| -> Fallible<Gate> {
    let at = dir.path().join(name);
    fs::create_dir(&at)?;
    Ok(Gate::new(&at)?)
  };
  let (small, large) = (fifo("small").unwrap(), fifo("large").unwrap());
  let script = format!(
    concat!(
      r#"exec 3<"$1"; {own_dd}; "$dd" if=/dev/urandom of="$2" & "#,
      r#"dd if="$2" of=/dev/null bs=1 count=1; echo {held}; read -r _ <&3 || :; "#,
      r#""$dd" if=/dev/urandom of="$3" bs={n} count=1 & "#,
      r#"dd if="$3" of=/dev/null bs=1 count=1; echo {full}; wait"#,
    ),
    own_dd = OWN_DD,
    held = HELD,
    n = N,
    full = FULL,
  );
  let copy = dir.path().join("dd");
  let args = [
    "-c",
    script.as_str(),
    "sh",
    gate.path(),
    small.path(),
    large.path(),
    copy.to_str().unwrap(),
  ];
  let id = submit_steps(&facade, "r1", vec![step("sh", &args).unwrap()]).unwrap();
  let _cancels = Cancels {
    facade: &facade,
    job: id.clone(),
  };
  holding(&state, &id).unwrap();

  let bytes = |row: &JobRow| task_use(row, 0).ok().and_then(|used| used.memory_bytes);
  let m1 = bytes(&row_of(&facade, &id).unwrap()).unwrap();
  assert!(m1 < N, "m1 is {m1} bytes");
  gate.open();
  said(&state, &id, FULL).unwrap();
  let grown = in_time(|| {
    let m2 = bytes(&row_of(&facade, &id)?);
    Ok(m2.filter(|m2| m2.saturating_sub(m1) >= N))
  })
  .unwrap();
  let m2 = grown
    .ok_or_else(|| format!("the task did not grow by {N} bytes from {m1}"))
    .unwrap();
  assert!(m2 - m1 <= N + m1, "m1 {m1}, m2 {m2}");

  stop(&facade, &id).unwrap();
  drop((small, large));
}

// AT-0.61 (STaeb93a7, AC-0.9): the host's row gives the memory that facts
// gives as its total, and its memory in use, at most the total. On macOS,
// the host's CPU is not served: it gives no counter, and says so. On
// Linux, its busy time is at most its total, and its total rises by at
// most W on each core and one tick on each core. Linux counts busy time by
// whole ticks of the kernel, and idle time by a clock, so the error of its
// total grows with W. So the wait between the samples is the bound's slack,
// one tick on each core, and no longer.
#[test]
fn the_host_s_row_gives_facts_memory_and_its_cpu_within_cc_s_bounds() {
  let dir = TestDir::new("jobs-host");
  let state = StateDir::new(dir.path().join("state"));
  let facade = facade(&state, Empty, Session::new(CYBRID)).unwrap();
  let sample =
    || -> Fallible<HostUse> { Ok(jobs(&facade, &Caller::Local, 0, true, Budget::MAX)?.host) };
  let on = u64::from(cores().unwrap());
  let slack = on * tick_ns().unwrap();
  let first = sample().unwrap();
  thread::sleep(Duration::from_nanos(slack));
  let second = sample().unwrap();
  let total = figures().unwrap().memory_bytes;

  for host in [&first, &second] {
    let memory = &host.memory;
    assert_eq!(memory.total_bytes, Some(total), "{host:?}");
    assert!(
      memory.used_bytes.is_some_and(|used| used <= total),
      "{host:?}"
    );
  }
  if cfg!(target_os = "macos") {
    let not_served = HostCpu {
      busy_ns: None,
      total_ns: None,
      unread: Some(Unread::NotServed),
    };
    assert_eq!(second.cpu, Some(not_served));
    return;
  }
  let counters = |host: &HostUse| {
    let cpu = host.cpu.as_ref()?;
    cpu.busy_ns.zip(cpu.total_ns)
  };
  let (busy1, total1) = counters(&first).unwrap();
  let (busy2, total2) = counters(&second).unwrap();
  assert!(busy1 <= total1 && busy2 <= total2);
  let w = second.at_ns - first.at_ns;
  assert!(total2 - total1 <= w * on + slack, "{first:?} {second:?}");
}
