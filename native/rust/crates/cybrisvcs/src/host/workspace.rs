//! The workspace of a job: a git repository of its own, with HEAD detached
//! at the job's revision, made from the host's repository of the project.
//!
//! cybrid checks the workspace of a job at each submit, makes it before the
//! job starts, and removes it after the job. The module never chooses a
//! path: the host gives `at`, and the module writes nothing outside it.
//!
//! A workspace is a local clone, by a plain path: git hard links the object
//! files where the file system allows, and copies them where it does not.
//! The clone has no remote, no ref, and no alternates, so it needs nothing
//! from the host's repository after the make. A commit, a branch, a tag, a
//! config change, a gc, a fetch, or a push in the workspace changes nothing
//! in the host's repository. That holds against git commands. It does not
//! hold against a task that writes the host's files by their paths, because
//! a task runs as the host's user.
//!
//! make marks each workspace: its config gives `cybri.workspace` as `true`.
//! remove takes away only a tree with that mark, so it refuses the host's
//! own repository and any other checkout.
//!
//! Each git command here reads only the repository's own config: no system
//! or global config file, no user attributes file, no template directory,
//! and no `GIT_` variable from cybrid's environment. No command looks for a
//! repository above the path that it is given.
//!
//! Each git command has a fixed identity of Cybri's own, for its author and
//! for its committer, so git asks the system for no user's name or address.
//! With no identity, git asks the resolver for the host's full name in each
//! command that writes a reflog entry, eg the clone and the checkout of a
//! make, and that lookup can take seconds.

use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output};

use crate::model::ids::{RepoName, Rev};
use crate::model::work::Workspace;

/// The repositories that this host holds, by project. cybrid makes it from
/// its policy. The module never reads a policy or a config file itself.
#[derive(Debug, Clone)]
pub struct Repos {
  repos: BTreeMap<RepoName, PathBuf>,
}

impl Repos {
  /// The repositories: for each project, the path of its repository on this
  /// host.
  pub fn new(repos: BTreeMap<RepoName, PathBuf>) -> Self {
    Self { repos }
  }

  /// The path of the repository of `repo`.
  pub(crate) fn path(&self, repo: &RepoName) -> Result<&Path, WorkspaceError> {
    self
      .repos
      .get(repo)
      .map(PathBuf::as_path)
      .ok_or_else(|| WorkspaceError::RepoUnknown {
        repo: repo.to_owned(),
      })
  }
}

/// Says if the host holds `ws.rev` as a commit in `ws.repo`'s repository.
/// Admission calls it at each submit. It makes nothing.
pub fn check(repos: &Repos, ws: &Workspace) -> Result<(), WorkspaceError> {
  let repo = repos.path(&ws.repo)?;
  let peeled = format!("{}^{{commit}}", ws.rev);
  let mut command = git(repo)?;
  command.args(["rev-parse", "--verify", "--quiet", peeled.as_str()]);
  let output = exec(&mut command, "check the revision")?;
  // Exit 1 is git's answer that the id names no commit: no object has the
  // id, or the object is a tree, a blob, or a tag. A tag's id peels to the
  // id of its commit, which is not the revision.
  let named = output.stdout.trim_ascii_end() == ws.rev.as_str().as_bytes();
  match output.status.code() {
    Some(0) if named => Ok(()),
    Some(0 | 1) => Err(WorkspaceError::RevMissing {
      repo: ws.repo.clone(),
      rev: ws.rev.clone(),
    }),
    _ => Err(git_failed("check the revision", &output)),
  }
}

/// Makes the workspace of `ws` at `at`, which must not exist. The host
/// calls it after admission and before it starts the job.
///
/// The parent of `at` must exist, because the module writes nothing outside
/// `at`. make checks the revision first, so a revision that the repository
/// no longer holds makes nothing. A make that fails removes what it made.
pub fn make(repos: &Repos, ws: &Workspace, at: &Path) -> Result<(), WorkspaceError> {
  check(repos, ws)?;
  let repo = repos.path(&ws.repo)?;
  fs::create_dir(at).map_err(|source| match source.kind() {
    io::ErrorKind::AlreadyExists => WorkspaceError::Exists { at: at.to_owned() },
    _ => WorkspaceError::Io {
      what: "make the workspace's directory",
      source,
    },
  })?;
  fill(repo, &ws.rev, at).map_err(|failure| unclean(at, failure, fs::remove_dir_all(at)))
}

/// Removes the workspace at `at`. Nothing at `at` is no error.
///
/// A workspace here is a directory, and not a link, with a `.git` directory
/// in it, and its config gives the mark that make sets. A clone that
/// stopped half-way has the mark once git has written its config. remove
/// also takes away an empty directory, which a make that stopped before
/// git wrote `.git` leaves. So after a restart, the host can make the
/// workspace again. remove refuses each other path, eg the host's own
/// repository or any other checkout, so a wrong path loses no tree but a
/// workspace. It takes `.git` last, so a second remove can end a remove
/// that stopped part-way.
pub fn remove(at: &Path) -> Result<(), WorkspaceError> {
  let Some(kind) = file_type(at)? else {
    return Ok(());
  };
  if !kind.is_dir() {
    return Err(WorkspaceError::NotAWorkspace { at: at.to_owned() });
  }
  let dot_git = file_type(&at.join(".git"))?;
  if dot_git.is_some_and(|found| found.is_dir()) && marked(at)? {
    return clear(at).map_err(|source| WorkspaceError::Io {
      what: "remove the workspace",
      source,
    });
  }
  // remove_dir refuses a directory that is not empty.
  fs::remove_dir(at).map_err(|source| match source.kind() {
    io::ErrorKind::DirectoryNotEmpty => WorkspaceError::NotAWorkspace { at: at.to_owned() },
    _ => WorkspaceError::Io {
      what: "remove an empty directory",
      source,
    },
  })
}

/// Why a workspace cannot be checked, made, or removed.
#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
  /// The host holds no repository for the project. On the wire:
  /// `repo_unknown`.
  #[error("the host holds no repository for the project {repo}")]
  RepoUnknown {
    /// The project.
    repo: RepoName,
  },
  /// The repository does not hold the revision as a commit. On the wire:
  /// `rev_missing`.
  #[error("the repository of {repo} does not hold {rev} as a commit")]
  RevMissing {
    /// The project.
    repo: RepoName,
    /// The revision.
    rev: Rev,
  },
  /// Something is at `at` already.
  #[error("something is at {at} already")]
  Exists {
    /// Where the workspace was to be.
    at: PathBuf,
  },
  /// `remove` was given a path that is neither a workspace nor an empty
  /// directory.
  #[error("{at} is not a workspace")]
  NotAWorkspace {
    /// The path.
    at: PathBuf,
  },
  /// git refused. The job's tasks end as `HostFault::Workspace`.
  #[error("git could not {what} ({status}): {stderr}")]
  Git {
    /// What git was to do.
    what: &'static str,
    /// The exit of git.
    status: ExitStatus,
    /// What git wrote to its stderr.
    stderr: String,
  },
  /// A read or a write failed. The job's tasks end as
  /// `HostFault::Workspace`.
  #[error("cannot {what}: {source}")]
  Io {
    /// What was to be done.
    what: &'static str,
    /// Why it failed.
    #[source]
    source: io::Error,
  },
  /// A make failed, and the removal of what it made failed too, so
  /// something is still at `at`. The host ends the job's tasks as
  /// `HostFault::Workspace`, and it makes no second workspace at `at`.
  #[error("a make failed ({make}), and something is still at {at}: {remove}")]
  Unclean {
    /// Where the workspace was to be.
    at: PathBuf,
    /// Why the make failed.
    make: Box<WorkspaceError>,
    /// Why the removal of what the make made failed.
    remove: io::Error,
  },
}

/// Clones the repository at `repo` into the empty directory `at`, detaches
/// HEAD at `rev`, and deletes each ref of the clone.
fn fill(repo: &Path, rev: &Rev, at: &Path) -> Result<(), WorkspaceError> {
  // A plain path, with no --local: git hard links the object files, and
  // copies them where a hard link fails. With --local, a failed hard link
  // stops the clone. An empty --template puts no hooks in the clone. git
  // writes the mark in the clone's config just after its init, before the
  // fetch.
  let mut clone = git_command(env::vars_os(), repo)?;
  let mark = format!("--config={MARK}={MARKED}");
  clone.args(CLONE).arg(mark).arg("--").arg(repo).arg(at);
  run(&mut clone, "clone the repository")?;
  git_in(at, &["remote", "remove", "origin"], "remove the remote")?;
  let detach = ["checkout", "--quiet", "--detach", rev.as_str()];
  git_in(at, &detach, "detach HEAD at the revision")?;
  let list = ["for-each-ref", "--format=%(refname)"];
  let refs = git_in(at, &list, "list the refs")?;
  for name in refs.split(|&byte| byte == b'\n') {
    if name.is_empty() {
      continue;
    }
    let mut delete = git(at)?;
    delete.args(["update-ref", "-d"]);
    delete.arg(OsStr::from_bytes(name));
    run(&mut delete, "delete a ref")?;
  }
  Ok(())
}

/// The arguments of the clone, before its mark and its two paths.
const CLONE: [&str; 5] = [
  "clone",
  "--quiet",
  "--no-checkout",
  "--no-tags",
  "--template=",
];

/// The key of the mark that make sets in the config of each workspace.
const MARK: &str = "cybri.workspace";

/// The value of the mark.
const MARKED: &str = "true";

/// The name of the fixed identity of each git command: Cybri's own.
const IDENTITY_NAME: &str = "cybrid";

/// The address of the fixed identity. Its domain, `invalid`, is reserved
/// (RFC 2606), so the address is no one's.
const IDENTITY_EMAIL: &str = "cybrid@invalid";

/// The fixed identity of each git command, by git's variables, for its
/// author and for its committer. git takes it for each reflog entry, each
/// commit, and each tag.
const IDENTITY: [(&str, &str); 4] = [
  ("GIT_AUTHOR_NAME", IDENTITY_NAME),
  ("GIT_AUTHOR_EMAIL", IDENTITY_EMAIL),
  ("GIT_COMMITTER_NAME", IDENTITY_NAME),
  ("GIT_COMMITTER_EMAIL", IDENTITY_EMAIL),
];

/// The error of a make that failed with `failure`, after it tried to remove
/// what it made: the failure itself when the removal worked, or else
/// [`WorkspaceError::Unclean`].
fn unclean(at: &Path, failure: WorkspaceError, removed: io::Result<()>) -> WorkspaceError {
  match removed {
    Ok(()) => failure,
    Err(remove) => WorkspaceError::Unclean {
      at: at.to_owned(),
      make: Box::new(failure),
      remove,
    },
  }
}

/// Removes the workspace at `at`: each entry but `.git` first, then `.git`,
/// then `at` itself. A removal that stops part-way keeps `.git`, so a
/// second remove still knows `at` as a workspace. It follows no link.
fn clear(at: &Path) -> io::Result<()> {
  for entry in fs::read_dir(at)? {
    let entry = entry?;
    if entry.file_name() == ".git" {
      continue;
    }
    if entry.file_type()?.is_dir() {
      fs::remove_dir_all(entry.path())?;
    } else {
      fs::remove_file(entry.path())?;
    }
  }
  fs::remove_dir_all(at.join(".git"))?;
  fs::remove_dir(at)
}

/// Whether the config of the repository at `at` gives the mark that make
/// sets. git exits with 1 when the config has no such key, or when the
/// file is missing.
fn marked(at: &Path) -> Result<bool, WorkspaceError> {
  let what = "read the mark of a workspace";
  let mut command = git(at)?;
  command.args(["config", "--file", ".git/config", "--get", MARK]);
  let output = exec(&mut command, what)?;
  match output.status.code() {
    Some(0) => Ok(output.stdout.trim_ascii_end() == MARKED.as_bytes()),
    Some(1) => Ok(false),
    _ => Err(git_failed(what, &output)),
  }
}

/// The type of the file at `path`, read without following a link, or `None`
/// when nothing is there.
fn file_type(path: &Path) -> Result<Option<fs::FileType>, WorkspaceError> {
  match fs::symlink_metadata(path) {
    Ok(metadata) => Ok(Some(metadata.file_type())),
    Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(None),
    Err(source) => Err(WorkspaceError::Io {
      what: "read a path of the workspace",
      source,
    }),
  }
}

/// A git command on the repository at `repo`, with only the repository's
/// own config: no system or global config file, no user attributes file,
/// and no `GIT_` variable from `inherited`, the environment that cybrid
/// passes on. It has the fixed identity of Cybri's own, which takes the
/// place of an identity in `inherited`. It never looks for a repository
/// above `repo`. git ignores a ceiling that is not absolute, so the path is
/// made absolute first.
fn git_command<I>(inherited: I, repo: &Path) -> Result<Command, WorkspaceError>
where
  I: IntoIterator<Item = (OsString, OsString)>,
{
  let repo = std::path::absolute(repo).map_err(|source| WorkspaceError::Io {
    what: "make the path of a repository absolute",
    source,
  })?;
  let mut command = Command::new("git");
  for (name, _) in inherited {
    if name.as_encoded_bytes().starts_with(b"GIT_") {
      command.env_remove(name);
    }
  }
  command
    .envs(IDENTITY)
    .env("GIT_CONFIG_NOSYSTEM", "1")
    .env("GIT_CONFIG_GLOBAL", "/dev/null")
    .args(["-c", "core.attributesFile=/dev/null"]);
  if let Some(parent) = repo.parent() {
    command.env("GIT_CEILING_DIRECTORIES", parent);
  }
  Ok(command)
}

/// A git command that runs in the repository at `dir`.
pub(crate) fn git(dir: &Path) -> Result<Command, WorkspaceError> {
  let mut command = git_command(env::vars_os(), dir)?;
  command.arg("-C").arg(dir);
  Ok(command)
}

/// Runs git in the workspace at `at` with `args`, and gives its stdout.
fn git_in(at: &Path, args: &[&str], what: &'static str) -> Result<Vec<u8>, WorkspaceError> {
  run(git(at)?.args(args), what)
}

/// Runs a git command, and gives what it wrote to its stdout. A git that
/// exits with an error gives [`WorkspaceError::Git`]. This is the one place
/// where the host runs git to its end and judges its exit: each part of the
/// host that runs git calls it, and maps the error to its own.
pub(crate) fn run(command: &mut Command, what: &'static str) -> Result<Vec<u8>, WorkspaceError> {
  let output = exec(command, what)?;
  stdout_of(what, output)
}

/// What a git that ran to its end wrote to its stdout, or
/// [`WorkspaceError::Git`] if it exited with an error. [`run`] calls it, and
/// so does a caller that feeds git's stdin itself.
pub(crate) fn stdout_of(what: &'static str, output: Output) -> Result<Vec<u8>, WorkspaceError> {
  if output.status.success() {
    Ok(output.stdout)
  } else {
    Err(git_failed(what, &output))
  }
}

/// Runs a git command to its end, and gives its exit and what it wrote. A
/// caller that reads one of git's own exit codes as an answer calls it, as
/// [`check`] does, and gives each other exit to [`git_failed`].
pub(crate) fn exec(command: &mut Command, what: &'static str) -> Result<Output, WorkspaceError> {
  command
    .output()
    .map_err(|source| WorkspaceError::Io { what, source })
}

/// The error of a git that exited with an error, with what git wrote to its
/// stderr, less the blanks at its end.
fn git_failed(what: &'static str, output: &Output) -> WorkspaceError {
  WorkspaceError::Git {
    what,
    status: output.status,
    stderr: String::from_utf8_lossy(&output.stderr)
      .trim_end()
      .to_owned(),
  }
}

/// Runs git with `args` in the repository at `dir`, as the host runs it,
/// and gives its stdout without its last newline: the one git of the tests'
/// repositories, in this crate and in cybrid's. Another crate's tests have
/// it through the feature `testing`, which only a dev-dependency turns on.
#[cfg(any(test, feature = "testing"))]
pub fn git_text(dir: &Path, args: &[&str]) -> Result<String, WorkspaceError> {
  let stdout = git_in(dir, args, "do what a test asks")?;
  let text = String::from_utf8(stdout).map_err(|error| WorkspaceError::Io {
    what: "read a test's git output as text",
    source: io::Error::new(io::ErrorKind::InvalidData, error),
  })?;
  Ok(text.trim_end().to_owned())
}

/// Commits what is staged in the repository at `repo` with `message`, and
/// gives the commit: the one commit step of the tests' repositories, in
/// this crate and in cybrid's.
#[cfg(any(test, feature = "testing"))]
pub fn commit_staged(repo: &Path, message: &str) -> Result<Rev, WorkspaceError> {
  git_text(repo, &["commit", "--quiet", "--message", message])?;
  let head = git_text(repo, &["rev-parse", "HEAD"])?;
  Rev::parse(&head).map_err(|error| WorkspaceError::Io {
    what: "read the id of a test's commit",
    source: io::Error::new(io::ErrorKind::InvalidData, error),
  })
}

#[cfg(test)]
mod tests;
