---
verblock: "2026-12-06T14:50:23Z:v0.87: vc - fold 45, end of day, 2bc7 run 5 is RED, hv's questions wait"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST9bc6d82: v0.1.0 is released at 70321912 (tag v0.1.0, 2026-12-05). Run 5 of package 2bc7's VM proof is RED at the first VM boot. The next VM step waits for hv.**

- Package 2bc7 (dc, hv decision 169): the module landed as 65f19451 and is pushed. Then, local only: 648079cd (devbin source), ac0d9526 (nixpkgs source and docs out of the image, and a list of 5 known findings, decisions 182 and 183), afbe1a57 (gitMinimal, decision 184), and 2ee6829c (a short TMPDIR for the VM's sockets and a path check, decision 185). A push waits for a later green and a new word of hv (decision 187).
- Run 5 on kovacs at 2ee6829c (hv's go, decision 186): the VM booted and sent no boot report in 900 s, and cybrid's first start failed past systemd's 90 s start timeout. Decision 177's premise, full speed under nested virtualisation, is false. kovacs is clean.
- The image scan passed again in run 5: 0 findings, 5 known, and the 4 plants stop the build. So AC-2bc7c49e.2 holds. Its AT row needs its id in a test file: dc's next 2bc7 bank adds it, and vc records the red and the green at that landing. AC-2bc7c49e.1 is not proved.
- The estate pause (hv's words at 05:11Z, by the Desk): no new work until hv reviews the estate plan. Three questions wait for that review, in one dialog round in vc's window: 2bc7's next VM step (dc recommends the start fix, longer bounds, and one full rerun on kovacs); the wire version for I5b9d15a's new refusal (cc and ic recommend cybri/0.4 in the same stack); gyges and cybri-top on hv's PATH (dc recommends: remove gyges, PATH later).
- Ruled by hv and held by the pause: the three removes (Intent's 5 oldest backups, dc's 5 landed 2bc7 branches, and cc's devbin bundle; decision 188), and 42ac's plan with the kovacs VM as the remote host (decision 190).
- The next code stack, after hv's choices: dc's 2bc7 fix (the seed clone in its own oneshot unit, check 7 for NRestarts 0, longer bounds, and boot measure lines) and cc's issue I5b9d15a, in one chain, then run 6 on kovacs.
- 13 commit messages on main carry a stamp later than the commit's own time. They stay as they are, and vc's watchout 3 marks them (decision 189).

**STbbeccc1: Cybri/Functions. On hold, not started (hv's decision 144).**

## Upcoming Work

- The pool's four limits and its architecture wait for package 55ba, with live prices. A Mac that builds Cybri needs libclang (vc's todo 49).
- cybri-top on hv's PATH needs a host at cybri/0.3, and gyges is at cybri/0.2 (decision 130). The third question above is about it.
- The live run of step2.bats with OOMPolicy=kill: the next kovacs install does it.
- For a later round of hv: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
- A push of code needs hv's word. Commits that touch only the whiteboard, intent/.canon, intent/st, intent/issues, and intent/wip.md are pushed with no new word (hv's decision 148).
- A UI or UX change goes on hv's machine from a local build, for hv to try, before the final run and the cut (hv directive 1).
- Text that a person reads: a label is the noun of the thing, with no needless definite article (hv's decision 146).
