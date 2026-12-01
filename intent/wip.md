---
verblock: "2026-12-01T09:26:00Z:v0.62: vc - fold 26, kovacs remove queued"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. Package 81f8 is done (303a266c) and pushed (ab5d185d): the record run on kovacs is accepted (decisions 118 and 119). Next: the spike's remove on kovacs (decision 120), granted first after fold 26's bounce; then go or stop on the spike, which hv has not yet ruled.**

- The record run passed step2.bats 7 of 7, and its counts equal row kovacs-gates-job. The peak came from the journal (7.3G); the highest anon was 6.71 GiB, with no OOM kill. The gates lane stays at 8 GiB.
- hv's try of the approver's key: approvals.list is empty, and the client refuses a grant of a job that is not parked, with nothing signed.
- Open for the next code cycle: Ic9bb1eb (a cybrid restart loses a job's end and memory peak), I893cef9 (step2.bats checks its names before the submit), and the residuals of decision 112.
- The spike's remove on kovacs (dc's todo 34): kovacs-sysadm ACKed notice 7072dab7, and ask 01M8RE3GSJ5YPWW9Y2GV26SJ6J is queued. After it, Cybri runs nothing on kovacs, which shares rhadamanth's hardware; gyges stays as the separate machine.
- Before a go on the pool (ST9bc6d82), measure two points: speed on gyges against rhadamanth (kovacs ran 1333 s against the row's 1111 s), and the cost of each host's install.

**STaeb93a77076efadc: the Swarm view, as the binary `cybri-top` (decision 117). ic's design and 13 criteria are in, with hv's points of 2026-12-01 (decisions 114, 116, and 117). It waits for the next code cycle (decision 108).**

## Upcoming Work

- The live proof of the seal lens on a real project, which waits for devbin's own release 0.1.37 (devbin's work, not Cybri's).
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (decision 30).
- The next code cycle: the Swarm view as cybri-top (decision 117), Id5e5e97 (the tool words of three MCP tools), I8311b73, Ie336160, I893cef9, and Ic9bb1eb.
- ST9bc6d82, Agentic Build Swarm: no package starts before hv's go. For its pool, hv sets the four limits and chooses the architecture from the prices.

## Rules

- No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and hv's go. What the sysadmins of kovacs and gyges need from hv goes through the Desk (decisions 52 and 84).
- Each cargo or bats run needs a slot from the Desk. A run on kovacs holds each lane of rhadamanth.
