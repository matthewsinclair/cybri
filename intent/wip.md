---
verblock: "2026-12-01T03:41:00Z:v0.58: vc - the fold of 03:40Z, at the Desk's fold order"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. The host bank of step 5, the package ST1d6c2e2/81f8, is one stack that holds every open issue of 2026-11-29 (hv's decisions 100 to 106). The stack is landed on main as ebcd618f, and main is 94ddb87b, not pushed. Next: the push, then one install on kovacs on hv's go.**

- The package has 33 criteria (AC-81f8306a.1 to .33): 31 that the proof chain proves, and 2 that the record run on kovacs proves after the install.
- cc/81f8 is final at 6443920: 37 commits on fa57f0c, one for each of cc's issues (I6e790cd has two). fmt, test (701 passed), and clippy were green on its third try, and check doc was green on the final tree.
- ic/81f8 is final at ea688a01, on 6443920: cb5094c6 (69 commits, green in cargo and bats) plus one commit for Ia2c3cb7, where input_of takes its shape by reference. The proof chain found that lint at the OWNERSHIP gate, which ic's final run had not run; check all is green at ea688a01.
- dc/81f8 is at ac84495b, on ea688a01: 36 commits, with I615d0ec's commit last. The install's commit is 3a9f7179, the tip's parent.
- The proof chain 01M8PSCJQJ281VSCKB8YYNSFM2 is green, one whole run: dc's steps, all 12 red sets as planned, test all, and check all with its 10 gates. Earlier grants stopped at step 0 on faults in dc's driver, and at red plants of cc and ic that did not compile; each was fixed, and all 12 plants were compiled before the last run.
- hv's decisions of 2026-11-30: one home for each Highlander copy that the stack kept (103); I615d0ec's commit last, and package 11 and the remove at the spike's end from the commit before it (104); TASK_COLUMNS stays tied by AT-81f8306a.147 (105); the tool words of three MCP tools go to the next cycle as Id5e5e97 (106); hv types each push in vc's window (107); the Swarm view's new cybrid method goes in the next code cycle (108); no new right for its reach over ssh (109).
- The landing: ac84495b is on main as ebcd618f (177 cherry-picks, every patch id equal), and the install's commit on main is ce946526. The doc commits B of cc and ic are on main (92aa1065, e5f54279), and each seat closed its issues (I8311b73 stays open). vc's rows b0e5ca49 hold 189 new test rows, each red then green, and a new criterion AC-81f8306a.34 for decision 100. 32 of the 34 criteria are satisfied; .28 and .29 wait for the record run.
- The push: the scan found 10 findings, each an OpenSSH key type name that the email pattern reads as an address. hv chose to allow them (option a, through the Desk); vc adds the 5 allow lines after hv's word in vc's window, runs the scan again, and hv types the push. After the push: the tree-wide sync of closed issues' views, then package 11.

**STaeb93a77076efadc: the Swarm view. One CLI verb, `cybri swarm`, finds the swarm and draws hosts, cybrids, cymgrs, and cywkrs, as a text view and with `--url` as a local web view. ic's design and 8 criteria are in. It waits for the next code cycle (decision 108), in three packages: the new read method with cc, the verb and its text view, and the web view.**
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
- With a passphrase on the approver's key, hv types it 3 times to list the parked jobs and then approve one: once for each ssh connection and once for the signature. The two commands need a terminal.
- No run has measured an interactive session: by ic's read of claude's code, it puts an MCP call in the background after 2 minutes. Each measure ran headless.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
