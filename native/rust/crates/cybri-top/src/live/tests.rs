//! The tests of `cybri-top --live`, for the view of the swarm, STaeb93a7.
//! They are its acceptance tests AT-0.14 to AT-0.16 and AT-0.18, of ic's
//! range.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::PathBuf;

use cybrisvcs::fatline::swarm::SCHEMA;
use cybrisvcs::fatline::testing::{Fake, serving};
use serde_json::Value;

use super::*;
use crate::{JSON, LIVE, LOCAL, UsageError, live_check, parse, peer};

/// The options of the arguments.
fn options(words: &[&str]) -> Options {
  let args: Vec<OsString> = words.iter().map(OsString::from).collect();
  parse(&args).unwrap()
}

/// The local cybrid, whose endpoint no test connects to.
fn local() -> Vec<(String, Endpoint)> {
  let socket = Endpoint::Socket(PathBuf::from("/nowhere/local.sock"));
  vec![(LOCAL.to_owned(), socket)]
}

/// A writer that takes `lines` whole lines, and then gives a closed pipe.
struct Closes {
  lines: usize,
  taken: Vec<u8>,
}

impl Write for Closes {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    let ends = self.taken.iter().filter(|byte| **byte == b'\n').count();
    if ends >= self.lines {
      return Err(io::Error::from(ErrorKind::BrokenPipe));
    }
    self.taken.extend_from_slice(bytes);
    Ok(bytes.len())
  }

  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// The acceptance test AT-0.14 of STaeb93a7, for AC-0.12: `--live --json`
/// prints one whole JSON document on each line, with the schema's name,
/// waits the interval between two, and ends with no error at a signal or
/// when its reader closes the pipe, with no part line.
#[test]
fn live_json_prints_whole_documents_and_ends_at_a_signal_or_a_closed_pipe() {
  let asked = options(&[LIVE, JSON]);
  let samples = 2;
  for closes in [false, true] {
    let fake = Fake::default();
    let waits = Cell::new(0);
    let mut out = Closes {
      lines: if closes { 1 } else { samples },
      taken: Vec::new(),
    };
    let mut ended = None;
    serving(&fake, samples, |connector| {
      let connect = |_: &Endpoint| Client::over(connector.stream(), &peer());
      let wait = |interval: Duration| {
        assert_eq!(interval, Duration::from_secs(asked.interval_s));
        waits.set(waits.get() + 1);
        waits.get() >= samples
      };
      ended = Some(stream(&asked, &local(), &connect, &mut out, &wait));
    });
    assert!(ended.unwrap().is_ok(), "closes {closes}");
    let text = String::from_utf8(out.taken).unwrap();
    assert!(text.ends_with('\n'), "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), if closes { 1 } else { samples }, "{text}");
    for line in lines {
      let document: Value = serde_json::from_str(line).unwrap();
      assert_eq!(document["schema"], SCHEMA);
      assert_eq!(document["interval_s"], asked.interval_s);
    }
  }
}

/// The acceptance test AT-0.15 of STaeb93a7, for AC-0.13: the live screen
/// ends at `q` and at Ctrl-C, a frame that cannot hold each row says how
/// many it shows, and `--live` with no `--json` and no terminal is refused
/// with its next step.
#[test]
fn the_live_screen_ends_at_q_or_ctrl_c_and_says_what_a_frame_left_out() {
  let ends = [
    KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
    KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
  ];
  assert!(ends.iter().all(quits));
  let others = [
    KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
    KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE),
  ];
  assert!(!others.iter().any(quits));
  let header = vec!["SWARM".to_owned()];
  let rows: Vec<Vec<String>> = (0..10).map(|row| vec![row.to_string()]).collect();
  // A note under a row is a row of the frame too (Ie2e0e7c).
  let notes = BTreeMap::from([(0, "unreachable: no socket".to_owned())]);
  let table = Table {
    header: header.clone(),
    columns: vec!["HOST"],
    rows: rows.clone(),
    notes: notes.clone(),
  };
  let room = 3;
  let height = header.len() + 1 + room + 1;
  let lines = fitted(&table, height);
  assert_eq!(lines.len(), height, "{lines:?}");
  let framed = rows.len() + notes.len();
  let last = format!("shown {room} of {framed} rows");
  assert_eq!(lines.last(), Some(&last), "{lines:?}");
  let all = fitted(&table, usize::MAX);
  assert_eq!(all.len(), header.len() + 1 + framed);
  let refused = live_check(&options(&[LIVE]), false);
  assert_eq!(refused, Err(UsageError::NoTerminal));
  assert!(refused.unwrap_err().to_string().contains(JSON));
  assert_eq!(live_check(&options(&[LIVE, JSON]), false), Ok(()));
  assert_eq!(live_check(&options(&[LIVE]), true), Ok(()));
}

/// The acceptance test AT-0.18 of STaeb93a7, for AC-0.13: a start of the
/// live screen that fails part way restores the terminal before it gives
/// back its error, and a start that succeeds restores nothing. An error of
/// the restore is named in the start's error, and at the end it is given
/// back, so no error of the terminal is lost.
#[test]
fn a_failed_start_restores_the_terminal_and_no_error_of_a_restore_is_lost() {
  let start = "no alternate screen";
  let stuck = "raw mode stays on";
  let restored = Cell::new(false);
  let restore = || {
    restored.set(true);
    Ok(())
  };
  assert!(started(Ok(()), restore).is_ok());
  assert!(!restored.get());
  let failed = started::<()>(Err(io::Error::other(start)), restore);
  let error = failed.unwrap_err();
  assert!(restored.get());
  assert_eq!(error.to_string(), start);
  let fails = || Err(io::Error::other(stuck));
  let both = started::<()>(Err(io::Error::other(start)), fails);
  let text = both.unwrap_err().to_string();
  assert!(text.contains(start) && text.contains(stuck), "{text}");
  let ended = after_restore(Ok(()), fails()).unwrap_err();
  assert_eq!(ended.to_string(), stuck);
}

/// The packages of the workspace's lock, each with the names of its
/// dependencies.
fn locked() -> BTreeMap<String, Vec<String>> {
  let lock = include_str!("../../../../Cargo.lock");
  let mut packages = BTreeMap::new();
  for block in lock.split("[[package]]").skip(1) {
    let name = block
      .lines()
      .find_map(|line| line.strip_prefix("name = \""))
      .map(|rest| rest.trim_end_matches('"').to_owned())
      .unwrap();
    let depends = block
      .lines()
      .skip_while(|line| !line.starts_with("dependencies = ["))
      .skip(1)
      .take_while(|line| !line.starts_with(']'))
      .map(|line| line.trim().trim_matches(['"', ',']))
      .map(|line| line.split(' ').next().unwrap_or_default().to_owned())
      .collect();
    packages.insert(name, depends);
  }
  packages
}

/// Each package that `root` needs, at any depth, by the lock.
fn closure(packages: &BTreeMap<String, Vec<String>>, root: &str) -> BTreeSet<String> {
  let mut seen = BTreeSet::new();
  let mut left = vec![root.to_owned()];
  while let Some(name) = left.pop() {
    if seen.insert(name.clone()) {
      left.extend(packages.get(&name).into_iter().flatten().cloned());
    }
  }
  seen
}

/// The acceptance test AT-0.16 of STaeb93a7, for AC-0.7: cybri's tree of
/// dependencies has neither ratatui nor crossterm, which serve only the
/// view, and cybri-top's has both (hv's decision 117).
#[test]
fn cybri_needs_no_crate_of_the_view_and_cybri_top_does() {
  let packages = locked();
  let view = ["ratatui", "crossterm"];
  let cybri = closure(&packages, "cybri");
  assert!(cybri.len() > 1, "{cybri:?}");
  assert!(view.iter().all(|name| !cybri.contains(*name)), "{cybri:?}");
  let top = closure(&packages, crate::NAME);
  assert!(view.iter().all(|name| top.contains(*name)), "{top:?}");
}
