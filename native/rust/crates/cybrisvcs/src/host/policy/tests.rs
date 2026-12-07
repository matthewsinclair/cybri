use serde_json::{Value, json};

use super::*;
use crate::host::approval::tests::key_line;
use crate::host::{TOOL_TEXT_MAX, TOOLS_MAX, VERSION};
use crate::job::files::TMPDIR;
use crate::model::grant::EffectClass;
use crate::model::verbs::{ArgType, ArgsShape, OptionName, OptionShape, ValuesShape};
use crate::model::work::{Does, Each, ITEM, OnFail, Run, Step, Workspace};
use crate::wire::ErrorKind;

/// The floor of free space in the test's file.
const FLOOR: u64 = 1 << 30;

/// The SHA-256 of the one devbin manifest that the test's file accepts.
const MANIFEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// A whole policy file, with each field. The identity `core` can use the
/// project `devbin` with the secret `token`, the identity `idle` can use no
/// project, and the identity `hv` grants approvals. The verb `test` builds,
/// with TAP, and takes `--jobs <count>`, `--verbose`, and files. The verb
/// `release` publishes, with the secret `token`, and takes no argument.
pub(crate) fn file() -> Value {
  json!({
    "host": "rhadamanth",
    "state_dir": "/var/cybri/state",
    "max_connections": 16,
    "identities": {
      "core": {"projects": ["devbin"], "ceiling": "build", "secrets": ["token"], "transfers_at_once": 2},
      "idle": {"projects": [], "ceiling": "read", "secrets": [], "transfers_at_once": 1}
    },
    "local": {"ceiling": "change", "secrets": ["token"], "transfers_at_once": 4},
    "approver": {"identity": "hv", "key": key_line("ssh-ed25519", &[32])},
    "secrets": {"token": {"env": "REGISTRY_TOKEN"}},
    "devbin": {"manifests": [MANIFEST]},
    "min_free_bytes": FLOOR,
    "lanes": {
      "bats": {"jobs_at_once": 1, "memory_max_bytes": null},
      "cargo": {"jobs_at_once": 2, "memory_max_bytes": null}
    },
    "launcher": {"path": "/opt/cybri/bin/cywkr", "args": []},
    "rules": {"job_bound_s": 3600, "tasks_at_once": 4, "grace_ms": 10000},
    "tools": {"bats": "1.13.0"},
    "projects": {
      "devbin": {
        "repository": "/var/cybri/repos/devbin.git",
        "surface": {"path": "bin/devbin", "args": []},
        "verbs": {
          "test": {
            "class": "build",
            "lens": "tap",
            "secrets": [],
            "args": {
              "options": {"--jobs": {"value": {"count": [1, 64]}}, "--verbose": {"value": null}},
              "values": {"type": {"file": null}, "min": 0, "max": 64}
            }
          },
          "release": {
            "class": "publish",
            "lens": null,
            "secrets": ["token"],
            "args": {"options": {}, "values": null}
          }
        },
        "lane": "bats",
        "env": {"PATH": "/usr/bin:/bin"}
      }
    }
  })
}

/// The test verb's entry in [`file`].
fn test_verb() -> VerbSpec {
  VerbSpec {
    class: EffectClass::Build,
    lens: Some(LensName::Tap),
    secrets: BTreeSet::new(),
    args: ArgsShape {
      options: BTreeMap::from([
        (
          OptionName::parse("--jobs").unwrap(),
          OptionShape {
            value: Some(ArgType::Count(1, 64)),
          },
        ),
        (
          OptionName::parse("--verbose").unwrap(),
          OptionShape { value: None },
        ),
      ]),
      values: Some(ValuesShape {
        kind: ArgType::File(()),
        min: 0,
        max: 64,
      }),
    },
  }
}

/// The release verb's entry in [`file`].
fn release_verb() -> VerbSpec {
  VerbSpec {
    class: EffectClass::Publish,
    lens: None,
    secrets: BTreeSet::from([SecretName::parse("token").unwrap()]),
    args: ArgsShape {
      options: BTreeMap::new(),
      values: None,
    },
  }
}

/// The file with one field set to `value`, by its path of keys.
fn with(path: &[&str], value: Value) -> String {
  let mut file = file();
  let mut at = &mut file;
  for key in path {
    at = &mut at[*key];
  }
  *at = value;
  file.to_string()
}

/// The file with one field taken away, by its path of keys.
fn without(path: &[&str]) -> String {
  let mut file = file();
  let (last, keys) = path.split_last().unwrap();
  let mut at = &mut file;
  for key in keys {
    at = &mut at[*key];
  }
  at.as_object_mut().unwrap().remove(*last);
  file.to_string()
}

// AT-81f8306a.1: a whole file gives each new field of the policy (C1).
#[test]
fn a_whole_file_gives_the_host_its_policy_its_repositories_and_what_it_says_of_itself() {
  let read = parse(&file().to_string()).unwrap();
  assert_eq!(read.state_dir, PathBuf::from("/var/cybri/state"));
  assert_eq!(read.max_connections, 16);

  let policy = &read.policy;
  let devbin = RepoName::parse("devbin").unwrap();
  let token = SecretName::parse("token").unwrap();
  assert_eq!(
    policy.identities,
    BTreeMap::from([
      (
        IdentityName::parse("core").unwrap(),
        Grant {
          projects: BTreeSet::from([devbin.clone()]),
          rights: Rights {
            ceiling: Ceiling::Build,
            secrets: BTreeSet::from([token.clone()]),
            transfers_at_once: 2,
          },
        },
      ),
      (
        IdentityName::parse("idle").unwrap(),
        Grant {
          projects: BTreeSet::new(),
          rights: Rights {
            ceiling: Ceiling::Read,
            secrets: BTreeSet::new(),
            transfers_at_once: 1,
          },
        },
      ),
    ])
  );
  assert_eq!(
    policy.local,
    Rights {
      ceiling: Ceiling::Change,
      secrets: BTreeSet::from([token.clone()]),
      transfers_at_once: 4,
    }
  );
  assert_eq!(
    policy.approver,
    Some(Approver {
      identity: IdentityName::parse("hv").unwrap(),
      key: ApproverKey::parse(&key_line("ssh-ed25519", &[32])).unwrap(),
    })
  );
  assert_eq!(
    policy.secrets,
    BTreeMap::from([(
      token,
      Secret {
        env: "REGISTRY_TOKEN".to_owned(),
      },
    )])
  );
  assert_eq!(
    policy.devbin_manifests,
    BTreeSet::from([Sha256::try_from(MANIFEST.to_owned()).unwrap()])
  );
  assert_eq!(policy.min_free_bytes, FLOOR);
  let limits = |jobs_at_once| LaneLimits {
    jobs_at_once,
    memory_max_bytes: None,
  };
  assert_eq!(
    policy.lanes,
    BTreeMap::from([
      (LaneName::parse("bats").unwrap(), limits(1)),
      (LaneName::parse("cargo").unwrap(), limits(2)),
    ])
  );
  assert_eq!(policy.launcher.path, PathBuf::from("/opt/cybri/bin/cywkr"));
  assert_eq!(
    policy.rules,
    Rules {
      job_bound: Millis(3_600_000),
      at_once: 4,
      grace: Millis(10_000),
    }
  );
  let project = &policy.projects[&devbin];
  assert_eq!(project.lane, LaneName::parse("bats").unwrap());
  assert_eq!(project.surface.path, PathBuf::from("bin/devbin"));
  assert_eq!(
    project.verbs,
    BTreeMap::from([
      (VerbName::parse("release").unwrap(), release_verb()),
      (VerbName::parse("test").unwrap(), test_verb()),
    ])
  );
  assert_eq!(
    project.env,
    BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())])
  );

  assert_eq!(read.about.host, HostName::parse("rhadamanth").unwrap());
  assert_eq!(read.about.cybrid, VERSION);
  assert_eq!(
    read.about.tools,
    BTreeMap::from([("bats".to_owned(), "1.13.0".to_owned())])
  );
}

#[test]
fn a_file_with_no_identities_takes_only_the_host_s_own_user() {
  let read = parse(&without(&["identities"])).unwrap();
  assert!(read.policy.identities.is_empty());
}

#[test]
fn a_floor_of_0_keeps_no_floor() {
  let read = parse(&with(&["min_free_bytes"], json!(0))).unwrap();
  assert_eq!(read.policy.min_free_bytes, 0);
}

// AT-81f8306a.3: a key that comes twice in each map of the file, the new
// maps among them, is refused (C1).
#[test]
fn a_key_that_comes_twice_in_a_map_is_refused() {
  let text = file().to_string();
  let whole = file();
  let project = &whole["projects"]["devbin"];
  for (key, value) in [
    ("bats", &whole["lanes"]["bats"]),
    ("bats", &whole["tools"]["bats"]),
    ("PATH", &project["env"]["PATH"]),
    ("core", &whole["identities"]["core"]),
    ("token", &whole["secrets"]["token"]),
    ("test", &project["verbs"]["test"]),
    (
      "--jobs",
      &project["verbs"]["test"]["args"]["options"]["--jobs"],
    ),
  ] {
    let once = format!(r#""{key}":{value}"#);
    assert!(text.contains(&once), "{once} is not in {text}");
    let repeated = text.replacen(&once, &format!("{once},{once}"), 1);
    assert!(
      matches!(parse(&repeated), Err(FileError::Shape(_))),
      "{repeated}"
    );
  }
  let devbin = file()["projects"]["devbin"].to_string();
  let projects = text.replacen(
    r#""projects":{"#,
    &format!(r#""projects":{{"devbin":{devbin},"#),
    1,
  );
  let error = parse(&projects).unwrap_err();
  assert!(
    error.to_string().contains(": key devbin comes twice"),
    "{error}"
  );
}

// AT-81f8306a.4: an item that comes twice in each set of the file, the new
// sets among them, is refused (C1).
#[test]
fn an_item_that_comes_twice_in_a_list_is_refused() {
  let release = ["projects", "devbin", "verbs", "release", "secrets"];
  let jobs = [
    "projects", "devbin", "verbs", "test", "args", "options", "--jobs", "value",
  ];
  for (path, twice) in [
    (
      &["identities", "core", "projects"][..],
      json!(["devbin", "devbin"]),
    ),
    (
      &["identities", "core", "secrets"],
      json!(["token", "token"]),
    ),
    (&["local", "secrets"], json!(["token", "token"])),
    (&["devbin", "manifests"], json!([MANIFEST, MANIFEST])),
    (&release, json!(["token", "token"])),
    (&jobs, json!({"choice": ["unit", "unit"]})),
  ] {
    let text = with(path, twice);
    assert!(matches!(parse(&text), Err(FileError::Shape(_))), "{text}");
  }
}

// AT-81f8306a.2: each new field is required, null where it can be null and
// never left out, and a field that the file does not know is refused (C1).
#[test]
fn a_field_that_the_file_does_not_know_or_does_not_have_is_refused() {
  fn at(parent: &[&'static str], key: &'static str) -> Vec<&'static str> {
    [parent, &[key]].concat()
  }
  let test = ["projects", "devbin", "verbs", "test"];
  let args = at(&test, "args");
  let verbose = [&args[..], &["options", "--verbose"]].concat();
  let values = at(&args, "values");
  for path in [
    vec!["extra"],
    vec!["rules", "job_bound_ms"],
    vec!["lanes", "bats", "capacity"],
    vec!["projects", "devbin", "command"],
    vec!["identities", "core", "lanes"],
    vec!["local", "projects"],
    vec!["secrets", "token", "value"],
    vec!["devbin", "surface"],
    at(&test, "extra"),
    at(&args, "extra"),
    at(&verbose, "extra"),
    at(&values, "extra"),
  ] {
    let text = with(&path, json!(1));
    assert!(matches!(parse(&text), Err(FileError::Shape(_))), "{text}");
  }
  for path in [
    vec!["host"],
    vec!["state_dir"],
    vec!["min_free_bytes"],
    vec!["rules", "grace_ms"],
    vec!["projects", "devbin", "verbs"],
    vec!["identities", "core", "projects"],
    vec!["identities", "core", "ceiling"],
    vec!["identities", "core", "secrets"],
    vec!["identities", "core", "transfers_at_once"],
    vec!["local"],
    vec!["local", "ceiling"],
    vec!["local", "secrets"],
    vec!["local", "transfers_at_once"],
    vec!["approver"],
    vec!["approver", "identity"],
    vec!["approver", "key"],
    vec!["secrets"],
    vec!["secrets", "token", "env"],
    vec!["devbin"],
    vec!["devbin", "manifests"],
    vec!["lanes", "bats", "memory_max_bytes"],
    at(&test, "class"),
    at(&test, "lens"),
    at(&test, "secrets"),
    at(&test, "args"),
    at(&args, "options"),
    at(&args, "values"),
    at(&verbose, "value"),
    at(&values, "type"),
    at(&values, "min"),
    at(&values, "max"),
  ] {
    let text = without(&path);
    assert!(matches!(parse(&text), Err(FileError::Shape(_))), "{text}");
  }
}

#[test]
fn each_path_that_must_be_absolute_is_refused_when_it_is_not() {
  for path in [
    &["state_dir"][..],
    &["launcher", "path"],
    &["projects", "devbin", "repository"],
  ] {
    let text = with(path, json!("relative/path"));
    assert!(
      matches!(parse(&text), Err(FileError::NotAbsolute { .. })),
      "{text}"
    );
  }
}

// AT-81f8306a.171: a verb surface is a plain relative path in the workspace,
// after one leading `./`, with a `/` in it, so that the launcher runs it
// from the workspace and does not look for it on PATH (Id4da293).
#[test]
fn a_surface_that_is_not_a_path_in_the_workspace_is_refused() {
  for surface in [
    "/usr/bin/env",
    "",
    ".",
    "./.",
    "../bin/devbin",
    "bin/../../devbin",
    "devbin",
    "bin//devbin",
    "bin/./devbin",
  ] {
    let text = with(&["projects", "devbin", "surface", "path"], json!(surface));
    assert!(
      matches!(parse(&text), Err(FileError::Surface { .. })),
      "{surface:?}"
    );
  }
  for surface in ["./bin/devbin", "./devbin"] {
    let here = with(&["projects", "devbin", "surface", "path"], json!(surface));
    assert!(parse(&here).is_ok(), "{surface:?}");
  }
}

// AT-81f8306a.5: a count of 0 is refused, each grant's open transfers and a
// lane's memory among them (C1).
#[test]
fn a_count_of_0_is_refused() {
  for path in [
    &["max_connections"][..],
    &["rules", "tasks_at_once"],
    &["rules", "job_bound_s"],
    &["lanes", "bats", "jobs_at_once"],
    &["lanes", "bats", "memory_max_bytes"],
    &["identities", "core", "transfers_at_once"],
    &["local", "transfers_at_once"],
  ] {
    let text = with(path, json!(0));
    assert!(
      matches!(parse(&text), Err(FileError::Zero { .. })),
      "{text}"
    );
  }
}

#[test]
fn a_bound_too_long_for_milliseconds_is_refused() {
  let text = with(&["rules", "job_bound_s"], json!(u64::MAX));
  assert!(matches!(
    parse(&text),
    Err(FileError::Bound { seconds: u64::MAX })
  ));
}

#[test]
fn tools_at_the_cap_are_taken_and_tools_over_it_are_refused() {
  let at_the_cap: BTreeMap<String, String> = (0..TOOLS_MAX)
    .map(|n| (format!("{n:x>TOOL_TEXT_MAX$}"), "x".repeat(TOOL_TEXT_MAX)))
    .collect();
  let read = parse(&with(&["tools"], json!(at_the_cap))).unwrap();
  assert_eq!(read.about.tools, at_the_cap);

  let many: BTreeMap<String, String> = (0..=TOOLS_MAX)
    .map(|n| (format!("tool{n}"), "1".to_owned()))
    .collect();
  let text = with(&["tools"], json!(many));
  assert!(matches!(
    parse(&text),
    Err(FileError::Tools(ToolsError::TooMany { .. }))
  ));
  let long = "x".repeat(TOOL_TEXT_MAX + 1);
  for tools in [
    json!({ long.clone(): "1" }),
    json!({"bats": long}),
    json!({"bats": ""}),
    json!({"bats": "1.13\"0"}),
    json!({"bats": "1.13\\0"}),
    json!({"bats": "1.13\u{1}0"}),
    json!({"b\u{e4}ts": "1.13.0"}),
  ] {
    let text = with(&["tools"], tools);
    assert!(
      matches!(
        parse(&text),
        Err(FileError::Tools(ToolsError::BadText { .. }))
      ),
      "{text}"
    );
  }
}

#[test]
fn an_environment_that_no_task_could_start_with_is_refused() {
  for env in [json!({"TMPDIR": "/tmp"}), json!({"NOT-A-NAME": "x"})] {
    let text = with(&["projects", "devbin", "env"], env);
    assert!(
      matches!(parse(&text), Err(FileError::Spec { .. })),
      "{text}"
    );
  }
}

#[test]
fn a_policy_that_breaks_a_rule_of_the_host_is_refused() {
  let lane = with(&["projects", "devbin", "lane"], json!("nowhere"));
  assert!(matches!(
    parse(&lane),
    Err(FileError::Policy(PolicyError::NoLane { .. }))
  ));
  let local = with(
    &["identities"],
    json!({ LOCAL: {"projects": [], "ceiling": "read", "secrets": [], "transfers_at_once": 1} }),
  );
  assert!(matches!(
    parse(&local),
    Err(FileError::Policy(PolicyError::LocalIdentity))
  ));
  let elsewhere = with(&["identities", "core", "projects"], json!(["nothere"]));
  assert!(
    matches!(
      parse(&elsewhere),
      Err(FileError::Policy(PolicyError::NoProject { .. }))
    ),
    "a grant names only a project of the policy"
  );
}

/// A work of the project `repo`, with one step for each verb, and the lane
/// that it names, if any.
fn work(repo: &str, verbs: &[&str], lane: Option<&str>) -> Work {
  Work {
    workspace: Workspace {
      repo: RepoName::parse(repo).unwrap(),
      rev: Rev::parse(&"a".repeat(40)).unwrap(),
    },
    lane: lane.map(|lane| LaneName::parse(lane).unwrap()),
    bound: None,
    steps: verbs
      .iter()
      .map(|verb| Step {
        does: Does::Run(Run {
          verb: VerbName::parse(verb).unwrap(),
          args: Vec::new(),
          bound: None,
          lens: None,
        }),
        on_fail: OnFail::Go,
      })
      .collect(),
  }
}

#[test]
fn the_policy_places_a_work_in_its_project_and_its_lane_or_says_why_not() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let devbin = RepoName::parse("devbin").unwrap();
  let bats = LaneName::parse("bats").unwrap();
  let cargo = LaneName::parse("cargo").unwrap();

  let (project, lane) = policy
    .place(&Caller::Local, &work("devbin", &["test"], None))
    .unwrap();
  assert_eq!(project, &policy.projects[&devbin]);
  assert_eq!(lane, bats);
  let (_, named) = policy
    .place(&Caller::Local, &work("devbin", &["test"], Some("cargo")))
    .unwrap();
  assert_eq!(named, cargo);

  let kind = |work: Work| {
    policy
      .place(&Caller::Local, &work)
      .err()
      .map(|refusal| refusal.kind())
  };
  assert_eq!(
    kind(work("devbin", &[], None)),
    Some(ErrorKind::WorkRefused)
  );
  assert_eq!(
    kind(work("nothere", &["test"], None)),
    Some(ErrorKind::RepoUnknown)
  );
  assert_eq!(
    kind(work("devbin", &["test", "clean"], None)),
    Some(ErrorKind::VerbUnknown)
  );
  assert_eq!(
    kind(work("devbin", &["test"], Some("nolane"))),
    Some(ErrorKind::NotAllowed)
  );
  assert_eq!(
    kind(work("nothere", &[], None)),
    Some(ErrorKind::WorkRefused),
    "the form of the work comes first"
  );
  assert_eq!(
    kind(work("devbin", &["clean"], Some("nolane"))),
    Some(ErrorKind::VerbUnknown),
    "the verb comes before the lane"
  );
}

/// `work` with the lens of each step's run set as `lenses` says.
fn with_lenses(mut work: Work, lenses: &[Option<LensName>]) -> Work {
  for (step, lens) in work.steps.iter_mut().zip(lenses) {
    step.does.run_mut().lens = *lens;
  }
  work
}

// AT-81f8306a.15: the policy's decision gives each run that names no lens
// its verb's lens in the policy, for a run and for the run of each item,
// keeps a run's lens that is its verb's own, and fills the work with those
// lenses (C2).
#[test]
fn the_decision_gives_each_run_that_names_no_lens_its_verb_s_lens_and_fills_the_work() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let tap = Some(LensName::Tap);
  let sent = work("devbin", &["test", "release"], None);

  let placed = policy.decide(&Caller::Local, &sent, false).unwrap();
  assert_eq!(placed.lane, LaneName::parse("bats").unwrap());
  assert_eq!(placed.lenses, vec![tap, None]);
  let filled = placed.fill(sent.clone());
  assert_eq!(filled, with_lenses(sent.clone(), &[tap, None]));
  assert_eq!(filled.lenses(), placed.lenses);

  let named = with_lenses(sent, &[tap, None]);
  assert_eq!(
    policy.decide(&Caller::Local, &named, false).unwrap().lenses,
    vec![tap, None],
    "a run that names its verb's own lens keeps it"
  );

  let mut each = work("devbin", &["test"], None);
  each.steps[0].does = Does::Each(Each {
    items: vec!["tests/a.bats".to_owned(), "tests/b.bats".to_owned()],
    at_once: 1,
    run: each.steps[0].does.run().clone(),
  });
  let placed = policy.decide(&Caller::Local, &each, false).unwrap();
  assert_eq!(placed.lenses, vec![tap]);
  assert_eq!(placed.fill(each).steps[0].does.run().lens, tap);
}

// AT-81f8306a.16: a run that names another lens than its verb's lens in the
// policy gets lens_mismatch, whose detail is {verb, lens, named}, with
// null for a verb with no lens. The refusals of the place come first (C3).
#[test]
fn a_run_that_names_another_lens_than_its_verb_s_gets_lens_mismatch_with_both_lenses() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let tap = Some(LensName::Tap);

  let other = with_lenses(work("devbin", &["test", "release"], None), &[tap, tap]);
  let refused = policy.decide(&Caller::Local, &other, false).unwrap_err();
  assert_eq!(refused.kind(), ErrorKind::LensMismatch);
  assert_eq!(
    serde_json::to_value(&refused).unwrap(),
    json!({"verb": "release", "lens": null, "named": "tap"})
  );
  assert_eq!(
    refused.to_string(),
    "run of verb release names lens tap, and host gives that verb no lens"
  );

  let unknown = with_lenses(work("devbin", &["release", "clean"], None), &[tap, None]);
  assert_eq!(
    policy
      .decide(&Caller::Local, &unknown, false)
      .err()
      .map(|refusal| refusal.kind()),
    Some(ErrorKind::VerbUnknown),
    "the place's refusal comes before the lens"
  );
}

// AT-81f8306a.26: the policy's decision says that a work waits for the
// human's grant when one of its steps' verbs publishes, whatever the
// caller's ceiling, or has a class above the caller's ceiling. A work whose
// verbs are all within the ceiling does not wait (C15).
#[test]
fn a_work_waits_for_a_grant_when_a_verb_publishes_or_is_above_the_ceiling() {
  let read = parse(&file().to_string()).unwrap();
  let reader = parse(&with(
    &["identities", "idle", "projects"],
    json!(["devbin"]),
  ))
  .unwrap();
  let agent = |name: &str| Caller::Agent(IdentityName::parse(name).unwrap());
  let waits = |policy: &Policy, caller: &Caller, verbs: &[&str]| {
    policy
      .decide(caller, &work("devbin", verbs, None), false)
      .unwrap()
      .waits
  };

  assert!(
    !waits(&read.policy, &agent("core"), &["test"]),
    "a build verb under the ceiling of build"
  );
  assert!(!waits(&read.policy, &Caller::Local, &["test"]));
  assert!(
    waits(&read.policy, &Caller::Local, &["release"]),
    "a publish verb under the highest ceiling"
  );
  assert!(
    waits(&read.policy, &agent("core"), &["test", "release"]),
    "one step that waits is enough"
  );
  assert!(
    waits(&reader.policy, &agent("idle"), &["test"]),
    "a build verb above the ceiling of read"
  );
}

// I5b9d15a: on a host whose policy has no approver, the decision refuses a
// work that would wait with approver_missing, whose detail is the caller's
// ceiling and each verb that waits, once each, in the order of the steps. A
// work within the ceiling is placed as before. Each other refusal of the
// decision comes first, so approver_missing names only a work that would
// otherwise park.
#[test]
fn a_host_with_no_approver_refuses_a_work_that_would_wait_for_a_grant() {
  let mut file = file();
  file["approver"] = json!(null);
  file["identities"]["core"]["ceiling"] = json!("read");
  let none = parse(&file.to_string()).unwrap();
  let policy = &none.policy;
  let core = Caller::Agent(IdentityName::parse("core").unwrap());
  let refused = |caller: &Caller, verbs: &[&str]| {
    let refusal = policy
      .decide(caller, &work("devbin", verbs, None), false)
      .unwrap_err();
    assert_eq!(refusal.kind(), ErrorKind::ApproverMissing, "{refusal}");
    serde_json::to_value(&refusal).unwrap()
  };

  assert_eq!(
    refused(&core, &["release", "test", "release"]),
    json!({"ceiling": "read", "verbs": ["release", "test"]})
  );
  assert_eq!(
    refused(&Caller::Local, &["test", "release"]),
    json!({"ceiling": "change", "verbs": ["release"]}),
    "a publish verb under the highest ceiling"
  );
  let placed = policy
    .decide(&Caller::Local, &work("devbin", &["test"], None), false)
    .unwrap();
  assert!(!placed.waits, "a work within the ceiling does not wait");

  let mut bad = work("devbin", &["release"], None);
  bad.steps[0].does.run_mut().args = vec!["v1".to_owned()];
  let first = policy.decide(&Caller::Local, &bad, false).unwrap_err();
  assert_eq!(first.kind(), ErrorKind::ArgsRefused, "{first}");
}

// AT-81f8306a.28: the policy's decision checks each task's arguments
// against its verb's shape after the {item} swap, and refuses the first
// that does not fit with args_refused, whose detail is {verb, task, at,
// why}: the task by its path, and no text of the work (C19).
#[test]
fn the_decision_refuses_a_task_whose_argument_does_not_fit_its_verb_s_shape() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let with_args = |verbs: &[&str], args: &[&str]| {
    let mut work = work("devbin", verbs, None);
    for step in &mut work.steps {
      step.does.run_mut().args = args.iter().map(|arg| (*arg).to_owned()).collect();
    }
    work
  };
  let detail = |work: &Work| {
    let refused = policy.decide(&Caller::Local, work, false).unwrap_err();
    assert_eq!(refused.kind(), ErrorKind::ArgsRefused, "{refused}");
    serde_json::to_value(&refused).unwrap()
  };

  assert!(
    policy
      .decide(
        &Caller::Local,
        &with_args(&["test"], &["--jobs", "8", "a.bats"]),
        false
      )
      .is_ok()
  );
  assert_eq!(
    detail(&with_args(&["test"], &["--jobs", "0"])),
    json!({"verb": "test", "task": "0", "at": 1, "why": "value_type"})
  );
  assert_eq!(
    detail(&with_args(&["release"], &["v1"])),
    json!({"verb": "release", "task": "0", "at": 0, "why": "too_many_values"})
  );

  let mut each = with_args(&["test"], &["--verbose", ITEM]);
  each.steps[0].does = Does::Each(Each {
    items: vec!["tests/a.bats".to_owned(), "../b.bats".to_owned()],
    at_once: 1,
    run: each.steps[0].does.run().clone(),
  });
  assert_eq!(
    detail(&each),
    json!({"verb": "test", "task": "0.1", "at": 1, "why": "value_type"}),
    "the second item does not fit after the swap"
  );
}

// AT-81f8306a.21: the policy admits its approver's identity as the
// approver, each of its identities as an agent, and the host's own user as
// itself, and it refuses each other identity with identity_unknown. The
// approver reaches no project, so it never takes the rights of the host's
// own user, and its work is refused (C17).
#[test]
fn the_policy_admits_its_approver_as_the_approver_which_reaches_no_project() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let agent = |name: &str| Caller::Agent(IdentityName::parse(name).unwrap());
  let hv = Caller::Approver(IdentityName::parse("hv").unwrap());
  let kind = |refused: Result<Caller, Refusal>| refused.err().map(|refusal| refusal.kind());

  assert_eq!(policy.admit(&agent("hv")).unwrap(), hv);
  assert_eq!(policy.admit(&hv).unwrap(), hv);
  assert_eq!(policy.admit(&agent("core")).unwrap(), agent("core"));
  assert_eq!(policy.admit(&Caller::Local).unwrap(), Caller::Local);
  for stranger in [
    agent("stranger"),
    Caller::Approver(IdentityName::parse("core").unwrap()),
  ] {
    assert_eq!(
      kind(policy.admit(&stranger)),
      Some(ErrorKind::IdentityUnknown),
      "{stranger:?}"
    );
  }
  let no_approver = parse(&with(&["approver"], json!(null))).unwrap();
  assert_eq!(
    kind(no_approver.policy.admit(&agent("hv"))),
    Some(ErrorKind::IdentityUnknown)
  );

  let devbin = RepoName::parse("devbin").unwrap();
  assert_eq!(
    policy
      .reach(&hv, &devbin)
      .err()
      .map(|refusal| refusal.kind()),
    Some(ErrorKind::NotAllowed),
    "the approver can use no project"
  );
  assert_eq!(
    policy
      .decide(&hv, &work("devbin", &["test"], None), false)
      .err()
      .map(|refusal| refusal.kind()),
    Some(ErrorKind::NotAllowed),
    "the approver's work is refused"
  );
}

/// The project devbin of [`file`] as config shows it to a caller of
/// `ceiling`: release publishes, so it always waits, and test waits only
/// above the ceiling.
fn devbin_config(ceiling: Ceiling) -> ProjectConfig {
  let token = SecretName::parse("token").unwrap();
  ProjectConfig {
    lane: LaneName::parse("bats").unwrap(),
    seal_lens: true,
    verbs: vec![
      VerbConfig {
        verb: VerbName::parse("release").unwrap(),
        class: EffectClass::Publish,
        waits: true,
        lens: None,
        secrets: BTreeSet::from([token]),
        args: release_verb().args,
      },
      VerbConfig {
        verb: VerbName::parse("test").unwrap(),
        class: EffectClass::Build,
        waits: !ceiling.admits(EffectClass::Build),
        lens: Some(LensName::Tap),
        secrets: BTreeSet::new(),
        args: test_verb().args,
      },
    ],
  }
}

// AT-81f8306a.24: config gives an agent its ceiling, the names of its
// secrets, the policy's lanes, and only the projects of its grant, each
// with each verb's class, its wait under that ceiling, its lens, its
// secrets, and its args. The host's own user gets each project, with the
// policy's local rights. An identity that the policy does not have gets
// identity_unknown, and the approver gets approvals_only (C13).
#[test]
fn config_gives_each_caller_the_policy_in_effect_for_it() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let host = HostName::parse("rhadamanth").unwrap();
  let agent = |name: &str| Caller::Agent(IdentityName::parse(name).unwrap());
  let devbin = RepoName::parse("devbin").unwrap();
  let token = BTreeSet::from([SecretName::parse("token").unwrap()]);
  let lanes = vec![
    LaneName::parse("bats").unwrap(),
    LaneName::parse("cargo").unwrap(),
  ];

  assert_eq!(
    policy.config(&agent("core"), &host).unwrap(),
    Config {
      host: host.clone(),
      identity: Some(IdentityName::parse("core").unwrap()),
      ceiling: Ceiling::Build,
      secrets: token.clone(),
      lanes: lanes.clone(),
      projects: BTreeMap::from([(devbin.clone(), devbin_config(Ceiling::Build))]),
    }
  );
  assert_eq!(
    policy.config(&Caller::Local, &host).unwrap(),
    Config {
      host: host.clone(),
      identity: None,
      ceiling: Ceiling::Change,
      secrets: token,
      lanes,
      projects: BTreeMap::from([(devbin.clone(), devbin_config(Ceiling::Change))]),
    }
  );
  let idle = policy.config(&agent("idle"), &host).unwrap();
  assert_eq!(idle.ceiling, Ceiling::Read);
  assert!(
    idle.projects.is_empty(),
    "a grant with no project shows none"
  );

  let reader = parse(&with(
    &["identities", "idle", "projects"],
    json!(["devbin"]),
  ))
  .unwrap();
  let shown = reader.policy.config(&agent("idle"), &host).unwrap();
  assert_eq!(shown.projects[&devbin], devbin_config(Ceiling::Read));
  assert!(
    shown.projects[&devbin].verbs.iter().all(|verb| verb.waits),
    "each verb above the ceiling of read waits"
  );

  let kind = |refused: Result<Config, Refusal>| refused.err().map(|refusal| refusal.kind());
  assert_eq!(
    kind(policy.config(&agent("stranger"), &host)),
    Some(ErrorKind::IdentityUnknown)
  );
  assert_eq!(
    kind(policy.config(&Caller::Approver(IdentityName::parse("hv").unwrap()), &host)),
    Some(ErrorKind::ApprovalsOnly)
  );
}

// AT-81f8306a.25: config holds names only: no variable of a secret, no
// digest of a manifest, and no path of the policy. Its seal_lens is true
// only for a project whose surface is devbin's when the policy accepts at
// least one manifest (C13).
#[test]
fn config_holds_names_only_and_says_when_the_seal_lens_can_apply() {
  let read = parse(&file().to_string()).unwrap();
  let host = HostName::parse("rhadamanth").unwrap();
  let devbin = RepoName::parse("devbin").unwrap();
  let core = Caller::Agent(IdentityName::parse("core").unwrap());
  for caller in [Caller::Local, core] {
    let config = read.policy.config(&caller, &host).unwrap();
    let text = serde_json::to_string(&config).unwrap();
    for hidden in [
      "REGISTRY_TOKEN",
      MANIFEST,
      "/var/cybri",
      "/opt/cybri",
      "/usr/bin",
      DEVBIN_SURFACE,
    ] {
      assert!(!text.contains(hidden), "{hidden} is in {text}");
    }
  }

  let seal_lens = |text: String| {
    parse(&text)
      .unwrap()
      .policy
      .config(&Caller::Local, &host)
      .unwrap()
      .projects[&devbin]
      .seal_lens
  };
  assert!(seal_lens(file().to_string()));
  assert!(
    !seal_lens(with(&["devbin", "manifests"], json!([]))),
    "a policy that accepts no manifest"
  );
  assert!(
    !seal_lens(with(
      &["projects", "devbin", "surface", "path"],
      json!("bin/other")
    )),
    "a surface that is not devbin's"
  );
}

#[test]
fn an_agent_reaches_only_the_projects_of_its_grant_and_the_host_s_own_user_each_one() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let devbin = RepoName::parse("devbin").unwrap();
  let nothere = RepoName::parse("nothere").unwrap();
  let agent = |name: &str| Caller::Agent(IdentityName::parse(name).unwrap());
  let kind = |caller: &Caller, repo: &RepoName| {
    policy
      .reach(caller, repo)
      .err()
      .map(|refusal| refusal.kind())
  };

  assert_eq!(
    policy.reach(&agent("core"), &devbin).unwrap(),
    &policy.projects[&devbin]
  );
  assert_eq!(
    kind(&agent("idle"), &devbin),
    Some(ErrorKind::NotAllowed),
    "a project outside the grant"
  );
  assert_eq!(
    kind(&agent("core"), &nothere),
    Some(ErrorKind::NotAllowed),
    "an agent learns nothing of a project outside its grant"
  );
  assert_eq!(
    kind(&agent("stranger"), &devbin),
    Some(ErrorKind::IdentityUnknown)
  );
  assert_eq!(
    policy.reach(&Caller::Local, &devbin).unwrap(),
    &policy.projects[&devbin]
  );
  assert_eq!(kind(&Caller::Local, &nothere), Some(ErrorKind::RepoUnknown));
  assert_eq!(
    policy
      .place(&agent("idle"), &work("devbin", &["test"], None))
      .err()
      .map(|refusal| refusal.kind()),
    Some(ErrorKind::NotAllowed),
    "a submit outside the grant"
  );
}

#[test]
fn the_lane_of_a_work_is_the_one_that_it_names_or_its_project_s() {
  let read = parse(&file().to_string()).unwrap();
  let policy = &read.policy;
  let bats = LaneName::parse("bats").unwrap();
  let cargo = LaneName::parse("cargo").unwrap();
  assert_eq!(policy.lane_of(&work("devbin", &["test"], None)), Some(bats));
  assert_eq!(
    policy.lane_of(&work("devbin", &["test"], Some("cargo"))),
    Some(cargo.clone())
  );
  assert_eq!(
    policy.lane_of(&work("nothere", &["test"], Some("cargo"))),
    Some(cargo)
  );
  assert_eq!(policy.lane_of(&work("nothere", &["test"], None)), None);
}

#[test]
fn each_job_runs_in_a_session_of_its_own_when_jobs_run_in_is_not_there_or_is_session() {
  assert_eq!(
    parse(&file().to_string()).unwrap().jobs_run_in,
    JobsRunIn::Session
  );
  assert_eq!(
    parse(&with(&["jobs_run_in"], json!("session")))
      .unwrap()
      .jobs_run_in,
    JobsRunIn::Session
  );
}

#[test]
fn jobs_run_in_takes_systemd_user_on_linux_alone_and_refuses_each_other_value_by_its_name() {
  assert_eq!(
    jobs_run_in(Some("systemd_user"), true).unwrap(),
    JobsRunIn::SystemdUser
  );
  let off_linux = jobs_run_in(Some("systemd_user"), false).unwrap_err();
  assert!(matches!(off_linux, FileError::NotLinux), "{off_linux}");
  assert!(off_linux.to_string().contains("jobs_run_in"), "{off_linux}");
  let other = jobs_run_in(Some("launchd"), true).unwrap_err();
  assert!(matches!(other, FileError::JobsRunIn { .. }), "{other}");
  assert!(other.to_string().contains("jobs_run_in"), "{other}");
}

#[cfg(not(target_os = "linux"))]
#[test]
fn a_host_that_is_not_linux_refuses_a_file_that_names_systemd_user() {
  let read = parse(&with(&["jobs_run_in"], json!("systemd_user")));
  assert!(matches!(read, Err(FileError::NotLinux)));
}

#[cfg(target_os = "linux")]
#[test]
fn a_linux_host_takes_a_file_that_names_systemd_user() {
  let read = parse(&with(&["jobs_run_in"], json!("systemd_user"))).unwrap();
  assert_eq!(read.jobs_run_in, JobsRunIn::SystemdUser);
}

#[test]
fn a_file_that_sets_jobs_run_in_to_null_is_refused() {
  let read = parse(&with(&["jobs_run_in"], json!(null)));
  assert!(matches!(read, Err(FileError::Shape(_))), "{read:?}");
}

/// The rule of the host that the file breaks.
fn policy_error(text: &str) -> PolicyError {
  match parse(text) {
    Err(FileError::Policy(error)) => error,
    other => panic!("{other:?} for {text}"),
  }
}

// AT-81f8306a.6: the approver is null, or a name that is neither the host's
// own user nor a key of identities (C1).
#[test]
fn the_approver_is_null_or_a_name_that_is_not_local_and_not_an_identity() {
  let none = parse(&with(&["approver"], json!(null))).unwrap();
  assert_eq!(none.policy.approver, None);
  assert_eq!(
    policy_error(&with(&["approver", "identity"], json!(LOCAL))),
    PolicyError::LocalApprover
  );
  assert_eq!(
    policy_error(&with(&["approver", "identity"], json!("core"))),
    PolicyError::ApproverIsIdentity {
      identity: IdentityName::parse("core").unwrap(),
    }
  );
}

// AT-81f8306a.7: each secret that a grant or a verb names is a secret of the
// policy, and each secret's variable is a name that a shell can use, not
// TMPDIR, not another secret's, and not one that the verb's project sets
// (C1).
#[test]
fn each_secret_is_one_of_the_policy_and_has_a_variable_of_its_own() {
  let nothere = SecretName::parse("nothere").unwrap();
  assert_eq!(
    policy_error(&with(
      &["identities", "core", "secrets"],
      json!(["nothere"])
    )),
    PolicyError::GrantSecret {
      identity: Some(IdentityName::parse("core").unwrap()),
      secret: nothere.clone(),
    }
  );
  assert_eq!(
    policy_error(&with(&["local", "secrets"], json!(["nothere"]))),
    PolicyError::GrantSecret {
      identity: None,
      secret: nothere.clone(),
    }
  );
  assert_eq!(
    policy_error(&with(
      &["projects", "devbin", "verbs", "release", "secrets"],
      json!(["nothere"])
    )),
    PolicyError::VerbSecret {
      repo: RepoName::parse("devbin").unwrap(),
      verb: VerbName::parse("release").unwrap(),
      secret: nothere,
    }
  );
  for env in ["NOT-A-NAME", "1ST", "", TMPDIR] {
    let error = policy_error(&with(&["secrets", "token", "env"], json!(env)));
    assert!(matches!(error, PolicyError::SecretEnv { .. }), "{env:?}");
  }
  let mut twice = file();
  twice["secrets"]["other"] = json!({"env": "REGISTRY_TOKEN"});
  assert!(matches!(
    policy_error(&twice.to_string()),
    PolicyError::SecretEnvTwice { .. }
  ));
  let clash = with(&["projects", "devbin", "env", "REGISTRY_TOKEN"], json!("x"));
  assert_eq!(
    policy_error(&clash),
    PolicyError::VerbVars {
      repo: RepoName::parse("devbin").unwrap(),
      verb: VerbName::parse("release").unwrap(),
      source: VarError::SetByEnv {
        name: "REGISTRY_TOKEN".to_owned(),
        secret: SecretName::parse("token").unwrap(),
      },
    }
  );
}

// AT-81f8306a.167: a verb gets secrets only through a launcher that ends
// with cywkr, so that --secrets reaches cywkr as its first argument
// (I23ad93c). cywkr alone and a wrapper whose last argument is cywkr take
// them, and the policy refuses each other launcher.
#[test]
fn a_verb_s_secrets_need_a_launcher_that_ends_with_cywkr() {
  for (path, args) in [
    ("/opt/cybri/bin/cywkr", json!([])),
    ("/usr/bin/env", json!(["-i", "/opt/cybri/bin/cywkr"])),
  ] {
    let file = with(&["launcher"], json!({"path": path, "args": args}));
    assert!(parse(&file).is_ok(), "{path} {args}");
  }
  for (path, args) in [
    ("/usr/bin/env", json!(["-i"])),
    ("/opt/cybri/bin/cywkr", json!(["--verbose"])),
  ] {
    let file = with(&["launcher"], json!({"path": path, "args": args}));
    assert_eq!(
      policy_error(&file),
      PolicyError::SecretsLauncher {
        repo: RepoName::parse("devbin").unwrap(),
        verb: VerbName::parse("release").unwrap(),
      },
      "{path} {args}"
    );
  }
}

// AT-81f8306a.8: the policy gives a verb the lens tap or null, and refuses
// each other lens (C1).
#[test]
fn the_policy_gives_a_verb_the_lens_tap_or_null() {
  let lens = ["projects", "devbin", "verbs", "test", "lens"];
  let none = parse(&with(&lens, json!(null))).unwrap();
  let test = VerbName::parse("test").unwrap();
  let devbin = RepoName::parse("devbin").unwrap();
  assert_eq!(none.policy.projects[&devbin].verbs[&test].lens, None);
  let unknown = parse(&with(&lens, json!("cargo-test")));
  assert!(
    matches!(unknown, Err(FileError::Shape(_))),
    "a lens that is not in the list: {unknown:?}"
  );
}

// AT-81f8306a.9: a verb's arguments have a shape that an argument can fit,
// and a name of an option, a choice, a text, a count, or the values' counts
// that no argument could fit is refused (C1).
#[test]
fn a_shape_of_arguments_that_no_argument_could_fit_is_refused() {
  for name in ["--", "-", "jobs", "--jobs=4", "---jobs", "--j_b", "-\u{e4}"] {
    let mut bad = file();
    bad["projects"]["devbin"]["verbs"]["test"]["args"]["options"] =
      json!({ name: {"value": null} });
    assert!(
      matches!(parse(&bad.to_string()), Err(FileError::Shape(_))),
      "{name:?}"
    );
  }
  let jobs = [
    "projects", "devbin", "verbs", "test", "args", "options", "--jobs", "value",
  ];
  let values = ["projects", "devbin", "verbs", "test", "args", "values"];
  let shape_error = |text: String| match policy_error(&text) {
    PolicyError::VerbArgs { source, .. } => source,
    other => panic!("{other:?} for {text}"),
  };
  assert_eq!(
    shape_error(with(&jobs, json!({"choice": []}))),
    ShapeError::ChoiceEmpty
  );
  for value in ["-x", "", "a\u{200b}b", "tab\there"] {
    assert_eq!(
      shape_error(with(&jobs, json!({ "choice": [value] }))),
      ShapeError::ChoiceValue {
        value: value.to_owned(),
      },
      "{value:?}"
    );
  }
  assert_eq!(
    shape_error(with(&jobs, json!({"text": 0}))),
    ShapeError::TextZero
  );
  assert_eq!(
    shape_error(with(&jobs, json!({"count": [9, 1]}))),
    ShapeError::CountRange { lo: 9, hi: 1 }
  );
  for (min, max) in [(0, 0), (3, 2)] {
    let text = with(
      &values,
      json!({"type": {"file": null}, "min": min, "max": max}),
    );
    assert_eq!(shape_error(text), ShapeError::ValuesRange { min, max });
  }
  for fits in [
    json!({"choice": ["unit", "smoke"]}),
    json!({"text": 64}),
    json!({"count": [1, 1]}),
  ] {
    assert!(parse(&with(&jobs, fits.clone())).is_ok(), "{fits}");
  }
}

// AT-81f8306a.10: a lane's memory limit is null, or a count that only a host
// whose jobs run in systemd's user units takes (C1).
#[test]
fn a_lane_s_memory_limit_needs_jobs_that_run_in_systemd_s_user_units() {
  let limit = 1_u64 << 33;
  let bats = LaneName::parse("bats").unwrap();
  let shapes = || {
    BTreeMap::from([(
      bats.clone(),
      LaneShape {
        jobs_at_once: 1,
        memory_max_bytes: Some(limit),
      },
    )])
  };
  let units = lanes(shapes(), &JobsRunIn::SystemdUser).unwrap();
  assert_eq!(units[&bats].memory_max_bytes, Some(limit));
  let session = lanes(shapes(), &JobsRunIn::Session).unwrap_err();
  assert!(
    matches!(session, FileError::MemoryLimit { .. }),
    "{session}"
  );
  let read = parse(&with(&["lanes", "bats", "memory_max_bytes"], json!(limit)));
  assert!(
    matches!(read, Err(FileError::MemoryLimit { .. })),
    "a file whose jobs run in sessions refuses a limit: {read:?}"
  );
}

// AT-81f8306a.95: a run of a verb that names a secret that the caller's
// rights do not hold gets not_allowed with that secret's widening, before
// any run of it is placed. A caller whose rights hold it places the work
// (C22).
#[test]
fn a_run_whose_secret_the_caller_does_not_hold_is_not_allowed() {
  let read = parse(&with(&["identities", "core", "secrets"], json!([]))).unwrap();
  let core = Caller::Agent(IdentityName::parse("core").unwrap());
  let release = work("devbin", &["release"], None);

  let refused = read.policy.decide(&core, &release, false).unwrap_err();

  let token = SecretName::parse("token").unwrap();
  match refused {
    Refusal::NotAllowed { widenings } => {
      assert_eq!(widenings.0, [Widening::Secret(token)]);
    }
    other => panic!("the core's rights hold no token: {other:?}"),
  }
  assert!(read.policy.decide(&Caller::Local, &release, false).is_ok());
}

// AT-81f8306a.110: the approver is an identity and the line of its public key
// file, which the policy keeps without its comment. The old form, a name
// alone, an extra member, and a line that is not a key are refused (.31).
#[test]
fn the_approver_is_an_identity_and_its_public_key() {
  let line = key_line("ssh-ed25519", &[32]);
  let commented = json!({"identity": "hv", "key": format!("{line} a comment")});
  let read = parse(&with(&["approver"], commented)).unwrap();
  assert_eq!(
    read.policy.approver,
    Some(Approver {
      identity: IdentityName::parse("hv").unwrap(),
      key: ApproverKey::parse(&line).unwrap(),
    })
  );
  for shape in [
    json!("hv"),
    json!({"identity": "hv", "key": line, "note": "x"}),
  ] {
    assert!(
      matches!(
        parse(&with(&["approver"], shape.clone())),
        Err(FileError::Shape(_))
      ),
      "{shape}"
    );
  }
  let short = json!({"identity": "hv", "key": "ssh-ed25519"});
  assert!(matches!(
    parse(&with(&["approver"], short)),
    Err(FileError::ApproverKey(KeyError::Words))
  ));
}

// AT-081d276e.50: the policy's soe is the host's SOE version, a full git
// revision: SHA-1 or SHA-256 hex. A file that leaves it out declares none.
// A short id, a branch, or a null is a refusal, so the host never takes a
// version that can name another tree later (ST9bc6d82/081d).
#[test]
fn the_policy_s_soe_is_a_full_revision_or_none_and_never_a_short_id_or_a_null() {
  assert_eq!(parse(&file().to_string()).unwrap().policy.soe, None);
  for hex in [Rev::SHA1_HEX, Rev::SHA256_HEX] {
    let full = "a".repeat(hex);
    let read = parse(&with(&["soe"], json!(full))).unwrap();
    assert_eq!(read.policy.soe, Some(Rev::parse(&full).unwrap()));
  }
  let short = "a".repeat(Rev::SHA1_HEX / 5);
  for refused in [json!(short), json!("main"), json!(null)] {
    let read = parse(&with(&["soe"], refused.clone()));
    assert!(
      matches!(read, Err(FileError::Shape(_))),
      "{refused}: {read:?}"
    );
  }
}
