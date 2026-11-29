//! The client's send: it puts a revision of a local git repository into a
//! host's mirror, through a client after `hello`, at any endpoint. It is the
//! one function that cybri's command line and its MCP server are to call.
//!
//! [`send`] first checks that the repository holds the revision as a
//! commit, so no text reaches git as a revision. In one `tree.have`, it asks
//! the host for the commit and for the commit's first-parent ancestors at
//! the distances 1, 2, 4, 8, and so on, and at the root. If the host holds
//! the commit, nothing goes. Else the nearest of those ancestors that the
//! host holds is the base: the bundle holds the commit and its history less
//! the base's, or the whole history when the host holds none. A few commits
//! that the host holds can go again, and that is correct.
//!
//! git does not bundle a commit by its id alone, because a bundle's tips are
//! refs, and the send must not write to the client's repository. So the send
//! makes the bundle in a temporary bare repository, whose objects come from
//! the repository's common directory by alternates, with one ref,
//! [`SEND_REF`], at the commit. The repository is only read. The send reads
//! the bundle and removes the temporary repository before the first chunk
//! goes, on each path out.
//!
//! The bundle goes with `tree.put` in chunks of at most [`MAX_CHUNK_BYTES`],
//! in order from its start, and each chunk carries the bundle's name, the
//! SHA-256 of all its bytes, and its size. Each answer must say that the
//! host holds the bytes to the chunk's end, and the last answer that it
//! holds the whole bundle. After the last chunk, one `tree.have` must give
//! the commit as held. A refusal of the host comes back as the client's
//! refusal, with its error object.
//!
//! A chunk whose answer did not come ends the send with the client's error,
//! and the send makes no second attempt. The host keeps the bytes that it
//! took for `TRANSFER_IDLE`, as the transfer of that caller, project, and
//! bundle. A new send whose bundle has other bytes makes a new transfer.
//! git can make the same bytes again: when the host holds more than the
//! first chunk of them, the new send's first chunk then gets
//! `chunk_out_of_order`, with the byte where the host's copy ends, and the
//! send goes on from that byte. It goes on once, at the first chunk alone:
//! a `chunk_out_of_order` at a later chunk ends the send with that refusal.
//! A send after the host drops the transfer, or after a restart of cybrid,
//! starts again.
//!
//! git runs through the one home of git in cybrisvcs, `host::workspace`,
//! with no `GIT_` variable of the caller's, so the repository's path alone
//! names the repository. The send writes nothing on stdout or stderr: its
//! caller says what it did, from [`Sent`] or [`SendError`].
//!
//! cc owns what the send means, and ic owns its shape.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::fatline::client::{Client, ClientError};
use crate::host::workspace;
use crate::model::ids::{RepoName, Rev, Sha256};
use crate::model::tree::{Held, MAX_CHUNK_BYTES, Receipt, TreeHave, TreePut};
use crate::wire::error::{ErrorKind, ErrorObject};
use crate::wire::method::Method;

/// The one ref of the temporary repository, at the commit that the send
/// bundles. The host takes no ref name from a bundle, so this name does not
/// reach its mirror.
pub const SEND_REF: &str = "refs/cybri/send";

/// What a send did. On the wire it is `{"bundle": null}` when the host held
/// the commit before the send, else `{"bundle": {"digest", "size",
/// "base"}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sent {
  /// The bundle that went. `None` says that the host held the commit
  /// before the send, so nothing went.
  pub bundle: Option<SentBundle>,
}

/// The bundle that a send put into the host's mirror.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentBundle {
  /// The bundle's name: the SHA-256 of all its bytes.
  pub digest: Sha256,
  /// The bundle's size, in bytes.
  pub size: u64,
  /// The nearest first-parent ancestor of the commit that the host held,
  /// whose history the bundle leaves out. `None` when the host held none,
  /// so the bundle holds the whole history.
  pub base: Option<Rev>,
}

/// Why a send did not put the revision into the host's mirror. With
/// [`NoCommit`](SendError::NoCommit) and [`Local`](SendError::Local),
/// nothing went. [`Client`](SendError::Client) is a call that failed: the
/// host's refusal, or the connection's failure. With
/// [`Receipt`](SendError::Receipt) and [`NotHeld`](SendError::NotHeld), the
/// host broke the protocol after chunks went.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
  /// The repository holds no commit with the revision's id, so nothing
  /// went.
  #[error("the repository at {} holds no commit {rev}, so nothing went", .repository.display())]
  NoCommit {
    /// The repository.
    repository: PathBuf,
    /// The revision.
    rev: Rev,
  },
  /// git could not read the repository or make the bundle, or the
  /// temporary repository could not be made or removed, so nothing went.
  #[error("cannot {what}, so nothing went: {why}")]
  Local {
    /// What the send could not do.
    what: &'static str,
    /// Why: git's words, or the system's.
    why: String,
  },
  /// A call failed: the host refused it, or the connection failed. A chunk
  /// whose answer did not come ends the send here.
  #[error(transparent)]
  Client(#[from] ClientError),
  /// The host's answer to a chunk does not follow the chunk: it does not
  /// hold the bytes to the chunk's end, or it says whole at another chunk
  /// than the last.
  #[error(
    "the host's answer to the chunk of bundle {bundle} at byte {offset} does not follow it: the chunk ends at byte {end} of {size}, and the answer gives {received} bytes held, whole {whole}"
  )]
  Receipt {
    /// The bundle.
    bundle: Sha256,
    /// Where the chunk starts.
    offset: u64,
    /// Where the chunk ends.
    end: u64,
    /// The bundle's size.
    size: u64,
    /// The bytes that the answer says the host holds.
    received: u64,
    /// Whether the answer says that the host holds the whole bundle.
    whole: bool,
  },
  /// The host took the whole bundle, and its `tree.have` then does not
  /// give the commit as held.
  #[error("the host took the whole bundle {bundle}, and it does not hold {rev}")]
  NotHeld {
    /// The bundle.
    bundle: Sha256,
    /// The revision.
    rev: Rev,
  },
}

/// Puts the commit `rev` of the git repository at `repository` into the
/// mirror of the host's project `repo`, through `client`, which has said
/// `hello`. The temporary repository is made in the system's directory for
/// temporary files.
pub fn send(
  client: &mut Client,
  repo: &RepoName,
  rev: &Rev,
  repository: &Path,
) -> Result<Sent, SendError> {
  send_in(client, repo, rev, repository, &env::temp_dir())
}

/// [`send`], with the temporary repository made in the directory
/// `scratch`, which must exist.
pub fn send_in(
  client: &mut Client,
  repo: &RepoName,
  rev: &Rev,
  repository: &Path,
  scratch: &Path,
) -> Result<Sent, SendError> {
  check_commit(repository, rev)?;
  let ancestors = ancestors(repository, rev)?;
  let mut revs = Vec::with_capacity(ancestors.len() + 1);
  revs.push(rev.clone());
  revs.extend(ancestors.iter().cloned());
  let have = TreeHave {
    repo: repo.clone(),
    revs,
  };
  let held: Held = client.call(Method::TreeHave, &have)?;
  if held.held.contains(rev) {
    return Ok(Sent { bundle: None });
  }
  let base = ancestors
    .into_iter()
    .find(|ancestor| held.held.contains(ancestor));
  let bytes = bundle(repository, rev, base.as_ref(), scratch)?;
  let digest = Sha256::of(&bytes);
  let size = put(client, repo, digest, &bytes)?;
  let check = TreeHave {
    repo: repo.clone(),
    revs: vec![rev.clone()],
  };
  let held: Held = client.call(Method::TreeHave, &check)?;
  if !held.held.contains(rev) {
    return Err(SendError::NotHeld {
      bundle: digest,
      rev: rev.clone(),
    });
  }
  Ok(Sent {
    bundle: Some(SentBundle { digest, size, base }),
  })
}

/// The distances of the first-parent ancestors that the send asks the host
/// about, for a commit whose first-parent root is `depth` commits back:
/// each power of two up to `depth`, nearest first, and `depth` itself, the
/// root. None for a root commit.
fn distances(depth: usize) -> Vec<usize> {
  let mut distances = Vec::new();
  let mut distance = 1;
  while distance <= depth {
    distances.push(distance);
    match distance.checked_mul(2) {
      Some(next) => distance = next,
      None => break,
    }
  }
  if depth > 0 && distances.last() != Some(&depth) {
    distances.push(depth);
  }
  distances
}

/// Checks that an answer follows its chunk, which ends at byte `end` of a
/// bundle of `size` bytes: the host holds the bytes to `end`, and it says
/// whole at the last chunk alone.
fn follows(
  receipt: &Receipt,
  bundle: Sha256,
  offset: u64,
  end: u64,
  size: u64,
) -> Result<(), SendError> {
  if receipt.received == end && receipt.whole == (end == size) {
    Ok(())
  } else {
    Err(SendError::Receipt {
      bundle,
      offset,
      end,
      size,
      received: receipt.received,
      whole: receipt.whole,
    })
  }
}

/// Sends the bundle in chunks of at most [`MAX_CHUNK_BYTES`], in order from
/// its start, and gives its size. A host can hold the bundle's first bytes
/// from an earlier send. Its answer to the first chunk is then
/// `chunk_out_of_order`, and the chunks go on from the byte where its copy
/// ends ([`goes_on_from`]). Each other refusal ends the send, and so does a
/// refusal of a later chunk.
fn put(
  client: &mut Client,
  repo: &RepoName,
  bundle: Sha256,
  bytes: &[u8],
) -> Result<u64, SendError> {
  let size = byte_count(bytes.len());
  if bytes.is_empty() {
    return Ok(size);
  }
  let mut offset = match chunk_at(client, repo, bundle, bytes, 0) {
    Ok(end) => end,
    Err(SendError::Client(ClientError::Refused(error))) => {
      goes_on_from(&error, bundle, size).ok_or(SendError::Client(ClientError::Refused(error)))?
    }
    Err(error) => return Err(error),
  };
  while offset < size {
    offset = chunk_at(client, repo, bundle, bytes, offset)?;
  }
  Ok(size)
}

/// Sends the chunk of the bundle that starts at byte `offset`, of at most
/// [`MAX_CHUNK_BYTES`], checks the host's answer, and gives the byte where
/// the chunk ends.
fn chunk_at(
  client: &mut Client,
  repo: &RepoName,
  bundle: Sha256,
  bytes: &[u8],
  offset: u64,
) -> Result<u64, SendError> {
  let size = byte_count(bytes.len());
  // INVARIANT: put calls this only with an offset below the bundle's size,
  // so the offset fits a usize and the cut is never empty.
  let from = usize::try_from(offset).unwrap_or(bytes.len());
  let rest = bytes.get(from..).unwrap_or_default();
  let data = rest.get(..MAX_CHUNK_BYTES).unwrap_or(rest);
  let end = offset + byte_count(data.len());
  let chunk = TreePut {
    repo: repo.clone(),
    bundle,
    size,
    offset,
    data: data.to_vec(),
  };
  let receipt: Receipt = client.call(Method::TreePut, &chunk)?;
  follows(&receipt, bundle, offset, end, size)?;
  Ok(end)
}

/// The detail of `chunk_out_of_order`, as the host sends it: the bundle, and
/// the bytes of it that the host holds from its start. It is the shape of
/// the fields of `Refusal::ChunkOutOfOrder`. The tests of [`goes_on_from`]
/// make their detail with serve's `refusal_object`, so they keep the two
/// shapes the same.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct OutOfOrder {
  bundle: Sha256,
  received: u64,
}

/// The byte that a send goes on from after `error`, the host's refusal of
/// its first chunk. It is the end of the host's copy when `error` is
/// `chunk_out_of_order` for this bundle. That end must be past the bundle's
/// start and not past its size. For each other refusal it is None, and the
/// send ends.
fn goes_on_from(error: &ErrorObject, bundle: Sha256, size: u64) -> Option<u64> {
  if error.kind() != ErrorKind::ChunkOutOfOrder {
    return None;
  }
  let copy = OutOfOrder::deserialize(error.detail()?).ok()?;
  (copy.bundle == bundle && copy.received > 0 && copy.received <= size).then_some(copy.received)
}

/// A count of bytes as the wire gives it.
fn byte_count(len: usize) -> u64 {
  u64::try_from(len).unwrap_or(u64::MAX)
}

/// Checks that the repository holds a commit whose id is `rev`. A revision
/// that names no object, or an object that is not a commit, eg a tree or a
/// tag, is the caller's error.
fn check_commit(repository: &Path, rev: &Rev) -> Result<(), SendError> {
  const WHAT: &str = "read the repository";
  let spec = format!("{rev}^{{commit}}");
  let mut command = git(repository, WHAT)?;
  command.args([
    "rev-parse",
    "--verify",
    "--quiet",
    "--end-of-options",
    spec.as_str(),
  ]);
  let output = exec(&mut command, WHAT)?;
  match output.status.code() {
    Some(0) if text(&output.stdout) == rev.as_str() => Ok(()),
    // A tag's id peels to its commit, whose id is another one. With
    // --quiet, git exits 1 for a revision that names no commit.
    Some(0 | 1) => Err(SendError::NoCommit {
      repository: repository.to_owned(),
      rev: rev.clone(),
    }),
    _ => Err(failed(WHAT, &output)),
  }
}

/// The first-parent ancestors of the commit at [`distances`], nearest
/// first.
fn ancestors(repository: &Path, rev: &Rev) -> Result<Vec<Rev>, SendError> {
  const WHAT: &str = "read the commit's history";
  let mut command = git(repository, WHAT)?;
  command.args(["rev-list", "--first-parent", rev.as_str()]);
  let out = run(&mut command, WHAT)?;
  let line_of_each = text(&out);
  let lines: Vec<&str> = line_of_each.lines().collect();
  distances(lines.len().saturating_sub(1))
    .into_iter()
    .filter_map(|distance| lines.get(distance))
    .map(|line| {
      Rev::parse(line).map_err(|error| SendError::Local {
        what: WHAT,
        why: format!("git gave {line:?}: {error}"),
      })
    })
    .collect()
}

/// The bytes of a bundle of the commit and its history less the base's, or
/// its whole history with no base. It is made in a temporary bare
/// repository in `scratch`, which is removed on each path out.
fn bundle(
  repository: &Path,
  rev: &Rev,
  base: Option<&Rev>,
  scratch: &Path,
) -> Result<Vec<u8>, SendError> {
  let objects = objects(repository)?;
  let format = object_format(repository)?;
  let temp = Temp::make(scratch)?;
  let path = temp.path().to_owned();
  let made = make_bundle(&path, &objects, &format, rev, base);
  let removed = temp.remove();
  match (made, removed) {
    (Ok(bytes), Ok(())) => Ok(bytes),
    (Ok(_), Err(left)) => Err(SendError::Local {
      what: "remove the temporary repository",
      why: format!("{}: {left}", path.display()),
    }),
    (Err(error), Ok(())) => Err(error),
    (Err(error), Err(left)) => Err(SendError::Local {
      what: "make the bundle, and remove the temporary repository",
      why: format!("{error}; and {}: {left}", path.display()),
    }),
  }
}

/// Makes the bundle in the temporary directory `temp`: a bare repository
/// whose objects come from `objects` by alternates, with [`SEND_REF`] at
/// the commit, and the bundle beside it. Gives the bundle's bytes.
fn make_bundle(
  temp: &Path,
  objects: &Path,
  format: &str,
  rev: &Rev,
  base: Option<&Rev>,
) -> Result<Vec<u8>, SendError> {
  const WHAT: &str = "make the bundle";
  let bare = temp.join("send.git");
  let file = temp.join("send.bundle");
  let mut init = git(temp, WHAT)?;
  init
    .args(["init", "--quiet", "--bare"])
    .arg(format!("--object-format={format}"))
    .arg(&bare);
  run(&mut init, WHAT)?;
  let mut alternates = objects.as_os_str().as_bytes().to_vec();
  alternates.push(b'\n');
  fs::write(bare.join("objects/info/alternates"), alternates).map_err(|error| {
    SendError::Local {
      what: "write the temporary repository's alternates",
      why: error.to_string(),
    }
  })?;
  let mut point = git(&bare, WHAT)?;
  point.args(["update-ref", SEND_REF, rev.as_str()]);
  run(&mut point, WHAT)?;
  let mut create = git(&bare, WHAT)?;
  create
    .args(["bundle", "create", "--quiet"])
    .arg(&file)
    .arg(SEND_REF);
  if let Some(base) = base {
    create.arg(format!("^{base}"));
  }
  run(&mut create, WHAT)?;
  let bytes = fs::read(&file).map_err(|error| SendError::Local {
    what: "read the bundle",
    why: error.to_string(),
  })?;
  if bytes.is_empty() {
    return Err(SendError::Local {
      what: WHAT,
      why: "git made a bundle of no bytes".to_owned(),
    });
  }
  Ok(bytes)
}

/// The objects directory of the repository's common directory, which a
/// linked worktree shares with its main repository.
fn objects(repository: &Path) -> Result<PathBuf, SendError> {
  const WHAT: &str = "find the repository's objects";
  let mut command = git(repository, WHAT)?;
  command.args(["rev-parse", "--path-format=absolute", "--git-common-dir"]);
  let out = run(&mut command, WHAT)?;
  let common = out.strip_suffix(b"\n").unwrap_or(&out);
  Ok(Path::new(OsStr::from_bytes(common)).join("objects"))
}

/// The object format of the repository: sha1 or sha256.
fn object_format(repository: &Path) -> Result<String, SendError> {
  const WHAT: &str = "read the repository's object format";
  let mut command = git(repository, WHAT)?;
  command.args(["rev-parse", "--show-object-format"]);
  Ok(text(&run(&mut command, WHAT)?))
}

/// A git command in `dir`, from the one home of git in cybrisvcs.
fn git(dir: &Path, what: &'static str) -> Result<Command, SendError> {
  workspace::git(dir).map_err(|error| SendError::Local {
    what,
    why: error.to_string(),
  })
}

/// Runs a git command to its end, and gives its exit and what it wrote.
fn exec(command: &mut Command, what: &'static str) -> Result<Output, SendError> {
  workspace::exec(command, what).map_err(|error| SendError::Local {
    what,
    why: error.to_string(),
  })
}

/// Runs a git command, and gives what it wrote on stdout. A git that exits
/// with an error gives its words on stderr.
fn run(command: &mut Command, what: &'static str) -> Result<Vec<u8>, SendError> {
  let output = exec(command, what)?;
  if output.status.success() {
    Ok(output.stdout)
  } else {
    Err(failed(what, &output))
  }
}

/// The error of a git that exited with an error.
fn failed(what: &'static str, output: &Output) -> SendError {
  SendError::Local {
    what,
    why: format!(
      "git exited with {}: {}",
      output.status,
      String::from_utf8_lossy(&output.stderr).trim_end()
    ),
  }
}

/// git's output as text, without its last newline.
fn text(out: &[u8]) -> String {
  String::from_utf8_lossy(out)
    .trim_end_matches('\n')
    .to_owned()
}

/// A directory of the send's own, for its temporary repository and its
/// bundle.
struct Temp(PathBuf);

impl Temp {
  /// Makes a new directory in `scratch`, named for this process and a
  /// count of its sends.
  fn make(scratch: &Path) -> Result<Temp, SendError> {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let count = MADE.fetch_add(1, Ordering::Relaxed);
    let path = scratch.join(format!("cybri-send-{}-{count}", std::process::id()));
    fs::create_dir(&path).map_err(|error| SendError::Local {
      what: "make the temporary repository",
      why: format!("{}: {error}", path.display()),
    })?;
    Ok(Temp(path))
  }

  /// The directory.
  fn path(&self) -> &Path {
    &self.0
  }

  /// Removes the directory and all that it holds.
  fn remove(self) -> io::Result<()> {
    fs::remove_dir_all(&self.0)
  }
}

#[cfg(test)]
mod tests;
