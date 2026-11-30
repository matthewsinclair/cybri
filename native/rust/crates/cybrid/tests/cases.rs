//! The acceptance test AT-81f8306a.20, for AC-81f8306a.27: cybrid cases
//! answers a file of expected decisions of a policy file, with no serve.
//!
//! Each test runs this crate's binary as `cybrid cases`, on the policy file
//! of a test home ([`Home`]) and a cases file that the test writes beside
//! it, and reads the binary's exit code, its stdout, and its stderr. The
//! binary prints one line for each case and the count of the cases that
//! hold, and it exits with 0 when each case holds, with CASES_MISS on a
//! miss, and with CASES_UNREAD, and one line on stderr, when a file cannot
//! be read or the cases file has no case. The policy can come on a pipe
//! through /dev/stdin, as install.zsh gives it. `--os` names the system
//! that the read is for, and with no `--os` the read is for this host. The
//! tests of the file's rules are in cybrisvcs's host/cases/tests.rs.

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use cybrid::{CASES_MISS, CASES_UNREAD, OS_OPTION, USAGE_CODE};
use cybrisvcs::fatline::testing;
use cybrisvcs::host::policy::HostOs;
use cybrisvcs::model::ids::{RepoName, VerbName};
use cybrisvcs::model::work::{Does, OnFail, Run, Step, Work, Workspace};
use serde_json::{Value, json};

use crate::support::{CYBRID, Fallible, Home, LANE, REPO};

/// A case of the home's policy: the host's own user runs `verb` once, and
/// the case expects `expect`. Its work is as a client sends it
/// ([`testing::sent`]).
fn case(home: &Home, name: &str, verb: &str, expect: Value) -> Fallible<Value> {
  let work = Work {
    workspace: Workspace {
      repo: RepoName::parse(REPO)?,
      rev: home.rev.clone(),
    },
    lane: None,
    bound: None,
    steps: vec![Step {
      does: Does::Run(Run {
        verb: VerbName::parse(verb)?,
        args: Vec::new(),
        bound: None,
        lens: None,
      }),
      on_fail: OnFail::default(),
    }],
  };
  Ok(json!({
    "name": name,
    "identity": null,
    "work": testing::sent(&work),
    "expect": expect,
  }))
}

/// What cybrid cases prints for cases whose lines are `lines`, one line for
/// each case, with the policy read for `os`: each line, and then the count
/// of the cases that hold.
fn printed(lines: &[&str], os: HostOs) -> String {
  let held = lines.iter().filter(|line| line.starts_with("ok: ")).count();
  let mut out: String = lines.iter().map(|line| format!("{line}\n")).collect();
  out.push_str(&format!(
    "{held} of {} cases hold, read for {}\n",
    lines.len(),
    os.as_str()
  ));
  out
}

/// The decision that a run of the home's verb `pass` gets: its lane, the
/// TAP lens of its entry in the policy, and no wait, because it builds and
/// the host's own user has the ceiling change.
fn placed() -> Value {
  json!({"placed": {"lane": LANE, "lenses": ["tap"], "waits": false}})
}

/// Writes a cases file of `cases` in the home, and gives its path.
fn cases_file(home: &Home, cases: &[Value]) -> Fallible<PathBuf> {
  let path = home.dir.path().join("cases.json");
  fs::write(&path, json!({ "cases": cases }).to_string())?;
  Ok(path)
}

/// Runs `cybrid cases` with `args`, with nothing on its stdin.
fn cases(args: &[&OsStr]) -> Fallible<Output> {
  Ok(
    Command::new(CYBRID)
      .arg("cases")
      .args(args)
      .env_clear()
      .stdin(Stdio::null())
      .output()?,
  )
}

/// Runs `cybrid cases` with `args`, with `input` on a pipe as its stdin.
fn cases_on_a_pipe(args: &[&OsStr], input: &[u8]) -> Fallible<Output> {
  let mut child = Command::new(CYBRID)
    .arg("cases")
    .args(args)
    .env_clear()
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()?;
  let mut stdin = child.stdin.take().ok_or("cybrid cases has no stdin")?;
  stdin.write_all(input)?;
  drop(stdin);
  Ok(child.wait_with_output()?)
}

/// The exit code of a run.
fn code(output: &Output) -> Fallible<i32> {
  Ok(
    output
      .status
      .code()
      .ok_or("cybrid cases ended by a signal")?,
  )
}

/// A run's stdout and stderr, as text.
fn streams(output: &Output) -> Fallible<(String, String)> {
  Ok((
    String::from_utf8(output.stdout.clone())?,
    String::from_utf8(output.stderr.clone())?,
  ))
}

/// The one line of a run's stderr, which says why cybrid cases could not
/// read a file. The run printed nothing on stdout.
fn reason(output: &Output) -> Fallible<String> {
  let (out, err) = streams(output)?;
  assert_eq!(out, "", "{err}");
  let line = err.strip_suffix('\n').ok_or("stderr has no line")?;
  assert!(!line.contains('\n'), "{err:?} is not one line");
  assert!(line.starts_with("cybrid cases: "), "{line}");
  Ok(line.to_owned())
}

/// The home's policy file with `jobs_run_in` systemd_user and a memory
/// limit on its lane, as kovacs's policy has them.
fn linux_policy(home: &Home) -> Fallible<PathBuf> {
  let mut policy: Value = serde_json::from_str(&fs::read_to_string(&home.policy)?)?;
  policy["jobs_run_in"] = json!("systemd_user");
  policy["lanes"][LANE]["memory_max_bytes"] = json!(1_u64 << 30);
  let path = home.dir.path().join("linux-policy.json");
  fs::write(&path, policy.to_string())?;
  Ok(path)
}

fn os(path: &Path) -> &OsStr {
  path.as_os_str()
}

// AT-81f8306a.20
#[test]
fn a_file_whose_cases_hold_exits_0_and_a_miss_exits_with_cases_miss_and_its_line() -> Fallible<()> {
  let home = Home::new("cases-hold")?;
  let this = HostOs::this();
  let holds = cases_file(
    &home,
    &[
      case(&home, "local runs pass", "pass", placed())?,
      case(
        &home,
        "an unknown verb",
        "deploy",
        json!({"refused": "verb_unknown"}),
      )?,
    ],
  )?;
  let output = cases(&[os(&home.policy), os(&holds)])?;
  assert_eq!(code(&output)?, 0, "{output:?}");
  assert_eq!(
    streams(&output)?,
    (
      printed(&["ok: local runs pass", "ok: an unknown verb"], this),
      String::new()
    )
  );

  let misses = cases_file(
    &home,
    &[
      case(&home, "local runs pass", "pass", placed())?,
      case(
        &home,
        "pass in bats",
        "pass",
        json!({"placed": {"lane": "bats", "lenses": ["tap"], "waits": false}}),
      )?,
    ],
  )?;
  let output = cases(&[os(&home.policy), os(&misses)])?;
  assert_eq!(code(&output)?, i32::from(CASES_MISS), "{output:?}");
  let (out, err) = streams(&output)?;
  assert_eq!(err, "");
  let want = r#"{"placed":{"lane":"bats","lenses":["tap"],"waits":false}}"#;
  let got = format!(r#"{{"placed":{{"lane":"{LANE}","lenses":["tap"],"waits":false}}}}"#);
  let miss = format!("miss: pass in bats: want {want}, got {got}");
  assert_eq!(out, printed(&["ok: local runs pass", &miss], this));
  Ok(())
}

// AT-81f8306a.20
#[test]
fn a_file_that_cannot_be_read_or_has_no_case_exits_with_cases_unread_and_one_line() -> Fallible<()>
{
  let home = Home::new("cases-unread")?;
  let good = cases_file(&home, &[case(&home, "local runs pass", "pass", placed())?])?;
  let nothere = home.dir.path().join("nothere.json");
  let not_policy = home.dir.path().join("not-policy.json");
  fs::write(&not_policy, "{}")?;

  for (policy, cases_path, says) in [
    (&nothere, &good, "cannot read the policy file"),
    (&not_policy, &good, "the policy file is not a policy"),
    (&home.policy, &nothere, "cannot read the cases file"),
  ] {
    let output = cases(&[os(policy), os(cases_path)])?;
    assert_eq!(code(&output)?, i32::from(CASES_UNREAD), "{output:?}");
    let line = reason(&output)?;
    assert!(line.contains(says), "{line}");
  }

  let empty = cases_file(&home, &[])?;
  let output = cases(&[os(&home.policy), os(&empty)])?;
  assert_eq!(code(&output)?, i32::from(CASES_UNREAD), "{output:?}");
  assert!(reason(&output)?.ends_with("the file has no case"));
  Ok(())
}

// AT-81f8306a.20
#[test]
fn the_policy_can_come_on_a_pipe_through_dev_stdin() -> Fallible<()> {
  let home = Home::new("cases-pipe")?;
  let holds = cases_file(&home, &[case(&home, "local runs pass", "pass", placed())?])?;
  let policy = fs::read(&home.policy)?;
  let output = cases_on_a_pipe(&[OsStr::new("/dev/stdin"), os(&holds)], &policy)?;
  assert_eq!(code(&output)?, 0, "{output:?}");
  let (out, err) = streams(&output)?;
  assert_eq!(err, "");
  assert_eq!(out, printed(&["ok: local runs pass"], HostOs::this()));
  Ok(())
}

// AT-81f8306a.20
#[test]
fn os_names_the_system_that_the_read_is_for_and_no_os_reads_for_this_host() -> Fallible<()> {
  let home = Home::new("cases-os")?;
  let holds = cases_file(&home, &[case(&home, "local runs pass", "pass", placed())?])?;
  let linux = linux_policy(&home)?;
  assert_eq!(HostOs::this().as_str(), std::env::consts::OS);

  let output = cases(&[
    OsStr::new(OS_OPTION),
    OsStr::new(HostOs::Linux.as_str()),
    os(&linux),
    os(&holds),
  ])?;
  assert_eq!(code(&output)?, 0, "{output:?}");
  assert_eq!(
    streams(&output)?.0,
    printed(&["ok: local runs pass"], HostOs::Linux)
  );

  let output = cases(&[
    OsStr::new(OS_OPTION),
    OsStr::new(HostOs::Macos.as_str()),
    os(&linux),
    os(&holds),
  ])?;
  assert_eq!(code(&output)?, i32::from(CASES_UNREAD), "{output:?}");
  assert!(reason(&output)?.contains("systemd_user"));

  let named = cases(&[
    OsStr::new(OS_OPTION),
    OsStr::new(HostOs::this().as_str()),
    os(&linux),
    os(&holds),
  ])?;
  let bare = cases(&[os(&linux), os(&holds)])?;
  assert_eq!(
    (bare.status.code(), streams(&bare)?),
    (named.status.code(), streams(&named)?)
  );
  Ok(())
}

// AT-81f8306a.20
#[test]
fn an_os_that_is_not_known_or_comes_twice_or_a_wrong_count_of_files_is_a_usage_error()
-> Fallible<()> {
  let home = Home::new("cases-usage")?;
  let holds = cases_file(&home, &[case(&home, "local runs pass", "pass", placed())?])?;
  let (policy, file) = (os(&home.policy), os(&holds));
  let flag = OsStr::new(OS_OPTION);
  let linux = OsStr::new(HostOs::Linux.as_str());
  for args in [
    vec![flag],
    vec![flag, OsStr::new("windows"), policy, file],
    vec![flag, linux, flag, linux, policy, file],
    vec![policy],
    vec![policy, file, file],
    vec![policy, file, flag, linux],
  ] {
    let output = cases(&args)?;
    assert_eq!(code(&output)?, i32::from(USAGE_CODE), "{args:?}");
    let (out, err) = streams(&output)?;
    assert_eq!(out, "", "{args:?}");
    assert!(err.contains("usage: "), "{args:?}: {err}");
  }
  Ok(())
}
