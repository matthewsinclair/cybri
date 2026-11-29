//! The host's mirror of each project: the commits that the host holds, and
//! the git bundles that a client sends it, a chunk at a time.
//!
//! `tree.have` says which revisions the mirror holds as commits. `tree.put`
//! takes one chunk of a bundle, which the SHA-256 of all its bytes names.
//! The rules of the chunks are pure functions of the host's transfers, over
//! a time that the caller gives ([`Transfers`]), so a test sets the clock:
//!
//! - A transfer is keyed by the caller's name, the project, and the bundle.
//!   The host's own user has the name `local`, as in a comlog, so another
//!   identity's put of the same bundle starts a transfer of its own.
//! - A first chunk from a caller that holds as many open transfers as its
//!   rights' `transfers_at_once` gets `transfers_busy`. A transfer is open
//!   until it is whole or it goes.
//! - A first chunk whose size, with the bytes that each open transfer still
//!   needs, would take the free space below the policy's floor gets
//!   `disk_low`. So transfers that are open at one time cannot each count
//!   on the same free space.
//! - The first chunk fixes the size, and a later chunk with another size
//!   gets `bundle_refused`, and the transfer goes.
//! - A chunk that does not start where the host's copy ends gets
//!   `chunk_out_of_order` with what the host holds. A repeat of the last
//!   chunk gets the answer that its first copy got, and the host writes
//!   nothing for it.
//! - A finished transfer keeps its answer, so a repeat of its last chunk
//!   gets `{received: size, whole: true}`.
//! - The host drops a transfer that takes no chunk for [`TRANSFER_IDLE`],
//!   and a finished one's answer then too. A later chunk gets
//!   `chunk_out_of_order` with `received` 0, and so does each chunk after a
//!   restart, because a restart drops each transfer.
//!
//! [`HostMirror`] does the I/O. It keeps a transfer's bytes in a part file
//! under the state directory. When it holds the whole bundle, it takes the
//! bundle in, or refuses it with its reason and keeps none of its bytes:
//!
//! 1. The SHA-256 of the bytes must be the bundle's name.
//! 2. Each commit that the bundle needs, as its header says, must be in the
//!    mirror. The host reads the header itself, so no text from git decides
//!    which commits are missing.
//! 3. `git bundle verify` must take the bundle.
//! 4. git fetches each tip, by its id, into a quarantine: a bare repository
//!    of its own beside the part file, which reads the mirror's objects as
//!    its alternate. `fetch.fsckObjects` is on, so git checks each object,
//!    and the mirror's own config cannot turn a check off.
//! 5. Only then does the mirror fetch the tips from the quarantine. So a
//!    bundle that fails a check leaves none of its bytes and none of its
//!    objects in the mirror: a fetch that git refuses can leave a part of a
//!    pack, and that part is in the quarantine, which the host removes.
//!
//! The host takes no ref name from a bundle: it fetches each tip by its id,
//! and pins it under `refs/cybri/held/<the id>`, so that no gc drops it.
//! Neither fetch runs git's maintenance, so no git process outlives a put:
//! the mirror's owner runs it. The host takes one chunk at a time. cybrid
//! makes no repository: the mirror of a project is the policy's repository
//! of it. The floor of free space is the policy's `min_free_bytes`.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::fatline::serve::Mirror;
use crate::host::admission::name_of;
use crate::host::policy::Policy;
use crate::host::system;
use crate::host::workspace::{self, Repos, WorkspaceError};
use crate::job::seal::for_each_chunk;
use crate::model::calls::Caller;
use crate::model::grant::{Widening, Widenings};
use crate::model::ids::{IdentityName, RepoName, Rev, Sha256, Sha256Hasher};
use crate::model::refusal::Refusal;
use crate::model::tree::{BundleError, Held, Receipt, TreeHave, TreePut};
use crate::model::work::Workspace;
use crate::wire::Untrusted;

/// How long the host keeps a transfer that takes no chunk, and the answer
/// of a finished transfer.
pub const TRANSFER_IDLE: Duration = Duration::from_secs(600);

/// The most bytes of a bundle's header that the host reads.
pub const HEADER_MAX: usize = 64 * 1024;

/// The refs under which the host pins each tip that it takes in.
pub const HELD_REFS: &str = "refs/cybri/held";

/// The key of a transfer: who sends it, to which project, and which bundle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
  /// The caller's name: its identity, or `local` for the host's own user.
  pub who: IdentityName,
  /// The project.
  pub repo: RepoName,
  /// The bundle, by the SHA-256 of all its bytes.
  pub bundle: Sha256,
}

/// One chunk, as the rules read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk {
  /// The size of the whole bundle, in bytes.
  pub size: u64,
  /// Where the chunk starts in the bundle.
  pub offset: u64,
  /// The chunk's length, in bytes.
  pub len: u64,
}

/// What the host does with a chunk.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
  /// Write the chunk's bytes at its offset, then answer with `receipt`. If
  /// `whole`, the host then holds each byte of the bundle, and it takes the
  /// bundle in before it answers.
  Write {
    /// The answer, unless the bundle is whole.
    receipt: Receipt,
    /// The host holds each byte of the bundle after this write.
    whole: bool,
  },
  /// Answer with this receipt, and write nothing: a repeat of the last
  /// chunk.
  Again(Receipt),
  /// Refuse the chunk. If `drop`, the transfer and its bytes go.
  Refuse {
    /// Why.
    refusal: Refusal,
    /// The transfer goes.
    drop: bool,
  },
}

/// One transfer that the host holds.
#[derive(Debug, Clone)]
struct Transfer {
  size: u64,
  received: u64,
  /// The offset and the length of the last chunk that the host took.
  last: (u64, u64),
  /// The bundle is in the mirror.
  whole: bool,
  /// When the transfer last took a chunk.
  touched: Instant,
}

/// The host's transfers, and the rules of their chunks.
#[derive(Debug)]
pub struct Transfers {
  held: BTreeMap<Key, Transfer>,
  idle: Duration,
}

impl Transfers {
  /// No transfer, with the time after which an idle transfer goes.
  pub fn new(idle: Duration) -> Transfers {
    Transfers {
      held: BTreeMap::new(),
      idle,
    }
  }

  /// Drops each transfer that has taken no chunk for the idle time, and
  /// gives their keys.
  pub fn expire(&mut self, now: Instant) -> Vec<Key> {
    let idle = self.idle;
    let gone: Vec<Key> = self
      .held
      .iter()
      .filter(|(_, transfer)| now.saturating_duration_since(transfer.touched) >= idle)
      .map(|(key, _)| key.clone())
      .collect();
    for key in &gone {
      self.held.remove(key);
    }
    gone
  }

  /// What the host does with a chunk of the transfer `key`, at `now`.
  /// `free_bytes` is the free space of the disk that holds the transfers,
  /// `floor` the free space that the policy keeps, and `most` the most
  /// transfers that the caller can hold open at one time.
  pub fn take(
    &mut self,
    key: &Key,
    chunk: Chunk,
    free_bytes: u64,
    floor: u64,
    most: u32,
    now: Instant,
  ) -> Step {
    let bundle = key.bundle;
    let Some(transfer) = self.held.get_mut(key) else {
      if chunk.offset != 0 {
        return refuse(Refusal::ChunkOutOfOrder {
          bundle,
          received: 0,
        });
      }
      let open = self.open_of(&key.who);
      if open >= most {
        return refuse(Refusal::TransfersBusy { open, most });
      }
      let need_bytes = chunk
        .size
        .saturating_add(floor)
        .saturating_add(self.still_needed());
      if free_bytes < need_bytes {
        return refuse(Refusal::DiskLow {
          free_bytes,
          need_bytes,
        });
      }
      self.held.insert(
        key.clone(),
        Transfer {
          size: chunk.size,
          received: chunk.len,
          last: (0, chunk.len),
          whole: false,
          touched: now,
        },
      );
      return Step::Write {
        receipt: Receipt {
          received: chunk.len,
          whole: false,
        },
        whole: chunk.len == chunk.size,
      };
    };
    transfer.touched = now;
    if chunk.size != transfer.size {
      let first = transfer.size;
      self.held.remove(key);
      return Step::Refuse {
        refusal: Refusal::BundleRefused {
          bundle,
          why: BundleError::SizeChanged {
            first,
            size: chunk.size,
          },
        },
        drop: true,
      };
    }
    let again = (chunk.offset, chunk.len) == transfer.last;
    if transfer.whole {
      if again {
        return Step::Again(Receipt {
          received: transfer.size,
          whole: true,
        });
      }
      return refuse(Refusal::ChunkOutOfOrder {
        bundle,
        received: transfer.size,
      });
    }
    if chunk.offset == transfer.received {
      transfer.received = transfer.received.saturating_add(chunk.len);
      transfer.last = (chunk.offset, chunk.len);
      return Step::Write {
        receipt: Receipt {
          received: transfer.received,
          whole: false,
        },
        whole: transfer.received == transfer.size,
      };
    }
    if again {
      return Step::Again(Receipt {
        received: transfer.received,
        whole: false,
      });
    }
    refuse(Refusal::ChunkOutOfOrder {
      bundle,
      received: transfer.received,
    })
  }

  /// The bundle of the transfer is in the mirror, so the transfer keeps
  /// its answer.
  pub fn finished(&mut self, key: &Key) {
    if let Some(transfer) = self.held.get_mut(key) {
      transfer.whole = true;
    }
  }

  /// The transfer goes.
  pub fn forget(&mut self, key: &Key) {
    self.held.remove(key);
  }

  /// How many transfers of the caller `who` are open: not yet whole.
  fn open_of(&self, who: &IdentityName) -> u32 {
    let open = self
      .held
      .iter()
      .filter(|(key, transfer)| key.who == *who && !transfer.whole)
      .count();
    u32::try_from(open).unwrap_or(u32::MAX)
  }

  /// The bytes that the open transfers still need, each up to its size.
  fn still_needed(&self) -> u64 {
    self
      .held
      .values()
      .filter(|transfer| !transfer.whole)
      .map(|transfer| transfer.size.saturating_sub(transfer.received))
      .fold(0, u64::saturating_add)
  }
}

/// A refusal that keeps the transfer.
fn refuse(refusal: Refusal) -> Step {
  Step::Refuse {
    refusal,
    drop: false,
  }
}

/// What a git bundle's header says: the commits that the bundle needs, and
/// its tips. The host keeps no name that the bundle gives a tip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
  /// The commits that the bundle needs.
  pub prerequisites: Vec<Rev>,
  /// The id of each tip, in the header's order.
  pub tips: Vec<Rev>,
}

/// Reads a git bundle's header: its signature line (`# v2 git bundle` or
/// `# v3 git bundle`), for v3 its capability lines (`@...`), then a line
/// for each commit that the bundle needs (`-<id> <comment>`) and for each
/// tip (`<id> <name>`), up to an empty line. `None` if the bytes do not
/// start with such a header, or it names no tip.
pub fn bundle_header(bytes: &[u8]) -> Option<Header> {
  let end = bytes.windows(2).position(|pair| pair == b"\n\n")?;
  let text = std::str::from_utf8(bytes.get(..end)?).ok()?;
  let mut lines = text.split('\n');
  let v3 = match lines.next()? {
    "# v2 git bundle" => false,
    "# v3 git bundle" => true,
    _ => return None,
  };
  let mut header = Header {
    prerequisites: Vec::new(),
    tips: Vec::new(),
  };
  for line in lines {
    if v3 && line.starts_with('@') {
      continue;
    }
    if let Some(needed) = line.strip_prefix('-') {
      let id = needed.split(' ').next()?;
      header.prerequisites.push(Rev::parse(id).ok()?);
      continue;
    }
    let (id, name) = line.split_once(' ')?;
    if name.is_empty() {
      return None;
    }
    header.tips.push(Rev::parse(id).ok()?);
  }
  (!header.tips.is_empty()).then_some(header)
}

/// The host's mirrors: it answers `tree.have` and `tree.put` for each
/// project of its policy.
pub struct HostMirror {
  policy: Policy,
  repos: Repos,
  staging: PathBuf,
  transfers: Mutex<Transfers>,
}

/// Why the host could not take a whole bundle in.
enum TakeIn {
  /// The bundle fails a check.
  Refused(BundleError),
  /// The host failed.
  Host(String),
}

impl HostMirror {
  /// The mirrors of the policy's projects, at `repos`, with each transfer's
  /// bytes under `staging`. It empties `staging`, because a restart drops
  /// each transfer, so `staging` is a directory that only this host uses.
  pub fn open(policy: Policy, repos: Repos, staging: &Path) -> io::Result<Self> {
    remove_tree(staging)?;
    fs::create_dir_all(staging)?;
    let staging = fs::canonicalize(staging)?;
    Ok(Self {
      policy,
      repos,
      staging,
      transfers: Mutex::new(Transfers::new(TRANSFER_IDLE)),
    })
  }

  /// Says if the mirror of `repo` holds `rev` as a commit.
  fn holds(&self, repo: &RepoName, rev: &Rev) -> Result<bool, Refusal> {
    let ws = Workspace {
      repo: repo.clone(),
      rev: rev.clone(),
    };
    match workspace::check(&self.repos, &ws) {
      Ok(()) => Ok(true),
      Err(WorkspaceError::RevMissing { .. }) => Ok(false),
      Err(WorkspaceError::RepoUnknown { repo }) => Err(Refusal::RepoUnknown { repo }),
      Err(other) => Err(Refusal::internal(other)),
    }
  }

  /// The part file of a transfer.
  fn part(&self, key: &Key) -> PathBuf {
    self
      .staging
      .join(key.who.as_str())
      .join(key.repo.as_str())
      .join(format!("{}.part", key.bundle))
  }

  /// Removes the part file of each transfer, if it is there.
  fn remove_parts(&self, keys: &[Key]) -> Result<(), Refusal> {
    for key in keys {
      match fs::remove_file(self.part(key)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
          return Err(Refusal::internal(error));
        }
        _ => {}
      }
    }
    Ok(())
  }

  /// Takes the whole bundle in the part file into the mirror of `key`'s
  /// project, or says why not.
  fn take_in(&self, key: &Key, part: &Path) -> Result<(), TakeIn> {
    let host = |error: &dyn std::fmt::Display| TakeIn::Host(error.to_string());
    let mut hasher = Sha256Hasher::default();
    for_each_chunk(part, |chunk| hasher.update(chunk)).map_err(|error| host(&error))?;
    if hasher.finish() != key.bundle {
      return Err(TakeIn::Refused(BundleError::NotItsDigest));
    }
    let head = read_head(part).map_err(|error| host(&error))?;
    let Some(header) = bundle_header(&head) else {
      return Err(TakeIn::Refused(BundleError::NotABundle {
        what: Untrusted::from_text("the bytes do not start with a git bundle's header"),
      }));
    };
    let mut missing = Vec::new();
    for rev in &header.prerequisites {
      if !self.holds(&key.repo, rev).map_err(|error| host(&error))? {
        missing.push(rev.clone());
      }
    }
    if !missing.is_empty() {
      return Err(TakeIn::Refused(BundleError::MissingBase { revs: missing }));
    }
    let mirror = self.repos.path(&key.repo).map_err(|error| host(&error))?;
    let mut verify = workspace::git(mirror).map_err(|error| host(&error))?;
    verify.args(["bundle", "verify"]).arg(part);
    if let Some(said) = refused(&mut verify, "verify the bundle")? {
      return Err(TakeIn::Refused(BundleError::NotABundle { what: said }));
    }
    let quarantine = part.with_extension("git");
    let taken = quarantined(mirror, &quarantine, part, &header.tips);
    let removed = remove_tree(&quarantine).map_err(|error| host(&error));
    taken.and(removed)
  }
}

/// The options of each fetch: git checks each object that it fetches, and
/// runs none of its maintenance.
const FETCH: [&str; 7] = [
  "-c",
  "fetch.fsckObjects=true",
  "fetch",
  "--no-tags",
  "--no-write-fetch-head",
  "--no-auto-maintenance",
  "--quiet",
];

/// Takes the bundle's tips into the mirror through the quarantine, as the
/// module says.
fn quarantined(mirror: &Path, quarantine: &Path, part: &Path, tips: &[Rev]) -> Result<(), TakeIn> {
  let host = |error: &dyn std::fmt::Display| TakeIn::Host(error.to_string());
  let objects = git_text(
    mirror,
    &[
      "rev-parse",
      "--path-format=absolute",
      "--git-path",
      "objects",
    ],
    "find the objects of the mirror",
  )?;
  let staging = quarantine.parent().unwrap_or(quarantine);
  let mut init = workspace::git(staging).map_err(|error| host(&error))?;
  init.args(["init", "--quiet", "--bare"]).arg(quarantine);
  git_runs(&mut init, "make the quarantine")?;
  let alternates = quarantine.join("objects").join("info").join("alternates");
  fs::write(&alternates, format!("{objects}\n")).map_err(|error| host(&error))?;

  let mut fetch = workspace::git(quarantine).map_err(|error| host(&error))?;
  fetch.args(FETCH).arg(part);
  let mut pinned = Vec::new();
  for rev in tips {
    if !pinned.contains(rev) {
      fetch.arg(format!("+{rev}:{HELD_REFS}/{rev}"));
      pinned.push(rev.clone());
    }
  }
  if let Some(said) = refused(&mut fetch, "fetch the bundle")? {
    return Err(TakeIn::Refused(BundleError::NotABundle { what: said }));
  }

  let mut take = workspace::git(mirror).map_err(|error| host(&error))?;
  take
    .args(FETCH)
    .arg(quarantine)
    .arg(format!("+{HELD_REFS}/*:{HELD_REFS}/*"));
  git_runs(&mut take, "take the checked bundle into the mirror")
}

/// Runs git to its end, and gives what git said if it exits with an error.
fn refused(command: &mut Command, what: &'static str) -> Result<Option<Untrusted>, TakeIn> {
  let output = workspace::exec(command, what).map_err(|error| TakeIn::Host(error.to_string()))?;
  if output.status.success() {
    Ok(None)
  } else {
    Ok(Some(Untrusted::from_bytes(&output.stderr)))
  }
}

/// Runs git, whose failure is the host's own.
fn git_runs(command: &mut Command, what: &'static str) -> Result<(), TakeIn> {
  git_out(command, what).map(drop)
}

/// Runs git in `dir` with `args`, whose failure is the host's own, and
/// gives its stdout as one line of text.
fn git_text(dir: &Path, args: &[&str], what: &'static str) -> Result<String, TakeIn> {
  let mut command = workspace::git(dir).map_err(|error| TakeIn::Host(error.to_string()))?;
  command.args(args);
  let stdout = git_out(&mut command, what)?;
  let text = String::from_utf8(stdout).map_err(|error| TakeIn::Host(error.to_string()))?;
  Ok(text.trim_end_matches('\n').to_owned())
}

/// Runs git, whose failure is the host's own, and gives its stdout.
fn git_out(command: &mut Command, what: &'static str) -> Result<Vec<u8>, TakeIn> {
  let output = workspace::exec(command, what).map_err(|error| TakeIn::Host(error.to_string()))?;
  if output.status.success() {
    Ok(output.stdout)
  } else {
    Err(TakeIn::Host(format!(
      "git cannot {what}: {}",
      String::from_utf8_lossy(&output.stderr).trim_end()
    )))
  }
}

/// Removes the directory at `path` and all that it holds, if it is there.
fn remove_tree(path: &Path) -> io::Result<()> {
  match fs::remove_dir_all(path) {
    Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
    _ => Ok(()),
  }
}

/// The first bytes of a file, at most [`HEADER_MAX`].
fn read_head(path: &Path) -> io::Result<Vec<u8>> {
  let mut head = Vec::new();
  fs::File::open(path)?
    .take(u64::try_from(HEADER_MAX).unwrap_or(u64::MAX))
    .read_to_end(&mut head)?;
  Ok(head)
}

/// Writes a chunk's bytes at their offset in the part file. The first chunk
/// of a transfer starts the file again.
fn write_at(path: &Path, offset: u64, data: &[u8]) -> io::Result<()> {
  if let Some(dir) = path.parent() {
    fs::create_dir_all(dir)?;
  }
  let mut file = OpenOptions::new()
    .create(true)
    .write(true)
    .truncate(offset == 0)
    .open(path)?;
  file.seek(SeekFrom::Start(offset))?;
  file.write_all(data)
}

impl Mirror for HostMirror {
  fn have(&self, caller: &Caller, have: TreeHave) -> Result<Held, Refusal> {
    self.policy.reach(caller, &have.repo)?;
    let mut held = Vec::new();
    for rev in have.revs {
      if self.holds(&have.repo, &rev)? {
        held.push(rev);
      }
    }
    Ok(Held { held })
  }

  fn put(&self, caller: &Caller, put: TreePut) -> Result<Receipt, Refusal> {
    self.policy.reach(caller, &put.repo)?;
    let key = Key {
      who: name_of(caller).map_err(Refusal::internal)?,
      repo: put.repo.clone(),
      bundle: put.bundle,
    };
    let chunk = Chunk {
      size: put.size,
      offset: put.offset,
      len: u64::try_from(put.data.len()).unwrap_or(u64::MAX),
    };
    let mut transfers = self
      .transfers
      .lock()
      .unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    let gone = transfers.expire(now);
    self.remove_parts(&gone)?;
    let free = system::disk(&self.staging)
      .map_err(Refusal::internal)?
      .free_bytes;
    let most = self
      .policy
      .rights(caller)
      .ok_or_else(|| Refusal::NotAllowed {
        widenings: Widenings(vec![Widening::Repo]),
      })?
      .transfers_at_once;
    match transfers.take(&key, chunk, free, self.policy.min_free_bytes, most, now) {
      Step::Again(receipt) => Ok(receipt),
      Step::Refuse { refusal, drop } => {
        if drop {
          self.remove_parts(std::slice::from_ref(&key))?;
        }
        Err(refusal)
      }
      Step::Write { receipt, whole } => {
        let part = self.part(&key);
        if let Err(error) = write_at(&part, put.offset, &put.data) {
          transfers.forget(&key);
          self.remove_parts(std::slice::from_ref(&key))?;
          return Err(Refusal::internal(error));
        }
        if !whole {
          return Ok(receipt);
        }
        let taken = self.take_in(&key, &part);
        self.remove_parts(std::slice::from_ref(&key))?;
        match taken {
          Ok(()) => {
            transfers.finished(&key);
            Ok(Receipt {
              received: put.size,
              whole: true,
            })
          }
          Err(TakeIn::Refused(why)) => {
            transfers.forget(&key);
            Err(Refusal::BundleRefused {
              bundle: put.bundle,
              why,
            })
          }
          Err(TakeIn::Host(what)) => {
            transfers.forget(&key);
            Err(Refusal::internal(what))
          }
        }
      }
    }
  }
}

#[cfg(test)]
mod tests;
