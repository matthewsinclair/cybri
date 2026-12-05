---
verblock: "2026-12-05T04:32:04Z:v0.82: vc - fold 41, v0.1.0 waits for hv's review"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST9bc6d82: v0.1.0. Main a83b8b71 holds the code (If53a1f6 and the release prep, pushed). hv's decision 166: the measure-only run on kovacs, then the cut on green. Both wait for hv's review of the day's plan (FOLD ORDER 41).**

- The measure-only run (dc, size S): notice 6 to kovacs-sysadm, its ACK, one heavy Desk grant (5 to 10 min, bound 30 min). Its green gives AT-8936fb24.1 and the Linux green of I0732fb2's tests. Then decision 162 narrows AC-8936fb24.2, package 8936 closes, and I0732fb2 closes.
- The cut (dc, size S, one slot of about 6 min), at once on green. No seat commits on main while it runs. If the run is not green as planned, vc asks hv again.
- The remove on kovacs (dc, size M, decision 150): one light harness run, notice 4, hv's go, and kovacs-sysadm's ACK. Act 3's job records go to rhadamanth first.

**STbbeccc1: Cybri/Functions. On hold, not started (hv's decision 144).**

## Upcoming Work

- After the cut: package 2bc7, the worker layer (dc, size L, with cc's rulings and decision 165); issue I36eb60d (ic, XS); dc's three XS doc items (todo 38).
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
