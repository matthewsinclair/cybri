---
verblock: "2026-12-01T13:25:00Z:v0.66: vc - quiesced at fold 28 for hv's move; try 3 to be asked again"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2/0d4c4793 and STaeb93a7: the code cycle of decision 122. Compile tries 1 and 2 were red on clippy and rustfmt only; the owners folded each fix into its bank. dc's chain is 8c5b332e. The Desk denied try 3's ask (01M8RTZK) at the quiesce for hv's move, so dc asks again after the bounce, then runs try 3 and the chain. vc lands on its END.**

- The stack, in order: cc-1 66a5f9e4, cc-2 c6031873, cc-3 b01740eb, ic-B1 and ic-B2 (picked onto cc-3), cc-B3a a7ac11ee, cc-B3b bbe3b445, cc-B3c 8d454c6c, ic-B4, ic-B5 1548a7ea, then dc-2, dc-1, and dc-3, and the lock commit (80 new crate versions, none moved, ratatui on crossterm alone). Each pick's patch-id equals its source.
- AC-0.13's I/O-error and panic paths are read in the code: a try_init error did not restore, so ic's new ic-B5 restores there, with new test AT-0.18. At the landing: re-cite AT-81f8306a.43 if 081d has landed (its test is renamed for cybri/0.3).
- The Linux-only fixes land with stubs; their live proof on kovacs is in the next cycle (decision 129).
- The kovacs remove is done and checked. kovacs stays a test host for Linux builds and tests, not a worker for real work (decision 127).

**ST9bc6d82: the Agentic Build Swarm. hv said go (decision 121). The measures are done: gyges builds Cybri as fast as rhadamanth (30.38 to 34.95 s against 32.48 to 32.83 s), and a bats job takes 1.15 times rhadamanth's time. The install on gyges stays at cybri/0.2 (decision 126).**

- The next cycle (decision 128): 081d is banked (cc-S1 4dc3d145, ic-S2 548a680d, cc-S3 a778bcd2), with the bump to cybri/0.3 (decision 130). cc-S1 and ic-S2 need a rebase onto the new ic-B5. dc plans 8936 and d9ae.
- With it: a kovacs test install under a new notice, a live step2.bats run, and the first image (2bc7) on kovacs, if kovacs can run a nested guest at a useful speed. The gyges install needs an update act to 0.3.
- The pool's four limits and its architecture wait for package 55ba, with live prices. A Mac that builds Cybri needs libclang (vc's todo 49).

## Upcoming Work

- The live proof of the seal lens on a real project, which waits for devbin's own release 0.1.37 (devbin's work, not Cybri's).
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
