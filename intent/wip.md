---
verblock: "2026-11-28T07:48:34Z:v0.4: vc - the snapshot at the localfold before hv's compact of each seat"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Step 1 is proven. The next milestone is step 2: a job on kovacs, in a workspace made at a revision that came over ssh, that survives a closed connection.**

Each seat is folded for hv's compact, and no seat is released. After the compact, each seat runs `/in-session`, picks up, and goes on from its resume line with no new go.

The path to step 2, in order:

1. hv: the commit for the bank of ic's bridge (4078 part 3), which only hv can make, and the start of kovacs-sysadm, whose ack each run on kovacs needs.
2. ic: the bridge and the ssh endpoint (4078 part 3). Its bank is staged on main's tip in ic's worktree `ic-4078-p3`. After hv's commit come its red, its proof, and its END. Then a fix of two tests that can hang (XS), and the trace flag for hv's transcript.
3. cc: part 2 of step 2's host side (025d), the proof on kovacs. Part 1, the grants and the host's mirror on one host, is on main.
4. dc: the launcher for a transient unit (ab5b), which is written and not banked, and the bring-up on kovacs (530a): the install and remove scripts, the mirror repositories, and each agent's key line.

Beside that path:

- cc: the `lens_unknown` unit (1c95) is banked on `cc/1c95`. It waits for ic's signature of its shape, and then for vc's landing.
- ic: the MCP server (a5eb) waits for hv's review of a real job's transcript (hv's decision 30). ic's proposal for its tools is `docs/research/cybri-mcp-tools.md`.
- vc: lands each bank on its builder's proof, one bank at a time, on main's tip. After each landing, vc pushes through `bin/devbin push-scanned`.

Each run of cargo or bats needs a slot from the Desk, which grants nothing until the seats are back from the compact.

## Active Steel Threads

- ST1d6c2e2: the build spike. Step 1 is proven, step 2 is in progress, and steps 3 to 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Step 3, the measure: the MCP server (a5eb). hv rules on the pass line when the measure is in (hv's decision 11).
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 2, for hv to place: a unit of size S that counts the bytes of open transfers against the floor of free bytes, and a graceful stop of cybrid on SIGTERM.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- Open with hv: the commit for the bridge's bank. Open with hv and blocking nothing: where the MCP server is registered for step 3's measure, the bash handler of push-scanned, and vc's refused announces.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
