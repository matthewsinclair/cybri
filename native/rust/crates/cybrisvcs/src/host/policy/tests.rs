use serde_json::{Value, json};

use super::*;
use crate::host::{TOOL_TEXT_MAX, TOOLS_MAX, VERSION};
use crate::model::ids::Rev;
use crate::model::work::{Does, OnFail, Run, Step, Workspace};
use crate::wire::ErrorKind;

/// The floor of free space in the test's file.
const FLOOR: u64 = 1 << 30;

/// A whole policy file, with each field. The identity `core` can use the
/// project `devbin`, and the identity `idle` can use no project.
fn file() -> Value {
  json!({
    "host": "rhadamanth",
    "state_dir": "/var/cybri/state",
    "max_connections": 16,
    "identities": {"core": {"projects": ["devbin"]}, "idle": {"projects": []}},
    "min_free_bytes": FLOOR,
    "lanes": {"bats": {"jobs_at_once": 1}, "cargo": {"jobs_at_once": 2}},
    "launcher": {"path": "/opt/cybri/bin/cywkr", "args": []},
    "rules": {"job_bound_s": 3600, "tasks_at_once": 4, "grace_ms": 10000},
    "tools": {"bats": "1.13.0"},
    "projects": {
      "devbin": {
        "repository": "/var/cybri/repos/devbin.git",
        "surface": {"path": "bin/devbin", "args": []},
        "verbs": ["test"],
        "lane": "bats",
        "env": {"PATH": "/usr/bin:/bin"}
      }
    }
  })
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

#[test]
fn a_whole_file_gives_the_host_its_policy_its_repositories_and_what_it_says_of_itself() {
  let read = parse(&file().to_string()).unwrap();
  assert_eq!(read.state_dir, PathBuf::from("/var/cybri/state"));
  assert_eq!(read.max_connections, 16);

  let policy = &read.policy;
  let devbin = RepoName::parse("devbin").unwrap();
  assert_eq!(
    policy.identities,
    BTreeMap::from([
      (
        IdentityName::parse("core").unwrap(),
        Grant {
          projects: BTreeSet::from([devbin.clone()]),
        },
      ),
      (IdentityName::parse("idle").unwrap(), Grant::default()),
    ])
  );
  assert_eq!(policy.min_free_bytes, FLOOR);
  assert_eq!(
    policy.lanes,
    BTreeMap::from([
      (LaneName::parse("bats").unwrap(), 1),
      (LaneName::parse("cargo").unwrap(), 2),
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
    BTreeSet::from([VerbName::parse("test").unwrap()])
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

#[test]
fn a_key_that_comes_twice_in_a_map_is_refused() {
  let text = file().to_string();
  for (once, twice) in [
    (
      r#""bats":{"jobs_at_once":1}"#,
      r#""bats":{"jobs_at_once":1},"bats":{"jobs_at_once":2}"#,
    ),
    (r#""bats":"1.13.0""#, r#""bats":"1.13.0","bats":"1.14.0""#),
    (
      r#""PATH":"/usr/bin:/bin""#,
      r#""PATH":"/usr/bin:/bin","PATH":"/bin""#,
    ),
    (
      r#""core":{"projects":["devbin"]}"#,
      r#""core":{"projects":["devbin"]},"core":{"projects":[]}"#,
    ),
  ] {
    assert!(text.contains(once), "{once} is not in {text}");
    let repeated = text.replacen(once, twice, 1);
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
    error.to_string().contains("the key devbin comes twice"),
    "{error}"
  );
}

#[test]
fn an_item_that_comes_twice_in_a_list_is_refused() {
  for path in [
    &["identities", "core", "projects"][..],
    &["projects", "devbin", "verbs"],
  ] {
    let text = with(path, json!(["devbin", "devbin"]));
    assert!(matches!(parse(&text), Err(FileError::Shape(_))), "{text}");
  }
}

#[test]
fn a_field_that_the_file_does_not_know_or_does_not_have_is_refused() {
  for path in [
    &["extra"][..],
    &["rules", "job_bound_ms"],
    &["lanes", "bats", "capacity"],
    &["projects", "devbin", "command"],
    &["identities", "core", "lanes"],
  ] {
    let text = with(path, json!(1));
    assert!(matches!(parse(&text), Err(FileError::Shape(_))), "{text}");
  }
  for path in [
    &["host"][..],
    &["state_dir"],
    &["min_free_bytes"],
    &["rules", "grace_ms"],
    &["projects", "devbin", "verbs"],
    &["identities", "core", "projects"],
  ] {
    let text = without(path);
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

#[test]
fn a_surface_that_is_not_a_path_in_the_workspace_is_refused() {
  for surface in [
    "/usr/bin/env",
    "",
    ".",
    "./.",
    "../bin/devbin",
    "bin/../../devbin",
  ] {
    let text = with(&["projects", "devbin", "surface", "path"], json!(surface));
    assert!(
      matches!(parse(&text), Err(FileError::Surface { .. })),
      "{surface:?}"
    );
  }
  let here = with(
    &["projects", "devbin", "surface", "path"],
    json!("./bin/devbin"),
  );
  assert!(parse(&here).is_ok());
}

#[test]
fn a_count_of_0_is_refused() {
  for path in [
    &["max_connections"][..],
    &["rules", "tasks_at_once"],
    &["rules", "job_bound_s"],
    &["lanes", "bats", "jobs_at_once"],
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
  let local = with(&["identities"], json!({ LOCAL: {"projects": []} }));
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
