---
verblock: "2026-11-28T15:57:28Z:v0.27: vc - after the sixth bounce; hv's decision 50 for the live run"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Steps 1 and 2 are proven. The next milestone is step 3: the cost of a job to an agent, measured in two arms, and one live run by one Claude through the MCP tools.**

The path to step 3:

1. ic changes the harness by hv's rulings after the dry run (hv's decisions 48 and 49). The sandbox of Claude Code stays for arm one's shell. The two calls that hold the 4 tests that fail in it come out of the red job in both arms, so both arms run the same 20 calls. At each run's start, the sandbox also denies the shell the files of the other sessions in the temp directory that each Claude session shares, and the listing of that directory, and a probe checks each part before the run.
2. A new dry run of arm one on the red job goes alone on rhadamanth. If its answer differs from the expected one again, vc comes back to hv.
3. The 12 runs go alone on rhadamanth, for about 2 hours, with a cap of USD 2 for each run: two arms, a green and a red job, three times each.
4. vc reads the counts and gives hv the table, with the baseline of 2026-11-27 beside it. hv rules on the pass line, and on go or stop.
5. The live run: one Claude runs steps 1 and 2 through the MCP tools, with no script. hv gave the go for its one job on kovacs (hv's decision 50). It still needs hv's ruling on its plan, its cost on the key, and its cap, and then a new notice to kovacs-sysadm, with its read. cc's draft plan is complete, and cc reads its audit of devbin's gates again against the tools that changed on kovacs. vc puts the plan's open points to hv while the 12 runs go, so that the live run can follow the measure.

Beside the path:

- The unit of the bring-up scripts (530a) is open on one point: the tree has no record of the work directory that the seats made on kovacs by hand, with the way to remove it. dc writes it as a short README beside the scripts, with a fix of one stale check in its probe, as one bank. Its light proof runs after the 12 runs. Then vc lands it, and 530a closes.
- No run of Cybri goes beside a run of the measure: a load can push one of its calls past its bound.
- vc lands each bank on its builder's proof, one bank at a time, and pushes through `bin/devbin push-scanned` after each landing.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a new go of hv. vc relays between the seats and kovacs-sysadm, because they cannot reach each other by name (hv's decision 37).

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 and 2 are proven, step 3 is in progress, and steps 4 and 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- For hv to place: the units that waited for step 2's proof. vc holds them until hv rules go or stop on step 3, because none is on the path, and hv can ask for one sooner. A unit of size S that counts the bytes of open transfers against the floor of free bytes; a unit of size XS that lets a send go on after an interrupted one; a line in cybrid's log when a stop ends a job's unit (size XS); a guard for the two writers of the policy's shape outside Rust; and a comment-only correction in `tests/step2.bats` and in the lens test. No package is made before hv's word.
- For hv with the live run's plan: three settings for a job's environment that forbid a fetch by cargo and an install by rustup. kovacs-sysadm asks that the one for rustup goes onto kovacs before the live run, and cc proposes all three after it. The one setting first is size XS in the tree, and one more act on kovacs that needs hv's go.
- After the measure: the shape of a job's steps in the tool `cybri_submit`, which a fresh Claude had to probe (size XS as a worked example with a test, or size S through the schema). hv ruled that the measure takes the interface as it is on main (hv's decision 47).
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- The measure's harness is ic's (hv's decision 41): bare headless runs on an API key of hv's, Opus 5.5 at medium effort in both arms. hv confirmed the spend on the key (hv's decision 45). The dry run gave arm one on the red job at USD 0.19, with 11 calls and 4420 output tokens by the measure's rule, and arm two on the green job at USD 0.30, with 15 calls and 8849 output tokens. That is one run of each, on different jobs: a hint that arm two is not below arm one, and no result. The baseline of 2026-11-27 counted 40 calls for the red job and 31 for the green one.
- hv gave the API key in a file that git ignores. Only ic's harness reads it, and no seat reads or searches that file.
- In arm one, the sandbox of Claude Code holds the Claude's shell. It denies reads of the main checkout, each seat's scratch, the key's place, hv's key stores, the config directory, the state directory, and each other project of hv. The rest of hv's home stays readable. A block of the whole home costs one more dry run. The sandbox gives no terminal and runs no setuid tool, and the docs of Claude Code name no setting for either. It gives the shell the temp directory that each Claude session of the account shares, and no variable moves that.
- For hv with the live run's plan: the first build of the spike on kovacs fetched 12 crates into the account's cargo registry. kovacs-sysadm agrees that they stay as a shared cache, and it takes them out at an upkeep on hv's word. hv's decision 16 says that dc removes all of the spike at its end, so this is hv's to accept.
- hv owes one thing when the measure is in: the pass line, with go or stop.
- On a board, a seat names a scratch by its seat and a path inside it, never by a path of hv's local directories, and a board never says where a secret is (vc's decision 5).
- Step 2's job reads as incomplete, because 101 of its 3315 tests are skipped on kovacs, and a skip is never a pass. The proof holds the job to the counts of one recorded run of the gates on kovacs, of 2026-11-28. kovacs-sysadm's upkeep of 2026-11-28 moved Rust and cargo-deny on kovacs after that run. So a new replay of step 2 first needs a new recorded run, and the live run's job on kovacs can count differently.
- devbin's test of `brew style` fails on kovacs with today's Homebrew, and it can reach the network. The Desk filed it in devbin's project. Cybri's fix is on its own side: no brew in the reach of a job, so that test skips.
- A path under the account's home on kovacs goes on a board with a tilde, never with the account name. vc's scan before a push reads each seat's board text, and one finding holds the push for each seat.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
