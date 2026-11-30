use super::*;
use crate::job::testdir::{TestDir, spec, step};
use crate::model::ids::{RepoName, Rev, VerbName};
use crate::model::state::NotRun;
use crate::model::verdict::Verdict;
use crate::model::work::{Does, OnFail, Run, Step, Work};

/// A work of `steps` runs of the verb `true`.
fn work(steps: usize) -> Work {
  let run = Run {
    verb: VerbName::parse("true").unwrap(),
    args: Vec::new(),
    bound: None,
    lens: None,
  };
  Work {
    workspace: Workspace {
      repo: RepoName::parse("devbin").unwrap(),
      rev: Rev::parse(&"a".repeat(40)).unwrap(),
    },
    lane: None,
    bound: None,
    steps: (0..steps)
      .map(|_| Step {
        does: Does::Run(run.clone()),
        on_fail: OnFail::Go,
      })
      .collect(),
  }
}

// AT-81f8306a.31: when the host ends a job that no cymgr runs and some of
// its planned tasks have no end, cybrid's log gets a line that names the
// job and each lost task. A launcher can see a clean exit when a stop ends
// the job's unit, so this line is the one that the log has of the loss.
// When each task has its end, there is no line (C25).
#[test]
fn a_job_that_the_host_ends_with_lost_tasks_gives_a_line_that_names_them() {
  let job = JobId::parse("1795890684485-1").unwrap();
  let work = work(3);
  let plan = work.plan().unwrap();
  let exited = Outcome::from(TaskEnd::Exited { code: 0 });
  let mut ends = BTreeMap::from([(plan[0].path, exited.clone())]);
  let lost: Vec<String> = plan[1..].iter().map(|task| task.path.to_string()).collect();
  assert_eq!(
    lost_line(&job, &plan, &ends),
    Some(format!(
      "cybrid: job {job} has no cymgr and no end, so the host ends it, with {} task(s) lost: {}",
      lost.len(),
      lost.join(", ")
    ))
  );
  for task in &plan[1..] {
    ends.insert(task.path, exited.clone());
  }
  assert_eq!(lost_line(&job, &plan, &ends), None, "each task has its end");
}

/// One entry of a comlog, at `ms` milliseconds.
fn entry(seq: u64, ms: i64, kind: EventKind) -> Entry {
  Entry {
    seq,
    at: Timestamp { unix_ms: ms },
    kind,
  }
}

// AT-81f8306a.33: a job gets the limit of memory of the lane that its
// comlog says it was admitted to, and a job of a lane with no limit gets
// none. When its unit ends at the limit, each task that started and has no
// end ends at the limit, with the time since its start. A task that ended
// keeps its end, and a task that did not start gets none, so the fold
// reads it as lost. The verdict is incomplete, with the reason
// memory_limit by name, not a bare signal (C26).
#[test]
fn a_job_at_its_limit_of_memory_ends_each_started_task_at_the_limit() {
  use crate::host::policy::tests::file;
  use crate::host::policy::{HostOs, parse_for};
  use crate::model::ids::LaneName;
  use crate::model::verdict::{Verdict, Why};
  use serde_json::json;

  let limit = 8_u64 << 30;
  let mut text = file();
  text["jobs_run_in"] = json!("systemd_user");
  text["lanes"]["bats"]["memory_max_bytes"] = json!(limit);
  let policy = parse_for(&text.to_string(), HostOs::Linux).unwrap().policy;
  let admitted = |lane: &str| EventKind::Admitted {
    lane: LaneName::parse(lane).unwrap(),
  };
  assert_eq!(
    memory_max(&policy, &[entry(1, 0, admitted("bats"))]),
    Some(limit)
  );
  assert_eq!(memory_max(&policy, &[entry(1, 0, admitted("cargo"))]), None);
  assert_eq!(memory_max(&policy, &[]), None, "a job with no lane yet");

  let work = work(3);
  let plan = work.plan().unwrap();
  let (first, second) = (plan[0].path, plan[1].path);
  let started_at = 1_000;
  let now = Timestamp { unix_ms: 5_000 };
  let entries = [
    entry(1, 0, admitted("bats")),
    entry(2, 10, EventKind::TaskStarted { task: first }),
    entry(
      3,
      20,
      EventKind::TaskEnded {
        task: first,
        end: TaskEnd::Exited { code: 0 },
        took: Millis(10),
        counts: None,
        seal: None,
      },
    ),
    entry(4, started_at, EventKind::TaskStarted { task: second }),
  ];
  let at_limit = limit_ends(&entries, now);
  let took = Millis(u64::try_from(now.unix_ms - started_at).unwrap());
  assert_eq!(
    at_limit,
    [EventKind::TaskEnded {
      task: second,
      end: TaskEnd::MemoryLimit,
      took,
      counts: None,
      seal: None,
    }]
  );

  let mut all = entries.to_vec();
  let seq = u64::try_from(all.len()).unwrap();
  all.extend(
    at_limit
      .into_iter()
      .zip(seq + 1..)
      .map(|(kind, seq)| entry(seq, now.unix_ms, kind)),
  );
  let folded = fold(&plan, &comlog::ends(&all));
  assert_eq!(folded.verdict, Verdict::Incomplete);
  let whys: Vec<&Why> = folded.reasons.iter().map(|reason| &reason.why).collect();
  assert!(whys.contains(&&Why::MemoryLimit), "{whys:?}");
  assert_eq!(
    serde_json::to_value(TaskEnd::MemoryLimit).unwrap(),
    json!("memory_limit")
  );
  assert_eq!(
    serde_json::to_value(Why::MemoryLimit).unwrap(),
    json!("memory_limit")
  );
}

// AT-81f8306a.173: a job that a cancel ends before its cymgr began it ends
// by the job machine, as cymgr ends it (If4a13dc): the ask, each task's end
// as not run, and the job's end, incomplete. An ask that the comlog holds
// already is not recorded twice.
#[test]
fn a_cancel_before_the_job_began_ends_it_by_the_job_machine_with_one_ask() {
  let dir = TestDir::new("host-cancelled");
  let spec = spec(&dir, vec![step("true", &[], None), step("true", &[], None)]);
  let by = IdentityName::parse("core").unwrap();
  let asked = EventKind::CancelAsked { by: by.clone() };
  let ends: Vec<EventKind> = spec
    .work
    .plan()
    .unwrap()
    .iter()
    .map(|task| EventKind::TaskEnded {
      task: task.path,
      end: TaskEnd::NotRun {
        why: NotRun::JobCancelled,
      },
      took: Millis(0),
      counts: None,
      seal: None,
    })
    .collect();
  let ended = EventKind::JobEnded {
    verdict: Verdict::Incomplete,
  };

  let fresh = cancelled_records(&spec, &[], by.clone()).unwrap();
  let mut want = vec![asked.clone()];
  want.extend(ends.clone());
  want.push(ended.clone());
  assert_eq!(fresh, want);

  let again = cancelled_records(&spec, &[entry(1, 0, asked)], by).unwrap();
  let mut want = ends;
  want.push(ended);
  assert_eq!(again, want);
}
