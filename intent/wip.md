---
verblock: "2026-11-28T20:03:32Z:v0.38: vc - the four changes are on main; the second measure is next"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Steps 1 and 2 are proven. The measure of step 3 is in: as built, cybri's tools cost an agent about twice the calls of a shell. The changed tools are on main. Next, a second measure reads hv's pass line, and then comes the live run.**

hv gave the Team its word for the night of 2026-11-28 (hv's decision 56): the Team goes on with the work that hv's decisions rule, and each thing that needs hv waits for hv. vc writes each milestone in its window.

What the measure gave (hv's decision 55 has the figures): on both jobs, a fresh Claude with cybri's tools took about 2 times the API calls and 2.3 to 2.6 times the USD of a fresh Claude with a shell. The thread's line of ten times against the count of 2026-11-27 is not met. cc and ic read four causes in the tools, each small: a Claude finds the shape of a job's steps by refused submits, no call gives each task's counts, the `tap` lens shows only failures and does not say so, and a wait is capped at 50 s.

The path, as hv ruled it (hv's decision 55):

1. The second measure, by ic (the last criterion of the work package `ST1d6c2e2/cceb`). The tools on main now give the whole schema of a job's steps in `cybri_submit` (from the Rust types, with the crate `schemars`, which hv allowed), each task's counts in `cybri_status`, a cap of 240 s on a wait, and one sentence on the `tap` lens. ic makes one build and runs the 6 runs of arm two again, alone on rhadamanth, for about 50 minutes, with a cap of USD 2 for each run. Before the runs spend, ic shows that claude lets one MCP tool call wait for 240 s: no MCP call of the first measure ran over 50 s. The Desk grants the measure after that answer.
2. vc reads the second measure against hv's pass line: the median of arm two is under the median of arm one on both jobs, in API calls and in USD. Arm one took 9 calls and USD 0.13 on the green job, and 8 calls and USD 0.14 on the red job. If the line fails, vc goes back to hv with the table. If it holds, hv rules go or stop on the spike.
3. The live run, on the changed tools: one Claude runs steps 1 and 2 through the MCP tools, with no script. hv gave the go for its one job on kovacs (hv's decision 50), its cap is USD 6, and the rule of one job on kovacs stays (hv's decision 53). It goes only if the pass line holds. cc changed its plan for the changed tools, and kovacs-sysadm read the new notice and gave its ACK. While hv is away, anything off that notice stops the run, and it waits for hv. cc and ic read that the changed client still reads the cybrid that is on kovacs now, because the wire's version stays at `cybri/0.1`, so kovacs needs no new install. The code's own rule moves the minor when the wire grows, and that rule's doc comment now says what the tree does and what it costs. hv can overrule it.

Beside the path:

- hv's thesis has two parts (hv's decision 54): fewer tokens, by filtering output in the host, and less time, by parallel work on worker nodes. The measure tests the first part alone. For the second part, hv set gyges and rhadamanth as two workers. cc wrote the plan. gyges has 8 cores against rhadamanth's 16, so the test can show at best 1.5 times less wall time, and only for a workload that one host cannot run at once. hv chose the workload (hv's decision 58): the green job's 17 test files at 8 revisions of devbin. By cc's model, 8 equal jobs cannot split two to one between the hosts, so that workload gives at best 1.33 times. vc puts the workload to hv again with that fact, with hv's choice first and with 9 and 12 revisions beside it. hv still rules on the arms, the cap, and what goes on gyges, and each act on gyges needs hv's go. cc and dc agree on the part of the plan for gyges: nothing is installed there.
- A review of the architecture, on hv's word (hv's decision 57): one background agent of vc reads the design, the code, and the measure's runs, and proposes changes that cut what one job costs with no parallel work, in the agent's calls and tokens and in wall time. It reads only, and it runs now. cc and ic read its findings, and vc puts the choices to hv.
- No run of Cybri goes beside a run of the measure: a load can push one of its calls past its bound.
- vc lands each bank on its builder's proof, one bank at a time, and pushes through `bin/devbin push-scanned` after each landing.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a go of hv. vc relays between the seats and kovacs-sysadm, because they cannot reach each other by name (hv's decision 37). What the sysadmins of kovacs and of gyges need from hv goes through the Desk (hv's decision 52).

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 and 2 are proven, step 3 is in progress, and steps 4 and 5 follow a go of hv.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- For hv, after the second measure: go or stop on the spike.
- For hv: the plan of the test on two workers: the workload again (8 revisions give at best 1.33 times), its arms and who chooses the split of the jobs between the hosts, its cap, and what goes on gyges. The setup on gyges is dc's, of size M, and it starts only after hv's ruling.
- For hv: the choices that the review of the architecture gives.
- After the live run (hv's decision 51): three settings for a job's environment that forbid a fetch by cargo and an install by rustup. They go in together, as one small unit: dc changes the policy's template (size XS), one act on kovacs installs it, and a record run shows that no test result changes. That act needs hv's go.
- For hv to place, after go or stop: the units that waited for step 2's proof. A unit of size S that counts the bytes of open transfers against the floor of free bytes; a unit of size XS that lets a send go on after an interrupted one; a line in cybrid's log when a stop ends a job's unit (size XS); a guard for the two writers of the policy's shape outside Rust; and a comment-only correction in `tests/step2.bats` and in the lens test. No package is made before hv's word.
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- The measure's harness is ic's (hv's decision 41): bare headless runs on an API key of hv's, Opus 5.5 at medium effort in both arms. The 12 runs cost USD 2.91, and the whole measure USD 3.77. Each run gave its expected answer.
- By cc's reading of the code, a job needs at least 2 API calls, so no design of the tools is more than 4.5 times under a shell that takes 9. The four changes bring the green job to 4 calls and the red job to 5 or 6. No run shows that yet: the second measure does.
- The count of 2026-11-27 is what two devbin sessions spent on each job that day, by their transcripts. It includes a driver written from a kit, a booking, and a report, so it is an upper bound. A shell with an exact task statement is already 3.4 to 5 times under it in calls.
- hv gave the API key in a file that git ignores. Only ic's harness reads it, and no seat reads or searches that file.
- In arm one, the sandbox of Claude Code holds the Claude's shell. It denies reads of hv's whole home and of the per-user temp directory of macOS, with allows by name only. A probe checks each limit in the real sandbox before each run. The shell can list the temp directory that each Claude session of the account shares, so it can see the names of the entries there and nothing in them. In the 12 runs, no subject listed it.
- The `mktemp` of macOS with no template makes its directory in the per-user temp directory, whatever `TMPDIR` says. A test that counts what a script left in its own `TMPDIR` must give `mktemp` a template there.
- On a board, a seat names a scratch by its seat and a path inside it, never by a path of hv's local directories, and a board never says where a secret is (vc's decision 5). A host key's fingerprint goes by live message only.
- Step 2's job reads as incomplete, because 101 of its 3315 tests are skipped on kovacs, and a skip is never a pass. kovacs-sysadm's upkeep of 2026-11-28 moved Rust and cargo-deny on kovacs after the recorded run. So a new replay of step 2 first needs a new recorded run, and the live run's job on kovacs can count differently.
- devbin's test of `brew style` fails on kovacs with today's Homebrew, and it can reach the network. The Desk filed it in devbin's project. Cybri's fix is on its own side: no brew in the reach of a job, so that test skips.
- A path under the account's home on kovacs goes on a board with a tilde, never with the account name. vc's scan before a push reads each seat's board text, and one finding holds the push for each seat.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and each act on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
