use super::*;
use crate::model::ids::{RepoName, Rev, VerbName};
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
  let exited = Outcome {
    end: TaskEnd::Exited { code: 0 },
    counts: None,
  };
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
