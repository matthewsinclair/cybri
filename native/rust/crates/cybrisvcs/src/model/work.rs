//! Work: what a client asks a host to do. One job runs one [`Work`].
//!
//! The doc comment of each type and field of a work is also its text in the
//! work's JSON Schema, which a client's tool gives to a model. So these doc
//! comments say what a writer of a work must know, and they name no Rust
//! item.

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::LensName;
use crate::model::ids::{LaneName, RepoName, Rev, TaskPath, VerbName};

/// A length of time in whole seconds.
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct Seconds(pub u64);

/// The place where a job runs: a fresh worktree of one project at one
/// commit.
///
/// The host makes the worktree for the job from its own store of the
/// project's objects. A job never runs in a project's canon tree. A tree
/// with changes that are not committed cannot be a workspace, so a client
/// commits them first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
  /// The project.
  pub repo: RepoName,
  /// The commit. The host must hold it when it accepts the job, or the
  /// submit fails with `rev_missing`.
  pub rev: Rev,
}

/// The key of a work's workspace on the wire.
pub(crate) const WORKSPACE: &str = "workspace";

/// The key of a workspace's revision on the wire.
pub(crate) const REV: &str = "rev";

/// What one job does: its steps, in order, in one workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Work {
  /// The place where every step runs.
  pub workspace: Workspace,
  /// The lane that the job asks for. With no lane, the job takes the
  /// project's lane in the host's policy. The policy says if the identity
  /// can use it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lane: Option<LaneName>,
  /// The longest time that the job can run, from the start of its first
  /// task. With no bound, the job can run for the longest time that the
  /// grant allows. Time in the queue does not count. On the wire it is
  /// `bound_s`.
  #[serde(rename = "bound_s", default, skip_serializing_if = "Option::is_none")]
  pub bound: Option<Seconds>,
  /// The steps. A step starts when the step before it has ended.
  pub steps: Vec<Step>,
}

/// One step of a job, and what happens after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Step {
  /// What the step runs.
  pub does: Does,
  /// What the steps after this one do if this step does not pass.
  #[serde(default)]
  pub on_fail: OnFail,
}

/// What a step runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Does {
  /// One verb, once. Its task's path is the step's index, eg `2`.
  Run(Run),
  /// One verb, once for each item of a list. Each run is a task, whose path
  /// is the step's index and the item's index, eg `1.3`. Every item runs,
  /// whatever the others do.
  Each(Each),
}

/// One run of a project verb.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Run {
  /// The verb. The host reads its effect class from the project, never from
  /// the request.
  pub verb: VerbName,
  // Step 5 of the spike checks the arguments against the shape that the
  // verb declares.
  /// The arguments, in order. Each one goes to the verb as one argument,
  /// and no shell reads it.
  #[serde(default)]
  pub args: Vec<String>,
  /// The longest time that one run can take. With no bound, a run can take
  /// the job's bound. On the wire it is `bound_s`.
  #[serde(rename = "bound_s", default, skip_serializing_if = "Option::is_none")]
  pub bound: Option<Seconds>,
  /// The lens that counts the output while the run goes, or null for no
  /// lens. Each run names one of the two. The counts of a test lens, eg TAP,
  /// are a part of the verdict. With null, the verdict rests on the run's
  /// exit code alone: exit 0 is a pass, also when tests were skipped.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lens: Option<LensName>,
}

/// The key of a run's lens on the wire. The schema asks each run for it, and
/// [`Work::read_sent`] refuses a run that leaves it out, so that a verdict
/// on an exit code alone is a choice that the work's writer made. A host
/// still reads a run with no lens key as a run with no lens: serde writes no
/// lens that is null, so a work that a host stored can hold such runs.
const LENS: &str = "lens";

/// One verb, once for each item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Each {
  /// The items, in order. An item's index is its place in this list.
  pub items: Vec<String>,
  /// The most runs of this step at one time. The grant can make it lower.
  pub at_once: u32,
  /// The run for each item. Each argument that is exactly `{item}` becomes
  /// the item. No other text changes.
  pub run: Run,
}

/// The argument that [`Each`] replaces with the item. The doc comment of
/// `Each::run` names it too, because that comment is the schema's text, and
/// a test holds the two the same.
pub const ITEM: &str = "{item}";

/// What the steps after a step do when that step does not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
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

impl PlannedTask<'_> {
  /// True if the task's lens is a test lens, whose counts are a part of the
  /// task's verdict. A task with no test lens ends on its exit code alone.
  pub fn counts_tests(&self) -> bool {
    self.lens.is_some_and(|lens| lens.is_test())
  }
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

/// Why a client refuses a work before it sends the work to a host.
#[derive(Debug, thiserror::Error)]
pub enum SentError {
  /// The value is not a work.
  #[error(transparent)]
  Read(#[from] serde_json::Error),
  /// A run leaves out its lens.
  #[error(
    "a run leaves out its lens in steps {steps:?}: give each run its lens, or null for no lens"
  )]
  LensUnnamed {
    /// The index in the work's steps of each step whose run leaves out its
    /// lens.
    steps: Vec<usize>,
  },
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

  /// Reads a work as a client sends it, at the edge of a request, and
  /// refuses it if a run leaves out its lens key, which the schema asks for.
  /// A host does not take this check: its submit reads a work as serde does.
  pub fn read_sent(sent: &Value) -> Result<Work, SentError> {
    let work = Work::deserialize(sent)?;
    let steps = unnamed(&work, sent);
    if steps.is_empty() {
      Ok(work)
    } else {
      Err(SentError::LensUnnamed { steps })
    }
  }

  /// How many of the work's tasks end on their exit code alone, because
  /// their run names no test lens. For each of them, exit 0 is a pass, also
  /// when tests were skipped.
  pub fn exit_only_tasks(&self) -> Result<u64, WorkError> {
    let tasks = self.plan()?;
    let exit_only = tasks.iter().filter(|task| !task.counts_tests()).count();
    Ok(u64::try_from(exit_only).unwrap_or(u64::MAX))
  }
}

/// The index of each step of `work` whose run leaves out its lens key in
/// `sent`, the value that `work` was read from. The walk follows the typed
/// steps, so a new kind of step must say where its run is. A run that the
/// walk cannot find counts as a run with no lens key.
fn unnamed(work: &Work, sent: &Value) -> Vec<usize> {
  let sent_steps = sent.get("steps").and_then(Value::as_array);
  work
    .steps
    .iter()
    .enumerate()
    .filter(|(index, step)| {
      let does = sent_steps
        .and_then(|values| values.get(*index))
        .and_then(|value| value.get("does"));
      let run = match &step.does {
        Does::Run(_) => does.and_then(|does| does.get("run")),
        Does::Each(_) => does
          .and_then(|does| does.get("each"))
          .and_then(|each| each.get("run")),
      };
      !run
        .and_then(Value::as_object)
        .is_some_and(|run| run.contains_key(LENS))
    })
    .map(|(index, _)| index)
    .collect()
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

/// The JSON Schema of a work: what a host reads as a work, from these types
/// and their serde. A client's tool gives it to a model, so that the model
/// knows the whole shape of a work before its first submit.
///
/// The schema goes inside a tool's own schema, so it has no `$schema` key
/// and no references: each part is written out in its place, which is
/// possible because no part of a work holds itself. `lenses` are the lenses
/// that the host reads, and the schema offers only those as a run's lens,
/// because the host refuses a work whose lens it does not read.
///
/// The schema asks each run for its lens, with null for no lens, as
/// [`Work::read_sent`] does. A host reads a run with no lens key as a run
/// with no lens, so on that one key the schema asks more than a host takes.
pub fn schema(lenses: &[LensName]) -> Value {
  let mut schema = SchemaSettings::draft2020_12()
    .with(|settings| {
      settings.inline_subschemas = true;
      settings.meta_schema = None;
    })
    .into_generator()
    .into_root_schema_for::<Work>()
    .to_value();
  let every = names(&LensName::ALL);
  offer(&mut schema, &every, &names(lenses));
  require(&mut schema, LENS);
  schema
}

/// The lenses' names, as the schema writes them.
fn names(lenses: &[LensName]) -> Vec<Value> {
  lenses
    .iter()
    .map(|lens| Value::from(lens.as_str()))
    .collect()
}

/// Puts `offered` in the place of each enum of `every` in `schema`. It keeps
/// the null of an enum that has one, which is the schema of a lens that the
/// work leaves out.
fn offer(schema: &mut Value, every: &[Value], offered: &[Value]) {
  match schema {
    Value::Object(fields) => {
      if let Some(Value::Array(enumed)) = fields.get_mut("enum") {
        let null = enumed.iter().any(Value::is_null);
        let named: Vec<&Value> = enumed.iter().filter(|name| !name.is_null()).collect();
        if named.len() == every.len() && named.iter().zip(every).all(|(a, b)| *a == b) {
          let mut list = offered.to_vec();
          if null {
            list.push(Value::Null);
          }
          *enumed = list;
        }
      }
      for value in fields.values_mut() {
        offer(value, every, offered);
      }
    }
    Value::Array(items) => {
      for value in items {
        offer(value, every, offered);
      }
    }
    _ => {}
  }
}

/// Puts `key` in the required list of each object in `schema` that has it
/// as a property. schemars writes a field that serde reads with a default as
/// one that a work may leave out, whatever the field's own attributes say,
/// so this step asks for it.
fn require(schema: &mut Value, key: &str) {
  match schema {
    Value::Object(fields) => {
      let has = fields
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|properties| properties.contains_key(key));
      if has {
        let required = fields
          .entry("required")
          .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(names) = required
          .as_array_mut()
          .filter(|names| !names.iter().any(|name| name == key))
        {
          names.push(Value::from(key));
        }
      }
      for value in fields.values_mut() {
        require(value, key);
      }
    }
    Value::Array(items) => {
      for value in items {
        require(value, key);
      }
    }
    _ => {}
  }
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

  /// A work with each field that a work can have, and each kind of step.
  fn full_work() -> Work {
    let counted = |verb: &str, args: &[&str]| Run {
      bound: Some(Seconds(60)),
      lens: Some(LensName::Tap),
      ..run(verb, args)
    };
    let mut w = work(vec![
      Step {
        does: Does::Run(counted("lint", &["--all"])),
        on_fail: OnFail::Go,
      },
      Step {
        does: Does::Each(Each {
          items: vec!["a.bats".to_owned(), "b.bats".to_owned()],
          at_once: 2,
          run: counted("test bats", &[ITEM]),
        }),
        on_fail: OnFail::Stop,
      },
    ]);
    w.lane = Some(LaneName::parse("bats").unwrap());
    w.bound = Some(Seconds(600));
    w
  }

  /// What `schema` finds wrong in `value`, as far as a work needs, or none
  /// if it takes the value. One of a oneOf must take the value. The value
  /// must be the schema's const, or one of its enum, where the schema has
  /// one, and of the schema's type. Each key of an object must be one of its
  /// properties, each required property must be there, and each property
  /// and each item of a list must be taken by its own schema.
  fn refusal(schema: &Value, value: &Value) -> Option<String> {
    if let Some(alternatives) = schema.get("oneOf").and_then(Value::as_array) {
      return if alternatives.iter().any(|one| refusal(one, value).is_none()) {
        None
      } else {
        Some(format!("no alternative takes {value}"))
      };
    }
    if let Some(constant) = schema.get("const").filter(|constant| *constant != value) {
      return Some(format!("{value} is not {constant}"));
    }
    if let Some(names) = schema
      .get("enum")
      .and_then(Value::as_array)
      .filter(|names| !names.contains(value))
    {
      return Some(format!("{value} is not one of {names:?}"));
    }
    let kind = match value {
      Value::Null => "null",
      Value::Bool(_) => "boolean",
      Value::Number(_) => "integer",
      Value::String(_) => "string",
      Value::Array(_) => "array",
      Value::Object(_) => "object",
    };
    let typed = match schema.get("type") {
      Some(Value::String(one)) => one == kind,
      Some(Value::Array(some)) => some.iter().any(|one| one == kind),
      _ => false,
    };
    if !typed {
      return Some(format!(
        "{value} is not of the type {:?}",
        schema.get("type")
      ));
    }
    match value {
      Value::Object(fields) => {
        let Some(properties) = schema["properties"].as_object() else {
          return Some(format!(
            "{value} is an object, and its schema has no properties"
          ));
        };
        for (key, field) in fields {
          let Some(property) = properties.get(key) else {
            return Some(format!("the schema has no property {key}"));
          };
          if let Some(why) = refusal(property, field) {
            return Some(format!("{key}: {why}"));
          }
        }
        for key in schema["required"].as_array().into_iter().flatten() {
          if !key.as_str().is_some_and(|key| fields.contains_key(key)) {
            return Some(format!("{key} is required"));
          }
        }
        None
      }
      Value::Array(items) => items
        .iter()
        .find_map(|item| refusal(&schema["items"], item)),
      _ => None,
    }
  }

  /// Each object schema in `schema` that has properties, with its path.
  fn objects<'s>(schema: &'s Value, path: &str, found: &mut Vec<(String, &'s Value)>) {
    match schema {
      Value::Object(fields) => {
        if fields.contains_key("properties") {
          found.push((path.to_owned(), schema));
        }
        for (key, value) in fields {
          objects(value, &format!("{path}/{key}"), found);
        }
      }
      Value::Array(items) => {
        for (index, value) in items.iter().enumerate() {
          objects(value, &format!("{path}/{index}"), found);
        }
      }
      _ => {}
    }
  }

  /// The names of each enum in `schema`, without its null.
  fn enums(schema: &Value, found: &mut Vec<Vec<Value>>) {
    match schema {
      Value::Object(fields) => {
        if let Some(Value::Array(names)) = fields.get("enum") {
          found.push(
            names
              .iter()
              .filter(|name| !name.is_null())
              .cloned()
              .collect(),
          );
        }
        for value in fields.values() {
          enums(value, found);
        }
      }
      Value::Array(items) => {
        for value in items {
          enums(value, found);
        }
      }
      _ => {}
    }
  }

  #[test]
  fn the_schema_takes_each_field_of_a_full_work_as_serde_writes_it() {
    let wire = serde_json::to_value(full_work()).unwrap();
    assert_eq!(refusal(&schema(&LensName::ALL), &wire), None);
  }

  #[test]
  fn each_object_of_the_schema_refuses_a_field_that_it_does_not_name_as_the_host_does() {
    let schema = schema(&LensName::ALL);
    let mut found = Vec::new();
    objects(&schema, "", &mut found);
    assert!(!found.is_empty());
    for (path, object) in found {
      assert_eq!(
        object["additionalProperties"],
        Value::Bool(false),
        "at {path}"
      );
    }
  }

  #[test]
  fn the_schema_writes_each_part_in_its_place_with_no_key_of_a_document_root() {
    let text = schema(&LensName::ALL).to_string();
    for key in ["\"$ref\"", "\"$defs\"", "\"$schema\""] {
      assert!(!text.contains(key), "the schema holds {key}");
    }
  }

  #[test]
  fn the_schema_offers_as_a_lens_only_the_lenses_that_it_is_given() {
    let all = LensName::ALL;
    let every = names(&all);
    let given = &all[..1];
    let mut found = Vec::new();
    enums(&schema(given), &mut found);
    let lenses: Vec<Vec<Value>> = found
      .into_iter()
      .filter(|names| names.iter().all(|name| every.contains(name)))
      .collect();
    assert!(!lenses.is_empty());
    for offered in lenses {
      assert_eq!(offered, names(given));
    }
  }

  #[test]
  fn the_schema_names_the_argument_that_each_replaces_with_the_item() {
    let schema = schema(&LensName::ALL);
    let does = &schema["properties"]["steps"]["items"]["properties"]["does"];
    let each = does["oneOf"]
      .as_array()
      .unwrap()
      .iter()
      .find_map(|one| one["properties"].get("each"))
      .unwrap();
    let text = each["properties"]["run"]["description"].as_str().unwrap();
    assert!(text.contains(ITEM), "{text}");
  }

  // AT-9a3c7dc3.4: each run names its lens, with null for no lens, in the
  // schema and at the edge of a request, and a work counts the tasks that
  // end on their exit code alone. The four tests below.

  /// The lens of the run of `step`.
  fn lens_of(step: &mut Step) -> &mut Option<LensName> {
    match &mut step.does {
      Does::Run(run) => &mut run.lens,
      Does::Each(each) => &mut each.run.lens,
    }
  }

  #[test]
  fn the_schema_asks_each_run_for_its_lens() {
    let schema = schema(&LensName::ALL);
    let mut found = Vec::new();
    objects(&schema, "", &mut found);
    let runs: Vec<&(String, &Value)> = found
      .iter()
      .filter(|entry| entry.1["properties"].get(LENS).is_some())
      .collect();
    assert!(!runs.is_empty());
    for (path, run) in runs {
      let required = run["required"].as_array();
      assert!(
        required.is_some_and(|names| names.iter().any(|name| name == LENS)),
        "at {path}"
      );
    }
  }

  #[test]
  fn the_schema_and_read_sent_refuse_each_run_that_leaves_out_its_lens() {
    let schema = schema(&LensName::ALL);
    let full = full_work();
    let sent = serde_json::to_value(&full).unwrap();
    assert_eq!(refusal(&schema, &sent), None);
    assert_eq!(Work::read_sent(&sent).unwrap(), full);
    for (index, _) in full.steps.iter().enumerate() {
      // serde writes no lens that is null, so this run leaves its key out.
      let mut unnamed = full.clone();
      *lens_of(&mut unnamed.steps[index]) = None;
      let sent = serde_json::to_value(&unnamed).unwrap();
      assert!(
        refusal(&schema, &sent).is_some(),
        "the schema took step {index} with no lens key"
      );
      match Work::read_sent(&sent) {
        Err(SentError::LensUnnamed { steps }) => assert_eq!(steps, [index]),
        other => panic!("step {index} with no lens key gave {other:?}"),
      }
    }
  }

  #[test]
  fn read_sent_takes_a_lens_of_null_as_no_lens() {
    let sent = serde_json::json!({
      "workspace": { "repo": "devbin", "rev": "a".repeat(40) },
      "steps": [
        { "does": { "run": { "verb": "lint", "args": [], "lens": null } } },
        { "does": { "each": {
          "items": ["a.bats", "b.bats"],
          "at_once": 2,
          "run": { "verb": "test bats", "args": [ITEM], "lens": null }
        } } }
      ]
    });
    assert_eq!(refusal(&schema(&LensName::ALL), &sent), None);
    let work = Work::read_sent(&sent).unwrap();
    let tasks = work.plan().unwrap();
    assert!(!tasks.is_empty());
    assert!(tasks.iter().all(|task| task.lens.is_none()));
  }

  #[test]
  fn exit_only_tasks_counts_each_task_whose_run_names_no_test_lens() {
    let files = ["a.bats", "b.bats", "c.bats"];
    let counted = Step {
      does: Does::Run(Run {
        lens: Some(LensName::Tap),
        ..run("test bats", &["x.bats"])
      }),
      on_fail: OnFail::Go,
    };
    // Each item of the each step is a task, and its run names no lens. The
    // last step's run counts its tests.
    let w = work(vec![each(&files, 2), counted]);
    assert_eq!(w.exit_only_tasks(), Ok(files.len() as u64));
    assert_eq!(full_work().exit_only_tasks(), Ok(0));
  }
}
