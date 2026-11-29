---
verblock: "2026-11-29T11:24:49Z:v0.48: vc - fold 14; the two-worker test gained; gyges removed"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. hv gave its go on the spike (hv's decision 80). The test on two workers showed a gain, and gyges's setup is removed (hv's decision 85). Next: dc's chain for devbin's part of the reader of test output, then hv's read of the threat model's third draft and of the host bank's plan.**

- Part 2 of hv's thesis shows a gain on W1, the green job's 17 test files at 8 revisions of devbin. At medians of 3 runs, the jobs' time is 152.2 s for a shell on rhadamanth alone against 80.3 s for cybri's tools on rhadamanth and gyges (1.90 times), and the session is 161 s against 96 s (1.68 times). Against the shell's best form with no Claude, the machine time falls 1.52 times. The tools took 4 API calls against 9, and USD 0.104 against USD 0.110 a run. The test spent USD 0.690 of its cap of USD 5. ic's table states its conditions: the kovacs VM on rhadamanth, Spotlight's load on gyges, and a 1-minute load on rhadamanth of up to 125.4 at a run's start.
- gyges's setup is off: G7 ran under the Desk's grants, and gyges-sysadm checked it. One read of `/tmp` on gyges is open, as gyges-sysadm's first act after the bounce.
- cybrid owns a host's lanes (hv's decision 85, design section 9). On hv's hosts, a seat books each cybrid window at the Desk. At scale, on a cloud host with a pool of dynamic workers, cybrid admits the jobs by itself.
- When a host reads devbin's seal, a Rust test marked `#[ignore]` did not run: it is in no count, and a skipped bats test stays Incomplete (hv's decision 84, part six).
- The host bank of step 5: cc's plan, about L for cc and ic, M for devbin's part, and one install on kovacs that holds the three settings of a job's environment (hv's decision 51). hv reads the threat model's third draft and the plan, and then answers three questions in one round: where step 5's own parts go, two insights of the note on FleetLayer, and what the act on kovacs holds.
- devbin's part of the reader: dc's bank in a clone of devbin, with one proof chain at the Desk after the review of critic-shell. devbin-vc lands it, and a release of devbin needs hv's word.
- While hv is away, devbin-vc wears the pen and the Desk (hv's decisions 65 and 83). hv sees only the windows on rhadamanth.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a go of hv. What the sysadmins of kovacs and of gyges need from hv goes through the Desk (hv's decisions 52 and 84).

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 to 3 are proven, hv gave its go, and part 2 of hv's thesis shows a gain. The host bank of step 5 is planned next, and steps 4 and 5 are open.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Now, after the Desk's bounce: gyges-sysadm's read of `/tmp` on gyges, then dc's one chain for devbin's part of the reader.
- For hv: read the threat model's third draft and cc's plan of the host bank, then answer the plan's questions 1 to 3. vc can give hv both on one private page.
- Then the host bank, with its one install on kovacs on hv's go, and a record run that shows that no test result changes.
- For hv to place: the units that waited for step 2's proof. A unit of size S that counts the bytes of open transfers against the floor of free bytes; a unit of size XS that lets a send go on after an interrupted one; a line in cybrid's log when a stop ends a job's unit (size XS); a guard for the two writers of the policy's shape outside Rust; and a comment-only correction in `tests/step2.bats` and in the lens test. No package is made before hv's word.
- For hv's next round: nine insights of the note on FleetLayer (`docs/research/fleetlayer-deepdive.md`), five with the host bank and four with the swarm. Insight 4, admission only while a host has room, is the later control for a lane's size (design section 9).
- From hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.
- At the end of the spike: the remove on kovacs, read by kovacs-sysadm first.

## Notes

- The measure's harness is ic's (hv's decision 41): bare headless runs on an API key of hv's, Opus 5.5 at medium effort in both arms. The 12 runs cost USD 2.91, and the whole measure USD 3.77. Each run gave its expected answer.
- By cc's reading of the code, a job needs at least 2 API calls, so no design of the tools is more than 4.5 times under a shell that takes 9. With the four changes, the second measure took 4 or 5 calls on the green job and 5 or 6 on the red job.
- In the second measure, the harness set claude's two limits for one MCP call to 600 s by name, and each wait of up to 240 s came back with no error. By ic's read of claude's code, an interactive session puts an MCP call in the background after 2 minutes. No run has measured that.
- The count of 2026-11-27 is what two devbin sessions spent on each job that day, by their transcripts. It includes a driver written from a kit, a booking, and a report, so it is an upper bound. A shell with an exact task statement is already 3.4 to 5 times under it in calls.
- In the test on two workers, rhadamanth ran about 14.5 tasks at once on 16 cores under its policy of 8 jobs with 3 tasks each, at a 1-minute load of 125.4 at one run's start. A lane's size is hv's policy.
- hv gave the API key in a file that git ignores. Only ic's harness reads it, and no seat reads or searches that file.
- In arm one, the sandbox of Claude Code holds the Claude's shell. It denies reads of hv's whole home and of the per-user temp directory of macOS, with allows by name only. A probe checks each limit in the real sandbox before each run. The shell can list the temp directory that each Claude session of the account shares, so it can see the names of the entries there and nothing in them. In the 12 runs, no subject listed it.
- The `mktemp` of macOS with no template makes its directory in the per-user temp directory, whatever `TMPDIR` says. A test that counts what a script left in its own `TMPDIR` must give `mktemp` a template there.
- On a board, a seat names a scratch by its seat and a path inside it, never by a path of hv's local directories, and a board never says where a secret is (vc's decision 5). A host key's fingerprint goes by live message only.
- Step 2's job reads as incomplete, because 101 of its 3315 tests are skipped on kovacs, and a skip is never a pass. kovacs-sysadm's upkeep of 2026-11-28 moved Rust and cargo-deny on kovacs after the recorded run. So a new replay of step 2 first needs a new recorded run. The live run's job on kovacs counted as the recorded run did: 3,214 ok and 101 skipped.
- devbin's test of `brew style` fails on kovacs with today's Homebrew, and it can reach the network. The Desk filed it in devbin's project. Cybri's fix is on its own side: no brew in the reach of a job, so that test skips.
- A path under the account's home on kovacs goes on a board with a tilde, never with the account name. vc's scan before a push reads each seat's board text, and one finding holds the push for each seat.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: each act on kovacs, and a release of devbin.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
