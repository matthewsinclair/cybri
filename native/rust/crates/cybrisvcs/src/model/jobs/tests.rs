//! Tests of the shape of `jobs` on the wire, for the Swarm view, STaeb93a7.
//! The tests here are its acceptance tests AT-0.1 to AT-0.3, of ic's range.

use serde_json::json;

use super::*;

/// A job's use with each value, as a host of a job with a cgroup gives it.
fn whole_use() -> JobUse {
  JobUse {
    at_ns: 1,
    cpu_ns: Some(2),
    memory_bytes: Some(3),
    charged_bytes: Some(4),
    limit_bytes: Some(5),
    groups_only: false,
    unread: None,
  }
}

/// The acceptance test AT-0.1 of STaeb93a7, for AC-0.6: each value of the
/// answer carries its unit in its name, a value that the host did not read
/// is absent from the wire and never 0, and the shape refuses a field that
/// it does not know.
#[test]
fn a_value_carries_its_unit_and_an_unread_value_is_absent_never_zero() {
  let wire = serde_json::to_value(whole_use()).unwrap();
  let names: Vec<&String> = wire.as_object().unwrap().keys().collect();
  for name in &names {
    let unit = ["_ns", "_bytes"].iter().any(|unit| name.ends_with(unit));
    assert!(unit || *name == "groups_only", "{name} has no unit");
  }
  let none = JobUse {
    cpu_ns: None,
    charged_bytes: None,
    limit_bytes: None,
    groups_only: true,
    unread: Some(Unread::NotServed),
    ..whole_use()
  };
  let wire = serde_json::to_value(&none).unwrap();
  for absent in ["cpu_ns", "charged_bytes", "limit_bytes"] {
    assert!(
      wire.get(absent).is_none(),
      "{absent} is on the wire: {wire}"
    );
  }
  assert_eq!(wire["unread"], json!("not_served"));
  let read: JobUse = serde_json::from_value(wire.clone()).unwrap();
  assert_eq!(read, none);
  let mut more = wire;
  more["cache_bytes"] = json!(0);
  assert!(serde_json::from_value::<JobUse>(more).is_err());
}

/// The acceptance test AT-0.2 of STaeb93a7, for AC-0.10: the params of
/// `jobs` with none given ask for no ended job and no CPU value, at the
/// default budget, and a host's fault on a value is its own words.
#[test]
fn jobs_with_no_params_asks_for_no_ended_job_and_no_cpu() {
  let asked: JobsOf = serde_json::from_value(json!({})).unwrap();
  assert_eq!(asked, JobsOf::default());
  assert!(!asked.cpu);
  assert_eq!(asked.ended, 0);
  let fault = Unread::Fault {
    detail: "hw.tbfrequency is 0".to_owned(),
  };
  let wire = serde_json::to_value(&fault).unwrap();
  assert_eq!(
    wire,
    json!({ "fault": { "detail": "hw.tbfrequency is 0" } })
  );
}

/// The acceptance test AT-0.3 of STaeb93a7, for AC-0.1: a job is live in
/// each state but ended, by `JobState::is_live`, the one home of the rule.
#[test]
fn a_job_is_live_in_each_state_but_ended() {
  let states = [
    JobState::Parked,
    JobState::Queued,
    JobState::Preparing,
    JobState::Running,
    JobState::Ended,
  ];
  let ended: Vec<JobState> = states
    .into_iter()
    .filter(|state| !state.is_live())
    .collect();
  assert_eq!(ended, [JobState::Ended]);
}
