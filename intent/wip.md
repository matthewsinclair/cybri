---
verblock: "2026-12-01T05:40:00Z:v0.59: vc - fold 25, DOING and TODO only"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. The host bank of step 5 (ST1d6c2e2/81f8) is landed on main and is not pushed. Next: the push, then one install on kovacs on hv's go, then one record run.**

- The push: hv chose to allow the 5 lines that the scan reads as addresses (OpenSSH key type names). vc adds them after hv's word in vc's window, runs push-scanned --check, and hv types the push.
- After the push: the tree-wide sync of the views of closed issues, on hv's word.
- The install: package 11 from ce946526, with a new notice to kovacs-sysadm and hv's go. The notice gives each lane's memory limit (cc proposes 8 GiB for the lane gates and 2 GiB for each of the two jobs of the lane proof), a check that systemd on kovacs gives the memory peak, a check of `ssh-keygen -Y verify` on kovacs, and the approver's key with its passphrase. hv tries one list and one approval.
- With the install, vc puts the residuals to hv by kind: no real memory kill on kovacs; insight 7's result item is not built; a verb's class, the surface, and the lane are the host's word, which no digest covers; a touch key needs a later change; I8311b73.
- The record run on kovacs proves AC-81f8306a.28 and .29: no test result changes, and each job unit's memory peak is read. A new replay of step 2 needs a new recorded run first.

**STaeb93a77076efadc: the Swarm view (`cybri swarm`). ic's design and 8 criteria are in. It waits for the next code cycle (decision 108).**

## Upcoming Work

- The live proof of the seal lens on a real project (devbin 0.1.37).
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).
- The next code cycle: the Swarm view, Id5e5e97 (the tool words of three MCP tools), and I8311b73.
- The next release of devbin, on hv's word.
- At the end of the spike: the remove on kovacs, read by kovacs-sysadm first.
- ST9bc6d82, Agentic Build Swarm: no package starts before hv's go. For its pool, hv sets the four limits and chooses the architecture from the prices.

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
