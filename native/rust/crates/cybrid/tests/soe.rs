//! The SOE version in a job's record (ST9bc6d82/081d): the host records the
//! version that its policy declares in each job that it accepts. The
//! helpers that the host's tests share are in `support`.

use std::fs;
use std::slice;

use cybrisvcs::fatline::serve::Answer;
use cybrisvcs::host::launch::Session;
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::job::files::JobSpec;
use cybrisvcs::model::calls::{Caller, JobView};
use cybrisvcs::model::ids::{JobId, Rev};
use cybrisvcs::wire::Budget;
use testkit::dir::TestDir;

use crate::support::{CYBRID, Empty, Fallible, Job, ended, facade_with, open_with, policy, submit};

/// The spec that the host wrote for the job, as cymgr reads it from the
/// job's directory, and its text.
fn spec_of(state: &StateDir, job: &JobId) -> Fallible<(JobSpec, String)> {
  let text = fs::read_to_string(state.job(job).spec())?;
  Ok((serde_json::from_str(&text)?, text))
}

// AT-081d276e.51: a job that the host accepts records the SOE version that
// the host's policy declares, in the spec in its directory. A host that
// declares none records none, and its spec has no soe field, so it is the
// spec that a host built before the field wrote (ST9bc6d82/081d).
#[test]
fn a_job_records_the_soe_version_that_its_host_declares_and_none_when_it_declares_none() {
  let declared = Rev::parse(&"b".repeat(Rev::SHA1_HEX)).unwrap();
  let plain = Job::plain().unwrap();
  for soe in [Some(declared), None] {
    let dir = TestDir::new("soe-record");
    let state = StateDir::new(dir.path().join("state"));
    let mut with_soe = policy().unwrap();
    with_soe.soe = soe.clone();
    let host = open_with(with_soe, &state, Empty, Session::new(CYBRID)).unwrap();
    let id = submit(&host, "r1", &plain).unwrap();
    ended(&host, slice::from_ref(&id)).unwrap();

    let (spec, text) = spec_of(&state, &id).unwrap();
    assert_eq!(spec.soe, soe, "{text}");
    assert_eq!(text.contains("\"soe\""), soe.is_some(), "{text}");
  }
}

// AT-081d276e.3: facts give the SOE version that the host's policy declares
// now, and null when it declares none, and a job's result gives the version
// that its host declared at the accept, from the job's record, even after
// the host opens again on the same state with no version. A host that opens
// once more with the version gives it in facts (ST9bc6d82/081d).
#[test]
fn facts_give_the_soe_version_now_and_a_result_the_one_recorded_at_the_accept() {
  let first = Rev::parse(&"c".repeat(Rev::SHA1_HEX)).unwrap();
  let plain = Job::plain().unwrap();
  let dir = TestDir::new("soe-wire");
  let state = StateDir::new(dir.path().join("state"));
  let mut declared = policy().unwrap();
  declared.soe = Some(first.clone());
  let id = {
    let host = open_with(declared, &state, Empty, Session::new(CYBRID)).unwrap();
    let id = submit(&host, "r1", &plain).unwrap();
    ended(&host, slice::from_ref(&id)).unwrap();
    id
  };
  let mut none = policy().unwrap();
  none.soe = None;
  let facade = facade_with(none, &state, Empty, Session::new(CYBRID)).unwrap();
  assert_eq!(facade.facts(&Caller::Local).unwrap().soe, None);
  let view = JobView {
    job: id,
    budget: Budget::DEFAULT,
  };
  let result = facade.result(&Caller::Local, view).unwrap();
  assert_eq!(result.inputs.soe, Some(first.clone()));
  drop(facade);
  let mut again = policy().unwrap();
  again.soe = Some(first.clone());
  let facade = facade_with(again, &state, Empty, Session::new(CYBRID)).unwrap();
  assert_eq!(facade.facts(&Caller::Local).unwrap().soe, Some(first));
}
