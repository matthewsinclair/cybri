---
verblock: "2026-11-28T10:24:09Z:v0.12: vc - hv named the kovacs-sysadm session"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Step 1 is proven. The next milestone is step 2: a job on kovacs, in a workspace made at a revision that came over ssh, that survives a closed connection.**

Main holds each part of the client and of the host that step 2 needs. The path to step 2 is now two windows on kovacs, in order:

1. dc: the first window, the bring-up. Its bank is the final one of the install, remove, and probe scripts (530a), with each fix from the critic's review, at a base with no bridge. kovacs-sysadm reads the scripts before they run. The window runs the build, the install, the probe, and the launcher's proof (ab5b).
2. dc: what the second window needs. The window's bank is the one with cybri over ssh (068ff42), with no graceful stop in it (hv's decision 33). dc gives the install a form for that window, with the agent's grant for devbin alone and a HOME of their own for the gates, and makes the bundle. cc's `tests/step2.bats` is final for it, for part 2 of step 2's host side (025d).
3. The second window on kovacs: cc's proof of step 2. One replay runs the release gates of devbin on kovacs, for about 30 minutes. Then seven reds and the proof run on rhadamanth, on the answers that the replay kept. The window needs its own notice, kovacs-sysadm's read, and hv's second go, in kovacs-sysadm's session.

Beside that path:

- ic: the MCP server (a5eb). hv reviewed the contract on the transcript of one real job and finds it good (hv's decision 36). cc signs the send inside its submit tool.
- dc: step 1's replay on main's tip (6fe5, size XS), after the first window on kovacs. The policy that `tests/step1.bats` writes lacks a field that main now needs, so the replay cannot start a cybrid. It lands before step 3's measure.
- vc: lands each bank on its builder's proof, one bank at a time. The banks on the path land first. A bank that another seat's landing overtakes goes onto the new tip, and it runs only its proof again when the two share no file. After each landing, vc pushes through `bin/devbin push-scanned`.

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth, and it needs kovacs-sysadm's ack and hv's go there. Before a window starts, each ready run on rhadamanth goes first.

## Active Steel Threads

- ST1d6c2e2: the build spike. Step 1 is proven, step 2 is in progress, and steps 3 to 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Step 3, the measure (cc55, size M): one Claude runs steps 1 and 2 through the MCP tools, with no script, and a job's cost is counted in two arms (hv's decision 35). Both arms have the same Claude, the same task statement, and the same counting rule: a shell and the project's verbs with no cybrid, against cybri's MCP tools alone. Each arm runs a green and a red job three times. The MCP server is registered in local scope (hv's decision 31). vc places the unit when the server is on main and step 2 is proven. hv rules on the pass line when the measure is in (hv's decision 11).
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 2, for hv to place: a unit of size S that counts the bytes of open transfers against the floor of free bytes, and a unit of size XS that lets a send go on after an interrupted one.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- No question is open with hv. hv named the session that is kovacs-sysadm now (hv's decision 37), and vc relays dc's notice for the first window to it. hv's go for each window on kovacs is given in kovacs-sysadm's session.
- Step 2's job reads as incomplete, because 100 of its 3315 tests are skipped on kovacs, and a skip is never a pass. The proof holds the job to those counts.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
