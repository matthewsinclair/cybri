---
verblock: "2026-12-05T08:36:27Z:v0.84: vc - fold 42, the remove done, 2bc7 next"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST9bc6d82: v0.1.0 is released at 70321912 (tag v0.1.0, 2026-12-05, hv decisions 166 to 168). Next: package 2bc7, the worker layer.**

- Package 2bc7 (dc, size L, hv decision 169): one NixOS module, with cc's rulings (decision 165). dc sends cc its questions, writes the module, then runs dev slots and one proof chain. vc lands it.
- Cybri has nothing on kovacs: the remove of acts 2 to 4 is done (2026-12-05), and kovacs-sysadm's after-check is clean. Only act 1's Nix and the crates stay there.

**STbbeccc1: Cybri/Functions. On hold, not started (hv's decision 144).**

## Upcoming Work

- The pool's four limits and its architecture wait for package 55ba, with live prices. A Mac that builds Cybri needs libclang (vc's todo 49).
- cybri-top on hv's PATH needs a host at cybri/0.3, and gyges is at cybri/0.2 (decision 130).
- The live run of step2.bats with OOMPolicy=kill: the next kovacs install does it.
- For a later round of hv: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
- A push of code needs hv's word. Commits that touch only the whiteboard, intent/.canon, intent/st, intent/issues, and intent/wip.md are pushed with no new word (hv's decision 148).
- A UI or UX change goes on hv's machine from a local build, for hv to try, before the final run and the cut (hv directive 1).
- Text that a person reads: a label is the noun of the thing, with no needless definite article (hv's decision 146).
