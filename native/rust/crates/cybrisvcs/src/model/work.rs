//! Work: what a client asks a host to do. One job runs one [`Work`].

use serde::{Deserialize, Serialize};

use crate::model::LensName;
use crate::model::ids::{LaneName, RepoName, Rev, TaskPath, VerbName};

/// A length of time in whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Seconds(pub u64);

/// The place where a job runs: a fresh worktree of one project at one
/// commit.
///
/// The host makes the worktree for the job from its own store of the
/// project's objects. A client puts objects in that store with `tree.put`.
/// A job never runs in a project's canon tree. A tree with changes that are
/// not committed cannot be a workspace, so a client commits them first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
  /// The project.
  pub repo: RepoName,
  /// The commit. The host must hold it when it accepts the job, or the
  /// submit fails with `rev_missing`.
  pub rev: Rev,
}

/// What one job does: its steps, in order, in one workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
  /// The place where every step runs.
  pub workspace: Workspace,
  /// The lane that the job asks for. `None` gives the project's default
  /// lane in the host's policy. The policy says if the identity can use it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lane: Option<LaneName>,
  /// The longest time that the job can run, from the start of its first
  /// task. `None` gives the longest time that the grant allows. Time in the
  /// queue does not count. On the wire it is `bound_s`.
  #[serde(rename = "bound_s", default, skip_serializing_if = "Option::is_none")]
  pub bound: Option<Seconds>,
  /// The steps. A step starts when the step before it has ended.
  pub steps: Vec<Step>,
}

/// One step of a job, and what happens after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
  /// What the step runs.
  pub does: Does,
  /// What the steps after this one do if this step does not pass.
  #[serde(default)]
  pub on_fail: OnFail,
}

/// What a step runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Does {
  /// One verb, once. Its task has the path [`TaskPath::Step`].
  Run(Run),
  /// One verb, once for each item of a list. Each run is a task with the
  /// path [`TaskPath::Item`]. Every item runs, whatever the others do.
  Each(Each),
}

/// One run of a project verb.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
  /// The verb. The host reads its effect class from the project, never from
  /// the request.
  pub verb: VerbName,
  /// The arguments, in order. Each one goes to the verb as one argument,
  /// and no shell reads it. Step 5 of the spike checks them against the
  /// shape that the verb declares.
  #[serde(default)]
  pub args: Vec<String>,
  /// The longest time that one run can take. `None` gives the job's bound.
  /// On the wire it is `bound_s`.
  #[serde(rename = "bound_s", default, skip_serializing_if = "Option::is_none")]
  pub bound: Option<Seconds>,
  /// The lens that counts the output while the run goes. The counts of a
  /// test lens, eg TAP, are a part of the verdict.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lens: Option<LensName>,
}

/// One verb, once for each item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Each {
  /// The items, in order. An item's index is its place in this list.
  pub items: Vec<String>,
  /// The most runs of this step at one time. The grant can make it lower.
  pub at_once: u32,
  /// The run for each item. Each argument that is exactly [`ITEM`] becomes
  /// the item. No other text changes.
  pub run: Run,
}

/// The argument that [`Each`] replaces with the item.
pub const ITEM: &str = "{item}";

/// What the steps after a step do when that step does not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnFail {
  /// They do not run. Each one ends as not run. This is the default.
  #[default]
  Stop,
  /// They run.
  Go,
}

/// One task of a job, as its work plans it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedTask<'w> {
  /// The task's place in the work.
  pub path: TaskPath,
  /// The verb.
  pub verb: &'w VerbName,
  /// The arguments, with the item in place for a step that runs once for
  /// each item.
  pub args: Vec<String>,
  /// The task's own bound, if its run gives one.
  pub bound: Option<Seconds>,
  /// The lens for the task's output.
  pub lens: Option<&'w LensName>,
}

/// Why the host refuses a work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum WorkError {
  /// The work has no steps.
  #[error("the work has no steps")]
  NoSteps,
  /// A step that runs once for each item has no items.
  #[error("step {step} runs once for each item and has no items")]
  NoItems {
    /// The index of the step.
    step: u32,
  },
  /// A step that runs once for each item has an `at_once` of 0.
  #[error("step {step} has an at_once of 0")]
  ZeroAtOnce {
    /// The index of the step.
    step: u32,
  },
  /// The work has more steps, or a step has more items, than a task path
  /// can hold.
  #[error("the work has more steps or items than a task path can hold")]
  TooMany,
}

impl Work {
  /// Checks the work and lists its tasks, in the order of the work.
  ///
  /// The fold checks the ends of a job against this list. So the number of
  /// tasks that a job must end comes from its work, never from a count that
  /// a request gives.
  pub fn plan(&self) -> Result<Vec<PlannedTask<'_>>, WorkError> {
    if self.steps.is_empty() {
      return Err(WorkError::NoSteps);
    }
    let mut tasks = Vec::new();
    for (index, step) in self.steps.iter().enumerate() {
      let step_index = u32::try_from(index).map_err(|_| WorkError::TooMany)?;
      match &step.does {
        Does::Run(run) => tasks.push(PlannedTask {
          path: TaskPath::Step { step: step_index },
          verb: &run.verb,
          args: run.args.clone(),
          bound: run.bound,
          lens: run.lens.as_ref(),
        }),
        Does::Each(each) => {
          if each.items.is_empty() {
            return Err(WorkError::NoItems { step: step_index });
          }
          if each.at_once == 0 {
            return Err(WorkError::ZeroAtOnce { step: step_index });
          }
          for (index, item) in each.items.iter().enumerate() {
            let item_index = u32::try_from(index).map_err(|_| WorkError::TooMany)?;
            tasks.push(PlannedTask {
              path: TaskPath::Item {
                step: step_index,
                item: item_index,
              },
              verb: &each.run.verb,
              args: with_item(&each.run.args, item),
              bound: each.run.bound,
              lens: each.run.lens.as_ref(),
            });
          }
        }
      }
    }
    Ok(tasks)
  }
}

/// The arguments of a run for one item: each argument that is exactly
/// [`ITEM`] becomes the item.
fn with_item(args: &[String], item: &str) -> Vec<String> {
  args
    .iter()
    .map(|arg| if arg == ITEM { item } else { arg.as_str() })
    .map(str::to_owned)
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn run(verb: &str, args: &[&str]) -> Run {
    Run {
      verb: VerbName::parse(verb).unwrap(),
      args: args.iter().map(|a| (*a).to_owned()).collect(),
      bound: None,
      lens: None,
    }
  }

  fn each(items: &[&str], at_once: u32) -> Step {
    Step {
      does: Does::Each(Each {
        items: items.iter().map(|i| (*i).to_owned()).collect(),
        at_once,
        run: run("test bats", &[ITEM]),
      }),
      on_fail: OnFail::Stop,
    }
  }

  fn work(steps: Vec<Step>) -> Work {
    Work {
      workspace: Workspace {
        repo: RepoName::parse("devbin").unwrap(),
        rev: Rev::parse(&"a".repeat(40)).unwrap(),
      },
      lane: None,
      bound: None,
      steps,
    }
  }

  #[test]
  fn each_plans_one_task_for_each_item_in_order() {
    let files = ["tests/unit/howto.bats", "tests/unit/surfaces.bats"];
    let lint = Step {
      does: Does::Run(run("lint", &[])),
      on_fail: OnFail::Go,
    };
    let w = work(vec![lint, each(&files, 8)]);
    let plan = w.plan().unwrap();

    let mut want = vec![TaskPath::Step { step: 0 }];
    for item in 0..files.len() {
      want.push(TaskPath::Item {
        step: 1,
        item: u32::try_from(item).unwrap(),
      });
    }
    let paths: Vec<TaskPath> = plan.iter().map(|t| t.path).collect();
    assert_eq!(paths, want);

    for (task, file) in plan.iter().skip(1).zip(files) {
      assert_eq!(task.args, [file]);
    }
  }

  #[test]
  fn only_an_argument_that_is_exactly_the_item_mark_is_replaced() {
    let args = [ITEM, "x{item}", "--filter-tags", "{ITEM}"].map(String::from);
    assert_eq!(
      with_item(&args, "a.bats"),
      ["a.bats", "x{item}", "--filter-tags", "{ITEM}"]
    );
  }

  #[test]
  fn the_same_work_plans_the_same_tasks() {
    let w = work(vec![each(&["a.bats", "b.bats"], 1)]);
    assert_eq!(w.plan(), w.plan());
  }

  #[test]
  fn work_that_cannot_run_is_refused() {
    assert_eq!(work(vec![]).plan(), Err(WorkError::NoSteps));
    assert_eq!(
      work(vec![each(&[], 1)]).plan(),
      Err(WorkError::NoItems { step: 0 })
    );
    assert_eq!(
      work(vec![each(&["a.bats"], 0)]).plan(),
      Err(WorkError::ZeroAtOnce { step: 0 })
    );
  }

  #[test]
  fn a_work_comes_back_whole_from_the_wire() {
    let mut w = work(vec![each(&["a.bats", "b.bats"], 2)]);
    w.bound = Some(Seconds(3000));
    let json = serde_json::to_string(&w).unwrap();
    assert_eq!(serde_json::from_str::<Work>(&json).unwrap(), w);
  }

  #[test]
  fn a_bound_goes_on_the_wire_with_its_unit() {
    let bound = Seconds(3000);
    let lint = Step {
      does: Does::Run(Run {
        bound: Some(bound),
        ..run("lint", &[])
      }),
      on_fail: OnFail::Stop,
    };
    let mut w = work(vec![lint]);
    w.bound = Some(bound);
    let wire = serde_json::to_value(&w).unwrap();
    assert_eq!(wire["bound_s"], bound.0);
    assert_eq!(wire["steps"][0]["does"]["run"]["bound_s"], bound.0);
    assert!(wire.get("bound").is_none());
  }

  #[test]
  fn a_work_with_a_field_that_the_host_does_not_know_is_refused() {
    let mut value = serde_json::to_value(work(vec![each(&["a.bats"], 1)])).unwrap();
    if let Some(map) = value.as_object_mut() {
      map.insert("shell".to_owned(), serde_json::Value::Bool(true));
    }
    assert!(serde_json::from_value::<Work>(value).is_err());
  }
}
