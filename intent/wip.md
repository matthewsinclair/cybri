---
verblock: "2026-12-05T17:13:19Z:v0.86: vc - fold 44, end of day, 2bc7 run 5 waits for hv's go"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST9bc6d82: v0.1.0 is released at 70321912 (tag v0.1.0, 2026-12-05). Package 2bc7, the worker layer, is landed. Next: run 5 of its VM proof on kovacs.**

- Package 2bc7 (dc, hv decision 169): the module landed as 65f19451 and is pushed. Then, local only: 648079cd (devbin source), ac0d9526 (nixpkgs source and docs out of the image, and a list of 5 known findings, decisions 182 and 183), afbe1a57 (gitMinimal, decision 184), and 2ee6829c (a short TMPDIR for the VM's sockets and a path check, decision 185). A code push needs hv's word.
- The VM proof on kovacs, by notice 7: runs 1 to 4 each found a fault, and each was fixed. Run 4 proved AC-2bc7c49e.2 on the real image (0 findings, 5 known, 4 plants stop). Run 5 at 2ee6829c: notice 7 (sha256 67414b81) is with the Desk, which asks hv once; then kovacs-sysadm's ACK and the grant. AC-2bc7c49e.1 closes on its green.
- kovacs is clean after each run. Only act 1's Nix and its own state stay there.
- For hv, from the cleanup: Intent's 5 oldest backups, cc's 5 KB bundle of devbin 4c74669c, and git branch -D of dc's five landed 2bc7 branches.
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
