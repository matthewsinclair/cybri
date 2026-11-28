---
verblock: "2026-11-28T10:07:47Z:v0.9: vc - hv's review of the contract, and the measure's two arms"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Step 1 is proven. The next milestone is step 2: a job on kovacs, in a workspace made at a revision that came over ssh, that survives a closed connection.**

The path to step 2, in order:

1. ic: cybri over ssh (4cfb): the ssh endpoint on the command line, and the send of a revision. It is ic's last bank on the path.
2. cc: `tests/step2.bats` for part 2 of step 2's host side (025d). It is a draft, and it waits for ic's 4cfb and for dc's bank of the second window. It replays the release gates of devbin once on kovacs.
3. dc: the final bank of the install, remove, and probe scripts (530a), with each fix from the critic's review. Then the first window on kovacs, the bring-up: the build, the install, the probe, and the launcher's proof (ab5b). kovacs-sysadm reads the scripts before they run.
4. The second window on kovacs: cc's proof of step 2, at the bank with the bridge and both client units. It needs hv's second go, in kovacs-sysadm's session.

Beside that path:

- cc: a graceful stop of cybrid (3ee0, size M). It has hv's go, and it never holds a window on kovacs (hv's decision 33). Its bank waits for 4cfb on main, because both change cybri's command line. Then it moves once, and its chain runs once.
- ic: the MCP server (a5eb) has its go. hv reviewed the contract on the transcript of one real job and finds it good (hv's decision 36). ic starts it after cybri over ssh.
- dc: step 1's replay on main's tip (6fe5, size XS), after the first window on kovacs. The policy that `tests/step1.bats` writes lacks a field that main now needs, so the replay cannot start a cybrid. It lands before step 3's measure.
- vc: lands each bank on its builder's proof, one bank at a time. ic's banks land first, because they are the path. A bank that another seat's landing overtakes goes onto the new tip, and it runs only its proof again when the two share no file. After each landing, vc pushes through `bin/devbin push-scanned`.

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth, and it needs kovacs-sysadm's ack and hv's go there.

## Active Steel Threads

- ST1d6c2e2: the build spike. Step 1 is proven, step 2 is in progress, and steps 3 to 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Step 3, the measure: the MCP server (a5eb), registered in local scope (hv's decision 31). The measure has two arms, with the same Claude, the same task statement, and the same counting rule: a shell and the project's verbs with no cybrid, against cybri's MCP tools alone (hv's decision 35). Each arm runs a green and a red job three times. vc places it as a unit of its own when the server is on main and step 2 is proven. hv rules on the pass line when the measure is in (hv's decision 11).
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 2, for hv to place: a unit of size S that counts the bytes of open transfers against the floor of free bytes, and a unit of size XS that lets a send go on after an interrupted one.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- No question is open with hv. hv's second go for kovacs comes with the second window.
- Step 2's job reads as incomplete, because 100 of its 3315 tests are skipped on kovacs, and a skip is never a pass. The proof holds the job to those counts.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
