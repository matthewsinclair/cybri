//! Runs the cybrid binary, as cybrid starts each job: by its own path, with
//! `argv[0]` `cymgr`.

use std::env;
use std::os::unix::process::CommandExt;
use std::process::{self, Command};

use cybrisvcs::host::launch::{CYMGR, JOB_MODE};
use cybrisvcs::job::files::JobDir;

const CYBRID: &str = env!("CARGO_BIN_EXE_cybrid");

#[test]
fn cybrid_with_no_mode_says_how_it_is_used() {
  let out = Command::new(CYBRID).output().unwrap();

  assert_eq!(out.status.code(), Some(i32::from(cybrid::USAGE_CODE)));
  let stderr = String::from_utf8(out.stderr).unwrap();
  assert!(stderr.contains(&cybrid::usage()), "{stderr}");
}

#[test]
fn the_job_mode_reads_the_spec_in_the_job_s_directory_and_says_why_it_cannot() {
  let dir = env::temp_dir().join(format!("cybrid-no-such-job-{}", process::id()));
  assert!(!dir.exists(), "{} is there already", dir.display());
  let spec = JobDir::new(&dir).spec();

  let out = Command::new(CYBRID)
    .arg0(CYMGR)
    .arg(JOB_MODE)
    .arg(&dir)
    .output()
    .unwrap();

  assert_eq!(out.status.code(), Some(i32::from(cybrid::FAILED)));
  let stderr = String::from_utf8(out.stderr).unwrap();
  assert!(stderr.starts_with("cymgr: "), "{stderr}");
  assert!(stderr.contains(&spec.display().to_string()), "{stderr}");
}
