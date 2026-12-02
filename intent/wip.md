---
verblock: "2026-12-02T18:28:00Z:v0.74: vc - night fold, Cybri holds for hv"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST9bc6d82: the Agentic Build Swarm. hv started the day's development at 12:15Z (the Desk's relay). Three landings went to main and were pushed: ic's (f5b2b0db), dc's Icff3812 (afa67bb6), and cc's stack (7560d48d). At the night fold, each open item waits for hv.**

- The live kovacs proof of Ic9bb1eb's fix (decisions 127 and 129). Act 1, Nix 2.34.3 from Ubuntu apt, is done on kovacs (12:45Z). Act 2, dc's test install of cybri 0.3 from main 7560d48d, waits for one thing: the path of hv's approver public key file, which hv gives in vc's window. Then kovacs-sysadm asks hv for the two authorized_keys lines. Act 3 is cc's live step2.bats run, which gives AT-0d4c4793.59 to .61 their red and green and satisfies AC-0d4c4793.3 again.
- dc's 8936 (a Nix devShell) and d9ae (Nix packages): the flake is on dc/nix (49e37f3d), not tested. Act 4 builds it on kovacs after act 2 (vc decision 8: nixpkgs stable, nixpkgs' Rust, no overlay).
- 2bc7's first image on kovacs, and gyges's update act to 0.3.
- The pool's four limits and its architecture wait for package 55ba, with live prices. A Mac that builds Cybri needs libclang (vc's todo 49).

**STaeb93a7: the swarm view. AC-0.3 is satisfied (AT-0.19, landed 98a96923).**

- AC-0.5 (`--url`) waits for package 4, the web view, or for hv's descope.

## Upcoming Work

- The live proof of the seal lens on a real project, which waits for devbin's own release 0.1.37 (devbin's work, not Cybri's).
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).
- Main is pushed after each landing (hv's decisions 133 and 135). Board-only commits are pushed with no new word (vc decision 7).

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
- A UI or UX change goes on hv's machine from a local build, for hv to try, before the final run and the cut (hv directive 1).
