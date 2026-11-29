---
verblock: "2026-11-29T15:53:01Z:v0.50: vc - fold 16; the host bank's stack grows green"
---

# Work In Progress

DOING and TODO only; finished work lives in its commit, its closed issue or its satisfied criterion. Lead each focus item with its thread's id in bold, copied as Intent printed it, eg `ST3f9a2c1` or `ST0000`: the SessionStart hook shows the first such line as the session's `WIP:` line.

The live state is on the whiteboard: `intent wb status`, and `intent wb show <seat>` for a seat's items and its resume line. This file is the snapshot that the mediator, vc, writes at a milestone, at a fold, and at the end of a day.

## Current Focus

**ST1d6c2e2: the build spike. The host bank of step 5 is in its build as one stack, the package ST1d6c2e2/81f8 (hv's decisions 89, 90, and 91). Next: the rest of the stack, one proof chain, then one install on kovacs on hv's go.**

- hv read the threat model's third draft (AC-0.4), and its fourth draft is on main (adf644a). The fourth draft records hv's design of step 5 (decision 91) and devbin-cc's finding that a seal line is the project's own report.
- hv took each recommendation of cc's plan of the host bank (decision 89). Under hv's rule of one release cycle for all the code that is needed (decision 90), step 5's own parts are in the same stack. So the bank has one proof chain, one install on kovacs, one record run, and one move of the wire to cybri/0.2, about XL.
- Step 5's design (decision 91): one approver identity, whose key lives only on rhadamanth, grants a parked job by the digest of its work, and never through an MCP tool. Each secret lives in a file of its own in cybrid's state directory on each host, reaches a task by a pipe, and is removed from the task's logs in each encoded form.
- The package has 30 criteria (AC-81f8306a.1 to .30): 28 that the proof chain proves, and 2 that the record run on kovacs proves after the install. vc added .30 for the install's parts of the host bank, after dc checked its text.
- The stack so far, each commit green by its builder's dev run: cc's shapes commit, its packages 4, 12, 3, 14, 15, 18, 20, and 21, and the types of 17, with check all green over them; ic's six commits on them; and dc's first commit, the install's parts. Still to come: cc's packages 5, 6, 7, 16, the host part of 8, and the rest of 17; ic's parts of 17, 8, and 5; and dc's package 12.
- No test runs systemd. The fakes prove how the host reads a memory kill, and no real kill runs on kovacs in this bank, because a kill needs a test project in the policy of kovacs, which is an act of its own. vc puts this residual to hv with the install's go.
- devbin's seal line is on devbin's main (5dda4aa), local, for devbin's next release, which needs hv's word. It is the one change that Cybri needs from devbin's release cycle.
- The study of FleetLayer went to ccusage-vc for review by Ccusage's Team (decision 87).
- While hv is away, devbin-vc wears the pen and the Desk (hv's decisions 65 and 83). hv sees only the windows on rhadamanth.

No run of Cybri goes on kovacs without a new notice to kovacs-sysadm and a go of hv. What the sysadmins of kovacs and of gyges need from hv goes through the Desk (hv's decisions 52 and 84).

Each run of cargo or bats needs a slot from the Desk. A seat releases a stretch when no next run is ready. A run on kovacs holds each lane of rhadamanth.

## Active Steel Threads

- ST1d6c2e2: the build spike. Steps 1 to 3 are proven, hv gave its go, and part 2 of hv's thesis shows a gain. The host bank of step 5 (81f8) is in its build, and steps 4 and 5 are open.
- ST9bc6d82: Agentic Build Swarm. hv accepted it as Cybri's target (hv's decision 28). No package starts before hv's go.

## Upcoming Work

- Now, after the Desk's bounce: the seats finish the stack in the order of cc's plan (its ninth form, 42d326cd). Then the stack is made linear in the order cc, ic, dc, and dc runs one proof chain on it, which vc reads and lands.
- For hv, with the install's notice: the go for the one install on kovacs, and the memory limit of each lane. cc proposes 8 GiB for the lane gates and 2 GiB for each of the two jobs of the lane proof, 12 GiB of 15.07 GiB. Before the install, kovacs-sysadm checks that systemd on kovacs prints the memory peak in its summary of a unit, because the record run reads the peak there.
- Then one record run on kovacs. It shows that no test result changes, and it reads the memory peak of each job unit.
- For hv: devbin's next release, which carries the seal line, and its sweep. Then the live proof of the seal lens on a real project.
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
- A job unit that succeeds is unloaded at its end, so its MemoryPeak cannot be read after the job. So cc's launcher runs systemd-run with no --quiet, and the summary line of the memory peak goes into cymgr's log.
- Later gates are hv's: each act on kovacs, and a release of devbin.
- For the pool's package of ST9bc6d82, hv sets its four limits and chooses its architecture from the prices.
