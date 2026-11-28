//! AT-4b71720b.1: the client's send puts a revision of a local git
//! repository into the host's mirror, through fatline's client, at the
//! socket of a cybrid that the binary started in its daemon mode.
//!
//! Each test starts `cybrid serve` on a home of its own. Its project is the
//! home's repository at its one commit, which the host holds. The client's
//! repository is a clone of it with commits that the host does not hold, or
//! a repository with a history of its own. Where a test reads the size of a
//! bundle, a commit holds a file of noise, bytes that do not compress: a
//! bundle that holds the noise is larger than the noise, and a bundle that
//! leaves it out is smaller. The send makes its temporary repository in a
//! directory of the test's own, so a test reads that nothing is left there.
//! The send's own tests, of the distances that it asks about and of a chunk
//! whose answer does not come, are in cybrisvcs's fatline/send/tests.rs.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use cybrisvcs::fatline::client::{Client, ClientError};
use cybrisvcs::fatline::send::{SEND_REF, SendError, Sent, SentBundle, send_in};
use cybrisvcs::model::ids::{RepoName, Rev, Sha256};
use cybrisvcs::model::tree::{Held, MAX_CHUNK_BYTES, TreeHave};
use cybrisvcs::wire::error::ErrorKind;
use cybrisvcs::wire::method::Method;

use crate::support::{Daemon, Fallible, Home, REPO, client, git};

/// `len` bytes that do not compress: a chain of SHA-256 digests.
fn noise(len: usize) -> Vec<u8> {
  let mut bytes = Vec::with_capacity(len);
  let mut digest = Sha256::of(b"noise");
  while bytes.len() < len {
    bytes.extend_from_slice(&digest.0);
    digest = Sha256::of(&digest.0);
  }
  bytes.truncate(len);
  bytes
}

/// The size of the bytes, as the wire gives a size.
fn size_of(bytes: &[u8]) -> Fallible<u64> {
  Ok(u64::try_from(bytes.len())?)
}

/// A clone of the home's repository, at `name` in the home's directory.
fn clone_of(home: &Home, name: &str) -> Fallible<PathBuf> {
  let dir = home.dir.path();
  let repo = dir.join("repo").display().to_string();
  git(dir, &["clone", "--quiet", &repo, name])?;
  Ok(dir.join(name))
}

/// A repository with no commit, at `name` in the home's directory.
fn new_repository(home: &Home, name: &str) -> Fallible<PathBuf> {
  let path = home.dir.path().join(name);
  fs::create_dir(&path)?;
  git(&path, &["init", "--quiet"])?;
  Ok(path)
}

/// Commits the file `name`, which holds `bytes`, in the repository, and
/// gives the commit.
fn commit_file(repository: &Path, name: &str, bytes: &[u8]) -> Fallible<Rev> {
  fs::write(repository.join(name), bytes)?;
  git(repository, &["add", name])?;
  git(repository, &["commit", "--quiet", "-m", name])?;
  Ok(Rev::parse(&git(repository, &["rev-parse", "HEAD"])?)?)
}

/// An empty directory for the send's temporary repository.
fn scratch(home: &Home) -> Fallible<PathBuf> {
  let path = home.dir.path().join("scratch");
  fs::create_dir(&path)?;
  Ok(path)
}

/// True if the directory holds nothing.
fn is_empty(dir: &Path) -> Fallible<bool> {
  Ok(fs::read_dir(dir)?.next().is_none())
}

/// True if the host holds the commit, by a `tree.have` of the test's own.
fn holds(client: &mut Client, rev: &Rev) -> Fallible<bool> {
  let have = TreeHave {
    repo: RepoName::parse(REPO)?,
    revs: vec![rev.clone()],
  };
  let held: Held = client.call(Method::TreeHave, &have)?;
  Ok(held.held.contains(rev))
}

/// The bundle that went, or a failure if none went.
fn went(sent: Sent) -> Fallible<SentBundle> {
  sent.bundle.ok_or_else(|| "the send sent no bundle".into())
}

/// Each file under `dir`, with its size and the time of its last change.
fn files_of(dir: &Path) -> Fallible<Vec<(PathBuf, u64, SystemTime)>> {
  let mut files = Vec::new();
  let mut dirs = vec![dir.to_owned()];
  while let Some(next) = dirs.pop() {
    for entry in fs::read_dir(&next)? {
      let entry = entry?;
      let meta = entry.metadata()?;
      if meta.is_dir() {
        dirs.push(entry.path());
      } else {
        files.push((entry.path(), meta.len(), meta.modified()?));
      }
    }
  }
  files.sort();
  Ok(files)
}

#[test]
fn a_commit_whose_history_the_host_holds_none_of_goes_whole_in_chunks_and_the_host_then_holds_it() {
  let home = Home::new("send-whole").unwrap();
  let own = new_repository(&home, "own").unwrap();
  let big = noise(2 * MAX_CHUNK_BYTES);
  let root = commit_file(&own, "noise", &big).unwrap();
  let tip = commit_file(&own, "a-file", b"a line\n").unwrap();
  let scratch = scratch(&home).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let mut client = client(&home).unwrap();
  let repo = RepoName::parse(REPO).unwrap();

  let bundle = went(send_in(&mut client, &repo, &tip, &own, &scratch).unwrap()).unwrap();
  assert_eq!(bundle.base, None, "the host held none of the history");
  assert!(
    bundle.size > size_of(&big).unwrap(),
    "the whole history went, the noise too, so in more than one chunk: {bundle:?}"
  );
  assert!(
    holds(&mut client, &tip).unwrap(),
    "the host holds the commit"
  );
  assert!(holds(&mut client, &root).unwrap(), "and its history");
  assert!(is_empty(&scratch).unwrap(), "no temporary file is left");
}

#[test]
fn a_new_commit_on_one_that_the_host_holds_goes_as_a_bundle_on_that_one() {
  let home = Home::new("send-base").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let big = noise(MAX_CHUNK_BYTES);
  let noisy = commit_file(&clone, "noise", &big).unwrap();
  let scratch = scratch(&home).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let mut client = client(&home).unwrap();
  let repo = RepoName::parse(REPO).unwrap();
  let noise_size = size_of(&big).unwrap();

  let first = went(send_in(&mut client, &repo, &noisy, &clone, &scratch).unwrap()).unwrap();
  assert_eq!(
    first.base,
    Some(home.rev.clone()),
    "on the home's commit, which the host held"
  );
  assert!(first.size > noise_size, "the noise went: {first:?}");

  let small = commit_file(&clone, "a-file", b"a line\n").unwrap();
  let second = went(send_in(&mut client, &repo, &small, &clone, &scratch).unwrap()).unwrap();
  assert_eq!(
    second.base,
    Some(noisy),
    "on the commit that the first send put there"
  );
  assert!(
    second.size < noise_size,
    "the noise did not go again: {second:?}"
  );
  assert!(
    holds(&mut client, &small).unwrap(),
    "the host holds the commit"
  );
}

#[test]
fn a_commit_that_the_host_holds_sends_nothing() {
  let home = Home::new("send-held").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let scratch = scratch(&home).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let mut client = client(&home).unwrap();
  let repo = RepoName::parse(REPO).unwrap();

  let sent = send_in(&mut client, &repo, &home.rev, &clone, &scratch).unwrap();
  assert_eq!(sent, Sent { bundle: None });
  assert!(
    is_empty(&scratch).unwrap(),
    "no temporary repository was made"
  );
}

#[test]
fn a_revision_that_names_no_commit_of_the_repository_is_the_callers_error() {
  let home = Home::new("send-no-commit").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let scratch = scratch(&home).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let mut client = client(&home).unwrap();
  let repo = RepoName::parse(REPO).unwrap();
  // A full id that names no object, and the id of the commit's tree.
  let nothing = Rev::parse(&"0".repeat(home.rev.as_str().len())).unwrap();
  let tree = Rev::parse(&git(&clone, &["rev-parse", "HEAD^{tree}"]).unwrap()).unwrap();

  for rev in [nothing, tree] {
    match send_in(&mut client, &repo, &rev, &clone, &scratch) {
      Err(SendError::NoCommit { rev: named, .. }) => assert_eq!(named, rev),
      other => panic!("{rev}: {other:?}"),
    }
  }
  assert!(is_empty(&scratch).unwrap(), "no temporary file is left");
}

#[test]
fn a_refusal_of_the_host_comes_back_as_the_clients_refusal_with_its_error_object() {
  let home = Home::new("send-refused").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let tip = commit_file(&clone, "a-file", b"a line\n").unwrap();
  let scratch = scratch(&home).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let mut client = client(&home).unwrap();
  // A project that the host's policy does not have.
  let elsewhere = RepoName::parse("elsewhere").unwrap();

  match send_in(&mut client, &elsewhere, &tip, &clone, &scratch) {
    Err(SendError::Client(ClientError::Refused(object))) => {
      assert_eq!(object.kind(), ErrorKind::RepoUnknown, "{object:?}");
    }
    other => panic!("{other:?}"),
  }
  assert!(is_empty(&scratch).unwrap(), "no temporary file is left");
}

#[test]
fn a_send_leaves_the_clients_repository_as_it_was() {
  let home = Home::new("send-read-only").unwrap();
  let clone = clone_of(&home, "clone").unwrap();
  let tip = commit_file(&clone, "a-file", b"a line\n").unwrap();
  let scratch = scratch(&home).unwrap();
  let git_dir = clone.join(".git");
  let refs = git(&clone, &["for-each-ref"]).unwrap();
  let files = files_of(&git_dir).unwrap();
  let _daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let mut client = client(&home).unwrap();
  let repo = RepoName::parse(REPO).unwrap();

  went(send_in(&mut client, &repo, &tip, &clone, &scratch).unwrap()).unwrap();
  assert_eq!(git(&clone, &["for-each-ref"]).unwrap(), refs);
  assert!(!refs.contains(SEND_REF), "{refs}");
  assert_eq!(
    files_of(&git_dir).unwrap(),
    files,
    "no file of the repository changed"
  );
}

/// The home of a host whose policy keeps a floor of free space that no
/// disk has, so it refuses the first chunk of each bundle with disk_low.
fn full_home(name: &str) -> Fallible<Home> {
  let home = Home::new(name)?;
  let policy = fs::read_to_string(&home.policy)?;
  let floor = r#""min_free_bytes": 0"#;
  if !policy.contains(floor) {
    return Err(format!("the home's policy has no {floor}: {policy}").into());
  }
  let full = format!(r#""min_free_bytes": {}"#, u64::MAX);
  fs::write(&home.policy, policy.replace(floor, &full))?;
  Ok(home)
}

#[test]
fn a_send_leaves_no_temporary_file_after_a_success_or_a_failure() {
  let repo = RepoName::parse(REPO).unwrap();
  let home = Home::new("send-temp").unwrap();
  let home_clone = clone_of(&home, "clone").unwrap();
  let home_tip = commit_file(&home_clone, "a-file", b"a line\n").unwrap();
  let home_scratch = scratch(&home).unwrap();
  // The bundle is made there too, and the host refuses its first chunk.
  let full = full_home("send-temp-full").unwrap();
  let full_clone = clone_of(&full, "clone").unwrap();
  let full_tip = commit_file(&full_clone, "a-file", b"a line\n").unwrap();
  let full_scratch = scratch(&full).unwrap();
  let _home_daemon = Daemon::start(&home, "cybrid.log").unwrap();
  let _full_daemon = Daemon::start(&full, "cybrid.log").unwrap();
  let mut home_client = client(&home).unwrap();
  let mut full_client = client(&full).unwrap();

  went(
    send_in(
      &mut home_client,
      &repo,
      &home_tip,
      &home_clone,
      &home_scratch,
    )
    .unwrap(),
  )
  .unwrap();
  assert!(
    is_empty(&home_scratch).unwrap(),
    "after a success, no temporary file is left"
  );

  match send_in(
    &mut full_client,
    &repo,
    &full_tip,
    &full_clone,
    &full_scratch,
  ) {
    Err(SendError::Client(ClientError::Refused(object))) => {
      assert_eq!(object.kind(), ErrorKind::DiskLow, "{object:?}");
    }
    other => panic!("{other:?}"),
  }
  assert!(
    is_empty(&full_scratch).unwrap(),
    "after a failure, no temporary file is left"
  );
}
