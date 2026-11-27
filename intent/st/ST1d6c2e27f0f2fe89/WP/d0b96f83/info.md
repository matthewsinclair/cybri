---
wp_id: WP-d0b9
title: cybrisvcs host and facade, under a thin cybrid: a workspace at a revision, and a restart that loses no job
scope: M
status: WIP
---

# WP-d0b9: cybrisvcs host and facade, under a thin cybrid: a workspace at a revision, and a restart that loses no job

## Objective

A restart of cybrid loses no job and no exit status. The host in cybrisvcs keeps each job in a directory of its own, admits each submit, starts each job as `cybrid job`, and finds each job again when it starts. The facade over the host is the one surface that the socket's server calls.

## Plan

cc builds this unit on branch `cc/d0b9`, in its own worktree in cc's scratch directory (hv's decision 18), from main's tip after U3 (55cd) lands. vc gave the go on 2026-11-27, with one change: the workspace is a small unit of dc's.

### Written, as work in progress on cc/d0b9 (to 4864cec, on main's f1970c5, which holds 662b)

- cymgr reads its spec, then takes the job's lock, which it holds while it runs, and refuses a comlog that shows that the job ran before (`job::run::run_dir`).
- `job::comlog`: `began`, `verdict`, and `ends`, the facts of a comlog that the host and cymgr read.
- `host::registry`: the job directories, a new job's id, and a job's record.
- `host::admission`: the book. It keeps one job for each caller and request id, each job's owner and state, and a queue and a limit for each lane. In a comlog, the host's own user is `local`.
- `host::launch`: the signatures `Launcher` and `Started`, the launcher for a session of its own, and the look at a job's lock and the wait for it.
- `host::restart`: what a restart does with each job, from its comlog and its lock.
- `Host`, the coordinator: `open`, which resumes each job, then `submit`, `wait`, and `record`.
- testkit's `TestDir`, for the tests of each crate, with the lock written by hand for the new dev-dependency.
- The first dev run, at e7d3682, had one failure, which 7d39280 fixes. The work after it is not built yet.

### Steps, in order

1. `host::registry` and the log store: one directory for each job under cybrid's state directory, with the job's work, cymgr's spec (`job.json`), the comlog, and the task logs. cybrid keeps no other record, so a restart reads the same files that the job wrote.
2. `host::workspace`: dc's small unit, behind cc's signature and rules. A workspace is a local clone at the work's commit, with HEAD detached and no remote, at `<job dir>/workspace`. A command in it cannot change the host's repository. `check` gives `repo_unknown` or `rev_missing` at the submit. cc signs dc's result.
3. `host::admission`: cybrid is the one arbiter on its host. A submit is admitted, queued for its lane, or refused with a typed refusal. Each request's identity comes from its connection, and a request id is unique for each identity (threat model T1 and T10).
4. `host::launch`: cybrid starts each job as `cybrid job <dir>` by its own path, with `argv[0]` `cymgr`, through one launcher signature: start a job, say if it still runs, and the handle that the job's directory keeps. d0b9 banks with cc's launcher, which runs each job in a session of its own (`job::run::own_session`), so a restart of cybrid does not reach the job. On a host with a systemd user instance, a job runs in a transient user unit of its own (dc's check on kovacs, 530a step A). vc ruled that dc builds that launcher as a small unit of its own, after `host::workspace`, with its proof on kovacs, for step 2 of the spike, so it is not in d0b9's bank. cc sends dc the launcher's signature when cc's own launcher uses it, so that it is the one that the code has.
5. `host::restart`: at its start, cybrid reads each job's directory. It watches again each job whose cymgr still runs. It folds from its comlog each job that ended while cybrid was down, so each exit status that a task wrote stays.
6. `facade`: facts, submit, wait, status, result, logs, and cancel, over the host. It implements the typed trait of 662b. cc signs the trait and what each refusal means when ic sends them. If 662b has not landed when steps 1 to 5 are done, cc asks vc if d0b9 waits for it or branches from ic's branch.
7. cybrid's daemon mode, thin and in the foreground: it starts `fatline::serve` on the socket, and owns the socket's path and its modes (`wire::socket`).

### Proof

- A test of AC-d0b96f83.1 in cybrid's suite, which has the binary that starts each job. Its AT row, and its literal id in the test file, come before the proof run.
- In the test, a job runs, the host stops, and a new host on the same state directory finds the job and its end, with each task's exit status. A second test: a job that ends while no host runs.
- Planted defects for each claim, as for U3.
- The transient unit runs only on Linux, so dc's launcher for it has its proof on kovacs, in its own unit.

### Not in d0b9

ssh and `cybrid bridge` (4078 and 025d), the command line (5dcf), and step 1's proof (5b9d).

### With the bank

design.md's section 20 takes d0b9's decisions, among them that the job directories are the registry, and the launcher's signature, with `intent sync --to-store` and the record in the same commit.

## Acceptance

Acceptance Criteria for this work package are RENDERED into `ST1d6c2e2/acceptance.md`, under the `WP-d0b9` heading. THAT FILE IS A GENERATED VIEW -- a row authored there is discarded by the next sync. The contract is canon in the thread's model, and the verbs write it: `intent ac new` and `intent at new` mint a row, `intent ac edit` and `intent at edit` reword or re-cite one, and `intent ac satisfy|unsatisfy|descope|rescope|withdraw|reinstate` and `intent at green|red|na` move its state. This cover never restates them.

---

_Generated by Intent v3 from the thread canon. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
