---
verblock: "2026-11-28T07:15:46Z:v0.3: vc - step 1 of the spike is proven, and step 2 is next"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Step 1 is proven. The next milestone is step 2: a job on kovacs, in a workspace made at a revision that came over ssh, that survives a closed connection.**

Step 1's proof is on main as 7ec360c (5b9d): through one cybrid on rhadamanth, the howto run of devbin 0.1.36 gave fail and its rerun gave pass, with the counts of 2026-11-27.

The path to step 2, in order:

1. hv: start kovacs-sysadm. Each run on kovacs needs its ack.
2. ic: the bridge and the ssh endpoint (4078 part 3). Its bank is staged, and it waits for one commit that only hv can make. Then a fix of two tests that can hang (XS), and the trace flag for hv's transcript.
3. cc: step 2's host side (025d), part 1 on one host: a grant for each identity, the host's mirror, and a job that survives a closed connection. Part 2 is the proof on kovacs.
4. dc: the bring-up on kovacs (530a), and the launcher for a transient unit (ab5b). Before them, the testkit guard for the shape's rules (38dd).

Beside that path:

- vc: lands each bank on its builder's proof, one bank at a time, on main's tip. After each landing, vc pushes through `bin/devbin push-scanned`.
- ic: the MCP server (a5eb) waits for hv's review of a real job's transcript (hv's decision 30). ic's proposal for its tools is `docs/research/cybri-mcp-tools.md`.

Each run of cargo or bats needs a slot from the Desk.

## Active Steel Threads

- ST1d6c2e2: the build spike. Step 1 is proven, step 2 is in progress, and steps 3 to 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Step 3, the measure: the MCP server (a5eb). hv rules on the pass line when the measure is in (hv's decision 11).
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- Open with hv, and blocking nothing but ic's bank: the commit for the bridge's bank, where the MCP server is registered for step 3's measure, the bash handler of push-scanned, and vc's refused announces.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
