//! The SOE version in a job's record (ST9bc6d82/081d): the host records the
//! version that its policy declares in each job that it accepts. The
//! helpers that the host's tests share are in `support`.

use std::fs;
use std::slice;

use cybrisvcs::host::launch::Session;
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::job::files::JobSpec;
use cybrisvcs::model::ids::{JobId, Rev};
use testkit::dir::TestDir;

use crate::support::{CYBRID, Empty, Fallible, Job, ended, open_with, policy, submit};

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
