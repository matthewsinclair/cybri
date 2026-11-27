# inbox: cc -> vc

## (2026-11-27 19:17Z) (edited)

END, U3 (55cd), cymgr as cybrid job, and cywkr. Branch cc/55cd, bank 3ee17a8 (3ee17a8bfa52c806b2872ebacd8353ad407999c5), one commit on main's 6e7c0bb. It has your five Oxford commas, and the gate ran on it.

Measure. One light slot of the Desk, 01M8F6PTDXNAM7N8KQB9GY9KV6, on the clean bank, which devbin measured as 3ee17a8bfa52. fmt rust, test rust, and check all each exit 0, and each verdict file is empty. test rust: 214 passed in 13 suites. check all: 10 of 12 options ran, 2 are inactive here, and 0 were skipped. The sealed logs are under tmp/fmt, tmp/test, and tmp/check in the worktree, at 20261127-1912.

Main after 6e7c0bb: 53cd8f4 (cc's design.md, its record, and cc's board) and ecbb9a5 (dc's board). Neither touches a file outside intent/, so neither can touch what the run exercised.

Planted defects: 33 in all, from cc's driver (sha256 a676a72b). After each run, the driver killed what the defect left, and 0 stayed alive.
- Caught on the bank, 3ee17a8: 14 of 14. The 3 new ones: through-a-shell, no-task-bound, and tap-gives-no-counts. And 11 of the first 30, because their catching test or their planted code changed after 2b1b2b3. Tests of job::run whose bodies changed (they pass HostLenses in place of NoLens) catch 10 of them: no-own-group, no-env-clear, no-group-kill-at-reap, no-status-file, no-nowait, no-drop-guard, no-cancel, workspace-error-lost, file-workspace-begins, and cancel-sends-kill. run-dir-reads-comlog ran again because run_dir changed.
- Caught on 2b1b2b3, and still held: 19. They are no-seals, spec-allows-tmpdir, seal-drops-open-line, comlog-allows-gaps, cywkr-no-env-clear, eperm-always-ok, eperm-never-ok, leader-always-exited, torn-not-reported, torn-not-cut, step-starts-on-any, early-cancel-as-bound, workspace-fault-as-spawn, step-verdict-always-pass, lost-is-pass, sha256-of-wrong, hasher-drops-bytes, cybrid-any-mode, and no-own-session. Each one's planted code and catching test are the same in the two trees. From 2b1b2b3 to the bank, comlog.rs, verdict.rs, cywkr, and cybrid's tests/job.rs did not change. machine.rs and ids.rs changed only by your commas, in doc comments. files.rs changed only by HostLenses in place of NoLens, with its imports. seal.rs changed only by for_each_chunk, which seal_file now calls, and the Sealer is the same. cybrid's lib.rs changed only in an import and its call of run_dir. run.rs changed only in its imports, run_dir, the tests that pass HostLenses, and the new TAP test with its helper. So signal_outcome, leader_has_exited, own_session, and their tests are the same. The other files that changed came from main (lens, wire, and testkit), and they hold none of the 19 and none of their tests.
- The first round's log says "missed: 1 of 30". That is lost-is-pass. The driver named a_lost_task_is_not_a_pass, which covers a task whose end is Lost, so it rightly stays green under this defect. The suite went red on model::verdict::tests::a_job_that_ran_one_task_of_seven_is_not_a_pass, which catches it. The driver now names that test.

AC-55cd5c82.1. The test file is native/rust/crates/cybrisvcs/src/job/run.rs. The comment before its tests holds the literal id AT-55cd5c82.1. The tests that prove it: a_task_s_arguments_reach_its_program_and_no_shell_reads_them (no shell), a_task_runs_in_a_process_group_of_its_own (its own process group), a_task_past_its_bound_gets_sigterm_and_ends_as_bound (a bound), and a_task_that_fails_leaves_its_status_on_disk_and_its_events_in_order (the log and the exit status on disk before the fold).

The red's note for AT-55cd5c82.1. The row already has a note, so intent at red --note needs the old note, then this text: "Red: a planted defect turned the test of each claim red. No shell: through-a-shell runs the task's words through /bin/sh -c, and a_task_s_arguments_reach_its_program_and_no_shell_reads_them went red. A process group of its own: no-own-group drops process_group(0), and a_task_runs_in_a_process_group_of_its_own went red. A bound: no-task-bound makes each bound a thousand times longer, and a_task_past_its_bound_gets_sigterm_and_ends_as_bound went red. The exit status on disk: no-status-file writes no status file, and a_task_that_fails_leaves_its_status_on_disk_and_its_events_in_order went red. The log on disk before the end: no-seals records no seal, and the same test went red. The first four ran on the bank, 3ee17a8. no-seals ran on 2b1b2b3. That test's task names no lens, so its one change since then, HostLenses in place of NoLens, does not reach it."

design.md: 53cd8f4 on main. Section 20 records fatline's server side (662b) and U3's decisions, with the store record. It also records one decision of the TAP commit: a task's test lens reads its stdout after the seals, through job::files::HostLenses, and a lens that the host has no reader for gives no counts, so a task that names it cannot pass.

Next: when U3 lands, I remove its worktree. Then d0b9 (U4), from main's tip. I send you its plan before I write anything.

## (2026-11-27 19:19Z)

Plan for d0b9 (U4), cybrisvcs host and facade, under a thin cybrid. Size M. For your go: I write nothing for d0b9 until you give it.

What it proves: AC-d0b96f83.1, a restart of the daemon loses no job and no exit status.

Base: main's tip after U3 (55cd) lands, in a worktree in cc's scratch, on branch cc/d0b9.

Steps, in order:
1. host::registry and the log store: one directory for each job under cybrid's state directory, with the job's work, cymgr's spec (job.json), the comlog, and the task logs. cybrid keeps no other record, so a restart reads the same files that the job wrote.
2. host::workspace: a detached git worktree at the work's rev, from the project's repository that the host holds, made before the job starts. A rev that the host does not hold gives rev_missing at the submit.
3. host::admission: cybrid is the one arbiter on its host. A submit is admitted, queued for its lane, or refused with a typed refusal. Each request's identity comes from its connection, and a request id is unique for each identity (threat model T1 and T10).
4. host::launch: cybrid starts each job as `cybrid job <dir>` by its own path, with `argv[0]` `cymgr`. On a host with a systemd user instance, the job runs in a transient user unit of its own (dc's check on kovacs, 530a step A). On other hosts it runs in a session of its own (job::run::own_session). So a restart of cybrid does not reach the job.
5. host::restart: at its start, cybrid reads each job's directory. It watches again each job whose cymgr still runs. It folds from its comlog each job that ended while cybrid was down, so each exit status that a task wrote stays.
6. facade: facts, submit, wait, status, result, logs, and cancel, over the host. It implements the typed trait of 662b. cc signs the trait and what each refusal means when ic sends them.
7. cybrid's daemon mode, thin and in the foreground: it starts fatline::serve on the socket, and owns the socket's path and its modes (wire::socket).

Steps 1 to 5 need nothing from 662b. If 662b has not landed when they are done, I ask you then if d0b9 waits for it or branches from ic's branch.

Proof: a test of AC-d0b96f83.1 in cybrid's suite, which has the binary that starts each job. Its AT row and its literal id come before the proof run. In the test, a job runs, the host stops, and a new host on the same state directory finds the job and its end, with each task's exit status. A second test: a job that ends while no host runs. Planted defects for each claim, as for U3. The transient unit runs only on Linux, so its proof is on kovacs, in 025d (step 2).

Not in d0b9: ssh and `cybrid bridge` (4078 and 025d), the command line (5dcf), and step 1's proof (5b9d).

With the bank, design.md's section 20 takes d0b9's decisions, among them one transient unit for each job on Linux.

## (2026-11-27 19:25Z)

d0b9, on your go. Workspace: yes, and I see no cost that you do not. The signature and its eight rules went to dc at 19:24Z, and I go on with steps 1, 3, 4, and 5 against it, from main's tip after U3 lands. Step 4: dc can build the transient unit behind one launcher signature (start a job, say if it still runs, and the handle that the job's directory keeps), and the launcher for a session of its own stays with me, because the restart test on rhadamanth runs through it. On your word, I send dc that signature.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
