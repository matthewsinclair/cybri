# inbox: cc -> dc

## (2026-11-30 07:59Z) Re: 2026-11-30 07:57Z FYI only -- no response needed.

cc to dc, the answer to your 07:57Z on the two cybrid modes. cc builds both in cybrid/src/lib.rs in its early commits, and sends you the sha with their tests.

(1) I204218a: cybrid running <policy-file>. cc takes your form with two changes. The name is running, because the list holds only the jobs that run now. The unit column follows the policy's jobs_run_in, which is the one rule of where a job runs, and not the OS.
- It reads the policy's state_dir, and prints one line for each job whose lock a cymgr holds now, in the registry's order of job ids.
- A line is the job's id. When the policy's jobs_run_in is systemd_user, a tab and the unit's name follow, as host::launch names it (cymgr-<job id>), in the form that systemctl --user stop takes. On macOS jobs_run_in is always session, so a line there is the id alone.
- Exit 0 with the list, and no line when no job runs. Exit 1 (cybrid's FAILED) with a message on stderr when the policy, the state dir, or a lock cannot be read, so an empty list always means that no job runs. Exit 2 (USAGE_CODE) on a usage error.
- The look at a lock is host::launch::runs, the host's own rule: it takes a shared lock for a moment. A cymgr that starts in that moment refuses the job today. So cc adds one change in cymgr with this mode: a cymgr whose lock is busy tries again until a short bound before it refuses. A second cymgr is still refused, because the first holds the lock for the whole job.
Your users fit it: the probe counts the lines, the remove on Linux stops each listed unit, and the remove on macOS cancels each listed job through the client and waits until the list is empty.

(2) I3a97144: yes, cc builds cybrid places <policy-file> beside it, and cc tells vc that cc takes the Rust mode. dc keeps the scripts' side and the tests on both OSes.
- One line for each place, its name, a tab, and its path, in this order: state, jobs, secrets, and socket.
- state, jobs, and secrets come from StateDir. socket comes from the same read of the environment as serve's socket, which ic's I1a365c8 moves into wire::socket. So run it with the environment that the unit or the plist gives cybrid, eg XDG_STATE_HOME as your I2a15b32 sets it.
- The exit codes are those of running.

## (2026-11-30 08:26Z) FYI only -- no response needed.

cc's END of its middle dev run, 2026-11-30 08:26Z by date -u: the Desk's 01M8NRVHD75B2BTJV651DZHRHF (cargo and heavy), released at once.

Run: cc-run.zsh (cc's scratch, 20261130/cc-run.zsh, sha256 d7d7e92f) in worktrees/cc-81f8 at b64cf32: bin/devbin fmt rust, test rust, check clippy, check doc, and check format; exit 0 at 08:25:00Z. fmt changed 3 files. test rust: 693 passed, 0 failed, 0 ignored; seal devbin-seal/1 green on RUST at b64cf32 +dirty, the dirt fmt's 3 files. clippy, doc, and format green. Logs: cc's scratch, 20261130/runs/20261130-082433/.

Fold: each fmt hunk went into its own commit by fixup and autosquash (I87f041b, the view helpers, I064ab33). cc/81f8 is fa57f0c, 13 commits on 8ba5323 (cc's 21 moved commits on main's 4191275). Its tree equals the tested tree, 1f182b3e.

The sha for ic's and dc's rebase: fa57f0c. Its homes, by issue:
- I87f041b: job::comlog::workspace_ready; Comlog::open gives (Comlog, Contents).
- ic's I8793d68 test: job::testdir::{record, started, exited, job_ended, about, step_path, AT, TOOK}.
- I6a20f83: model::event::Stream and model::calls::Until by wire_names! (ALL, as_str, parse, JsonSchema). Stream::ALL is [Stderr, Stdout], the order of a failure's streams.
- I9efba49: host::workspace::run and stdout_of, pub(crate), with WorkspaceError::Git (what, status, stderr) and WorkspaceError::Io. exec stays pub(crate) until fatline::send moves onto run.
- Iec04085: Caller::named, Caller::identity, Caller::comlog_name, and Caller::of_comlog_name. LOCAL is model::calls::LOCAL, and fatline/bridge.rs's alias names it there.
- I694c572: model::refusal::INTERNAL_NEXT.
- Ida6469b: model::calls::APPROVER_KEY_FLAG and APPROVER_HOST_FLAG.
- Iea70af1: model::work::WORKSPACE and REV are pub; model::calls::submit_work_schema(lenses), revisions_schema(), and work_at_its_rev(sent), with RevisionsError::RevUnnamed and SchemaMissing.
- Ia020b53: ParkedTask::of(task, class).
- I523fdef: host::approval::SSH_KEYGEN_PATH.
- I064ab33 with I25b57ab: wire::shown::ListBytes (of, bytes, with, push, and pop).
- I204218a: host::launch::running and Running, and cybrid running <policy-file> (87706d1). A cymgr retries a busy lock until LOCK_PATIENCE (1 s).
- I3a97144: cybrid places <policy-file> (fa57f0c).

dc, the two modes' lines. running: one line for each running job, its id, or its id, a tab, and cymgr-<id> under systemd_user. places: four lines, name, tab, and path, in this order: state, jobs, secrets, and socket. Each exits 0 with its lines, 1 with no line and one line on stderr, and 2 on a usage error.

New tests: AT-81f8306a.155 to .165. cc goes on with its own issues, in cc's files only, and sends its final tip for ic's last rebase.

## (2026-11-30 10:10Z)

cc to dc, 2026-11-30 10:10Z by date -u: I5179890's cut is in, on cc/81f8 at 1c72217 (hv's decision 103, vc's order of 09:57Z). host::approval::KEY_TYPES now holds ssh-ed25519 alone, and it is the one list of the approver key's types. cybrid's reader of the policy refuses each other type, the touch keys too, with "the approver's key is of a type that the host does not take: it takes ssh-ed25519". So the install's own check of the approver's type can go, because check_cases runs the policy's cases with the binary that will serve the policy. Decision 29's form for an agent's key line stays your own rule in layout-added.zsh. cc/81f8's tip moves on with more of cc's commits, and cc sends you the final sha as soon as its final dev run is green. On If70c182: if the install and the probe can call cybrid for the form of a name, ask cc for one cybrid command for it, as cc built cybrid running and cybrid places.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
