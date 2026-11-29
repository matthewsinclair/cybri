//! `AT-6d8969c5.1` / `AC-6d8969c5.1`: the tests of the workspace of a job.
//! Each test that runs git does so in a directory of its own. A host's
//! repository there has two commits after git init: the first adds `a`,
//! and the second adds `b`. Each expected id, file, and ref comes from
//! git's own answer about that repository.
//!
//! The tests that are parts of the acceptance test AT-9a3c7dc3.3, for
//! AC-9a3c7dc3.3, say so: each git command has a fixed identity of Cybri's
//! own, and an identity that cybrid inherits is not read.

use std::assert_matches;
use std::os::unix::fs::{PermissionsExt, symlink};

use crate::job::testdir::{TestDir, commit, git_ok};

use super::*;

/// The project of each test.
fn project() -> RepoName {
  RepoName::parse("devbin").unwrap()
}

/// A revision, from its id.
fn rev(id: &str) -> Rev {
  Rev::parse(id).unwrap()
}

/// The workspace of the project at `rev`.
fn at_rev(rev: &Rev) -> Workspace {
  Workspace {
    repo: project(),
    rev: rev.clone(),
  }
}

/// Whether git in `dir` exits with 0.
fn git_says_yes(dir: &Path, args: &[&str]) -> bool {
  let output = git(dir).unwrap().args(args).output().unwrap();
  output.status.success()
}

/// The exit code of a command, and its stdout without its last newline.
fn answer(command: &mut Command) -> (Option<i32>, String) {
  let output = command.output().unwrap();
  let stdout = String::from_utf8(output.stdout).unwrap();
  (output.status.code(), stdout.trim_end().to_owned())
}

/// The names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
  let mut names: Vec<String> = fs::read_dir(dir)
    .unwrap()
    .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
    .collect();
  names.sort();
  names
}

/// Whether nothing is at `path`, not even a link. An error other than
/// NotFound fails the test, so a path that cannot be read is never read as
/// missing.
fn nothing_at(path: &Path) -> bool {
  match fs::symlink_metadata(path) {
    Ok(_) => false,
    Err(error) => {
      let kind = error.kind();
      assert_eq!(kind, io::ErrorKind::NotFound, "{}", path.display());
      true
    }
  }
}

/// Every file under `dir`, by its path, with its bytes.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
  let mut files = BTreeMap::new();
  let mut dirs = vec![dir.to_owned()];
  while let Some(next) = dirs.pop() {
    for entry in fs::read_dir(next).unwrap() {
      let path = entry.unwrap().path();
      if path.is_dir() {
        dirs.push(path);
      } else {
        let bytes = fs::read(&path).unwrap();
        files.insert(path, bytes);
      }
    }
  }
  files
}

/// A host's repository with two commits, in a directory of its own.
struct Host {
  dir: TestDir,
  repo: PathBuf,
  first: Rev,
  second: Rev,
}

impl Host {
  /// The repository, for the test named.
  fn new(name: &str) -> Self {
    let dir = TestDir::new(name);
    git_ok(dir.path(), &["init", "--quiet", "-b", "main", "host"]);
    let repo = dir.path().join("host");
    let first = commit(&repo, "a");
    let second = commit(&repo, "b");
    Self {
      dir,
      repo,
      first,
      second,
    }
  }

  /// The host's repositories: this one, for the project.
  fn repos(&self) -> Repos {
    Repos::new(BTreeMap::from([(project(), self.repo.clone())]))
  }

  /// A path for a workspace, in a job's directory that exists.
  fn at(&self) -> PathBuf {
    let job = self.dir.path().join("job");
    fs::create_dir_all(&job).unwrap();
    job.join("workspace")
  }
}

#[test]
fn check_holds_a_commit_and_no_other_id() {
  let host = Host::new("workspace-check");
  let repos = host.repos();
  check(&repos, &at_rev(&host.first)).unwrap();
  check(&repos, &at_rev(&host.second)).unwrap();
  // An id that no object of the repository has: git computes it from a
  // file outside the repository, and writes nothing.
  let outside = host.dir.path().join("outside");
  fs::write(&outside, "not in the repository\n").unwrap();
  let path = outside.to_str().unwrap();
  let missing = rev(&git_ok(&host.repo, &["hash-object", path]));
  let tree = rev(&git_ok(&host.repo, &["rev-parse", "HEAD^{tree}"]));
  let blob = rev(&git_ok(&host.repo, &["rev-parse", "HEAD:a"]));
  let annotate = ["tag", "-a", "-m", "t", "t", host.first.as_str()];
  git_ok(&host.repo, &annotate);
  let tag = rev(&git_ok(&host.repo, &["rev-parse", "t"]));
  for id in [missing, tree, blob, tag] {
    assert_matches!(
      check(&repos, &at_rev(&id)),
      Err(WorkspaceError::RevMissing { repo, rev }) if repo == project() && rev == id,
      "{id}"
    );
  }
}

#[test]
fn check_and_make_refuse_a_project_that_the_host_does_not_hold() {
  let host = Host::new("workspace-unknown");
  let repos = Repos::new(BTreeMap::new());
  let ws = at_rev(&host.first);
  assert_matches!(
    check(&repos, &ws),
    Err(WorkspaceError::RepoUnknown { repo }) if repo == project()
  );
  let at = host.at();
  assert_matches!(
    make(&repos, &ws, &at),
    Err(WorkspaceError::RepoUnknown { .. })
  );
  assert!(nothing_at(&at), "make made {}", at.display());
}

#[test]
fn no_command_uses_a_repository_above_the_path_that_it_is_given() {
  let host = Host::new("workspace-ceiling");
  let inner = host.repo.join("inner");
  fs::create_dir(&inner).unwrap();
  let repos = Repos::new(BTreeMap::from([(project(), inner)]));
  let ws = at_rev(&host.first);
  assert_matches!(check(&repos, &ws), Err(WorkspaceError::Git { .. }));
  let at = host.at();
  assert_matches!(make(&repos, &ws, &at), Err(WorkspaceError::Git { .. }));
  assert!(nothing_at(&at), "make made {}", at.display());
}

#[test]
fn make_gives_a_repository_of_its_own_at_the_revision() {
  let host = Host::new("workspace-make");
  let at = host.at();
  make(&host.repos(), &at_rev(&host.first), &at).unwrap();
  // Rule 1: the job's directory gains the workspace, and nothing else.
  assert_eq!(names(at.parent().unwrap()), ["workspace"]);
  // Rule 2: HEAD is detached at the revision, and the tree is clean.
  assert_eq!(git_ok(&at, &["rev-parse", "HEAD"]), host.first.as_str());
  let attached = git_says_yes(&at, &["symbolic-ref", "--quiet", "HEAD"]);
  assert!(!attached, "HEAD is not detached");
  assert_eq!(git_ok(&at, &["status", "--porcelain"]), "");
  // The files of the commit, and no other file.
  let list = ["ls-tree", "-r", "--name-only", host.first.as_str()];
  let mut want: Vec<String> = git_ok(&host.repo, &list)
    .lines()
    .map(str::to_owned)
    .collect();
  want.push(".git".to_owned());
  want.sort();
  assert_eq!(names(&at), want);
  assert_eq!(fs::read_to_string(at.join("a")).unwrap(), "a\n");
  // Rules 2, 3, and 6: a repository of its own, with no ref, no remote, no
  // alternates, and no hooks.
  assert!(at.join(".git").is_dir());
  assert_eq!(git_ok(&at, &["for-each-ref"]), "");
  assert_eq!(git_ok(&at, &["remote"]), "");
  assert!(nothing_at(&at.join(".git/objects/info/alternates")));
  assert!(nothing_at(&at.join(".git/hooks")));
  // Rule 7: the mark that remove looks for.
  assert_eq!(git_ok(&at, &["config", "--get", MARK]), MARKED);
}

#[test]
fn the_workspace_needs_nothing_from_the_hosts_repository_after_the_make() {
  let host = Host::new("workspace-alone");
  let at = host.at();
  make(&host.repos(), &at_rev(&host.second), &at).unwrap();
  fs::remove_dir_all(host.repo.as_path()).unwrap();
  assert_eq!(git_ok(&at, &["rev-parse", "HEAD"]), host.second.as_str());
  assert_eq!(git_ok(&at, &["status", "--porcelain"]), "");
  git_ok(&at, &["fsck", "--no-progress"]);
}

#[test]
fn a_task_in_the_workspace_changes_nothing_in_the_hosts_repository() {
  let host = Host::new("workspace-isolation");
  let at = host.at();
  make(&host.repos(), &at_rev(&host.first), &at).unwrap();
  let refs = git_ok(&host.repo, &["for-each-ref"]);
  let head = git_ok(&host.repo, &["symbolic-ref", "HEAD"]);
  let before = snapshot(&host.repo);
  // Rule 4: what a task can do in the workspace with git. The push and the
  // fetch fail, because the workspace has no remote.
  commit(&at, "c");
  git_ok(&at, &["branch", "task"]);
  git_ok(&at, &["tag", "task"]);
  git_ok(&at, &["config", "cybri.task", "yes"]);
  git_ok(&at, &["gc", "--quiet"]);
  let pushed = git_says_yes(&at, &["push", "origin", "HEAD:refs/heads/pushed"]);
  assert!(!pushed, "a push from the workspace worked");
  assert!(!git_says_yes(&at, &["fetch", "origin"]), "a fetch worked");
  assert_eq!(git_ok(&at, &["remote"]), "");
  // Each file of the host's repository, before git status can refresh its
  // index.
  assert_eq!(snapshot(&host.repo), before);
  assert_eq!(git_ok(&host.repo, &["for-each-ref"]), refs);
  assert_eq!(git_ok(&host.repo, &["symbolic-ref", "HEAD"]), head);
  let tip = git_ok(&host.repo, &["rev-parse", "HEAD"]);
  assert_eq!(tip, host.second.as_str());
  assert_eq!(git_ok(&host.repo, &["status", "--porcelain"]), "");
}

#[test]
fn check_and_make_write_nothing_in_the_hosts_repository() {
  let host = Host::new("workspace-read-only");
  let before = snapshot(&host.repo);
  let ws = at_rev(&host.first);
  check(&host.repos(), &ws).unwrap();
  make(&host.repos(), &ws, &host.at()).unwrap();
  assert_eq!(snapshot(&host.repo), before);
}

#[test]
fn make_refuses_a_path_that_exists_and_leaves_it_as_it_was() {
  let host = Host::new("workspace-exists");
  let at = host.at();
  fs::create_dir(&at).unwrap();
  fs::write(at.join("kept"), "kept\n").unwrap();
  assert_matches!(
    make(&host.repos(), &at_rev(&host.first), &at),
    Err(WorkspaceError::Exists { at: refused }) if refused == at
  );
  assert_eq!(names(&at), ["kept"]);
}

#[test]
fn make_refuses_a_path_whose_parent_is_missing_and_makes_nothing() {
  let host = Host::new("workspace-no-parent");
  let job = host.dir.path().join("job");
  let at = job.join("workspace");
  assert_matches!(
    make(&host.repos(), &at_rev(&host.first), &at),
    Err(WorkspaceError::Io { .. })
  );
  assert!(nothing_at(&job), "make made {}", job.display());
}

#[test]
fn a_make_that_fails_leaves_nothing_at_its_path() {
  let host = Host::new("workspace-failed");
  // The first commit's tree leaves the repository, so the check and the
  // clone work, and the checkout fails.
  let peeled = format!("{}^{{tree}}", host.first);
  let tree = git_ok(&host.repo, &["rev-parse", &peeled]);
  let (fan, rest) = tree.split_at(2);
  fs::remove_file(host.repo.join(".git/objects").join(fan).join(rest)).unwrap();
  let ws = at_rev(&host.first);
  check(&host.repos(), &ws).unwrap();
  let at = host.at();
  assert_matches!(
    make(&host.repos(), &ws, &at),
    Err(WorkspaceError::Git { .. })
  );
  assert!(nothing_at(&at), "a failed make left {}", at.display());
}

#[test]
fn a_make_that_cannot_remove_what_it_made_keeps_both_errors() {
  let at = Path::new("/hosts/jobs/1/workspace");
  let failure = || WorkspaceError::Exists { at: at.to_owned() };
  assert_matches!(
    unclean(at, failure(), Ok(())),
    WorkspaceError::Exists { .. }
  );
  let removed = Err(io::Error::from(io::ErrorKind::PermissionDenied));
  assert_matches!(
    unclean(at, failure(), removed),
    WorkspaceError::Unclean { at: still, make, remove }
      if still == at
        && matches!(*make, WorkspaceError::Exists { .. })
        && remove.kind() == io::ErrorKind::PermissionDenied
  );
}

/// A part of the acceptance test AT-9a3c7dc3.3: each git command has the
/// fixed identity, for its author and for its committer.
#[test]
fn git_runs_with_the_repositorys_own_config_and_no_git_variable_of_cybrid() {
  let inherited = [
    ("GIT_DIR", "/elsewhere/.git"),
    ("GIT_WORK_TREE", "/elsewhere"),
    ("GIT_CONFIG_GLOBAL", "/home/u/.gitconfig"),
    ("GIT_CEILING_DIRECTORIES", "/"),
    ("PATH", "/usr/bin"),
    ("NOT_GIT_DIR", "kept"),
  ]
  .map(|(name, value)| (OsString::from(name), OsString::from(value)));
  let command = git_command(inherited, Path::new("/hosts/devbin")).unwrap();
  let envs: BTreeMap<&OsStr, Option<&OsStr>> = command.get_envs().collect();
  let want: BTreeMap<&OsStr, Option<&OsStr>> = [
    ("GIT_AUTHOR_EMAIL", Some("cybrid@invalid")),
    ("GIT_AUTHOR_NAME", Some("cybrid")),
    ("GIT_CEILING_DIRECTORIES", Some("/hosts")),
    ("GIT_COMMITTER_EMAIL", Some("cybrid@invalid")),
    ("GIT_COMMITTER_NAME", Some("cybrid")),
    ("GIT_CONFIG_GLOBAL", Some("/dev/null")),
    ("GIT_CONFIG_NOSYSTEM", Some("1")),
    ("GIT_DIR", None),
    ("GIT_WORK_TREE", None),
  ]
  .map(|(name, value)| (OsStr::new(name), value.map(OsStr::new)))
  .into_iter()
  .collect();
  assert_eq!(envs, want);
  let args: Vec<&OsStr> = command.get_args().collect();
  assert_eq!(args, ["-c", "core.attributesFile=/dev/null"]);
}

/// A part of the acceptance test AT-9a3c7dc3.3: an identity that cybrid
/// inherits is not read, because the fixed one takes its place.
#[test]
fn an_inherited_identity_gives_way_to_the_fixed_one() {
  let inherited = [("GIT_COMMITTER_EMAIL", "u@elsewhere")]
    .map(|(name, value)| (OsString::from(name), OsString::from(value)));
  let command = git_command(inherited, Path::new("/hosts/devbin")).unwrap();
  let envs: BTreeMap<&OsStr, Option<&OsStr>> = command.get_envs().collect();
  let email = envs.get(OsStr::new("GIT_COMMITTER_EMAIL"));
  assert_eq!(email, Some(&Some(OsStr::new("cybrid@invalid"))));
}

#[test]
fn a_relative_path_has_an_absolute_ceiling_and_an_empty_path_is_refused() {
  let here = env::current_dir().unwrap();
  let command = git_command(env::vars_os(), Path::new("devbin")).unwrap();
  let envs: BTreeMap<&OsStr, Option<&OsStr>> = command.get_envs().collect();
  let ceiling = envs.get(OsStr::new("GIT_CEILING_DIRECTORIES"));
  assert_eq!(ceiling, Some(&Some(here.as_os_str())));
  let empty = git_command(env::vars_os(), Path::new(""));
  assert_matches!(empty, Err(WorkspaceError::Io { .. }));
}

#[test]
fn git_reads_no_global_config_file_and_no_user_attributes_file() {
  let dir = TestDir::new("workspace-home");
  let home = dir.path().join("home");
  fs::create_dir_all(home.join(".config/git")).unwrap();
  fs::write(home.join(".gitconfig"), "[cybri]\n\tglobal = read\n").unwrap();
  fs::write(home.join(".config/git/attributes"), "a cybri=read\n").unwrap();
  let init = ["init", "--quiet", "-b", "main", "repo"];
  git_ok(dir.path(), &init);
  let repo = dir.path().join("repo");
  let path = env::var_os("PATH").unwrap();
  // The control: a git with only this home and PATH reads both files.
  let control = |args: &[&str]| {
    let mut command = Command::new("git");
    command.env_clear();
    command.env("HOME", home.as_os_str());
    command.env("PATH", path.as_os_str());
    answer(command.arg("-C").arg(repo.as_os_str()).args(args))
  };
  // The module's git, with the same home, and no other place for git's
  // user files.
  let module = |args: &[&str]| {
    let mut command = git(&repo).unwrap();
    command.env("HOME", home.as_os_str());
    command.env_remove("XDG_CONFIG_HOME");
    answer(command.args(args))
  };
  let config = ["config", "--get", "cybri.global"];
  let attribute = ["check-attr", "cybri", "--", "a"];
  let read = (Some(0), "a: cybri: read".to_owned());
  let unspecified = (Some(0), "a: cybri: unspecified".to_owned());
  assert_eq!(control(&config), (Some(0), "read".to_owned()));
  assert_eq!(control(&attribute), read);
  assert_eq!(module(&config), (Some(1), String::new()));
  assert_eq!(module(&attribute), unspecified);
}

/// A part of the acceptance test AT-9a3c7dc3.3: git takes its identity from
/// the command, so it asks the system for no name and no address, whatever
/// the name of the host.
#[test]
fn git_takes_its_identity_from_the_command_whatever_the_host() {
  let dir = TestDir::new("workspace-identity");
  git_ok(dir.path(), &["init", "--quiet", "-b", "main", "repo"]);
  let mut command = git(&dir.path().join("repo")).unwrap();
  let (code, ident) = answer(command.args(["var", "GIT_COMMITTER_IDENT"]));
  assert_eq!(code, Some(0));
  assert!(ident.starts_with("cybrid <cybrid@invalid> "), "{ident}");
}

/// A part of the acceptance test AT-9a3c7dc3.3: each reflog entry that a
/// make writes names the fixed identity, so git looked up no identity of
/// the system's for the make.
#[test]
fn make_writes_each_reflog_entry_with_the_fixed_identity() {
  let host = Host::new("workspace-reflog");
  let at = host.at();
  make(&host.repos(), &at_rev(&host.first), &at).unwrap();
  let walk = ["log", "--walk-reflogs", "--format=%gn <%ge>", "HEAD"];
  let actors = git_ok(&at, &walk);
  assert!(!actors.is_empty(), "the make wrote no reflog entry");
  for actor in actors.lines() {
    assert_eq!(actor, "cybrid <cybrid@invalid>");
  }
}

#[test]
fn remove_takes_a_workspace_away_and_a_second_remove_is_no_error() {
  let host = Host::new("workspace-remove");
  let at = host.at();
  make(&host.repos(), &at_rev(&host.first), &at).unwrap();
  remove(&at).unwrap();
  assert!(nothing_at(&at), "remove left {}", at.display());
  remove(&at).unwrap();
}

#[test]
fn remove_takes_away_the_empty_directory_of_a_make_that_stopped() {
  // A make that stopped after it made its directory, and before git wrote
  // .git, leaves an empty directory.
  let dir = TestDir::new("workspace-empty");
  let at = dir.path().join("workspace");
  fs::create_dir(&at).unwrap();
  remove(&at).unwrap();
  assert!(nothing_at(&at), "remove left {}", at.display());
}

#[test]
fn remove_takes_away_a_clone_that_stopped_half_way() {
  // A clone that stopped after git wrote its config with the mark, and
  // before the clone ended. git init and the mark make the same start of a
  // repository, with no commit and no index.
  let dir = TestDir::new("workspace-half");
  let init = ["init", "--quiet", "-b", "main", "workspace"];
  git_ok(dir.path(), &init);
  let at = dir.path().join("workspace");
  git_ok(&at, &["config", MARK, MARKED]);
  assert!(at.join(".git").is_dir());
  assert!(nothing_at(&at.join(".git/index")));
  remove(&at).unwrap();
  assert!(nothing_at(&at), "remove left {}", at.display());
}

#[test]
fn remove_refuses_a_path_that_is_not_a_workspace_and_leaves_it() {
  let host = Host::new("workspace-refuse");
  let workspace = host.at();
  make(&host.repos(), &at_rev(&host.first), &workspace).unwrap();
  let dir = host.dir.path();
  // A directory with no .git, a directory whose .git is a file, as in a
  // linked worktree, a file, and a link to a workspace.
  let plain = dir.join("plain");
  fs::create_dir(&plain).unwrap();
  fs::write(plain.join("kept"), "kept\n").unwrap();
  let linked = dir.join("linked");
  fs::create_dir(&linked).unwrap();
  fs::write(linked.join(".git"), "gitdir: /elsewhere\n").unwrap();
  let file = dir.join("file");
  fs::write(&file, "kept\n").unwrap();
  let link = dir.join("link");
  symlink(&workspace, &link).unwrap();
  // Two checkouts with no mark: the host's own repository, and a
  // repository whose mark is false.
  let repo = host.repo.clone();
  let other = dir.join("other");
  git_ok(dir, &["init", "--quiet", "-b", "main", "other"]);
  git_ok(&other, &["config", MARK, "false"]);
  for path in [plain.clone(), linked, file, link, repo, other] {
    assert_matches!(
      remove(&path),
      Err(WorkspaceError::NotAWorkspace { at }) if at == path,
      "{}",
      path.display()
    );
    assert!(!nothing_at(&path), "remove took {}", path.display());
  }
  assert_eq!(names(&plain), ["kept"]);
  assert!(workspace.join(".git").is_dir());
  assert_eq!(names(&host.repo), [".git", "a", "b"]);
  assert_eq!(git_ok(&host.repo, &["status", "--porcelain"]), "");
}

#[test]
fn a_remove_that_stops_part_way_keeps_the_mark_for_a_second_remove() {
  let host = Host::new("workspace-part-way");
  let at = host.at();
  make(&host.repos(), &at_rev(&host.first), &at).unwrap();
  // A task leaves a directory that nobody can write, so remove cannot take
  // the file in it.
  let stuck = at.join("stuck");
  fs::create_dir(&stuck).unwrap();
  fs::write(stuck.join("kept"), "kept\n").unwrap();
  fs::set_permissions(&stuck, fs::Permissions::from_mode(0o555)).unwrap();
  let first = remove(&at);
  let kept = marked(&at);
  fs::set_permissions(stuck, fs::Permissions::from_mode(0o755)).unwrap();
  assert_matches!(first, Err(WorkspaceError::Io { .. }));
  assert_matches!(kept, Ok(true), "a remove that stopped took the mark");
  // Once the directory can be written, a second remove ends it.
  remove(&at).unwrap();
  assert!(nothing_at(&at), "remove left {}", at.display());
}
