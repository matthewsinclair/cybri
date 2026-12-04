---
verblock: "2026-12-04T02:53:01Z:v0.81: vc - fold 40, the sweep and v0.1.0 wait for hv's try"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST9bc6d82: the Agentic Build Swarm. The devShell's criterion (AC-8936fb24.1) needs the Linux fix I0732fb2 on main and one measure-only run on kovacs, with hv's go, a new notice, and an ACK.**

- The lock commit (native/nix/flake.lock) and dc's note on what nix develop leaves in /tmp land after the wider text sweep, each as a commit of its own.
- Then one remove act on kovacs takes the leftovers of acts 2 to 4, the install, and both key lines (decision 150). Act 3's job records go to rhadamanth first.
- hv's next round: the measure-only run, how package 8936 closes, and whether package 2bc7 (the worker layer) starts.
- The pool's four limits and its architecture wait for package 55ba, with live prices. A Mac that builds Cybri needs libclang (vc's todo 49).

**Wider text sweep (hv's decision 152): one stack of cc's 192 texts, dc's fix Ibbd3a2e, and ic's Linux fix I0732fb2, with ic's 11 texts if hv takes them. It waits for hv's try: one script of cc, then one dialog.**

- After hv's answers: cc's one chain (about 15 min), vc's landing, and the push as hv says.

**First versioned cut, v0.1.0 (hv's decision 154: as much done for release, and then released, as possible). dc's size is S with no Rust change. It waits for hv's go, because a cut pushes code, a tag, and a GitHub release.**

- With it: ic's new "Status" section of the README, which waits for hv's word.

**STbbeccc1: Cybri/Functions. On hold, not started (hv's decision 144).**

## Upcoming Work

- The web view reaches hv's installed cybri-top at a release cut, on hv's word. cybri-top on hv's PATH needs a host at cybri/0.3, and gyges is at cybri/0.2 (decision 130).
- Next code cycle: issue If53a1f6 (three more ends of a stream that read as a failure, S).
- The live run of step2.bats with OOMPolicy=kill (I49e8d74 is closed): the next kovacs install does it.
- The live proof of the seal lens on a real project.
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).
- A push of code needs hv's word. Commits that touch only the whiteboard, intent/.canon, intent/st, intent/issues, and intent/wip.md are pushed with no new word (hv's decision 148).

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
- A UI or UX change goes on hv's machine from a local build, for hv to try, before the final run and the cut (hv directive 1).
- Text that a person reads: a label is the noun of the thing, with no needless definite article (hv's decision 146).
