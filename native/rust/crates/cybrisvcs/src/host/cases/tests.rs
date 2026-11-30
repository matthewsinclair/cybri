use serde_json::{Value, json};

use super::*;
use crate::fatline::testing;
use crate::host::policy::parse_for;
use crate::host::policy::tests::file;
use crate::model::ids::{RepoName, Rev, VerbName};
use crate::model::work::{Does, OnFail, Run, Step, Workspace};

/// The system of the host that the tests read the policy for, which each
/// summary names.
const OS: HostOs = HostOs::Linux;

/// A work of the project devbin as a client sends it ([`testing::sent`]),
/// with one run of each verb, each with the lens that it names, and the
/// lane that it names.
fn sent(runs: &[(&str, Option<&str>)], lane: Option<&str>) -> Value {
  let steps = runs
    .iter()
    .map(|(verb, lens)| Step {
      does: Does::Run(Run {
        verb: VerbName::parse(verb).unwrap(),
        args: Vec::new(),
        bound: None,
        lens: lens.map(|lens| LensName::parse(lens).unwrap()),
      }),
      on_fail: OnFail::default(),
    })
    .collect();
  testing::sent(&Work {
    workspace: Workspace {
      repo: RepoName::parse("devbin").unwrap(),
      rev: Rev::parse(&"a".repeat(40)).unwrap(),
    },
    lane: lane.map(|lane| LaneName::parse(lane).unwrap()),
    bound: None,
    steps,
  })
}

/// A case, as a file of cases holds it, from the caller of `identity`.
fn case(name: &str, identity: Option<&str>, work: Value, expect: Value) -> Value {
  json!({"name": name, "identity": identity, "work": work, "expect": expect})
}

/// The text of a file of cases.
fn text(cases: &[Value]) -> String {
  json!({ "cases": cases }).to_string()
}

/// The policy of the policy's own test file, read for [`OS`].
fn policy() -> Policy {
  parse_for(&file().to_string(), OS).unwrap().policy
}

/// The lines that cybrid cases prints for `cases` on `policy` ([`report`]),
/// read for the system [`OS`], the last one the summary.
fn lines(cases: &Cases, policy: &Policy) -> Vec<String> {
  report(&cases.check(policy), OS).unwrap()
}

// AT-81f8306a.18: each case gets the policy's decision before any revision
// is read, as a submit gets it: placed with its lane and the lens of each
// step, or refused by the kind of the refusal. The host's own user and an
// identity each send as themselves. A case that holds prints ok, a case
// that misses prints the decision that it wants and the one that it got,
// and the last line counts the cases that hold (C27).
#[test]
fn each_case_gets_the_policy_s_decision_and_a_line_that_says_if_it_holds() {
  let cases = Cases::parse(&text(&[
    case(
      "core runs test",
      Some("core"),
      sent(&[("test", None)], None),
      json!({"placed": {"lane": "bats", "lenses": ["tap"], "waits": false}}),
    ),
    case(
      "local runs release in cargo",
      None,
      sent(&[("release", None)], Some("cargo")),
      json!({"placed": {"lane": "cargo", "lenses": [null], "waits": true}}),
    ),
    case(
      "idle may not use devbin",
      Some("idle"),
      sent(&[("test", None)], None),
      json!({"refused": "not_allowed"}),
    ),
    case(
      "release names tap",
      None,
      sent(&[("release", Some("tap"))], None),
      json!({"refused": "lens_mismatch"}),
    ),
    case(
      "a lane that the policy has not",
      None,
      sent(&[("test", None)], Some("heavy")),
      json!({"placed": {"lane": "heavy", "lenses": ["tap"], "waits": false}}),
    ),
  ]))
  .unwrap();
  assert_eq!(
    cases.cases()[0].caller,
    Caller::Agent(IdentityName::parse("core").unwrap())
  );
  assert_eq!(cases.cases()[1].caller, Caller::Local);
  let mut want: Vec<String> = [
    "ok: core runs test",
    "ok: local runs release in cargo",
    "ok: idle may not use devbin",
    "ok: release names tap",
    concat!(
      "miss: a lane that the policy has not: ",
      r#"want {"placed":{"lane":"heavy","lenses":["tap"],"waits":false}}, "#,
      r#"got {"refused":"not_allowed"}"#
    ),
  ]
  .map(str::to_owned)
  .to_vec();
  let held = want.iter().filter(|line| line.starts_with("ok: ")).count();
  want.push(format!(
    "{held} of {} cases hold, read for {}",
    cases.cases().len(),
    OS.as_str()
  ));
  assert_eq!(lines(&cases, &policy()), want);
}

// AT-81f8306a.18
#[test]
fn a_decision_is_the_one_that_a_submit_takes_from_the_policy() {
  let policy = policy();
  let cases = Cases::parse(&text(&[case(
    "two steps",
    None,
    sent(&[("test", None), ("release", None)], None),
    json!({"refused": "internal"}),
  )]))
  .unwrap();
  let work = &cases.cases()[0].work;
  let placed = policy.decide(&Caller::Local, work, false).unwrap();
  assert_eq!(
    decision(&policy, &Caller::Local, work),
    Decision::Placed(Placed {
      lane: placed.lane,
      lenses: placed.lenses,
      waits: placed.waits,
    })
  );
  let stranger = Caller::Agent(IdentityName::parse("stranger").unwrap());
  assert_eq!(
    decision(&policy, &stranger, work),
    Decision::Refused(policy.decide(&stranger, work, false).unwrap_err().kind())
  );
}

// AT-81f8306a.19: the read of a file of cases refuses a key that it does
// not know at each level, a name that two cases have, a name that is not
// one line of printable text of 1 to NAME_MAX bytes, a work that is not a
// work, an expect with two decisions, and a file with no case, so an empty
// file never passes (C27).
#[test]
fn a_file_of_cases_with_an_unknown_key_a_name_twice_or_no_case_is_refused() {
  let good = || {
    case(
      "core runs test",
      Some("core"),
      sent(&[("test", None)], None),
      json!({"placed": {"lane": "bats", "lenses": ["tap"], "waits": false}}),
    )
  };
  assert!(Cases::parse(&text(&[good()])).is_ok());

  let mut top = json!({ "cases": [good()] });
  top["more"] = json!(1);
  let mut in_case = good();
  in_case["note"] = json!("x");
  let mut in_placed = good();
  in_placed["expect"]["placed"]["parked"] = json!(false);
  let mut no_waits = good();
  no_waits["expect"]["placed"]
    .as_object_mut()
    .unwrap()
    .remove("waits");
  let mut two = good();
  two["expect"]["refused"] = json!("not_allowed");
  let mut no_identity = good();
  let identity = no_identity.as_object_mut().unwrap().remove("identity");
  let mut caller = no_identity.clone();
  caller["caller"] = identity.unwrap();
  for refused in [
    top.to_string(),
    text(&[in_case]),
    text(&[in_placed]),
    text(&[no_waits]),
    text(&[two]),
    text(&[no_identity]),
    text(&[caller]),
    text(&[case(
      "x",
      None,
      sent(&[("test", None)], None),
      json!({"refused": "no_such_kind"}),
    )]),
  ] {
    assert!(
      matches!(Cases::parse(&refused), Err(CasesError::Shape(_))),
      "{refused}"
    );
  }

  assert!(
    matches!(Cases::parse(&text(&[good(), good()])), Err(CasesError::NameTwice { name }) if name == "core runs test")
  );
  let long = "n".repeat(NAME_MAX + 1);
  for (n, name) in ["", "two\nlines", "a\ttab", "a\u{200b}space", long.as_str()]
    .into_iter()
    .enumerate()
  {
    let mut named = good();
    named["name"] = json!(name);
    let mut first = good();
    first["name"] = json!(format!("case {n}"));
    let both = [first, named];
    let last = both.len() - 1;
    assert!(
      matches!(Cases::parse(&text(&both)), Err(CasesError::Name { at }) if at == last),
      "{name:?}"
    );
  }
  let mut at_most = good();
  at_most["name"] = json!("n".repeat(NAME_MAX));
  assert!(Cases::parse(&text(&[at_most])).is_ok());

  let mut not_work = good();
  not_work["work"]["steps"] = json!("none");
  assert!(matches!(
    Cases::parse(&text(&[not_work])),
    Err(CasesError::Work { .. })
  ));
  assert!(matches!(Cases::parse(&text(&[])), Err(CasesError::NoCase)));
  assert!(matches!(Cases::parse("{}"), Err(CasesError::Shape(_))));
}
