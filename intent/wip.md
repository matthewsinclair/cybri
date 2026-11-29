---
verblock: "2026-11-29T05:45:13Z:v0.45: vc - fold 11; the batch 9a3c landed; its runs go to hv next"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Steps 1 and 2 are proven. In step 3, the second measure met hv's pass line, and the live run met its criterion: one Claude ran steps 1 and 2 through cybri's tools alone. hv reviewed the architecture review and ruled on its four decisions. The batch of changes that followed landed on 2026-11-29. Next, vc gives hv the list and the cost of one batch of runs on it, and then hv rules go or stop on the spike.**

On 2026-11-29, hv reviewed the result of the Socratic pass on Cybri's architecture and chose the first option in each of its four decisions (hv's decision 60). hv then gave the word for the edits, with one rule: the seats make each change that is recommended, reviewed, and agreed, and the expensive runs go as one batch after them (hv's decision 61). The batch is the work package 9a3c, by cc, ic, and dc. It changed no wire, and it needed no act on kovacs. It landed on main on 2026-11-29 as one stack on one proof run, and the package is done. At hv's word, the estate then folded for a compact (hv's decision 64). No run of the measure and no spend goes before vc gives hv the batch's list of runs and its cost. hv gave its go on the estate's plan of the day, and its part for Cybri is this order (hv's decision 63).

What the two measures gave, for hv's ruling. As built, a fresh Claude with cybri's tools took about 2 times the API calls and 2.3 to 2.6 times the USD of a fresh Claude with a shell (hv's decision 55 has the figures). After four small changes in the tools, it takes 5 calls and USD 0.08 on the green job, against the shell's 9 and 0.13, and 6 calls and USD 0.10 on the red job, against the shell's 8 and 0.14. Each of the six runs gave its expected answer. Net of the shell's calls to the measure's own sandbox, the red job is level in calls, 6 against 6. The wall time is level with the shell on both jobs. Against the count of 2026-11-27, the changed tools take 6.2 times fewer calls on the green job and 6.7 times fewer on the red job, so the thread's line of ten times is not met.

What the live run gave, for hv's ruling. On 2026-11-28, one fresh Claude ran step 1's two jobs on rhadamanth and step 2's job on kovacs through cybri's 7 MCP tools alone, with no script and no shell, in 16 API calls and USD 0.29. Each answer agrees with its host's result. The job on kovacs is incomplete, with 3,214 ok, 0 not ok, and 101 skipped: the tools say that a job with skipped tests is not a pass, where the task's exit code is 0. kovacs-sysadm found kovacs clean after the run. Two limits of the run:

- kovacs keeps the cybrid that is installed there. cc and ic kept the wire's version at `cybri/0.1`, so the changed client can talk to it, and nothing was installed on kovacs. The code's own rule moves the minor when the wire grows, and that rule's doc comment now says what the tree does and what it costs. hv can overrule it.
- One of the four changes has a half in the host: the counts of each task in a status. So a status of the job on kovacs has no counts, and that job's answer rests on its result.

What is left of step 3: the batch of changes, its one batch of runs, and then hv's ruling, go or stop on the spike. Two lines bear on that ruling, and they do not agree:

1. The thread's own rule stops the spike after step 3 if a green job does not cost the agent at least ten times less than it costs today. Against the count of 2026-11-27, the changed tools take 6.2 times fewer API calls and 5.3 times fewer output tokens on the green job. So that line is not met. The count is an upper bound: it includes a driver written from a kit, a booking, and a report.
2. hv's pass line of decision 55 is met: fewer API calls and less USD than a shell on both jobs.

The batch gives a third fact when its runs are in. vc's estimates for it, which no run shows yet: 7.8 to 10.3 times fewer API calls than the count of 2026-11-27 on the green job, and 5.8 to 9.6 times fewer output tokens.

Beside the path:

- hv's thesis has two parts (hv's decision 54): fewer tokens, by filtering output in the host, and less time, by parallel work on worker nodes. The measure tests the first part alone. For the second part, hv set gyges and rhadamanth as two workers. cc wrote the plan. gyges has 8 cores against rhadamanth's 16, so the test can show at best 1.5 times less wall time, and only for a workload that one host cannot run at once. hv chose the workload (hv's decision 58): the green job's 17 test files at 8 revisions of devbin. By cc's model, 8 equal jobs cannot split two to one between the hosts, so that workload gives at best 1.33 times. vc puts the workload to hv again with that fact, with hv's choice first and with 9 and 12 revisions beside it. hv still rules on the arms, the cap, and what goes on gyges, and each act on gyges needs hv's go. cc and dc agree on the part of the plan for gyges: nothing is installed there.
- The review of the architecture (hv's decision 57) and its Socratic pass are ruled (hv's decision 60). The four rulings: the tool says now when a pass rests on an exit code, and the policy closes that gap with step 5; `cybri_wait` gives a job's end; two check runs and then a harder job are the next measure; and the wire becomes `cybri/0.2` at the host bank, with one install on kovacs on hv's go. The host bank stays with step 5: the policy names each verb's lens, a window for logs, and a reader for the output of cargo's tests (size M).
- The batch, the work package 9a3c (size M). `cybri_wait` gives the end of each job that has ended, with cc's rule for several jobs in one wait. Each run names its lens or null, and a submit's answer counts the tasks whose verdict rests on an exit code alone. One sentence in the tool asks for an `each` step. A guard for waits in a row is in too, by hv's decision 62 (row 4 of the review). cybrid gives git a fixed identity, which removes the 10 s that a job on rhadamanth waits before its first task. The seats build it as one stack with one proof run: dc's commit, then cc's, then ic's, and ic runs the chain. vc lands the stack on that chain's END.
- The runs after the batch go as one batch too, under the measure's unit (AC-cc55ce53.3): two check runs of the MCP arm on the measured jobs, and a harder job in both arms. vc gives hv the list of the runs and its cost before any of them runs.
- hv named a gap on 2026-11-29: a cybrid runs a job in any language, and the host reads only one output form, TAP. So a test run of an Elixir project, or of cargo, gets a verdict on its exit code, with no counts and no failure lines. hv ruled the general fix on 2026-11-28 (hv's decision 30): a lens as a declared pipeline that a project can define in its own tree. It is not built. hv then asked why devbin's normalised test output is not used (hv's decision 62), and ruled that Cybri's workers and managers do not depend on devbin, but recognise a project that uses devbin and act on it (hv's decision 63). cc wrote five options. It recommends devbin's seal for a project that uses devbin: devbin's counters give passed, failed, and skipped apart, each gate writes one seal line, and one lens in Cybri reads it. A project that does not use devbin keeps TAP, as today. vc puts the options to hv as one decision in three parts, after ic's read: the form, a pin of devbin's counting code in each host's policy, and who builds devbin's part.
- A finding of the review on the verdict, which cc confirmed from the code: a job whose steps name no test lens passes on exit 0, also with skipped tests. In the six runs of the second measure, each step named the lens. The batch makes the gap visible, and the policy closes it with step 5 (hv's decision 60).
- No run of Cybri goes beside a run of the measure: a load can push one of its calls past its bound.
- vc lands each bank on its builder's proof, one bank at a time, and pushes through `bin/devbin push-scanned` after each landing.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a go of hv. vc relays between the seats and kovacs-sysadm, because they cannot reach each other by name (hv's decision 37). What the sysadmins of kovacs and of gyges need from hv goes through the Desk (hv's decision 52).

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 and 2 are proven. Step 3's measure and live run are in. One batch of changes and one batch of runs go before hv's go or stop. Steps 4 and 5 follow a go of hv.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Now: the preparation of the harder job (its statement, its expected answers, and dc's failing revision of devbin), and then the batch of runs.
- For hv, before the runs: the list of the runs of the batch and its cost, in one message.
- A research note on FleetLayer, on hv's word of 2026-11-29: what it does against what Cybri tries to do, and what Cybri can take from it, in `docs/research/fleetlayer-deepdive.md`. Its recommendations go to the next round, unless one bears on the next steps now.
- For hv, with the runs of the batch: go or stop on the spike.
- For hv, after ic's read: the form of a reader for test output that is not TAP. Five options, with devbin's seal among them.
- For hv: the plan of the test on two workers: the workload again (8 revisions give at best 1.33 times), its arms and who chooses the split of the jobs between the hosts, its cap, and what goes on gyges. The setup on gyges is dc's, of size M, and it starts only after hv's ruling.
- After the live run (hv's decision 51): three settings for a job's environment that forbid a fetch by cargo and an install by rustup. They go in together, as one small unit: dc changes the policy's template (size XS), one act on kovacs installs it, and a record run shows that no test result changes. That act needs hv's go.
- For hv to place, after go or stop: the units that waited for step 2's proof. A unit of size S that counts the bytes of open transfers against the floor of free bytes; a unit of size XS that lets a send go on after an interrupted one; a line in cybrid's log when a stop ends a job's unit (size XS); a guard for the two writers of the policy's shape outside Rust; and a comment-only correction in `tests/step2.bats` and in the lens test. No package is made before hv's word.
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- The measure's harness is ic's (hv's decision 41): bare headless runs on an API key of hv's, Opus 5.5 at medium effort in both arms. The 12 runs cost USD 2.91, and the whole measure USD 3.77. Each run gave its expected answer.
- By cc's reading of the code, a job needs at least 2 API calls, so no design of the tools is more than 4.5 times under a shell that takes 9. With the four changes, the second measure took 4 or 5 calls on the green job and 5 or 6 on the red job.
- In the second measure, the harness set claude's two limits for one MCP call to 600 s by name, and each wait of up to 240 s came back with no error. By ic's read of claude's code, an interactive session puts an MCP call in the background after 2 minutes. No run has measured that.
- The count of 2026-11-27 is what two devbin sessions spent on each job that day, by their transcripts. It includes a driver written from a kit, a booking, and a report, so it is an upper bound. A shell with an exact task statement is already 3.4 to 5 times under it in calls.
- hv gave the API key in a file that git ignores. Only ic's harness reads it, and no seat reads or searches that file.
- In arm one, the sandbox of Claude Code holds the Claude's shell. It denies reads of hv's whole home and of the per-user temp directory of macOS, with allows by name only. A probe checks each limit in the real sandbox before each run. The shell can list the temp directory that each Claude session of the account shares, so it can see the names of the entries there and nothing in them. In the 12 runs, no subject listed it.
- The `mktemp` of macOS with no template makes its directory in the per-user temp directory, whatever `TMPDIR` says. A test that counts what a script left in its own `TMPDIR` must give `mktemp` a template there.
- On a board, a seat names a scratch by its seat and a path inside it, never by a path of hv's local directories, and a board never says where a secret is (vc's decision 5). A host key's fingerprint goes by live message only.
- Step 2's job reads as incomplete, because 101 of its 3315 tests are skipped on kovacs, and a skip is never a pass. kovacs-sysadm's upkeep of 2026-11-28 moved Rust and cargo-deny on kovacs after the recorded run. So a new replay of step 2 first needs a new recorded run. The live run's job on kovacs counted as the recorded run did: 3,214 ok and 101 skipped.
- devbin's test of `brew style` fails on kovacs with today's Homebrew, and it can reach the network. The Desk filed it in devbin's project. Cybri's fix is on its own side: no brew in the reach of a job, so that test skips.
- A path under the account's home on kovacs goes on a board with a tilde, never with the account name. vc's scan before a push reads each seat's board text, and one finding holds the push for each seat.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and each act on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
