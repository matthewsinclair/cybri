//! The job machine: the pure core of cymgr.
//!
//! cymgr runs one job. Its coordinator does the impure work: it makes the
//! workspace, starts each task's process, sends signals, reads the clock,
//! runs the lens on each sealed log, and writes the comlog. The machine says
//! what happens next. It takes one input at a time, with the time of the
//! input, and gives back the actions for the coordinator to take, in order.
//! It never reads a clock and never starts a process, so each rule here has
//! a test.
//!
//! The rules:
//!
//! - The steps run in order. A step starts when every task of the step
//!   before it has ended.
//! - In a step that runs once for each item, the items start in order, and
//!   no more of them run at one time than the step's `at_once` and the
//!   rules' `at_once`, from the host's policy, allow.
//! - When a step that says stop does not pass, the tasks of the later steps
//!   end as not run.
//! - When a task's process is gone, the seals of its two logs go in the
//!   comlog before its end. A task whose exit status or logs the host could
//!   not keep ends as a host fault, with no counts.
//! - A task past its bound gets SIGTERM. A task that is still there after
//!   the grace gets SIGKILL. Either way, it ends as stopped at its bound,
//!   whatever its exit status.
//! - At the job's bound, or at a cancel, each running task gets SIGTERM,
//!   then SIGKILL after the grace, and each task that has not started ends
//!   as not run.
//! - When every task has ended, the machine folds the ends into the job's
//!   verdict.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::TestCounts;
use crate::model::event::{EventKind, LogSeal, Millis, Stream};
use crate::model::ids::{IdentityName, TaskPath};
use crate::model::seal::SealRead;
use crate::model::state::{HostFault, NotRun, TaskEnd};
use crate::model::verdict::{Folded, Outcome, Reason, Verdict, classify, fold, planned_reasons};
use crate::model::work::{Does, OnFail, PlannedTask, Work, WorkError};
use crate::wire::Untrusted;

/// What the host gives a job, beyond its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
  /// The job's bound, from the start of its first task: the work's own
  /// bound, or the policy's, whichever is shorter ([`Rules::for_work`]).
  #[serde(rename = "job_bound_ms")]
  pub job_bound: Millis,
  /// The most tasks of the job at one time, from the host's policy.
  pub at_once: u32,
  /// How long a task has to end after SIGTERM, before it gets SIGKILL.
  #[serde(rename = "grace_ms")]
  pub grace: Millis,
}

impl Rules {
  /// The rules of a job of `work` on a host whose policy gives `self`: the
  /// job's bound is the work's own bound when the work gives one that is
  /// shorter than the policy's, and the policy's otherwise. The host gives
  /// each job these rules.
  pub fn for_work(self, work: &Work) -> Rules {
    let job_bound = work
      .bound
      .map_or(self.job_bound, |own| self.job_bound.min(millis(own.0)));
    Rules { job_bound, ..self }
  }

  /// The first of the rules that is 0, with which no job could run, or
  /// `None`. The policy's read and the machine each check rules here.
  pub fn zero(&self) -> Option<ZeroRule> {
    if self.at_once == 0 {
      Some(ZeroRule::AtOnce)
    } else if self.job_bound == Millis(0) {
      Some(ZeroRule::JobBound)
    } else {
      None
    }
  }
}

/// A rule of 0, with which no job could run ([`Rules::zero`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ZeroRule {
  /// The rules give an `at_once` of 0, so no task could start.
  #[error("the rules give an at_once of 0, so no task could start")]
  AtOnce,
  /// The rules give a job bound of 0, so each job would end as it begins.
  #[error("the rules give a job bound of 0, so each job would end as it begins")]
  JobBound,
}

/// What the coordinator kept of a task whose process is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
  /// The exit status is on disk, and both logs are sealed.
  Logs {
    /// The seal of the task's stdout.
    stdout: LogSeal,
    /// The seal of the task's stderr.
    stderr: LogSeal,
  },
  /// The host could not keep the exit status or a log, so the task's
  /// output is not evidence.
  Fault {
    /// What failed.
    fault: HostFault,
    /// What went wrong.
    detail: Untrusted,
  },
}

/// What the coordinator tells the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
  /// The workspace is ready, so the job can start.
  Begin,
  /// The coordinator could not make the workspace, so no task can run.
  WorkspaceFailed {
    /// What went wrong.
    detail: Untrusted,
  },
  /// A task's process started. The coordinator sends it at once after a
  /// spawn that worked, before any exit of the task.
  Started {
    /// The task.
    task: TaskPath,
  },
  /// A task's process could not start.
  SpawnFailed {
    /// The task.
    task: TaskPath,
    /// What went wrong.
    detail: Untrusted,
  },
  /// A task's process is gone, and so is the rest of its process group.
  /// The coordinator kept what it could, and the lens read the sealed
  /// stdout.
  Exited {
    /// The task.
    task: TaskPath,
    /// How the process ended.
    status: ExitStatus,
    /// What the coordinator kept.
    kept: Kept,
    /// The counts of the task's test lens, if it has one.
    counts: Option<TestCounts>,
    /// What the seal lens read of its stdout, when its lens is the seal
    /// lens. It is boxed, so that this input stays near the size of the
    /// others.
    seal: Option<Box<SealRead>>,
  },
  /// A client asked to cancel the job.
  Cancel {
    /// The identity that asked.
    by: IdentityName,
  },
  /// Time passed. The coordinator sends this at [`Machine::next_wake`], or
  /// later.
  Tick,
}

/// How a process ended, as `wait` gave it. On disk it is `{"code": 0}` or
/// `{"signal": 9}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitStatus {
  /// It exited with this code.
  Code(i32),
  /// This signal stopped it.
  Signal(i32),
}

/// What the machine tells the coordinator to do. The coordinator takes the
/// actions in the order given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
  /// Start the task's cywkr, in a new process group.
  Spawn {
    /// The task.
    task: TaskPath,
  },
  /// Send SIGTERM to the task's process group.
  Term {
    /// The task.
    task: TaskPath,
  },
  /// Send SIGKILL to the task's process group.
  Kill {
    /// The task.
    task: TaskPath,
  },
  /// Write this event to the comlog, with its seq and the time.
  Record(EventKind),
  /// The job has ended: write its result. This is the last action.
  Finish(Folded),
}

/// Why the machine refuses an input or a job.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MachineError {
  /// The work cannot run.
  #[error("the work cannot run: {0}")]
  Work(#[from] WorkError),
  /// A rule is 0, so no job could run.
  #[error(transparent)]
  Zero(#[from] ZeroRule),
  /// An input names a task that the work does not plan.
  #[error("the work plans no task {task}")]
  UnknownTask {
    /// The task.
    task: TaskPath,
  },
  /// An input does not fit the state of its task, eg an exit for a task
  /// that has not started.
  #[error("{input} does not fit the state of task {task}")]
  OutOfTurn {
    /// The task.
    task: TaskPath,
    /// The input.
    input: &'static str,
  },
  /// `Begin` or `WorkspaceFailed` came after the job had begun.
  #[error("the job had begun already")]
  BegunTwice,
  /// An input came after the job ended.
  #[error("the job has ended")]
  Finished,
}

/// Why the machine stops a task before it ends by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StopWhy {
  /// The task's bound, or the job's bound.
  Bound,
  /// A client cancelled the job.
  Cancel,
}

/// A stop in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stop {
  why: StopWhy,
  /// When the machine sent SIGTERM.
  term_at: Millis,
  /// True once the machine has sent SIGKILL.
  killed: bool,
}

/// Where one task stands, as the machine sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
  Planned,
  /// The machine asked for a spawn, and has no answer yet.
  Spawning,
  Running {
    since: Millis,
    stop: Option<Stop>,
  },
  Ended,
}

/// What a step does when it ends, and how many of its tasks run at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StepRule {
  on_fail: OnFail,
  at_once: u32,
}

/// The run of one job.
#[derive(Debug, Clone)]
pub struct Machine<'w> {
  plan: Vec<PlannedTask<'w>>,
  index: BTreeMap<TaskPath, usize>,
  steps: Vec<StepRule>,
  /// The indexes in `plan` of each step's tasks, in order.
  step_tasks: Vec<Vec<usize>>,
  slots: Vec<Slot>,
  ends: BTreeMap<TaskPath, Outcome>,
  rules: Rules,
  begun: bool,
  started_at: Option<Millis>,
  stopping: Option<StopWhy>,
  /// The step that runs now, or the number of steps when none is left.
  cursor: usize,
  finished: bool,
}

impl<'w> Machine<'w> {
  /// The machine for one job, before it begins.
  pub fn new(work: &'w Work, rules: Rules) -> Result<Self, MachineError> {
    if let Some(zero) = rules.zero() {
      return Err(MachineError::Zero(zero));
    }
    let plan = work.plan()?;
    let index = plan
      .iter()
      .enumerate()
      .map(|(i, task)| (task.path, i))
      .collect();
    let steps = work
      .steps
      .iter()
      .map(|step| StepRule {
        on_fail: step.on_fail,
        at_once: match &step.does {
          Does::Run(_) => 1,
          Does::Each(each) => each.at_once.min(rules.at_once),
        },
      })
      .collect::<Vec<_>>();
    let mut step_tasks = vec![Vec::new(); steps.len()];
    for (i, task) in plan.iter().enumerate() {
      if let Some(tasks) = usize::try_from(task.path.step())
        .ok()
        .and_then(|step| step_tasks.get_mut(step))
      {
        tasks.push(i);
      }
    }
    Ok(Self {
      slots: vec![Slot::Planned; plan.len()],
      plan,
      index,
      steps,
      step_tasks,
      ends: BTreeMap::new(),
      rules,
      begun: false,
      started_at: None,
      stopping: None,
      cursor: 0,
      finished: false,
    })
  }

  /// Takes one input, at time `now`, and gives the actions to take.
  pub fn on(&mut self, input: Input, now: Millis) -> Result<Vec<Action>, MachineError> {
    if self.finished {
      return Err(MachineError::Finished);
    }
    let mut out = Vec::new();
    match input {
      Input::Begin => {
        if self.begun {
          return Err(MachineError::BegunTwice);
        }
        self.begun = true;
      }
      Input::WorkspaceFailed { detail } => {
        if self.begun {
          return Err(MachineError::BegunTwice);
        }
        self.begun = true;
        for i in 0..self.slots.len() {
          if self.slots[i] == Slot::Planned {
            let end = TaskEnd::HostFault {
              fault: HostFault::Workspace,
              detail: detail.clone(),
            };
            self.end(i, end.into(), Millis(0), &mut out);
          }
        }
      }
      Input::Started { task } => {
        let i = self.slot_of(task)?;
        if self.slots[i] != Slot::Spawning {
          return Err(MachineError::OutOfTurn {
            task,
            input: "started",
          });
        }
        self.started_at.get_or_insert(now);
        out.push(Action::Record(EventKind::TaskStarted { task }));
        let stop = self.stopping.map(|why| Stop {
          why,
          term_at: now,
          killed: false,
        });
        if stop.is_some() {
          out.push(Action::Term { task });
        }
        self.slots[i] = Slot::Running { since: now, stop };
      }
      Input::SpawnFailed { task, detail } => {
        let i = self.slot_of(task)?;
        if self.slots[i] != Slot::Spawning {
          return Err(MachineError::OutOfTurn {
            task,
            input: "spawn_failed",
          });
        }
        let end = TaskEnd::HostFault {
          fault: HostFault::Spawn,
          detail,
        };
        self.end(i, end.into(), Millis(0), &mut out);
      }
      Input::Exited {
        task,
        status,
        kept,
        counts,
        seal: read,
      } => {
        let i = self.slot_of(task)?;
        let Slot::Running { since, stop } = self.slots[i] else {
          return Err(MachineError::OutOfTurn {
            task,
            input: "exited",
          });
        };
        let outcome = match kept {
          Kept::Fault { fault, detail } => TaskEnd::HostFault { fault, detail }.into(),
          Kept::Logs { stdout, stderr } => {
            for (stream, seal) in [(Stream::Stdout, stdout), (Stream::Stderr, stderr)] {
              out.push(Action::Record(EventKind::LogSealed { task, stream, seal }));
            }
            let end = match stop.map(|s| s.why) {
              Some(StopWhy::Bound) => TaskEnd::Bound,
              Some(StopWhy::Cancel) => TaskEnd::Cancelled,
              None => match status {
                ExitStatus::Code(code) => TaskEnd::Exited { code },
                ExitStatus::Signal(signal) => TaskEnd::Signalled { signal },
              },
            };
            Outcome {
              end,
              counts,
              seal: read.map(|read| *read),
            }
          }
        };
        self.end(i, outcome, elapsed(since, now), &mut out);
      }
      Input::Cancel { by } => {
        out.push(Action::Record(EventKind::CancelAsked { by }));
        if self.stopping.is_none() {
          self.stop_all(StopWhy::Cancel, NotRun::JobCancelled, now, &mut out);
        }
      }
      Input::Tick => self.tick(now, &mut out),
    }
    self.advance(&mut out);
    Ok(out)
  }

  /// The earliest time at which the machine has something to do, if any.
  /// The coordinator sends [`Input::Tick`] then, or later.
  pub fn next_wake(&self) -> Option<Millis> {
    let job_deadline = match (self.started_at, self.stopping) {
      (Some(start), None) => Some(plus(start, self.rules.job_bound)),
      _ => None,
    };
    let task_deadlines = self
      .slots
      .iter()
      .zip(&self.plan)
      .filter_map(|(slot, task)| match slot {
        Slot::Running { since, stop: None } => task.bound.map(|b| plus(*since, millis(b.0))),
        Slot::Running {
          stop:
            Some(Stop {
              term_at,
              killed: false,
              ..
            }),
          ..
        } => Some(plus(*term_at, self.rules.grace)),
        _ => None,
      });
    job_deadline.into_iter().chain(task_deadlines).min()
  }

  /// The index of a task in the plan.
  fn slot_of(&self, task: TaskPath) -> Result<usize, MachineError> {
    self
      .index
      .get(&task)
      .copied()
      .ok_or(MachineError::UnknownTask { task })
  }

  /// Ends one task, and records its end.
  fn end(&mut self, i: usize, outcome: Outcome, took: Millis, out: &mut Vec<Action>) {
    let task = self.plan[i].path;
    self.slots[i] = Slot::Ended;
    out.push(Action::Record(EventKind::TaskEnded {
      task,
      end: outcome.end.clone(),
      took,
      counts: outcome.counts,
      seal: outcome.seal.clone(),
    }));
    self.ends.insert(task, outcome);
  }

  /// Stops the job: SIGTERM to each running task, and an end as not run for
  /// each task that has not started. A task that is spawning gets its
  /// SIGTERM when it starts.
  fn stop_all(&mut self, why: StopWhy, not_run: NotRun, now: Millis, out: &mut Vec<Action>) {
    self.stopping = Some(why);
    for i in 0..self.slots.len() {
      match self.slots[i] {
        Slot::Running { since, stop: None } => {
          self.slots[i] = Slot::Running {
            since,
            stop: Some(Stop {
              why,
              term_at: now,
              killed: false,
            }),
          };
          out.push(Action::Term {
            task: self.plan[i].path,
          });
        }
        Slot::Planned => self.end(i, TaskEnd::NotRun { why: not_run }.into(), Millis(0), out),
        Slot::Spawning | Slot::Running { stop: Some(_), .. } | Slot::Ended => {}
      }
    }
  }

  /// Acts on each bound that has passed.
  fn tick(&mut self, now: Millis, out: &mut Vec<Action>) {
    if let (Some(start), None) = (self.started_at, self.stopping)
      && now >= plus(start, self.rules.job_bound)
    {
      self.stop_all(StopWhy::Bound, NotRun::JobBound, now, out);
    }
    for i in 0..self.slots.len() {
      let task = self.plan[i].path;
      match self.slots[i] {
        Slot::Running { since, stop: None } => {
          let deadline = self.plan[i].bound.map(|b| plus(since, millis(b.0)));
          if deadline.is_some_and(|d| now >= d) {
            self.slots[i] = Slot::Running {
              since,
              stop: Some(Stop {
                why: StopWhy::Bound,
                term_at: now,
                killed: false,
              }),
            };
            out.push(Action::Term { task });
          }
        }
        Slot::Running {
          since,
          stop: Some(stop),
        } if !stop.killed && now >= plus(stop.term_at, self.rules.grace) => {
          self.slots[i] = Slot::Running {
            since,
            stop: Some(Stop {
              killed: true,
              ..stop
            }),
          };
          out.push(Action::Kill { task });
        }
        _ => {}
      }
    }
  }

  /// Closes each step that has ended, starts what can start, and finishes
  /// the job when every task has ended.
  fn advance(&mut self, out: &mut Vec<Action>) {
    if self.begun && self.stopping.is_none() {
      while self.cursor < self.steps.len() && self.step_has_ended(self.cursor) {
        let step = self.cursor;
        self.cursor += 1;
        if self.steps[step].on_fail == OnFail::Stop && self.step_verdict(step) != Verdict::Pass {
          self.end_later_steps(step, out);
          self.cursor = self.steps.len();
        }
      }
      if self.cursor < self.steps.len() {
        self.start_tasks(self.cursor, out);
      }
    }
    if !self.finished && self.slots.iter().all(|slot| *slot == Slot::Ended) {
      let folded = fold(&self.plan, &self.ends);
      out.push(Action::Record(EventKind::JobEnded {
        verdict: folded.verdict,
      }));
      out.push(Action::Finish(folded));
      self.finished = true;
    }
  }

  fn step_has_ended(&self, step: usize) -> bool {
    self.step_tasks[step]
      .iter()
      .all(|&i| self.slots[i] == Slot::Ended)
  }

  /// The verdict of one step that has ended, by the rule that the fold uses
  /// for each planned task.
  fn step_verdict(&self, step: usize) -> Verdict {
    let reasons: Vec<Reason> = self.step_tasks[step]
      .iter()
      .flat_map(|&i| planned_reasons(&self.plan[i], &self.ends))
      .collect();
    classify(&reasons)
  }

  /// Ends each task of the steps after `step` as not run.
  fn end_later_steps(&mut self, step: usize, out: &mut Vec<Action>) {
    let why = NotRun::EarlierStep {
      step: u32::try_from(step).unwrap_or(u32::MAX),
    };
    let later: Vec<usize> = self.step_tasks[step + 1..]
      .iter()
      .flatten()
      .copied()
      .collect();
    for i in later {
      if self.slots[i] == Slot::Planned {
        self.end(i, TaskEnd::NotRun { why }.into(), Millis(0), out);
      }
    }
  }

  /// Starts the next tasks of a step, in order, up to its `at_once`.
  fn start_tasks(&mut self, step: usize, out: &mut Vec<Action>) {
    let busy = self.step_tasks[step]
      .iter()
      .filter(|&&i| matches!(self.slots[i], Slot::Spawning | Slot::Running { .. }))
      .count();
    let room = usize::try_from(self.steps[step].at_once)
      .unwrap_or(usize::MAX)
      .saturating_sub(busy);
    let next: Vec<usize> = self.step_tasks[step]
      .iter()
      .copied()
      .filter(|&i| self.slots[i] == Slot::Planned)
      .take(room)
      .collect();
    for i in next {
      self.slots[i] = Slot::Spawning;
      out.push(Action::Spawn {
        task: self.plan[i].path,
      });
    }
  }
}

fn plus(a: Millis, b: Millis) -> Millis {
  Millis(a.0.saturating_add(b.0))
}

fn elapsed(since: Millis, now: Millis) -> Millis {
  Millis(now.0.saturating_sub(since.0))
}

/// A bound of the work in milliseconds ([`Millis::of_seconds`]). A bound too
/// long to hold in milliseconds holds nothing back: the policy's job bound,
/// which its read holds in milliseconds, still ends the job and each task.
fn millis(seconds: u64) -> Millis {
  Millis::of_seconds(seconds).unwrap_or(Millis(u64::MAX))
}

#[cfg(test)]
mod tests {
  use std::collections::BTreeSet;

  use crate::model::LensName;
  use crate::model::ids::{RepoName, Rev, Sha256, VerbName};
  use crate::model::work::{Each, ITEM, Run, Seconds, Step, Workspace};

  use super::*;

  fn run(verb: &str, bound: Option<u64>) -> Run {
    Run {
      verb: VerbName::parse(verb).unwrap(),
      args: vec![],
      bound: bound.map(Seconds),
      lens: None,
    }
  }

  fn lint(on_fail: OnFail) -> Step {
    Step {
      does: Does::Run(run("lint", None)),
      on_fail,
    }
  }

  fn bats(files: usize, at_once: u32) -> Step {
    Step {
      does: Does::Each(Each {
        items: (0..files)
          .map(|i| format!("tests/unit/t{i}.bats"))
          .collect(),
        at_once,
        run: Run {
          args: vec![ITEM.to_owned()],
          lens: Some(LensName::Tap),
          ..run("test bats", None)
        },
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

  const RULES: Rules = Rules {
    job_bound: Millis(3_000_000),
    at_once: 8,
    grace: Millis(10_000),
  };

  /// Two logs, sealed. The machine records the seals and reads nothing in
  /// them.
  fn sealed() -> Kept {
    let seal = |bytes: u64| LogSeal {
      bytes,
      lines: bytes,
      sha256: Sha256([0; 32]),
    };
    Kept::Logs {
      stdout: seal(2),
      stderr: seal(0),
    }
  }

  fn green(planned: u64) -> Option<TestCounts> {
    Some(TestCounts {
      planned: Some(planned),
      ok: planned,
      ..TestCounts::default()
    })
  }

  fn spawns(actions: &[Action]) -> Vec<TaskPath> {
    actions
      .iter()
      .filter_map(|a| match a {
        Action::Spawn { task } => Some(*task),
        _ => None,
      })
      .collect()
  }

  fn terms(actions: &[Action]) -> Vec<TaskPath> {
    actions
      .iter()
      .filter_map(|a| match a {
        Action::Term { task } => Some(*task),
        _ => None,
      })
      .collect()
  }

  fn kills(actions: &[Action]) -> Vec<TaskPath> {
    actions
      .iter()
      .filter_map(|a| match a {
        Action::Kill { task } => Some(*task),
        _ => None,
      })
      .collect()
  }

  fn ends(actions: &[Action]) -> Vec<(TaskPath, TaskEnd)> {
    actions
      .iter()
      .filter_map(|a| match a {
        Action::Record(EventKind::TaskEnded { task, end, .. }) => Some((*task, end.clone())),
        _ => None,
      })
      .collect()
  }

  fn finished(actions: &[Action]) -> Option<&Folded> {
    actions.iter().find_map(|a| match a {
      Action::Finish(folded) => Some(folded),
      _ => None,
    })
  }

  /// Starts each task the actions spawn, at `now`, and gives every action.
  fn start_spawned(m: &mut Machine<'_>, actions: &[Action], now: Millis) -> Vec<Action> {
    let mut out = Vec::new();
    for task in spawns(actions) {
      out.extend(m.on(Input::Started { task }, now).unwrap());
    }
    out
  }

  /// Runs a job to its end. Each task starts when it is spawned and exits
  /// with the code and counts that `exit` gives it. Returns the verdict, the
  /// order of the spawns, and the most tasks that ran at one time.
  fn run_all(
    w: &Work,
    exit: impl Fn(TaskPath) -> (i32, Option<TestCounts>),
  ) -> (Folded, Vec<TaskPath>, usize) {
    let mut m = Machine::new(w, RULES).unwrap();
    let mut order = Vec::new();
    let mut running: Vec<TaskPath> = Vec::new();
    let mut most = 0;
    let mut pending = m.on(Input::Begin, Millis(0)).unwrap();
    let mut now = 0;
    loop {
      if let Some(folded) = finished(&pending) {
        return (folded.clone(), order, most);
      }
      for task in spawns(&pending) {
        order.push(task);
        running.push(task);
        m.on(Input::Started { task }, Millis(now)).unwrap();
      }
      most = most.max(running.len());
      let task = running.remove(0);
      now += 1;
      let (code, counts) = exit(task);
      pending = m
        .on(
          Input::Exited {
            task,
            status: ExitStatus::Code(code),
            kept: sealed(),
            counts,
            seal: None,
          },
          Millis(now),
        )
        .unwrap();
    }
  }

  #[test]
  fn a_job_of_one_green_task_passes() {
    let w = work(vec![lint(OnFail::Stop)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let task = TaskPath::Step { step: 0 };

    assert_eq!(
      m.on(Input::Begin, Millis(0)).unwrap(),
      [Action::Spawn { task }]
    );
    assert_eq!(
      m.on(Input::Started { task }, Millis(1)).unwrap(),
      [Action::Record(EventKind::TaskStarted { task })]
    );
    let out = m
      .on(
        Input::Exited {
          task,
          status: ExitStatus::Code(0),
          kept: sealed(),
          counts: None,
          seal: None,
        },
        Millis(5),
      )
      .unwrap();
    assert_eq!(ends(&out), [(task, TaskEnd::Exited { code: 0 })]);
    assert_eq!(finished(&out).map(|f| f.verdict), Some(Verdict::Pass));
    assert_ends_with_job_ended_then_finish(&out);
  }

  /// The last two actions of a job are its `JobEnded` record, then `Finish`.
  fn assert_ends_with_job_ended_then_finish(out: &[Action]) {
    assert!(matches!(out.last(), Some(Action::Finish(_))), "{out:?}");
    let n = out.len();
    assert!(
      n >= 2 && matches!(out[n - 2], Action::Record(EventKind::JobEnded { .. })),
      "{out:?}"
    );
  }

  #[test]
  fn each_starts_its_items_in_order_and_never_more_than_at_once() {
    let files = 5;
    let at_once = 2;
    let w = work(vec![bats(files, at_once)]);
    let (folded, order, most) = run_all(&w, |_| (0, green(3)));

    let want: Vec<TaskPath> = w.plan().unwrap().iter().map(|t| t.path).collect();
    assert_eq!(order, want);
    assert_eq!(most, usize::try_from(at_once).unwrap());
    assert_eq!(folded.verdict, Verdict::Pass);
  }

  #[test]
  fn the_grant_lowers_a_step_at_once() {
    let w = work(vec![bats(5, 4)]);
    let rules = Rules {
      at_once: 1,
      ..RULES
    };
    let mut m = Machine::new(&w, rules).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    assert_eq!(spawns(&out).len(), usize::try_from(rules.at_once).unwrap());
  }

  #[test]
  fn a_step_waits_for_every_task_of_the_step_before_it() {
    let later = 3;
    let w = work(vec![bats(2, 8), bats(later, 8)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let green_exit = |task| Input::Exited {
      task,
      status: ExitStatus::Code(0),
      kept: sealed(),
      counts: green(1),
      seal: None,
    };

    let out = m.on(Input::Begin, Millis(0)).unwrap();
    let [first, second]: [TaskPath; 2] = spawns(&out).try_into().unwrap();
    start_spawned(&mut m, &out, Millis(0));

    let out = m.on(green_exit(first), Millis(1)).unwrap();
    assert_eq!(spawns(&out), []);

    let out = m.on(green_exit(second), Millis(2)).unwrap();
    assert_eq!(spawns(&out).len(), later);
    assert!(spawns(&out).iter().all(|t| t.step() == 1));
  }

  #[test]
  fn a_step_that_says_stop_and_does_not_pass_ends_the_later_steps_as_not_run() {
    let files = 3;
    let w = work(vec![lint(OnFail::Stop), bats(files, 8)]);
    let (folded, order, _) = run_all(&w, |_| (1, None));

    assert_eq!(order, [TaskPath::Step { step: 0 }]);
    assert_eq!(folded.verdict, Verdict::Fail);
    let not_run = folded
      .reasons
      .iter()
      .filter(|r| {
        r.why
          == crate::model::verdict::Why::NotRun {
            why: NotRun::EarlierStep { step: 0 },
          }
      })
      .count();
    assert_eq!(not_run, files);
  }

  #[test]
  fn a_step_that_says_go_lets_the_later_steps_run() {
    let files = 3;
    let w = work(vec![lint(OnFail::Go), bats(files, 8)]);
    let lint_task = TaskPath::Step { step: 0 };
    let (folded, order, _) = run_all(&w, |task| {
      if task == lint_task {
        (1, None)
      } else {
        (0, green(3))
      }
    });

    assert_eq!(order.len(), 1 + files);
    assert_eq!(folded.verdict, Verdict::Fail);
    assert_eq!(folded.tally.pass, u64::try_from(files).unwrap());
  }

  #[test]
  fn a_task_past_its_bound_gets_term_then_kill_and_ends_as_bound() {
    let bound = 10;
    let w = work(vec![Step {
      does: Does::Run(run("lint", Some(bound))),
      on_fail: OnFail::Stop,
    }]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let task = TaskPath::Step { step: 0 };
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    start_spawned(&mut m, &out, Millis(0));

    let deadline = millis(bound);
    assert_eq!(m.next_wake(), Some(deadline));
    assert_eq!(m.on(Input::Tick, Millis(deadline.0 - 1)).unwrap(), []);
    assert_eq!(terms(&m.on(Input::Tick, deadline).unwrap()), [task]);

    let kill_at = plus(deadline, RULES.grace);
    assert_eq!(m.next_wake(), Some(kill_at));
    assert_eq!(kills(&m.on(Input::Tick, kill_at).unwrap()), [task]);
    assert_eq!(m.next_wake(), Some(plus(Millis(0), RULES.job_bound)));

    let out = m
      .on(
        Input::Exited {
          task,
          status: ExitStatus::Signal(9),
          kept: sealed(),
          counts: None,
          seal: None,
        },
        plus(kill_at, Millis(1)),
      )
      .unwrap();
    assert_eq!(ends(&out), [(task, TaskEnd::Bound)]);
    assert_eq!(finished(&out).map(|f| f.verdict), Some(Verdict::Incomplete));
  }

  #[test]
  fn a_task_that_exits_after_its_term_ends_as_bound_whatever_its_code() {
    let bound = 10;
    let w = work(vec![Step {
      does: Does::Run(run("lint", Some(bound))),
      on_fail: OnFail::Stop,
    }]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let task = TaskPath::Step { step: 0 };
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    start_spawned(&mut m, &out, Millis(0));
    m.on(Input::Tick, millis(bound)).unwrap();

    let out = m
      .on(
        Input::Exited {
          task,
          status: ExitStatus::Code(0),
          kept: sealed(),
          counts: None,
          seal: None,
        },
        plus(millis(bound), Millis(1)),
      )
      .unwrap();
    assert_eq!(ends(&out), [(task, TaskEnd::Bound)]);
  }

  #[test]
  fn the_job_bound_stops_each_running_task_and_ends_the_rest_as_not_run() {
    let files = 5;
    let at_once = 2;
    let w = work(vec![bats(files, at_once)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    let running = spawns(&out);
    start_spawned(&mut m, &out, Millis(0));

    let out = m.on(Input::Tick, RULES.job_bound).unwrap();
    assert_eq!(terms(&out), running);
    let not_run: Vec<_> = ends(&out)
      .into_iter()
      .filter(|(_, end)| {
        *end
          == TaskEnd::NotRun {
            why: NotRun::JobBound,
          }
      })
      .collect();
    assert_eq!(not_run.len(), files - running.len());

    let mut last = Vec::new();
    for task in &running {
      last = m
        .on(
          Input::Exited {
            task: *task,
            status: ExitStatus::Signal(15),
            kept: sealed(),
            counts: None,
            seal: None,
          },
          plus(RULES.job_bound, Millis(1)),
        )
        .unwrap();
      assert_eq!(ends(&last), [(*task, TaskEnd::Bound)]);
    }
    assert_eq!(
      finished(&last).map(|f| f.verdict),
      Some(Verdict::Incomplete)
    );
  }

  #[test]
  fn a_cancel_stops_each_running_task_and_ends_the_rest_as_not_run() {
    let files = 4;
    let at_once = 1;
    let w = work(vec![bats(files, at_once)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    let running = spawns(&out);
    start_spawned(&mut m, &out, Millis(0));
    let by = IdentityName::parse("core").unwrap();

    let out = m.on(Input::Cancel { by: by.clone() }, Millis(3)).unwrap();
    assert_eq!(
      out.first(),
      Some(&Action::Record(EventKind::CancelAsked { by }))
    );
    assert_eq!(terms(&out), running);
    assert_eq!(ends(&out).len(), files - running.len());
    assert!(ends(&out).iter().all(|(_, end)| *end
      == TaskEnd::NotRun {
        why: NotRun::JobCancelled
      }));

    let task = running[0];
    let out = m
      .on(
        Input::Exited {
          task,
          status: ExitStatus::Signal(15),
          kept: sealed(),
          counts: None,
          seal: None,
        },
        Millis(4),
      )
      .unwrap();
    assert_eq!(ends(&out), [(task, TaskEnd::Cancelled)]);
    assert_eq!(finished(&out).map(|f| f.verdict), Some(Verdict::Incomplete));
  }

  #[test]
  fn a_second_cancel_is_recorded_and_changes_nothing_else() {
    let w = work(vec![bats(2, 1)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    start_spawned(&mut m, &out, Millis(0));
    let by = IdentityName::parse("core").unwrap();
    m.on(Input::Cancel { by: by.clone() }, Millis(1)).unwrap();

    let out = m.on(Input::Cancel { by: by.clone() }, Millis(2)).unwrap();
    assert_eq!(out, [Action::Record(EventKind::CancelAsked { by })]);
  }

  #[test]
  fn a_task_that_starts_during_a_cancel_gets_its_term_at_once() {
    let w = work(vec![bats(1, 1)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    let task = spawns(&out)[0];
    let by = IdentityName::parse("core").unwrap();
    m.on(Input::Cancel { by }, Millis(1)).unwrap();

    let out = m.on(Input::Started { task }, Millis(2)).unwrap();
    assert_eq!(terms(&out), [task]);
  }

  #[test]
  fn a_cancel_before_the_job_begins_ends_every_task_as_not_run() {
    let files = 3;
    let w = work(vec![bats(files, 2)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let by = IdentityName::parse("core").unwrap();

    let out = m.on(Input::Cancel { by }, Millis(0)).unwrap();
    let not_run = TaskEnd::NotRun {
      why: NotRun::JobCancelled,
    };
    let want: Vec<(TaskPath, TaskEnd)> = w
      .plan()
      .unwrap()
      .iter()
      .map(|task| (task.path, not_run.clone()))
      .collect();
    assert_eq!(want.len(), files);
    assert_eq!(ends(&out), want);
    assert_eq!(spawns(&out), []);
    assert_eq!(finished(&out).map(|f| f.verdict), Some(Verdict::Incomplete));
  }

  #[test]
  fn a_spawn_that_fails_is_a_host_fault() {
    let w = work(vec![lint(OnFail::Stop)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    let task = spawns(&out)[0];
    let detail = Untrusted::from_text("no such file");

    let out = m
      .on(
        Input::SpawnFailed {
          task,
          detail: detail.clone(),
        },
        Millis(1),
      )
      .unwrap();
    assert_eq!(
      ends(&out),
      [(
        task,
        TaskEnd::HostFault {
          fault: HostFault::Spawn,
          detail
        }
      )]
    );
    assert_eq!(finished(&out).map(|f| f.verdict), Some(Verdict::Error));
  }

  #[test]
  fn a_workspace_that_fails_ends_every_task_as_a_host_fault() {
    let files = 3;
    let w = work(vec![bats(files, 2)]);
    let mut m = Machine::new(&w, RULES).unwrap();

    let detail = Untrusted::from_text("fatal: bad object");

    let out = m
      .on(
        Input::WorkspaceFailed {
          detail: detail.clone(),
        },
        Millis(0),
      )
      .unwrap();
    let fault = TaskEnd::HostFault {
      fault: HostFault::Workspace,
      detail,
    };
    let want: Vec<(TaskPath, TaskEnd)> = w
      .plan()
      .unwrap()
      .iter()
      .map(|task| (task.path, fault.clone()))
      .collect();
    assert_eq!(want.len(), files);
    assert_eq!(ends(&out), want);
    assert_eq!(spawns(&out), []);
    assert_eq!(finished(&out).map(|f| f.verdict), Some(Verdict::Error));
  }

  #[test]
  fn an_input_out_of_turn_is_an_error() {
    let w = work(vec![bats(2, 1)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let first = TaskPath::Item { step: 0, item: 0 };
    let second = TaskPath::Item { step: 0, item: 1 };
    let stray = TaskPath::Step { step: 7 };
    m.on(Input::Begin, Millis(0)).unwrap();

    assert_eq!(m.on(Input::Begin, Millis(0)), Err(MachineError::BegunTwice));
    assert_eq!(
      m.on(Input::Started { task: stray }, Millis(0)),
      Err(MachineError::UnknownTask { task: stray })
    );
    assert_eq!(
      m.on(
        Input::Exited {
          task: second,
          status: ExitStatus::Code(0),
          kept: sealed(),
          counts: None,
          seal: None,
        },
        Millis(0)
      ),
      Err(MachineError::OutOfTurn {
        task: second,
        input: "exited"
      })
    );
    m.on(Input::Started { task: first }, Millis(0)).unwrap();
    assert_eq!(
      m.on(Input::Started { task: first }, Millis(0)),
      Err(MachineError::OutOfTurn {
        task: first,
        input: "started"
      })
    );
  }

  #[test]
  fn an_input_after_the_job_has_ended_is_an_error() {
    let w = work(vec![lint(OnFail::Stop)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    let task = spawns(&out)[0];
    m.on(Input::Started { task }, Millis(0)).unwrap();
    m.on(
      Input::Exited {
        task,
        status: ExitStatus::Code(0),
        kept: sealed(),
        counts: None,
        seal: None,
      },
      Millis(1),
    )
    .unwrap();

    assert_eq!(m.on(Input::Tick, Millis(2)), Err(MachineError::Finished));
  }

  #[test]
  fn rules_with_an_at_once_of_0_or_a_job_bound_of_0_are_refused() {
    let w = work(vec![lint(OnFail::Stop)]);
    let rules = Rules {
      at_once: 0,
      ..RULES
    };
    assert_eq!(
      Machine::new(&w, rules).err(),
      Some(MachineError::Zero(ZeroRule::AtOnce))
    );
    let rules = Rules {
      job_bound: Millis(0),
      ..RULES
    };
    assert_eq!(
      Machine::new(&w, rules).err(),
      Some(MachineError::Zero(ZeroRule::JobBound))
    );
  }

  #[test]
  fn no_task_is_spawned_twice() {
    let files = 6;
    let w = work(vec![lint(OnFail::Go), bats(files, 3), lint(OnFail::Go)]);
    let (_, order, _) = run_all(&w, |_| (0, green(1)));
    let unique: BTreeSet<_> = order.iter().collect();
    assert_eq!(unique.len(), order.len());
    assert_eq!(order.len(), w.plan().unwrap().len());
  }

  fn records(actions: &[Action]) -> Vec<EventKind> {
    actions
      .iter()
      .filter_map(|a| match a {
        Action::Record(kind) => Some(kind.clone()),
        _ => None,
      })
      .collect()
  }

  #[test]
  fn the_seals_of_a_task_s_logs_come_before_its_end() {
    let w = work(vec![lint(OnFail::Stop)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let start = Millis(0);
    let out = m.on(Input::Begin, start).unwrap();
    let task = spawns(&out)[0];
    start_spawned(&mut m, &out, start);
    let seal = |bytes: u64| LogSeal {
      bytes,
      lines: 1,
      sha256: Sha256([0; 32]),
    };
    let (stdout, stderr) = (seal(3), seal(5));
    let exit_at = Millis(4);

    let out = m
      .on(
        Input::Exited {
          task,
          status: ExitStatus::Code(0),
          kept: Kept::Logs { stdout, stderr },
          counts: None,
          seal: None,
        },
        exit_at,
      )
      .unwrap();
    let want = [
      EventKind::LogSealed {
        task,
        stream: Stream::Stdout,
        seal: stdout,
      },
      EventKind::LogSealed {
        task,
        stream: Stream::Stderr,
        seal: stderr,
      },
      EventKind::TaskEnded {
        task,
        end: TaskEnd::Exited { code: 0 },
        took: elapsed(start, exit_at),
        counts: None,
        seal: None,
      },
    ];
    assert_eq!(records(&out)[..want.len()], want);
    assert_ends_with_job_ended_then_finish(&out);
  }

  #[test]
  fn a_task_whose_logs_were_not_kept_ends_as_a_host_fault_with_no_counts() {
    let w = work(vec![bats(1, 1)]);
    let mut m = Machine::new(&w, RULES).unwrap();
    let out = m.on(Input::Begin, Millis(0)).unwrap();
    let task = spawns(&out)[0];
    start_spawned(&mut m, &out, Millis(0));
    let detail = Untrusted::from_text("cannot read stdout");

    let out = m
      .on(
        Input::Exited {
          task,
          status: ExitStatus::Code(0),
          kept: Kept::Fault {
            fault: HostFault::Log,
            detail: detail.clone(),
          },
          counts: green(3),
          seal: None,
        },
        Millis(1),
      )
      .unwrap();
    let kinds = records(&out);
    assert!(
      !kinds
        .iter()
        .any(|kind| matches!(kind, EventKind::LogSealed { .. })),
      "{kinds:?}"
    );
    assert_eq!(
      ends(&out),
      [(
        task,
        TaskEnd::HostFault {
          fault: HostFault::Log,
          detail
        }
      )]
    );
    let counts = kinds.iter().find_map(|kind| match kind {
      EventKind::TaskEnded { counts, .. } => Some(*counts),
      _ => None,
    });
    assert_eq!(counts, Some(None));
    assert_eq!(finished(&out).map(|f| f.verdict), Some(Verdict::Error));
  }

  #[test]
  fn an_exit_status_on_disk_is_code_or_signal() {
    for (status, json) in [
      (ExitStatus::Code(0), r#"{"code":0}"#),
      (ExitStatus::Signal(9), r#"{"signal":9}"#),
    ] {
      assert_eq!(serde_json::to_string(&status).unwrap(), json);
      assert_eq!(serde_json::from_str::<ExitStatus>(json).unwrap(), status);
    }
  }
}
