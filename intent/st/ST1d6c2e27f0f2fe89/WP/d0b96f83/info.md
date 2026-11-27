---
wp_id: WP-d0b9
title: cybrisvcs host, under a thin cybrid: a directory for each job, admission to lanes, cymgr's launcher, and a restart that loses no job
scope: M
status: Done
---

# WP-d0b9: cybrisvcs host, under a thin cybrid: a directory for each job, admission to lanes, cymgr's launcher, and a restart that loses no job

## Objective

A restart of cybrid loses no job and no exit status. The host in cybrisvcs keeps each job in a directory of its own, admits each submit to its lane, starts each job as `cybrid job`, and finds each job again when it starts. The facade over the host and cybrid's daemon mode are WP 7d44's.

## Plan

cc builds this unit on branch `cc/d0b9`, in its own worktree in cc's scratch directory (hv's decision 18), from main's tip after U3 (55cd) landed. vc gave the go on 2026-11-27, with one change: the workspace is a small unit of dc's (6d89). On 2026-11-27 vc split the unit, with option A: d0b9 banks the host core, and WP 7d44 takes the facade and cybrid's daemon mode. dc's 6d89 lands first, and d0b9 is rebased onto it for its proof.

### Banked as 21eca22 on cc/d0b9, one commit on main's 1c7d8e1

- cymgr reads its spec, then takes the job's lock, which it holds while it runs. It refuses a comlog that shows that the job ran before (`job::run::run_dir`).
- `job::comlog`: `began`, `verdict`, and `ends`, the facts of a comlog that the host and cymgr read.
- `host::registry`: the job directories, a new job's id, and a job's record.
- `host::admission`: the book. It keeps one job for each caller and request id, each job's owner and state, and a queue and a limit for each lane. In a comlog, the host's own user is `local`.
- `host::launch`: the signatures `Launcher` and `Started`, the launcher for a session of its own, and the look at a job's lock and the wait for it.
- `host::restart`: what a restart does with each job, from its comlog and its lock.
- `Host`, the coordinator: `open`, which resumes each job, then `submit`, `wait`, and `record`. A host that stops writes nothing more.
- testkit's `TestDir`, for the tests of each crate, with the lock written by hand for the new dev-dependency.
- cybrid's `tests/restart.rs`, the tests of AC-d0b96f83.1, with AT-d0b96f83.1.
- The red of AT-d0b96f83.1: six planted defects, one for each claim, each red on its named test. The proof run on 21eca22 passed: fmt rust, test rust, and check all.

### Steps, in order

1. `host::registry` and the log store: one directory for each job under cybrid's state directory, with the job's work, cymgr's spec (`job.json`), the comlog, and the task logs. cybrid keeps no other record, so a restart reads the same files that the job wrote.
2. `host::workspace`: dc's small unit (6d89), behind cc's signature and rules. The host uses it through the trait `Workspaces`, and WP 7d44 makes the adapter.
3. `host::admission`: cybrid is the one arbiter on its host. A submit is admitted, queued for its lane, or refused with a typed refusal. Each request's identity comes from its connection, and a request id is unique for each identity (threat model T1 and T10).
4. `host::launch`: cybrid starts each job as `cybrid job <dir>` by its own path, with `argv[0]` `cymgr`, through one launcher signature. d0b9 banks with cc's launcher, which runs each job in a session of its own (`job::run::own_session`), so a restart of cybrid does not reach the job. On a host with a systemd user instance, a job runs in a transient user unit of its own. dc builds that launcher as a small unit of its own (ab5b989f), with its proof on kovacs. cc sends dc the launcher's signature.
5. `host::restart`: at its start, cybrid reads each job's directory. It queues again each job that waited for its lane, makes again a workspace that was not ready, starts each job whose cymgr had not started, and watches again each job whose cymgr still runs. It keeps the end of each job that ended while cybrid was down, so each exit status that a task wrote stays. It ends a job whose cymgr began it and is gone with no end.

### Proof

- AC-d0b96f83.1, by cybrid's `tests/restart.rs` (AT-d0b96f83.1). Each test drops a host and opens a new one on the same state directory, with a job at one point: queued, its workspace being made, its cymgr being started, its cymgr running, or ended while no host ran. Each new host takes the job to its end, and the comlog has each task's start and exit status once.
- A planted defect for each of those claims, on the bank after the rebase, then the proof run.

### Not in d0b9

The facade and cybrid's daemon mode (7d44), ssh and `cybrid bridge` (4078 and 025d), the command line (5dcf), and step 1's proof (5b9d).

### With the bank

design.md's section 20 takes d0b9's decisions, among them that the job directories are the registry, and the launcher's signature, with `intent sync --to-store` and the record in the same commit.

## Acceptance

Acceptance Criteria for this work package are RENDERED into `ST1d6c2e2/acceptance.md`, under the `WP-d0b9` heading. THAT FILE IS A GENERATED VIEW -- a row authored there is discarded by the next sync. The contract is canon in the thread's model, and the verbs write it: `intent ac new` and `intent at new` mint a row, `intent ac edit` and `intent at edit` reword or re-cite one, and `intent ac satisfy|unsatisfy|descope|rescope|withdraw|reinstate` and `intent at green|red|na` move its state. This cover never restates them.

---

_Generated by Intent v3 from the thread canon. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
