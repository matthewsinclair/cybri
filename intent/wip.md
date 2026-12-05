---
verblock: "2026-12-05T11:45:51Z:v0.85: vc - fold 43, 2bc7 landed, the VM run next"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST9bc6d82: v0.1.0 is released at 70321912 (tag v0.1.0, 2026-12-05). Package 2bc7, the worker layer, is landed. Next: its VM proof on kovacs.**

- Package 2bc7 (dc, hv decision 169): the module, its image scan, and the VM proof driver landed as 65f19451 and are pushed (decisions 174 and 175). The devbin source landed as 648079cd, local only. The proof chain on rhadamanth was green, and it does not prove the Nix: rhadamanth has no Nix.
- The VM proof: kovacs has nested virtualisation (decision 177), and matts is in group kvm (decision 178). dc fills notice 7 (vm-proof.zsh on a bundle of main), vc puts the run to hv, and kovacs-sysadm ACKs. AC-2bc7c49e.1 and .2 close on its green.
- Cybri has nothing on kovacs: the remove of acts 2 to 4 is done (2026-12-05), and kovacs-sysadm's after-check is clean. Only act 1's Nix and the crates stay there.
- After 2bc7: cc's issue I5b9d15a (low), a refusal at admission for a host with no approver.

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
