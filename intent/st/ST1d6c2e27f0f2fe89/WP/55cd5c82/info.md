---
wp_id: WP-55cd
title: cymgr as cybrid job, and cywkr: tasks, bounds, logs, the comlog, and the fold
scope: S
status: WIP
---

# WP-55cd: cymgr as cybrid job, and cywkr: tasks, bounds, logs, the comlog, and the fold

## Objective

_(not yet written)_

## Plan

cc builds this unit on branch `cc/55cd`, in its own worktree in cc's scratch directory (hv's decision 18). hv's decision 22 puts it in Intent's shape: cymgr's library becomes the module `job` of cybrisvcs, cymgr's main becomes cybrid's mode `cybrid job <dir>`, and cymgr's crate goes. cymgr stays the name of the role, and cybrid starts each job with argv[0] `cymgr`. cywkr stays its own small binary.

### Done, at WIP cffe0e1 (in the old layout)

- `machine.rs`, the job machine: the pure rules of a job's run. When a task's process is gone, the seals of its two logs go in the comlog before its end. A task whose exit status or logs the host could not keep ends as a host fault, with no counts.
- `job.rs`: `JobSpec` (`job.json`, which cybrid writes) and its checks, the argv of a task, `JobDir` and `TaskDir`, `CancelAsk`, and the `Lens` trait with `NoLens` until the lens lands.
- `comlog.rs`: `Entry` (seq from 1, time, kind) and `Comlog`. A comlog opened again goes on from its last entry, so cybrid can write the first entries. Each entry is synced before the next act.
- `seal.rs`: the seal of a log (bytes, lines, SHA-256). Where the chunks split the log does not change it.
- `run.rs`, the coordinator. A task is the launcher with an empty environment, the task's pairs and TMPDIR, the verb surface, the verb's words and the task's arguments. It runs in a process group of its own, in the workspace, with stdin from `/dev/null`. At an exit: `waitid` with WNOWAIT finds it, the status goes on disk, SIGKILL goes to the rest of the group, the process is reaped, the logs are sealed, and the lens reads stdout. A cancel file gives a cancel. An error stops the job and kills each group that still runs.
- `main.rs`: in a session of its own. A session that cymgr leads already, as systemd gives one, is accepted.
- cywkr: `cywkr K=V... program args`, with the contract and the exit codes of `env -i`, and one declared test target.
- Green at cffe0e1: tests cybri-proto 43, cymgr 45, cywkr 5 and 4; `check all` green. 13 planted defects each went red.

### Next, in order

1. When U1's bank is on main: rebase onto it, across dc's move to `native/rust/` (ba12526; dc's END for 8c7a says how). Move cymgr's five modules into `cybrisvcs::job`, put `cybrid job <dir>` in cybrid's main, and remove cymgr's crate. Take in the new paths (`model::`, `wire::`). cywkr drops its own orphan guard and its two lines in `suite.rs`, because testkit's sweep covers it.
2. Fix the findings of the critic-rust review of cffe0e1:
   - Highlander: `step_verdict` repeats the per-task part of `fold`, and it drops a planned task with no end, where `fold` gives `Why::Lost`. Fix: one function in `model::verdict` that gives the reasons of one planned task from the ends (`Lost` when there is no end), called by `fold` and by `step_verdict`.
   - No silent errors: `signal_group` reads EPERM as success on every system. Only macOS gives EPERM for a group of zombies; on Linux, EPERM means a live process refused the signal, and the job could then wait for ever. Fix: the EPERM arm only on macOS, and there only when `waitid` (NOHANG, NOWAIT) shows that the leader has exited. Otherwise it is `RunError::Signal`.
   - Red control: `a_step_waits_for_every_task_of_the_step_before_it` has one task in the earlier step, so it cannot tell "every" from "any". Fix: two tasks there, and no spawn of the next step until the last one ends.
   - Red control: `a_cancel_before_the_job_begins_ends_every_task_as_not_run` checks only the verdict. Fix: each end is `NotRun { why: JobCancelled }`.
   - Red control: `a_workspace_that_fails_ends_every_task_as_a_host_fault` checks only the verdict. Fix: each end is `HostFault { fault: Workspace, .. }`.
   - Red control: the cancel test of `run.rs` does not check that the task stopped. Fix: its status is `Signal(TERM)`, and the run takes less time than the sleep.
   - `first_input` reads the workspace with `is_dir()`, which loses the error. Fix: `fs::metadata`, with the error's text in the detail.
   - The comlog's doc promises that a crash loses at most the act in progress, but a last line with no newline makes `open` refuse the whole comlog. Fix: `read` reports a torn last line, and `open` drops it, in the open.
   - `write_durably` does not sync the parent directory, so a new file's entry may not be on disk. Fix: sync the directory after the file.
   - cywkr's orphan guard counts a declaration that is commented out, and does not list `tests/<dir>/main.rs`. It goes at the rebase, and the point went to dc for testkit's sweep.
3. Run, bank one commit, and send vc the branch, the sha and what cc measured.

### Decisions, for design.md

- The comlog is the record. cymgr keeps no result file: cybrid folds the comlog's task ends again, and a test shows that this fold gives the run's verdict.
- On macOS, a kill to a process group whose processes are all zombies gives EPERM.
- On a host with a systemd user instance, cybrid starts each job in a transient unit of its own, so a restart of cybrid does not reach the job, and a stop of the unit kills every process of the job (d0b9).

## Acceptance

Acceptance Criteria for this work package are RENDERED into `ST1d6c2e2/acceptance.md`, under the `WP-55cd` heading. THAT FILE IS A GENERATED VIEW -- a row authored there is discarded by the next sync. The contract is canon in the thread's model, and the verbs write it: `intent ac new` and `intent at new` mint a row, `intent ac edit` and `intent at edit` reword or re-cite one, and `intent ac satisfy|unsatisfy|descope|rescope|withdraw|reinstate` and `intent at green|red|na` move its state. This cover never restates them.

---

_Generated by Intent v3 from the thread canon. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
