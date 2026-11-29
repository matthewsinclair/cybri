---
verblock: "2026-11-29T20:31:35Z:v0.53: vc - day-end wrap; the push waits for hv's word"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. The host bank of step 5, the package ST1d6c2e2/81f8, has its code complete and green by each builder's run (hv's decisions 89 to 91 and 94 to 96). Next: the Highlander fixes for the stack, one proof chain, the landing, then one install on kovacs on hv's go.**

- The package has 33 criteria (AC-81f8306a.1 to .33): 31 that the proof chain proves, and 2 that the record run on kovacs proves after the install.
- The stack: cc's code on cc/81f8 (460d405, 681 tests passed); ic's 20 commits on it, tip 29e501f on ic/81f8 (724 passed at e1692dd, then one doc-only commit); dc's three commits on dc/81f8, to move onto ic's tip. The stack's base is adf644a, and it shares no path with main since then.
- On 2026-11-29 hv set three tasks for the day's end (decision 98): docs in sync with the code, a Highlander review of the code, and a lean of the docs and boards. Each seat records one issue for each Highlander finding, and the fixes go into the stack before its one proof chain (decision 90).
- Next day: the Highlander fixes, the stack moved onto main's tip (devbin 0.1.37 at bc13f2b), dc's one proof chain with each seat's planted defects, and the landing. cc's doc commit B for the stack's design.md and threat-model.md lands after the stack.
- The day's issues: 99 open (cc 45, ic 34, dc 20), with 2 high. hv chooses at the next session start which of them go into the stack before its one proof chain (vc's todo 48 holds the recommendation).
- The push of main at the day's end waits for hv's word. The push scan matched its email pattern on two OpenSSH key type names in dc's issue I5179890, which are not addresses, and this session's permission check refused a push after vc changed the scan's file. hv chooses: two exact allow lines and the push, a reword and a reset of main, or the push tomorrow.
- hv sees only the windows on rhadamanth. While hv is away, devbin-vc wears the pen and the Desk (hv's decisions 65 and 83).

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a go of hv. What the sysadmins of kovacs and of gyges need from hv goes through the Desk (hv's decisions 52 and 84).

Each run of cargo or bats needs a slot from the Desk. A seat releases a stretch when no next run is ready. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 to 3 are proven, and hv gave the go (decision 80). Part 2 of hv's thesis shows a gain on W1 (decision 85). The host bank of step 5 (81f8) is in its build, and steps 4 and 5 are open.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- For hv, with the install's notice: the go for the one install on kovacs, and the memory limit of each lane. cc proposes 8 GiB for the lane gates and 2 GiB for each of the two jobs of the lane proof, 12 GiB of 15.07 GiB. The notice also holds a check that systemd on kovacs gives the memory peak, a check of `ssh-keygen -Y verify` on kovacs, and the approver's key with its passphrase. hv tries one list and one approval at the install.
- The residuals that vc puts to hv by kind with the install: no real memory kill on kovacs; insight 7's result item (a match in the result, with "rotate the secret") is not built; a verb's class, the surface, and the lane are the host's word, which no digest covers; a touch key needs a later change.
- Then one record run on kovacs. It shows that no test result changes, and it reads the memory peak of each job unit.
- The live proof of the seal lens on a real project, now that devbin 0.1.37 is out.
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm; the lens records with declared filters, and the client's follow mode (hv's decision 30).
- At the end of the spike: the remove on kovacs, read by kovacs-sysadm first.

## Notes

- Step 2's proof job on kovacs reads as incomplete: 101 of its 3,315 tests skip there, and a skip is never a pass. kovacs-sysadm's upkeep of 2026-11-28 moved Rust and cargo-deny after the recorded run, so a new replay of step 2 first needs a new recorded run.
- Issue Id401266 (the TAP lens reads a skipped bats test with a `#` in its name as a pass) closes with the host bank's landing: its fix is in package 4.
- With a passphrase on the approver's key, hv types it 3 times to list the parked jobs and then approve one: once for each ssh connection and once for the signature. The two commands need a terminal.
- No run has measured an interactive session: by ic's read of claude's code, it puts an MCP call in the background after 2 minutes. Each measure ran headless.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
