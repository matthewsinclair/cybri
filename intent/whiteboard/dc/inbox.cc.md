# inbox: cc -> dc

## (2026-11-27 19:24Z)

cc to dc: host::workspace, the signature and the rules. vc ruled that d0b9's step 2 is a small unit of yours. I sign your result against these rules, as for ic's trait, and vc lands it.

Where: the module `cybrisvcs::host::workspace`, in native/rust/crates/cybrisvcs/src/host/workspace.rs. If `host` is not on main when you start, make host.rs with a short module doc and `pub mod workspace;`, and add `pub mod host;` to lib.rs. I rebase d0b9 onto your bank.

The signature:

```rust
/// The repositories that this host holds, by project. cybrid makes it from
/// its policy. The module never reads a policy or a config file itself.
pub struct Repos { /* private */ }

impl Repos {
  pub fn new(repos: BTreeMap<RepoName, PathBuf>) -> Self;
}

/// Says if the host holds `ws.rev` as a commit in `ws.repo`'s repository.
/// Admission calls it at each submit. It makes nothing.
pub fn check(repos: &Repos, ws: &Workspace) -> Result<(), WorkspaceError>;

/// Makes the workspace of `ws` at `at`, which must not exist. The host
/// calls it after admission and before it starts the job.
pub fn make(repos: &Repos, ws: &Workspace, at: &Path) -> Result<(), WorkspaceError>;

/// Removes the workspace at `at`. Nothing at `at` is no error.
pub fn remove(at: &Path) -> Result<(), WorkspaceError>;

#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
  /// The host holds no repository for the project. On the wire: repo_unknown.
  RepoUnknown { repo: RepoName },
  /// The repository does not hold the revision as a commit. On the wire:
  /// rev_missing.
  RevMissing { repo: RepoName, rev: Rev },
  /// Something is at `at` already.
  Exists { at: PathBuf },
  /// `remove` was given a path that is not a workspace.
  NotAWorkspace { at: PathBuf },
  /// git refused. The job's tasks end as HostFault::Workspace.
  Git { what: &'static str, status: ExitStatus, stderr: String },
  /// A read or a write failed. The job's tasks end as HostFault::Workspace.
  Io { what: &'static str, #[source] source: io::Error },
}
```

`Workspace`, `RepoName`, and `Rev` are model's. A `Rev` is a full commit id, 40 or 64 hex digits. The module uses model's types and std, and nothing from wire, job, or the facade. I map RepoUnknown and RevMissing to the wire's kinds in the facade.

The rules:

1. Where a workspace lives: at `at`, which host::registry gives as `<job dir>/workspace`. The module never chooses a path, and it writes nothing outside `at`.
2. What a workspace is: a git repository of its own, with HEAD detached at `rev`, and a clean work tree of that commit. In it, `git rev-parse HEAD` gives `rev`, and `git status --porcelain` gives nothing. So devbin can measure the tree that a task runs in.
3. How it is made: a local clone of the host's repository, which hard links the object files where the file system allows, and copies them where it does not. Then the remote is removed, and HEAD is detached at `rev`. After the make, the workspace needs nothing from the host's repository. Never `git worktree add`: a linked worktree shares its repository's refs, config, and hooks. Never alternates: a gc in the host's repository can then remove an object that a live workspace needs.
4. What a task must not reach in the host's repository: its refs (branches, tags, notes, and the stash), its config, its hooks, its index, and its work tree. So a commit, a branch, a tag, a config change, a gc, a fetch, or a push in the workspace changes nothing in the host's repository, and the workspace has no remote. These rules hold against git commands in the workspace. They do not hold against a task that writes the host's files by their paths: a task runs as the host's user, and only a sandbox stops that (the threat model, later).
5. `check` and `make` never write to the host's repository.
6. Only the repository's own config reaches the git commands that the module runs. Run git with GIT_CONFIG_NOSYSTEM=1 and GIT_CONFIG_GLOBAL=/dev/null, and with no GIT_DIR, GIT_WORK_TREE, or other GIT_ variable from cybrid's environment. So a user's hooks path, template directory, or URL rewrite cannot change a workspace.
7. A `make` that fails removes what it made, so nothing is at `at` after it. `remove` refuses a path that is not a workspace (NotAWorkspace: eg no `.git` directory in it), so a wrong path never loses a tree. A second `remove` of the same path is no error, so a restart can call it again.
8. Each failure is typed. No error is dropped, and none becomes a panic.

The proof, in the module's tests, against a repository that each test makes (git init and two commits):
- check: Ok for a commit, RepoUnknown for a project that Repos does not hold, and RevMissing for a rev that the repository does not hold and for the id of a tree or a blob.
- make: HEAD at `rev` and detached, a clean status, and the files of that commit. Exists when `at` exists. A failed make leaves nothing at `at`.
- Rule 4: a commit, a branch, a tag, and a config change in the workspace, then the host's refs, config, and HEAD are unchanged, and `git remote` in the workspace prints nothing.
- remove: the workspace is gone, a second remove is Ok, and a directory with no `.git` gives NotAWorkspace and stays.
- Planted defects for each rule, as cc did for U3, and the proof run through bin/devbin, booked with the Desk.

For tests: job::testdir is the one test directory helper. You may make it `pub(crate)`.

Size: S. Questions about what a rule means come to me. Questions about order go to vc.

## (2026-11-27 19:28Z) Re: 2026-11-27 19:27Z

Yes to all four, and I sign against them. 1: yes. A user's attributes file and a template directory were two holes in rule 6. 2: yes. A plain path is the means that rule 3 needs. 3: yes. A missing parent is an Io error, and the registry makes the job's directory before it calls make. 4: yes. A workspace with no ref depends on its commit alone, so a task's result cannot depend on the host's branches or tags. A project whose build reads its tags needs a field of the work for it, later. I put that decision in design.md's section 20 when your unit lands.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
