---
verblock: "2026-11-29T18:32:20Z:v0.51: vc - fold 17; host bank code complete, proof chain next"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. The host bank of step 5, the package ST1d6c2e2/81f8, has its code complete but for one XS change (hv's decisions 89 to 91 and 94 to 96). Next: that change, one proof chain, the landing, then one install on kovacs on hv's go.**

- hv read the threat model's third draft (AC-0.4). The fourth draft is on main, and its approval bullet now records hv's decisions 94 and 95 (9c8a720).
- hv took each recommendation of cc's plan of the host bank (decision 89), one release cycle for all the code that is needed (decision 90), and step 5's design (decision 91). So the bank has one proof chain, one install on kovacs, one record run, and one move of the wire to cybri/0.2, about XL.
- A premise of decision 91 proved false: cybrid takes the identity that a hello names on its local socket, so any process in cybrid's account could grant a parked job with no key. hv then took a signed grant (decision 94): each grant carries the approver key's SSH signature over the host, the job, and the job's digest, and cybrid checks it against the approver's public key in the policy. hv closed a second gap (decision 95): cybri shows a parked job only when what it shows is that job's work, and it signs only that work's digest. No touch key is in this release. hv let the approver's key have a passphrase (decision 96).
- The package has 33 criteria (AC-81f8306a.1 to .33): 31 that the proof chain proves, and 2 that the record run on kovacs proves after the install.
- The stack, each commit green by its builder's dev run and read by vc off the commit: cc's code is complete (460d405, 681 tests passed); ic's 18 commits are on it (afe85cbd, 720 passed); dc's three commits are on ic's tip (3168eee). Open: ic's XS change for decision 96, with a short dev run. Then dc runs the one proof chain, with each seat's planted defects.
- No test runs systemd. The fakes prove how the host reads a memory kill, and no real kill runs on kovacs in this bank, because a kill needs a test project in the policy of kovacs, which is an act of its own. vc puts this residual to hv with the install's go.
- devbin's seal line (5dda4aa) is in devbin's 0.1.37 release, which ran on hv's go at the fold.
- The study of FleetLayer went to ccusage-vc for review by Ccusage's Team (decision 87).
- While hv is away, devbin-vc wears the pen and the Desk (hv's decisions 65 and 83). hv sees only the windows on rhadamanth.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a go of hv. What the sysadmins of kovacs and of gyges need from hv goes through the Desk (hv's decisions 52 and 84).

Each run of cargo or bats needs a slot from the Desk. A seat releases a stretch when no next run is ready. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 to 3 are proven, hv gave its go, and part 2 of hv's thesis shows a gain. The host bank of step 5 (81f8) is in its build, and steps 4 and 5 are open.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Now, after the Desk's bounce: ic's XS change for the passphrase and its short dev run. Then dc puts its commits on ic's new tip and runs the one proof chain on the stack, in the order cc, ic, dc. vc reads its END, counts the new tests against the planted defects, lands the stack on main, and makes the test rows and the criterion edits that its ledger names.
- For hv, with the install's notice: the go for the one install on kovacs, and the memory limit of each lane. cc proposes 8 GiB for the lane gates and 2 GiB for each of the two jobs of the lane proof, 12 GiB of 15.07 GiB. The notice also holds a check that systemd on kovacs gives the memory peak, a check of `ssh-keygen -Y verify` on kovacs, and the approver's key with its passphrase. hv tries one list and one approval at the install.
- The residuals that vc puts to hv by kind with the install: no real memory kill on kovacs; insight 7's result item (a match in the result, with "rotate the secret") is not built; a verb's class, the surface, and the lane are the host's word, which no digest covers; a touch key needs a later change.
- Then one record run on kovacs. It shows that no test result changes, and it reads the memory peak of each job unit.
- The live proof of the seal lens on a real project, after devbin's 0.1.37 release.
- For hv's next round: insights 2, 4, 9, and 11 of the note on FleetLayer, with the swarm.
- From hv's decision 30: lens records with declared filters, and the client's follow mode. vc proposes where each one lands, and hv gives each package its go.
- At the end of the spike: the remove on kovacs, read by kovacs-sysadm first.

## Notes

- The measure's harness is ic's (hv's decision 41): bare headless runs on an API key of hv's, Opus 5.5 at medium effort in both arms. The 12 runs cost USD 2.91, and the whole measure USD 3.77. Each run gave its expected answer.
- By cc's reading of the code, a job needs at least 2 API calls, so no design of the tools is more than 4.5 times under a shell that takes 9. With the four changes, the second measure took 4 or 5 calls on the green job and 5 or 6 on the red job.
- In the second measure, the harness set claude's two limits for one MCP call to 600 s by name, and each wait of up to 240 s came back with no error. By ic's read of claude's code, an interactive session puts an MCP call in the background after 2 minutes. No run has measured that.
- The count of 2026-11-27 is what two devbin sessions spent on each job that day, by their transcripts. It includes a driver written from a kit, a booking, and a report, so it is an upper bound. A shell with an exact task statement is already 3.4 to 5 times under it in calls.
- In the test on two workers, rhadamanth ran about 14.5 tasks at once on 16 cores under its policy of 8 jobs with 3 tasks each, at a 1-minute load of 125.4 at one run's start. A lane's size is hv's policy.
- hv gave the API key in a file that git ignores. Only ic's harness reads it, and no seat reads or searches that file.
- In arm one, the sandbox of Claude Code holds the Claude's shell. It denies reads of hv's whole home and of the per-user temp directory of macOS, with allows by name only. A probe checks each limit in the real sandbox before each run. The shell can list the temp directory that each Claude session of the account shares, so it can see the names of the entries there and nothing in them. In the 12 runs, no subject listed it.
- The `mktemp` of macOS with no template makes its directory in the per-user temp directory, whatever `TMPDIR` says. A test that counts what a script left in its own `TMPDIR` must give `mktemp` a template there.
- On a board, a seat names a scratch by its seat and a path inside it, never by a path of hv's local directories, and a board never says where a secret is (vc's decision 5). A host key's fingerprint goes by live message only.
- Step 2's job reads as incomplete, because 101 of its 3315 tests are skipped on kovacs, and a skip is never a pass. kovacs-sysadm's upkeep of 2026-11-28 moved Rust and cargo-deny on kovacs after the recorded run. So a new replay of step 2 first needs a new recorded run. The live run's job on kovacs counted as the recorded run did: 3,214 ok and 101 skipped.
- devbin's test of `brew style` fails on kovacs with today's Homebrew, and it can reach the network. It is devbin's issue Id4e6fa4, in devbin's next release, and vc gave devbin-dc the test's 71 lines of failure from the replay of step 2. Cybri's fix is on its own side: no brew in the reach of a job, so that test skips.
- Cybri's TAP lens reads only the first `#` of a line, so a skipped bats test whose name holds a `#` reads as a pass. No test of Cybri or devbin hits it today. It is issue Id401266, and its fix is in package 4 of the host bank.
- A path under the account's home on kovacs goes on a board with a tilde, never with the account name. vc's scan before a push reads each seat's board text, and one finding holds the push for each seat.
- Intent's issue Ie5462d5 (severity low) holds the refusal of an announce when one seat's inbox is at its bound. Intent has not put its fix in a sequence yet.
- A job unit that succeeds is unloaded at its end, so its MemoryPeak cannot be read after the job. So cc's launcher runs systemd-run with no --quiet, and the summary line of the memory peak goes into cymgr's log. By systemd's source at v259, systemd-run prints that line, with a right-aligned label, only with --wait and without --quiet, and only when the user manager gives the value.
- By OpenSSH's source at 10.5, `ssh-keygen -Y verify` only logs whether a key was touched and never requires it. So a touch key needs a check of its own in cybrid.
- With a passphrase on the approver's key, hv types it 3 times to list the parked jobs and then approve one: once for each ssh connection and once for the signature. The two commands need a terminal, and each other connection of cybri keeps BatchMode=yes.
- Later gates are hv's: each act on kovacs, and a release of devbin.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
