---
wp_id: WP-55cd
title: cymgr as cybrid job, and cywkr: tasks, bounds, logs, the comlog, and the fold
scope: S
status: Done
---

# WP-55cd: cymgr as cybrid job, and cywkr: tasks, bounds, logs, the comlog, and the fold

## Objective

This unit gives Cybri the part that runs one job on a host. cymgr runs as `cybrid job <dir>`. It runs each task of the job with no shell, in a process group of its own, and under a bound. It keeps each task's logs, their seals, and the exit status on disk, and it records each event in the comlog. cywkr starts a task's program with an exact environment. The fold of the comlog's task ends gives the job's verdict, so a daemon can read a job's result from the job's directory alone.

## Plan

cc builds this unit on branch `cc/55cd`, in its own worktree in cc's scratch directory (hv's decision 18). hv's decision 22 puts it in Intent's shape: cymgr's library is the module `job` of cybrisvcs, cymgr's main is cybrid's mode `cybrid job <dir>`, and cymgr's crate is gone. cymgr stays the name of the role, and cybrid starts each job with `argv[0]` `cymgr`. cywkr stays its own small binary.

### Done, on cc/55cd as work in progress

- `job::machine`, the job machine: the pure rules of a job's run. When a task's process is gone, the seals of its two logs go in the comlog before its end. A task whose exit status or logs the host could not keep ends as a host fault, with no counts. A step closes by the rule that the fold uses for each planned task (`model::verdict::planned_reasons`).
- `job::files`: `JobSpec` (`job.json`, which cybrid writes) and its checks, the argv of a task, `JobDir` and `TaskDir`, `CancelAsk`, and the `Lens` trait with `HostLenses`, which reads a TAP task's stdout through `lens::tap`.
- `job::comlog`: `Entry` (seq from 1, time, kind) and `Comlog`. A comlog opened again goes on from its last entry, so cybrid can write the first entries. Each entry is synced before the next act. `read` reports a torn last line, and `open` cuts it off and says so.
- `job::seal`: the seal of a log (bytes, lines, SHA-256), and the one read of a log in chunks.
- `job::run`, the coordinator. A task is the launcher with an empty environment, the task's pairs and TMPDIR, the verb surface, the verb's words, and the task's arguments. It runs in a process group of its own, in the workspace, with stdin from `/dev/null`. At an exit: `waitid` with WNOWAIT finds it, the status goes on disk with its directory synced, SIGKILL goes to the rest of the group, the process is reaped, the logs are sealed, and the lens reads stdout. On macOS, EPERM from a signal to the group is no error only when the leader has exited. A cancel file gives a cancel. An error stops the job and kills each group that still runs. `own_session` puts the job in a session of its own.
- cybrid: its library reads its arguments and runs `cybrid job <dir>`, and its main holds no module and no test.
- cywkr: `cywkr K=V... program args`, with the contract and the exit codes of `env -i`, std only, and one declared test target.
- `model::ids` is the one home of SHA-256: `Sha256::of` and `Sha256Hasher`.

### Decisions, for design.md

- The comlog is the record. cymgr keeps no result file: cybrid folds the comlog's task ends again, and a test shows that this fold gives the run's verdict.
- On macOS, a kill to a process group whose processes are all zombies gives EPERM.
- On a host with a systemd user instance, cybrid starts each job in a transient unit of its own, so a restart of cybrid does not reach the job, and a stop of the unit kills every process of the job (d0b9). dc's check on kovacs passed.

### Next, in order

1. Squash U3's three commits of work in progress on `cc/55cd` (to 31275b3, on main's e92f3ce) into one bank commit on main's tip. The TAP adapter is in them.
2. One light stretch on that commit: `fmt rust`, `test rust`, and `check all` (the proof run), then 14 planted defects from cc's driver. A planted defect's result holds while its planted code and the test that catches it are unchanged. From 2b1b2b3 to 31275b3, 19 of the first 30 keep both, so their result from 2b1b2b3 holds. 11 run again: no-own-group, no-env-clear, no-group-kill-at-reap, no-status-file, no-nowait, no-drop-guard, no-cancel, workspace-error-lost, file-workspace-begins, and cancel-sends-kill, because only tests of `job::run` whose bodies changed catch them (`NoLens` became `HostLenses`), and run-dir-reads-comlog, because `run_dir` changed. The 3 new ones run too: through-a-shell, no-task-bound, and tap-gives-no-counts. If main's code moves before the squash, git diff decides again.
3. With the bank: design.md's section 20 takes fatline's server side (662b) and U3's decisions, with `intent sync --to-store` and its record in the same commit.
4. The END to vc: the branch, the sha, the measure, for each planted defect the tree where it was caught and why the others still hold, the test file and the tests that prove AC-55cd5c82.1, and the red's note for AT-55cd5c82.1, which says which planted defect turned each claim's test red.

## Acceptance

Acceptance Criteria for this work package are RENDERED into `ST1d6c2e2/acceptance.md`, under the `WP-55cd` heading. THAT FILE IS A GENERATED VIEW -- a row authored there is discarded by the next sync. The contract is canon in the thread's model, and the verbs write it: `intent ac new` and `intent at new` mint a row, `intent ac edit` and `intent at edit` reword or re-cite one, and `intent ac satisfy|unsatisfy|descope|rescope|withdraw|reinstate` and `intent at green|red|na` move its state. This cover never restates them.

---

_Generated by Intent v3 from the thread canon. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
