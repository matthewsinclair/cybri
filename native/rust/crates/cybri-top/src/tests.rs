//! The tests of cybri-top, the view of the swarm, STaeb93a7. They are its
//! acceptance tests AT-0.6 to AT-0.9, of ic's range. Each runs against the
//! fake of the facade, served in process, as cybri's tests do.

use std::cell::Cell;
use std::path::PathBuf;

use cybrisvcs::fatline::swarm::{Reading, counts, quantity};
use cybrisvcs::fatline::testing::{Fake, job, serving};
use serde_json::Value;

use super::*;

/// The arguments as cybri-top takes them.
pub(crate) fn args(words: &[&str]) -> Vec<OsString> {
  words.iter().map(OsString::from).collect()
}

/// The hosts of a test, each at a socket that no test connects to: the
/// connector of the served fake stands in for each.
pub(crate) fn named(names: &[&str]) -> Vec<(String, Endpoint)> {
  let endpoint = |name: &str| Endpoint::Socket(PathBuf::from(format!("/nowhere/{name}.sock")));
  names
    .iter()
    .map(|name| ((*name).to_owned(), endpoint(name)))
    .collect()
}

/// The acceptance test AT-0.6 of STaeb93a7, for AC-0.7: the usage names
/// each flag from its one home, and cybri-top takes no flag that it does
/// not use: `--interval` without `--cpu` is refused, as are a flag twice, a
/// flag that is not one of its flags, and an interval out of its range.
#[test]
fn the_usage_names_each_flag_and_a_flag_that_is_not_used_is_refused() {
  let words = usage();
  for flag in VALUED.into_iter().chain(SWITCHES) {
    assert!(words.contains(&format!("[{flag}")), "{words} lacks {flag}");
  }
  let given = INTERVAL_DEFAULT_S.to_string();
  let refused = [
    vec![INTERVAL, given.as_str()],
    vec![CPU, CPU],
    vec!["--web"],
    vec![CPU, INTERVAL, "0"],
    vec![HOSTS],
  ];
  for words in refused {
    assert!(parse(&args(&words)).is_err(), "{words:?} was taken");
  }
  let taken = parse(&args(&[CPU, INTERVAL, given.as_str()])).unwrap();
  assert_eq!(taken.interval_s, INTERVAL_DEFAULT_S);
  assert!(taken.shape.cpu && taken.jobs.cpu);
  let plain = parse(&args(&[])).unwrap();
  assert!(!plain.shape.cpu && !plain.jobs.cpu && !plain.json);
  let note = include_str!("../../../../../docs/research/cybri-mcp-tools.md");
  assert!(note.contains(&format!("`{NAME}`")), "the note lacks {NAME}");
  for flag in VALUED.into_iter().chain(SWITCHES) {
    assert!(note.contains(&format!("`{flag}")), "the note lacks {flag}");
  }
}

/// A run that a signal stopped ends the terminal's line, so that the shell's
/// prompt does not follow the ^C that the terminal shows. It writes nothing
/// where stderr is no terminal, or where no signal stopped the run.
#[test]
fn a_stopped_run_ends_the_line_on_a_terminal_alone() {
  assert_eq!(after_stop(true, true), "\n");
  assert_eq!(after_stop(true, false), "");
  assert_eq!(after_stop(false, true), "");
}

/// The acceptance test AT-0.7 of STaeb93a7, for AC-0.1 and AC-0.11: a
/// snapshot of the local cybrid shows each job that `jobs` gives, with its
/// state's word, and its JSON is one document with the schema's name, whose
/// counts equal the text view's for the same sample.
#[test]
fn a_snapshot_shows_each_job_and_its_json_has_the_text_s_counts() {
  let fake = Fake::default();
  let options = parse(&args(&[])).unwrap();
  let mut swarm = None;
  serving(&fake, 1, |connector| {
    let connect = |_: &Endpoint| Client::over(connector.stream(), &peer());
    swarm = Some(super::swarm(&options, &named(&[LOCAL]), &connect, &|_| {}));
  });
  let swarm = swarm.unwrap();
  let text = printed(&swarm, &options).unwrap();
  assert!(text.contains(&job().to_string()), "{text}");
  assert!(text.contains("queued"), "{text}");
  let counted = counts(&swarm);
  let header = format!("{} live", quantity(counted.live_jobs, "job"));
  assert!(text.contains(&header), "{text}");
  let json = Options {
    json: true,
    ..options
  };
  let document: Value = serde_json::from_str(&printed(&swarm, &json).unwrap()).unwrap();
  assert_eq!(document["schema"], SCHEMA);
  let hosts = document["hosts"].as_array().unwrap();
  let live = hosts
    .iter()
    .flat_map(|host| host["jobs"]["read"]["jobs"]["items"].as_array().unwrap())
    .count();
  assert_eq!(live, counted.live_jobs);
}

/// The acceptance test AT-0.8 of STaeb93a7, for AC-0.2: with a list of two
/// hosts, a host that cannot be reached has a node with its fault, and the
/// other host's node is whole.
#[test]
fn a_host_that_cannot_be_reached_has_its_fault_and_the_other_is_whole() {
  let fake = Fake::default();
  let hosts = named(&["near", "far"]);
  let far = hosts[1].1.clone();
  let mut nodes = Vec::new();
  serving(&fake, 1, |connector| {
    let connect = |endpoint: &Endpoint| {
      if *endpoint == far {
        Client::connect(endpoint, &peer())
      } else {
        Client::over(connector.stream(), &peer())
      }
    };
    nodes = sample(&hosts, &JobsOf::default(), &connect);
  });
  let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
  assert_eq!(names, ["near", "far"]);
  assert!(nodes[0].fault.is_none(), "{:?}", nodes[0]);
  assert!(
    matches!(nodes[0].jobs, Some(Reading::Read(_))),
    "{:?}",
    nodes[0]
  );
  assert!(nodes[1].fault.is_some(), "{:?}", nodes[1]);
  assert!(nodes[1].jobs.is_none(), "{:?}", nodes[1]);
}

/// The acceptance test AT-0.9 of STaeb93a7, for AC-0.10: with no `--cpu`,
/// cybri-top takes one sample, waits for no interval, and asks no host for
/// CPU. With `--cpu`, it takes two samples one interval apart and asks for
/// CPU in each.
#[test]
fn cpu_only_with_cpu_and_then_two_samples_an_interval_apart() {
  for (words, samples) in [(vec![], 1), (vec![CPU], 2)] {
    let fake = Fake::default();
    let options = parse(&args(&words)).unwrap();
    let waited = Cell::new(Vec::new());
    let swarm = {
      let mut swarm = None;
      serving(&fake, samples, |connector| {
        let connect = |_: &Endpoint| Client::over(connector.stream(), &peer());
        let wait = |interval: Duration| {
          let mut all = waited.take();
          all.push(interval);
          waited.set(all);
        };
        swarm = Some(super::swarm(&options, &named(&[LOCAL]), &connect, &wait));
      });
      swarm.unwrap()
    };
    let asked: Vec<Value> = fake
      .calls()
      .into_iter()
      .filter(|call| call.method == Method::Jobs)
      .map(|call| call.params)
      .collect();
    assert_eq!(asked.len(), samples, "{words:?}");
    assert!(
      asked
        .iter()
        .all(|params| params["cpu"] == options.shape.cpu)
    );
    let waits = waited.take();
    assert_eq!(waits.len(), samples - 1, "{words:?}");
    let interval = Duration::from_secs(options.interval_s);
    assert!(waits.iter().all(|wait| *wait == interval), "{waits:?}");
    assert_eq!(swarm.interval_s.is_some(), options.shape.cpu);
  }
}
