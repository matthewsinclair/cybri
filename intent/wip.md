---
verblock: "2026-11-27T20:56:01Z:v0.2: vc - the snapshot at the end of 2026-11-27"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. The next milestone is step 1's proof: through cybrid, the howto run and its rerun give the counts and the verdicts that they give today.**

The path to step 1's proof, in order:

1. cc: the facade and cybrid's daemon mode (7d44), over the host core. Its work in progress is on `cc/7d44`, not yet built.
2. ic: the command line (5dcf). Part 1, the verbs over the fake of the facade, is written on `ic/5dcf` and needs its tests for each verb, its bank, and its proof. Part 2, the test through a real cybrid, comes after 7d44.
3. dc: the driver and the proof run of step 1 (5b9d), on the command line's contract that ic sent.

Beside that path:

- dc: push-scanned (6ffd), the scan before a push as a devbin command. Its handler is written on `dc/6ffd` and not yet run. Then the testkit guard for the shape's rules (38dd), which cc signs.
- ic: part 2 of the fatline unit (4078), the tree shapes, which cc signed. Its work in progress is on `ic/4078-tree`, not yet built.
- vc: lands each bank on its builder's proof, one bank at a time, on main's tip. Before each push, vc scans the tree and the whole history at the commit.

Each run of cargo or bats needs a slot from the Desk, which is folded until hv is back.

## Active Steel Threads

- ST1d6c2e2: the build spike. Step 1 is in progress, and steps 2 to 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Step 2, a job on a second host: the tree transfer and the bridge (4078 parts 2 and 3), the host side (025d), the bring-up on kovacs (530a), and the launcher for a transient unit (ab5b).
- Step 3, the measure: the MCP server (a5eb). Before it, hv says where the MCP server is registered for the spike's Claude. hv rules on the pass line when the measure is in (hv's decision 11).
- Steps 4 and 5. hv reads the threat model before step 5.

## Notes

- Nothing waits for hv now. Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
