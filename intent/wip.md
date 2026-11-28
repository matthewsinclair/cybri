---
verblock: "2026-11-28T18:13:23Z:v0.34: vc - the eighth localfold; the 12 runs go on in the background"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Steps 1 and 2 are proven. The next milestone is step 3: the cost of a job to an agent, measured in two arms, and one live run by one Claude through the MCP tools.**

Each seat folds for hv's eighth compact of 2026-11-28, and no seat is released. After the compact, each seat runs `/in-session`, picks up, and goes on from its resume line with no new go. The Desk grants no new run until then. The 12 runs of the measure go since 17:39:23Z and keep going in the background through the fold. kovacs-sysadm read the notice of the live run and gave its ACK.

The path to step 3:

1. The 12 runs go alone on rhadamanth, for about 2 hours, with a cap of USD 2 for each run: two arms, a green and a red job, three times each. Arm one's shell runs in the sandbox of Claude Code, and both arms run the same 20 calls in the red job (hv's decisions 48 and 49). At each run's start, the sandbox also denies the shell the files of the other sessions in the temp directory that each Claude session shares, and a probe checks that before the run. The dry run of arm one passed with these settings. A second dry run of arm one passed with the wider read block that the Notes describe. The probe also checks that a request of the shell through Claude Code's own proxy to an outside host fails, and that check held at the first probe of the 12 runs. After a run of arm one, the harness moves what the run left in the sandbox's temp places into the run's own directory, so that each run starts clean. If a subject lists the shared temp directory in one of the 12 runs, the measure stops after that run.
2. vc reads the counts and gives hv the table, with the baseline of 2026-11-27 beside it. hv rules on the pass line, and on go or stop.
3. The live run: one Claude runs steps 1 and 2 through the MCP tools, with no script. hv gave the go for its one job on kovacs (hv's decision 50). hv ruled on its plan (hv's decision 51): its cap is USD 6, and it does not wait for the fix of `cybri_submit`. cc's plan is complete: the Claude is told to run each job once, a watch cancels a second job on kovacs at once, and reads before the session stop the run if kovacs is not as the plan says. In the measure, a Claude sent a trial job and cancelled it before a test ran. hv ruled that the rule of one job on kovacs stays in that case too (hv's decision 53), and the Claude is told to send no trial job there. ic read the plan and found no limit of headless mode that changes the run, and ic runs it in a live mode of the measure's harness. The job on kovacs is expected to read as incomplete, as step 2's job does, and that by itself does not fail the run. kovacs-sysadm read the notice and gave its ACK with no objection. The live run follows the measure and dc's light slot, on the Desk's grant.

Beside the path:

- The unit of the bring-up scripts (530a) is open on one point: the tree has no record of the work directory that the seats made on kovacs by hand, with the way to remove it. dc wrote it as a short README beside the scripts, with a fix of one stale check in its probe, as one bank, and vc read it before its commit. Its light proof runs after the 12 runs. Then vc lands it, and 530a closes.
- No run of Cybri goes beside a run of the measure: a load can push one of its calls past its bound.
- vc lands each bank on its builder's proof, one bank at a time, and pushes through `bin/devbin push-scanned` after each landing.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a new go of hv. vc relays between the seats and kovacs-sysadm, because they cannot reach each other by name (hv's decision 37).

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 and 2 are proven, step 3 is in progress, and steps 4 and 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- For hv to place: the units that waited for step 2's proof. vc holds them until hv rules go or stop on step 3, because none is on the path, and hv can ask for one sooner. A unit of size S that counts the bytes of open transfers against the floor of free bytes; a unit of size XS that lets a send go on after an interrupted one; a line in cybrid's log when a stop ends a job's unit (size XS); a guard for the two writers of the policy's shape outside Rust; and a comment-only correction in `tests/step2.bats` and in the lens test. No package is made before hv's word.
- After the live run (hv's decision 51): three settings for a job's environment that forbid a fetch by cargo and an install by rustup. They go in together, as one small unit: dc changes the policy's template (size XS), one act on kovacs installs it, and a record run shows that no test result changes. That act needs hv's go.
- After the measure: the shape of a job's steps in the tool `cybri_submit`, which a fresh Claude had to probe (size XS as a worked example with a test, or size S through the schema). In the measure, 2 of the first 4 sessions of arm two sent a trial job that the host accepted, and cancelled it before a test ran. hv ruled that the measure takes the interface as it is on main (hv's decision 47), and that the live run does not wait for the fix (hv's decision 51).
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- The measure's harness is ic's (hv's decision 41): bare headless runs on an API key of hv's, Opus 5.5 at medium effort in both arms. hv confirmed the spend on the key (hv's decision 45). The dry run gave arm one on the red job at USD 0.18, with 13 calls and 5257 output tokens by the measure's rule, and arm two on the green job at USD 0.30, with 15 calls and 8849 output tokens. In arm one, 2 of the 13 calls ran no test, because the sandbox denied their place for logs. In arm two, 6 of the 15 calls went to probing the shape of a job's steps. That is one run of each, on different jobs: a hint that arm two is not below arm one, and no result. The baseline of 2026-11-27 counted 40 calls for the red job and 31 for the green one.
- hv gave the API key in a file that git ignores. Only ic's harness reads it, and no seat reads or searches that file.
- In arm one, the sandbox of Claude Code holds the Claude's shell. It denies reads of hv's whole home and of the per-user temp directory of macOS. Inside the home, the shell reads only the shell's startup files, git's config files, the shell's functions directory, and the Rust toolchain. Until 2026-11-28 17:15Z the deny took only the projects, the seats' scratch, the key stores, and the config and state directories, and no command of a dry run read the rest. What a shell reads goes to the API in the session's own requests, so a network deny does not make a readable place safe. A probe checks each limit in the real sandbox before each run: the home, the two temp directories, a unix socket, and the network. The sandbox gives no terminal and runs no setuid tool, and the docs of Claude Code name no setting for either. It gives the shell the temp directory that each Claude session of the account shares, and no variable moves that. The shell can list that directory, and no deny holds against the listing, so it can see the names of the entries there and nothing in them. ic reads each command of the subject after a run, and says if one lists it.
- hv owes one thing when the measure is in: the pass line, with go or stop.
- On a board, a seat names a scratch by its seat and a path inside it, never by a path of hv's local directories, and a board never says where a secret is (vc's decision 5).
- Step 2's job reads as incomplete, because 101 of its 3315 tests are skipped on kovacs, and a skip is never a pass. The proof holds the job to the counts of one recorded run of the gates on kovacs, of 2026-11-28. kovacs-sysadm's upkeep of 2026-11-28 moved Rust and cargo-deny on kovacs after that run. So a new replay of step 2 first needs a new recorded run, and the live run's job on kovacs can count differently.
- devbin's test of `brew style` fails on kovacs with today's Homebrew, and it can reach the network. The Desk filed it in devbin's project. Cybri's fix is on its own side: no brew in the reach of a job, so that test skips.
- A path under the account's home on kovacs goes on a board with a tilde, never with the account name. vc's scan before a push reads each seat's board text, and one finding holds the push for each seat.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
