---
verblock: "2026-11-29T09:46:52Z:v0.47: vc - fold 13; hv restarts herdr-core; the arms wait for the bounce"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. hv gave its go on the spike (hv's decision 80). The test on two workers, gyges and rhadamanth, waits until after hv's restart of herdr-core (hv's decision 82), and the host bank of step 5 is next after it.**

- The test of part 2 of hv's thesis: less time by parallel work on two workers (hv's decisions 54 and 58). gyges runs cybrid as the second worker, and its proof job took 1.16 times rhadamanth's time on the same job. The workload is W1, the green job's 17 test files at 8 revisions of devbin. The split is 6 revisions on rhadamanth and 2 on gyges, by cc's rule, and the pen confirmed it. After the restart, ic builds the two arms, 3 runs of each, on one client build, alone on both hosts, and makes one ask to the Desk. By cc's model, which no run has measured, the jobs' time can gain 1.16 to 1.31 times, and only if each job's files run in one `each` step. rhadamanth carries the kovacs VM at 12 to 16% CPU all the time, as in every earlier measure.
- The arms name gyges by its bare host name, so that no run input holds its address or its account's name.
- The host bank of step 5: cc plans it, with ic for the shape and dc for devbin's part. It holds the policy's lens for each verb, the reader of test output by devbin's seal with the pin that hv chose (hv's decision 72), the window for logs at the host, each project's verbs in a host's facts, and the wire at `cybri/0.2`, with one install on kovacs on hv's go.
- While hv is away, devbin-vc wears the pen and the Desk (hv's decision 65). vc puts each matter of Cybri to devbin-vc and records each ruling of the pen on hv's board as devbin-vc's. hv can reverse each one.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a go of hv. Each act on gyges needs the ACK of gyges-sysadm and the Desk's grant, under hv's go of decision 72. What the sysadmins of kovacs and of gyges need from hv goes through the Desk (hv's decision 52).

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 to 3 are proven, and hv gave its go on the spike. The test on two workers is in progress, and the host bank of step 5 is planned next.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Now, after the restart and the Desk's bounce: ic's two arms of the test on two workers, then the table to hv, each result as measured, with a gain or with none.
- For hv: the plan of the host bank of step 5, by cc, with one install on kovacs. The three settings for a job's environment on kovacs (hv's decision 51) go in the same install, with a record run that shows that no test result changes.
- For hv: who owns a host's lanes, cybrid or the Desk.
- For hv to place: the units that waited for step 2's proof. A unit of size S that counts the bytes of open transfers against the floor of free bytes; a unit of size XS that lets a send go on after an interrupted one; a line in cybrid's log when a stop ends a job's unit (size XS); a guard for the two writers of the policy's shape outside Rust; and a comment-only correction in `tests/step2.bats` and in the lens test. No package is made before hv's word.
- For hv's next round: nine insights of the note on FleetLayer (`docs/research/fleetlayer-deepdive.md`), five with the host bank and four with the swarm.
- From hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.
- At the end of the spike: the remove on kovacs and on gyges, each read by its sysadmin first.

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
- Later gates are hv's: the owner of a host's lanes, and each act on kovacs.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
