//! AT-025d49b7.2: the host's mirror answers tree.have and tree.put by its rules.

use std::collections::BTreeSet;
use std::process::Stdio;
use std::slice;

use serde_json::json;

use super::*;
use crate::host::policy::{PolicyFile, parse};
use crate::job::testdir::{TestDir, commit, git_ok, step};
use crate::model::work::Work;
use crate::wire::ErrorKind;

/// The size of the test's bundle: three chunks of [`PART`] bytes.
const PART: u64 = 100;
const SIZE: u64 = 3 * PART;

/// Free space that the test's transfers always have.
const ROOMY: u64 = u64::MAX;

/// A bound on a caller's open transfers that the test's transfers never meet.
const UNBOUND: u32 = u32::MAX;

fn key(who: &str) -> Key {
  Key {
    who: IdentityName::parse(who).unwrap(),
    repo: RepoName::parse("devbin").unwrap(),
    bundle: Sha256::of(b"bundle"),
  }
}

/// The chunk of the test's bundle that starts at `offset`.
fn at(offset: u64) -> Chunk {
  Chunk {
    size: SIZE,
    offset,
    len: PART,
  }
}

fn receipt(received: u64, whole: bool) -> Receipt {
  Receipt { received, whole }
}

fn out_of_order(received: u64) -> Step {
  Step::Refuse {
    refusal: Refusal::ChunkOutOfOrder {
      bundle: key("core").bundle,
      received,
    },
    drop: false,
  }
}

#[test]
fn a_transfer_takes_its_chunks_in_order_and_the_last_one_makes_it_whole() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  let core = key("core");
  let mut offset = 0;
  while offset + PART < SIZE {
    assert_eq!(
      transfers.take(&core, at(offset), ROOMY, 0, UNBOUND, now),
      Step::Write {
        receipt: receipt(offset + PART, false),
        whole: false,
      }
    );
    offset += PART;
  }
  assert_eq!(
    transfers.take(&core, at(offset), ROOMY, 0, UNBOUND, now),
    Step::Write {
      receipt: receipt(SIZE, false),
      whole: true,
    }
  );
}

#[test]
fn a_first_chunk_that_does_not_start_at_0_is_out_of_order_with_nothing_held() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  assert_eq!(
    transfers.take(&key("core"), at(PART), ROOMY, 0, UNBOUND, Instant::now()),
    out_of_order(0)
  );
}

#[test]
fn a_first_chunk_that_would_take_the_free_space_below_the_floor_gets_disk_low() {
  let floor = 1000;
  let need_bytes = SIZE + floor;
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  assert_eq!(
    transfers.take(&key("core"), at(0), need_bytes - 1, floor, UNBOUND, now),
    Step::Refuse {
      refusal: Refusal::DiskLow {
        free_bytes: need_bytes - 1,
        need_bytes,
      },
      drop: false,
    }
  );
  assert!(matches!(
    transfers.take(&key("core"), at(0), need_bytes, floor, UNBOUND, now),
    Step::Write { .. }
  ));
}

/// The transfer of `who` of the bundle named by `bytes`.
fn of(who: &str, bytes: &[u8]) -> Key {
  Key {
    bundle: Sha256::of(bytes),
    ..key(who)
  }
}

/// True when the host writes the chunk.
fn writes(step: &Step) -> bool {
  matches!(step, Step::Write { .. })
}

// AT-81f8306a.29: the floor of free space counts the bytes that each open
// transfer still needs. So a first chunk whose bundle fits the free space
// alone gets disk_low while another transfer is open. A whole transfer
// needs no more bytes, and it counts for nothing (C23).
#[test]
fn the_floor_counts_the_bytes_that_each_open_transfer_still_needs() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  let floor = 1000;
  let free = SIZE + floor;
  let (first, second) = (of("core", b"first"), of("local", b"second"));
  assert!(writes(&transfers.take(
    &first,
    at(0),
    free,
    floor,
    UNBOUND,
    now
  )));

  let still = SIZE - PART;
  assert_eq!(
    transfers.take(&second, at(0), free, floor, UNBOUND, now),
    Step::Refuse {
      refusal: Refusal::DiskLow {
        free_bytes: free,
        need_bytes: SIZE + floor + still,
      },
      drop: false,
    },
    "the first transfer still needs its last two chunks"
  );

  let mut offset = PART;
  while offset < SIZE {
    assert!(writes(&transfers.take(
      &first,
      at(offset),
      free,
      floor,
      UNBOUND,
      now
    )));
    offset += PART;
  }
  transfers.finished(&first);
  assert!(
    writes(&transfers.take(&second, at(0), free, floor, UNBOUND, now)),
    "a whole transfer needs no more bytes"
  );
}

// AT-81f8306a.30: a caller that holds as many open transfers as its rights
// allow gets transfers_busy {open, most} for the first chunk of another,
// and its open transfers go on. Another caller's transfers do not count,
// and a transfer that is whole, or that went, no longer counts (C23).
#[test]
fn a_caller_that_holds_its_most_open_transfers_gets_transfers_busy() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  let most = 2;
  let open: Vec<Key> = [b"one".as_slice(), b"two".as_slice()]
    .into_iter()
    .map(|bytes| of("core", bytes))
    .collect();
  for key in &open {
    assert!(writes(&transfers.take(key, at(0), ROOMY, 0, most, now)));
  }
  let third = of("core", b"three");
  assert_eq!(
    transfers.take(&third, at(0), ROOMY, 0, most, now),
    Step::Refuse {
      refusal: Refusal::TransfersBusy { open: most, most },
      drop: false,
    }
  );
  assert!(
    writes(&transfers.take(&open[0], at(PART), ROOMY, 0, most, now)),
    "an open transfer goes on"
  );
  assert!(
    writes(&transfers.take(&of("local", b"three"), at(0), ROOMY, 0, most, now)),
    "another caller's transfers do not count"
  );

  assert!(writes(&transfers.take(
    &open[0],
    at(2 * PART),
    ROOMY,
    0,
    most,
    now
  )));
  transfers.finished(&open[0]);
  assert!(
    writes(&transfers.take(&third, at(0), ROOMY, 0, most, now)),
    "a whole transfer no longer counts"
  );
  transfers.forget(&open[1]);
  assert!(
    writes(&transfers.take(&of("core", b"four"), at(0), ROOMY, 0, most, now)),
    "a transfer that went no longer counts"
  );
}

#[test]
fn a_chunk_with_another_size_refuses_the_bundle_and_the_transfer_goes() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  let core = key("core");
  transfers.take(&core, at(0), ROOMY, 0, UNBOUND, now);
  let other = Chunk {
    size: SIZE + PART,
    ..at(PART)
  };
  assert_eq!(
    transfers.take(&core, other, ROOMY, 0, UNBOUND, now),
    Step::Refuse {
      refusal: Refusal::BundleRefused {
        bundle: core.bundle,
        why: BundleError::SizeChanged {
          first: SIZE,
          size: SIZE + PART,
        },
      },
      drop: true,
    }
  );
  assert_eq!(
    transfers.take(&core, at(PART), ROOMY, 0, UNBOUND, now),
    out_of_order(0)
  );
}

#[test]
fn a_repeat_of_the_last_chunk_gets_its_first_answer_and_an_older_chunk_is_out_of_order() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  let core = key("core");
  transfers.take(&core, at(0), ROOMY, 0, UNBOUND, now);
  transfers.take(&core, at(PART), ROOMY, 0, UNBOUND, now);
  let held = 2 * PART;
  assert_eq!(
    transfers.take(&core, at(PART), ROOMY, 0, UNBOUND, now),
    Step::Again(receipt(held, false))
  );
  assert_eq!(
    transfers.take(&core, at(0), ROOMY, 0, UNBOUND, now),
    out_of_order(held)
  );
  assert_eq!(
    transfers.take(&core, at(held + PART), ROOMY, 0, UNBOUND, now),
    out_of_order(held)
  );
}

#[test]
fn a_finished_transfer_keeps_its_answer() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  let core = key("core");
  let whole = Chunk {
    size: PART,
    offset: 0,
    len: PART,
  };
  assert!(matches!(
    transfers.take(&core, whole, ROOMY, 0, UNBOUND, now),
    Step::Write { whole: true, .. }
  ));
  transfers.finished(&core);
  assert_eq!(
    transfers.take(&core, whole, ROOMY, 0, UNBOUND, now),
    Step::Again(receipt(PART, true))
  );
  let other = Chunk { len: 1, ..whole };
  assert_eq!(
    transfers.take(&core, other, ROOMY, 0, UNBOUND, now),
    out_of_order(PART)
  );
}

#[test]
fn each_identity_s_put_of_one_bundle_is_a_transfer_of_its_own() {
  let mut transfers = Transfers::new(TRANSFER_IDLE);
  let now = Instant::now();
  transfers.take(&key("core"), at(0), ROOMY, 0, UNBOUND, now);
  assert_eq!(
    transfers.take(&key("local"), at(0), ROOMY, 0, UNBOUND, now),
    Step::Write {
      receipt: receipt(PART, false),
      whole: false,
    },
    "the host's own user starts its own transfer"
  );
  assert_eq!(
    transfers.take(&key("other"), at(PART), ROOMY, 0, UNBOUND, now),
    out_of_order(0),
    "another identity holds nothing of the bundle"
  );
}

#[test]
fn a_transfer_that_takes_no_chunk_for_the_idle_time_goes_and_so_does_a_kept_answer() {
  let idle = Duration::from_secs(60);
  let mut transfers = Transfers::new(idle);
  let start = Instant::now();
  let core = key("core");
  let done = key("local");
  transfers.take(&core, at(0), ROOMY, 0, UNBOUND, start);
  let whole = Chunk {
    size: PART,
    offset: 0,
    len: PART,
  };
  transfers.take(&done, whole, ROOMY, 0, UNBOUND, start);
  transfers.finished(&done);

  assert!(
    transfers
      .expire(start + idle - Duration::from_millis(1))
      .is_empty()
  );
  let mut gone = transfers.expire(start + idle);
  gone.sort();
  let mut want = vec![core.clone(), done.clone()];
  want.sort();
  assert_eq!(gone, want);
  assert_eq!(
    transfers.take(&core, at(PART), ROOMY, 0, UNBOUND, start + idle),
    out_of_order(0)
  );
}

#[test]
fn a_chunk_keeps_its_transfer_from_going() {
  let idle = Duration::from_secs(60);
  let mut transfers = Transfers::new(idle);
  let start = Instant::now();
  let core = key("core");
  transfers.take(&core, at(0), ROOMY, 0, UNBOUND, start);
  let later = start + idle / 2;
  transfers.take(&core, at(PART), ROOMY, 0, UNBOUND, later);
  assert!(transfers.expire(start + idle).is_empty());
  assert_eq!(transfers.expire(later + idle), [core]);
}

fn id(c: char) -> String {
  c.to_string().repeat(40)
}

#[test]
fn a_bundle_s_header_gives_the_commits_that_it_needs_and_its_tips() {
  let v2 = format!(
    "# v2 git bundle\n-{} the base\n{} HEAD\n{} refs/heads/main\n\nPACK",
    id('a'),
    id('b'),
    id('c')
  );
  assert_eq!(
    bundle_header(v2.as_bytes()),
    Some(Header {
      prerequisites: vec![Rev::parse(&id('a')).unwrap()],
      tips: vec![Rev::parse(&id('b')).unwrap(), Rev::parse(&id('c')).unwrap()],
    })
  );
  let v3 = format!(
    "# v3 git bundle\n@object-format=sha1\n{} HEAD\n\nPACK",
    id('b')
  );
  assert_eq!(
    bundle_header(v3.as_bytes()).map(|header| header.tips.len()),
    Some(1)
  );
}

#[test]
fn bytes_that_are_not_a_bundle_s_header_give_nothing() {
  let tip = format!("{} HEAD", id('b'));
  for text in [
    "junk\n\n".to_owned(),
    format!("# v2 git bundle\n{tip}"),
    "# v2 git bundle\n\nPACK".to_owned(),
    format!("# v1 git bundle\n{tip}\n\n"),
    "# v2 git bundle\nnot-an-id HEAD\n\n".to_owned(),
    format!("# v2 git bundle\n{} \n\n", id('b')),
    format!("# v2 git bundle\n@object-format=sha1\n{tip}\n\n"),
  ] {
    assert_eq!(bundle_header(text.as_bytes()), None, "{text:?}");
  }
}

/// A client's repository of the project `devbin`, and the host's mirror of
/// it, in a directory of the test's own. The client commits `first` and
/// `second` on `main`, and the mirror fetches them. The client then commits
/// `tip` on the branch `elsewhere`, which only the client has. The policy's
/// identity `core` can use `devbin`, and `idle` can use no project.
struct Bench {
  dir: TestDir,
  client: PathBuf,
  mirror_repo: PathBuf,
  staging: PathBuf,
  policy: Policy,
  repos: Repos,
  first: Rev,
  second: Rev,
  tip: Rev,
}

impl Bench {
  /// The repositories, for the test named, with a policy that keeps
  /// `floor` bytes free.
  fn new(name: &str, floor: u64) -> Self {
    let dir = TestDir::new(name);
    git_ok(dir.path(), &["init", "--quiet", "-b", "main", "client"]);
    let client = dir.path().join("client");
    let first = commit(&client, "a");
    let second = commit(&client, "b");
    git_ok(dir.path(), &["init", "--quiet", "--bare", "mirror.git"]);
    let mirror_repo = dir.path().join("mirror.git");
    let from = client.display().to_string();
    git_ok(
      &mirror_repo,
      &["fetch", "--quiet", &from, "+main:refs/heads/main"],
    );
    git_ok(&client, &["switch", "--quiet", "-c", "elsewhere"]);
    let tip = commit(&client, "c");
    let file = policy_file(&mirror_repo, floor);
    Self {
      staging: dir.path().join("transfers"),
      dir,
      client,
      mirror_repo,
      policy: file.policy,
      repos: file.repos,
      first,
      second,
      tip,
    }
  }

  /// The host's mirror, opened on the bench's staging directory.
  fn open(&self) -> HostMirror {
    let (policy, repos) = (self.policy.clone(), self.repos.clone());
    HostMirror::open(policy, repos, &self.staging).unwrap()
  }

  /// Each ref of the mirror, as git lists it with its object.
  fn ref_lines(&self) -> BTreeSet<String> {
    self.refs().lines().map(str::to_owned).collect()
  }

  /// A bundle of the client's `range`, as git makes it, and its digest.
  fn bundle(&self, name: &str, range: &str) -> (Vec<u8>, Sha256) {
    let path = self.dir.path().join(name);
    let at = path.display().to_string();
    git_ok(&self.client, &["bundle", "create", "--quiet", &at, range]);
    let bytes = fs::read(&path).unwrap();
    let bundle = Sha256::of(&bytes);
    (bytes, bundle)
  }

  /// Each ref of the mirror, with its object, as git lists them.
  fn refs(&self) -> String {
    git_ok(&self.mirror_repo, &["for-each-ref"])
  }

  /// Each file under the mirror's objects, so a test sees each object and
  /// each part of a pack that a fetch left.
  fn objects(&self) -> BTreeSet<PathBuf> {
    files_under(&self.mirror_repo.join("objects"))
  }
}

/// The policy of the bench, read from a file as cybrid reads it.
fn policy_file(mirror: &Path, floor: u64) -> PolicyFile {
  let text = json!({
    "host": "rhadamanth",
    "state_dir": "/var/cybri/state",
    "max_connections": 1,
    "identities": {
      "core": {"projects": ["devbin"], "ceiling": "build", "secrets": [], "transfers_at_once": 4},
      "idle": {"projects": [], "ceiling": "read", "secrets": [], "transfers_at_once": 1}
    },
    "local": {"ceiling": "change", "secrets": [], "transfers_at_once": 4},
    "approver": null,
    "secrets": {},
    "devbin": {"manifests": []},
    "min_free_bytes": floor,
    "lanes": {"bats": {"jobs_at_once": 1, "memory_max_bytes": null}},
    "launcher": {"path": "/usr/bin/env", "args": ["-i"]},
    "rules": {"job_bound_s": 60, "tasks_at_once": 1, "grace_ms": 1000},
    "tools": {},
    "projects": {
      "devbin": {
        "repository": mirror,
        "surface": {"path": "bin/devbin"},
        "verbs": {
          "test": {"class": "build", "lens": "tap", "secrets": [], "args": {"options": {}, "values": null}}
        },
        "lane": "bats",
        "env": {}
      }
    }
  });
  parse(&text.to_string()).unwrap()
}

fn devbin() -> RepoName {
  RepoName::parse("devbin").unwrap()
}

fn agent(name: &str) -> Caller {
  Caller::Agent(IdentityName::parse(name).unwrap())
}

/// Each file under `dir`, by its path. A directory that is not there holds
/// none.
fn files_under(dir: &Path) -> BTreeSet<PathBuf> {
  let mut files = BTreeSet::new();
  let mut dirs = vec![dir.to_owned()];
  while let Some(next) = dirs.pop() {
    let entries = match fs::read_dir(&next) {
      Ok(entries) => entries,
      Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
      Err(error) => panic!("{}: {error}", next.display()),
    };
    for entry in entries {
      let path = entry.unwrap().path();
      if path.is_dir() {
        dirs.push(path);
      } else {
        files.insert(path);
      }
    }
  }
  files
}

/// The chunk of `bytes` from `offset`, of at most `len` bytes, as a put of
/// the bundle `bundle` to `devbin`.
fn chunk(bytes: &[u8], bundle: Sha256, offset: usize, len: usize) -> TreePut {
  let end = bytes.len().min(offset + len);
  TreePut {
    repo: devbin(),
    bundle,
    size: u64::try_from(bytes.len()).unwrap(),
    offset: u64::try_from(offset).unwrap(),
    data: bytes[offset..end].to_vec(),
  }
}

/// The whole of `bytes` in one put.
fn whole(bytes: &[u8], bundle: Sha256) -> TreePut {
  chunk(bytes, bundle, 0, bytes.len())
}

fn have(revs: &[&Rev]) -> TreeHave {
  TreeHave {
    repo: devbin(),
    revs: revs.iter().map(|rev| (*rev).clone()).collect(),
  }
}

#[test]
fn tree_have_gives_each_revision_that_the_mirror_holds_in_the_call_s_order() {
  let bench = Bench::new("mirror-have", 0);
  let mirror = bench.open();
  let missing = Rev::parse(&"f".repeat(40)).unwrap();
  let core = agent("core");
  let held = |revs: &[&Rev]| mirror.have(&core, have(revs)).unwrap().held;
  assert_eq!(
    held(&[&bench.tip, &bench.second, &missing, &bench.first]),
    [bench.second.clone(), bench.first.clone()]
  );
  assert_eq!(
    held(&[&bench.first, &bench.second]),
    [bench.first.clone(), bench.second.clone()]
  );
}

#[test]
fn a_call_for_a_project_outside_the_caller_s_grant_gets_not_allowed_and_the_host_s_own_user_has_each_project()
 {
  let bench = Bench::new("mirror-grant", 0);
  let mirror = bench.open();
  let (bytes, bundle) = bench.bundle("tip.bundle", "main..elsewhere");
  let idle = agent("idle");
  let kind = |refusal: Refusal| refusal.kind();
  assert_eq!(
    mirror.have(&idle, have(&[&bench.first])).map_err(kind),
    Err(ErrorKind::NotAllowed)
  );
  assert_eq!(
    mirror.put(&idle, whole(&bytes, bundle)).map_err(kind),
    Err(ErrorKind::NotAllowed)
  );
  let elsewhere = TreeHave {
    repo: RepoName::parse("nothere").unwrap(),
    revs: Vec::new(),
  };
  assert_eq!(
    mirror.have(&agent("core"), elsewhere.clone()).map_err(kind),
    Err(ErrorKind::NotAllowed),
    "an agent learns nothing of a project outside its grant"
  );
  assert_eq!(
    mirror.have(&Caller::Local, elsewhere).map_err(kind),
    Err(ErrorKind::RepoUnknown)
  );
  assert_eq!(
    mirror
      .have(&Caller::Local, have(&[&bench.first]))
      .unwrap()
      .held,
    slice::from_ref(&bench.first)
  );
  let work = Work {
    workspace: Workspace {
      repo: devbin(),
      rev: bench.first.clone(),
    },
    lane: None,
    bound: None,
    steps: vec![step("test", &[], None)],
  };
  assert_eq!(
    bench.policy.place(&idle, &work).err().map(kind),
    Some(ErrorKind::NotAllowed),
    "a submit outside the grant"
  );
  assert!(bench.policy.place(&Caller::Local, &work).is_ok());
}

#[test]
fn a_whole_bundle_goes_into_the_mirror_and_its_tip_is_pinned_under_a_name_made_from_its_id() {
  let bench = Bench::new("mirror-take", 0);
  let mirror = bench.open();
  let (bytes, bundle) = bench.bundle("tip.bundle", "main..elsewhere");
  let mut want = bench.ref_lines();
  want.insert(format!("{} commit\t{HELD_REFS}/{}", bench.tip, bench.tip));
  let core = agent("core");
  let size = u64::try_from(bytes.len()).unwrap();
  let part = bytes.len() / 3 + 1;
  let mut offset = 0;
  while offset < bytes.len() {
    let receipt = mirror
      .put(&core, chunk(&bytes, bundle, offset, part))
      .unwrap();
    offset += part;
    let received = size.min(u64::try_from(offset).unwrap());
    assert_eq!(
      receipt,
      Receipt {
        received,
        whole: received == size,
      }
    );
  }

  assert_eq!(
    bench.ref_lines(),
    want,
    "the host takes no ref name from a bundle"
  );
  assert_eq!(
    mirror.have(&core, have(&[&bench.tip])).unwrap().held,
    slice::from_ref(&bench.tip)
  );
}

#[test]
fn a_taken_bundle_leaves_nothing_in_the_staging_and_a_repeat_of_its_last_chunk_gets_its_answer() {
  let bench = Bench::new("mirror-again", 0);
  let mirror = bench.open();
  let (bytes, bundle) = bench.bundle("tip.bundle", "main..elsewhere");
  let core = agent("core");
  let taken = Receipt {
    received: u64::try_from(bytes.len()).unwrap(),
    whole: true,
  };
  assert_eq!(mirror.put(&core, whole(&bytes, bundle)), Ok(taken));
  assert_eq!(files_under(&bench.staging), BTreeSet::new());
  let refs = bench.ref_lines();

  assert_eq!(
    mirror.put(&core, whole(&bytes, bundle)),
    Ok(taken),
    "a finished transfer keeps its answer"
  );
  assert_eq!(bench.ref_lines(), refs);
  assert_eq!(files_under(&bench.staging), BTreeSet::new());
}

/// A commit on `second` whose tree has an entry named `.git`, which git's
/// check of each object refuses, on the client's branch `bad`.
fn commit_with_a_git_entry(bench: &Bench) -> Rev {
  let client = &bench.client;
  let blob = git_ok(client, &["hash-object", "-w", "a"]);
  let entry = format!("100644 blob {blob}\t.git\n");
  let mut mktree = workspace::git(client)
    .unwrap()
    .arg("mktree")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
  mktree
    .stdin
    .take()
    .unwrap()
    .write_all(entry.as_bytes())
    .unwrap();
  let made = mktree.wait_with_output().unwrap();
  assert!(
    made.status.success(),
    "{}",
    String::from_utf8_lossy(&made.stderr)
  );
  let tree = String::from_utf8(made.stdout)
    .unwrap()
    .trim_end()
    .to_owned();
  let second = bench.second.as_str();
  let bad = git_ok(client, &["commit-tree", &tree, "-p", second, "-m", "bad"]);
  git_ok(client, &["branch", "bad", &bad]);
  Rev::parse(&bad).unwrap()
}

/// Puts `bytes` as the bundle `name` in one chunk, and gives the reason of
/// the refusal. The refusal must leave the mirror's refs and objects as
/// they were, no part of a pack, nothing in the staging, and none of
/// `revs` in the mirror.
fn refusal_of(bench: &Bench, bytes: &[u8], name: Sha256, revs: &[&Rev]) -> BundleError {
  let mirror = bench.open();
  let core = agent("core");
  let refs = bench.refs();
  let objects = bench.objects();
  let why = match mirror.put(&core, whole(bytes, name)) {
    Err(Refusal::BundleRefused { why, .. }) => why,
    other => panic!("{other:?}"),
  };
  assert_eq!(bench.refs(), refs);
  assert_eq!(bench.objects(), objects, "no object and no part of a pack");
  assert_eq!(files_under(&bench.staging), BTreeSet::new());
  assert_eq!(
    mirror.have(&core, have(revs)).unwrap().held,
    Vec::<Rev>::new()
  );
  why
}

#[test]
fn a_bundle_whose_bytes_are_not_its_digest_is_refused_and_leaves_nothing() {
  let bench = Bench::new("mirror-digest", 0);
  let (good, _) = bench.bundle("tip.bundle", "main..elsewhere");
  let why = refusal_of(&bench, &good, Sha256::of(b"other bytes"), &[&bench.tip]);
  assert_eq!(why, BundleError::NotItsDigest);
}

#[test]
fn bytes_that_are_not_a_bundle_are_refused_and_leave_nothing() {
  let bench = Bench::new("mirror-junk", 0);
  let junk = b"# not a bundle\n\njunk";
  let why = refusal_of(&bench, junk, Sha256::of(junk), &[]);
  assert!(matches!(why, BundleError::NotABundle { .. }), "{why:?}");
}

#[test]
fn a_bundle_whose_base_the_mirror_lacks_is_refused_with_the_missing_commits_and_leaves_nothing() {
  let bench = Bench::new("mirror-base", 0);
  let above = commit(&bench.client, "d");
  let (orphan, _) = bench.bundle("orphan.bundle", "elsewhere~1..elsewhere");
  let why = refusal_of(&bench, &orphan, Sha256::of(&orphan), &[&bench.tip, &above]);
  assert_eq!(
    why,
    BundleError::MissingBase {
      revs: vec![bench.tip.clone()],
    }
  );
}

#[test]
fn a_bundle_with_an_object_that_fails_git_s_check_is_refused_and_leaves_none_of_its_objects() {
  let bench = Bench::new("mirror-fsck", 0);
  let bad = commit_with_a_git_entry(&bench);
  let (checked, _) = bench.bundle("bad.bundle", "main..bad");
  match refusal_of(&bench, &checked, Sha256::of(&checked), &[&bad]) {
    BundleError::NotABundle { what } => {
      assert!(what.as_str().contains("hasDotgit"), "{}", what.as_str());
    }
    other => panic!("{other:?}"),
  }
}

#[test]
fn a_first_chunk_that_would_take_the_disk_below_the_policy_s_floor_gets_disk_low() {
  let bench = Bench::new("mirror-floor", u64::MAX);
  let mirror = bench.open();
  let (bytes, bundle) = bench.bundle("tip.bundle", "main..elsewhere");
  match mirror.put(&agent("core"), whole(&bytes, bundle)) {
    Err(Refusal::DiskLow { need_bytes, .. }) => assert_eq!(need_bytes, u64::MAX),
    other => panic!("{other:?}"),
  }
  assert_eq!(files_under(&bench.staging), BTreeSet::new());
}

#[test]
fn a_restart_drops_each_transfer() {
  let bench = Bench::new("mirror-restart", 0);
  let (bytes, bundle) = bench.bundle("tip.bundle", "main..elsewhere");
  let half = bytes.len() / 2;
  let core = agent("core");
  let before = bench.open();
  before.put(&core, chunk(&bytes, bundle, 0, half)).unwrap();
  assert_ne!(files_under(&bench.staging), BTreeSet::new());
  drop(before);

  let after = bench.open();
  assert_eq!(files_under(&bench.staging), BTreeSet::new());
  assert_eq!(
    after.put(&core, chunk(&bytes, bundle, half, bytes.len())),
    Err(Refusal::ChunkOutOfOrder {
      bundle,
      received: 0,
    })
  );
}
