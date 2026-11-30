//! The acceptance tests AT-81f8306a.163 to .165: the two modes of cybrid
//! that print a list for the scripts that install, probe, and remove a host
//! (I204218a and I3a97144). cybrid running prints each job that a cymgr
//! runs now, by its lock, and cybrid places prints the places of an
//! install. Each exits with 0 and its lines, and with FAILED, no line, and
//! one line on stderr when it cannot give each line.

use std::fs::{self, File};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Instant;

use cybrid::FAILED;
use cybrisvcs::host::registry::StateDir;
use cybrisvcs::model::event::Timestamp;

use crate::support::{CYBRID, Fallible, Home, PATIENCE, POLL};

/// Runs `cybrid <mode>` on the home's policy file, with the home's
/// `XDG_STATE_HOME` and no other variable.
fn listed(home: &Home, mode: &str) -> Fallible<Output> {
  Ok(
    Command::new(CYBRID)
      .arg(mode)
      .arg(&home.policy)
      .env_clear()
      .env("XDG_STATE_HOME", &home.xdg)
      .stdin(Stdio::null())
      .output()?,
  )
}

/// What a mode wrote to its stdout.
fn stdout(output: &Output) -> Fallible<String> {
  Ok(String::from_utf8(output.stdout.clone())?)
}

// AT-81f8306a.163: cybrid running prints one line for each job of the
// state directory whose lock a cymgr holds, its id alone when the jobs run
// in sessions, and no line once the lock is free. It exits with 0 each time.
#[test]
fn cybrid_running_prints_each_job_whose_lock_a_cymgr_holds() -> Fallible<()> {
  let home = Home::new("cybrid-running")?;
  let state = StateDir::new(&home.state_dir);
  state.claim(Timestamp { unix_ms: 1 })?;
  let (held, held_dir) = state.claim(Timestamp { unix_ms: 2 })?;
  let lock = File::create(held_dir.lock())?;
  lock.lock()?;

  let running = listed(&home, "running")?;
  assert_eq!(running.status.code(), Some(0), "{running:?}");
  assert_eq!(stdout(&running)?, format!("{held}\n"));
  assert!(running.stderr.is_empty(), "{running:?}");

  drop(lock);
  // A child that another test of this binary forks holds a copy of the
  // lock until its exec (issue I7c8e874), so the look is made again until
  // PATIENCE ends.
  let deadline = Instant::now() + PATIENCE;
  let free = loop {
    let free = listed(&home, "running")?;
    if free.stdout.is_empty() || Instant::now() >= deadline {
      break free;
    }
    thread::sleep(POLL);
  };
  assert_eq!(free.status.code(), Some(0), "{free:?}");
  assert_eq!(stdout(&free)?, "");
  Ok(())
}

// AT-81f8306a.164: cybrid running that cannot read the jobs of the state
// directory prints no line, and exits with FAILED and one line on stderr,
// so that an empty list always means that no job runs.
#[test]
fn cybrid_running_that_cannot_read_the_jobs_prints_no_line_and_fails() -> Fallible<()> {
  let home = Home::new("cybrid-running-unread")?;
  fs::create_dir_all(StateDir::new(&home.state_dir).jobs().join("not a job"))?;

  let running = listed(&home, "running")?;

  assert_eq!(
    running.status.code(),
    Some(i32::from(FAILED)),
    "{running:?}"
  );
  assert!(running.stdout.is_empty(), "{running:?}");
  let stderr = String::from_utf8(running.stderr)?;
  assert!(stderr.starts_with("cybrid running: "), "{stderr}");
  assert_eq!(stderr.lines().count(), 1, "{stderr}");
  Ok(())
}

// AT-81f8306a.165: cybrid places prints the four places of an install, one
// line each, its name, a tab, and its path: the state directory, its jobs,
// its secrets, and the socket that serve listens on in this environment.
// It exits with 0.
#[test]
fn cybrid_places_prints_the_state_its_jobs_its_secrets_and_the_socket() -> Fallible<()> {
  let home = Home::new("cybrid-places")?;
  let state = StateDir::new(&home.state_dir);

  let places = listed(&home, "places")?;

  assert_eq!(places.status.code(), Some(0), "{places:?}");
  let want = [
    ("state", home.state_dir.clone()),
    ("jobs", state.jobs()),
    ("secrets", state.secrets()),
    ("socket", home.socket.clone()),
  ]
  .map(|(name, path)| format!("{name}\t{}\n", path.display()))
  .concat();
  assert_eq!(stdout(&places)?, want);
  assert!(places.stderr.is_empty(), "{places:?}");
  Ok(())
}
