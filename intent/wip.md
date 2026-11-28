---
verblock: "2026-11-28T11:26:47Z:v0.16: vc - the MCP server landed, and window 2 has hv's go"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Step 1 is proven. The next milestone is step 2: a job on kovacs, in a workspace made at a revision that came over ssh, that survives a closed connection.**

Each seat works from its resume line. After a compact, a seat runs `/in-session`, picks up, and goes on with no new go.

Main holds each part of the client and of the host that step 2 needs, and cybri's MCP server for step 3. The first window's bring-up is in place on kovacs: the binaries, cybrid as a user unit, and the agent's key line. The path to step 2 is the second window on kovacs, which has hv's go (hv's decision 40). Its bank is the one with cybri over ssh (068ff42), with no graceful stop in it (hv's decision 33). In order:

1. dc: the install. It puts the binaries with the bridge and a new policy on kovacs, and it restarts cybrid's unit once. The policy gives devbin's gates a HOME of their own and a job bound of 3600 s. From this install on, the agent's key line is live. kovacs-sysadm read the driver and the bundle. The install runs alone, on the Desk's grant.
2. cc: one replay of `tests/step2.bats` from rhadamanth, alone, for about 30 minutes. It runs the release gates of devbin on kovacs as one job, and it restarts cybrid's unit once while the job runs. kovacs-sysadm acks this part after it reads cc's files and cc's answers to its questions.
3. cc: seven reds and the proof on rhadamanth, on the answers that the replay kept. Then vc lands `tests/step2.bats` (part 2 of 025d) and the install's bank, and step 2 is proven.

Beside that path:

- dc: the bring-up's scripts (530a) go onto main's tip, run their light proof, and land.
- dc: step 1's replay on main's tip (6fe5, size XS), after the windows on kovacs. The policy that `tests/step1.bats` writes lacks a field that main now needs, so the replay cannot start a cybrid. It lands before step 3's measure.
- vc: lands each bank on its builder's proof, one bank at a time. The banks on the path land first. A bank that another seat's landing overtakes goes onto the new tip, and it runs only its proof again when the two share no file. After each landing, vc pushes through `bin/devbin push-scanned`.

hv is on an iPad with two windows, vc's and the Desk's. So each request for hv comes through one of them, and hv's go for a window on kovacs reaches kovacs-sysadm by relay, quoted with its time (hv's decision 38). vc also relays between dc and kovacs-sysadm, because the two cannot reach each other by name (hv's decision 37).

Each run of cargo or bats needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth, and it needs kovacs-sysadm's ack and hv's go. Before a window starts, each ready run on rhadamanth goes first.

## Active Steel Threads

- ST1d6c2e2: the build spike. Step 1 is proven, step 2 is in progress, and steps 3 to 5 follow.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Step 3, the measure (cc55, size M): one Claude runs steps 1 and 2 through the MCP tools, with no script, and a job's cost is counted in two arms (hv's decision 35). Both arms have the same Claude, the same task statement, and the same counting rule: a shell and the project's verbs with no cybrid, against cybri's MCP tools alone. Each arm runs a green and a red job three times. The MCP server is on main, and it is registered in local scope (hv's decision 31). vc places the unit when step 2 is proven. hv rules on the pass line when the measure is in (hv's decision 11).
- Steps 4 and 5. hv reads the threat model before step 5. Its second draft is in the thread.
- After step 2, for hv to place: a unit of size S that counts the bytes of open transfers against the floor of free bytes, and a unit of size XS that lets a send go on after an interrupted one.
- After step 3, from hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.

## Notes

- No question is open with hv. If devbin's gates must add a part of a toolchain to hv's account on kovacs, vc says so to hv before the replay.
- cc answers whether cybrid must write a line in its log when a stop ends a job's unit. The answer can become a unit after step 2.
- A path under a home directory goes on a board as a tilde or by its variable, never with the account name. vc's scan before a push reads each seat's board text, and one finding holds the push for each seat.
- Step 2's job reads as incomplete, because 100 of its 3315 tests are skipped on kovacs, and a skip is never a pass. The proof holds the job to those counts.
- An issue for Intent's project waits at the Desk for intent-vc: an announce is refused when one seat's inbox is at its bound.
- Later gates are hv's: the spike's go, the owner of a host's lanes, and anything on gyges.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
