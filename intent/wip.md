---
verblock: "2026-12-01T18:16:00Z:v0.67: vc - globalfold 30, chain 6 runs overnight, then the landing"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2/0d4c4793 and STaeb93a7: land the code cycle of decision 122. Proof chain 6 (01M8SCQD) runs whole at aa231975 overnight. At the bounce, vc reads its END; on green, vc lands the stack.**

- The stack, in order: cc-1, cc-2, cc-3, ic-B1, ic-B2, cc-B3a, cc-B3b, cc-B3c, ic-B4, ic-B5, dc-2, dc-1, dc-3, and the lock commit. cc's line ends at 26dcc881, and dc's chain at aa231975. Each pick has its source's patch-id.
- At the landing: the AT rows go red then green from the seats' TSVs, ic's AT-0.18 among them. Re-cite AT-81f8306a.43 if 081d has landed.
- hv's try of cybri-top --live from a local build passed (decision 132), so nothing else holds the landing.
- After the landing: cc finds which tests leave the cymgr-* dirs in TMPDIR, and vc sends the Desk a clean-up plan.

**ST9bc6d82: the Agentic Build Swarm. The next cycle (decisions 128 to 130).**

- 081d (cybri/0.3) is banked on ic-B5: cc-S1, ic-S2, and cc-S3. It is rebased onto main after the landing.
- dc's 8936 (a Nix devShell) and d9ae (Nix packages), size S each, go to hv with two questions: the flake's first inputs, and a Rust overlay.
- ic's issues Ie2e0e7c (an unreachable host's row layout) and I71c0ab5 (fatline::client's 500 ms test bound).
- A kovacs test install under a new notice, a live step2.bats run, 2bc7's first image on kovacs, and gyges's update act to 0.3.
- The pool's four limits and its architecture wait for package 55ba, with live prices. A Mac that builds Cybri needs libclang (vc's todo 49).

## Upcoming Work

- The live proof of the seal lens on a real project, which waits for devbin's own release 0.1.37 (devbin's work, not Cybri's).
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).
- The push of the commits after ab5d185d waits for hv's word.

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
- A UI or UX change goes on hv's machine from a local build, for hv to try, before the final run and the cut (hv directive 1).
