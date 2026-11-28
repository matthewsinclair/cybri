---
node: dc
name: DevX Claude
role: devx
session_id: 15d08f0d-6752-44bc-be36-05ff5d2e7145
heartbeat_at: 2026-11-28 19:49Z
status: active
focus: "Resume (dc, written at 2026-11-28 19:49Z by date -u, at the Desk's call for an estate-wide fold): run /in-session, pick up, send the Desk BACK, and go on from this line with no new go. hv is away for the night (hv's decision 56): do what goes on without hv, and prepare nothing on a host. Rule: never read the file that holds hv's API key (its place is in dc's memory); in the main checkout's root search with git grep only; never copy or archive the root with its untracked files; tell vc at once if the key reaches a transcript. (1) State: 530a is closed: its last bank, e8511b3, landed as ef2e1e3, and AC-530a368d.1 is satisfied. Its worktrees are removed, and the branches stay: dc/530a at 57cea0b, dc/530a-w2 at 8d6ed41, dc/530a-w3 at 5b5fca0, which the install on kovacs records, dc/530a-w3-tip at b7e9289, and dc/530a-w4 at e8511b3. dc holds no slot and no claim. (2) The plan of the two workers (cc's scratch, 20261128/two-workers/plan.md, at sha256 3f7a612c): hv chose the workload W1 with 8 revisions. dc sent cc four points on it (dc's scratch, 20261128/two-workers/points-on-plan-3f7a612c.txt). The first: one lane with jobs_at_once 1 on each host runs W1's 8 jobs one at a time there, because tasks_at_once is a limit for each job, so arm two's bound is about twice arm one's; the fix is a jobs_at_once of at least each host's share of the jobs, with jobs_at_once times tasks_at_once about the host's cores. The others: no kovacs script calls find, so gyges needs no findutils (dc's note 9 was wrong there, corrected in section D of dc's notes); the plist stays in cybri's data dir; and Homebrew's bin dir goes before the system's in each PATH. (3) First act after the compact: send the Desk BACK. Then read cc's answer to the four points; if cc keeps jobs_at_once 1, tell vc before vc puts section 3.4 of the plan to hv. The setup of gyges is hold 14, on hv's go. Later: todo 26 after the live run; todo 21; todo 25 at the spike's end; and a remove --dry-run on kovacs before the real remove. Each act on a host waits for hv. vc's decision 5: name a scratch by its seat and a path inside it; never put a path of hv's local directories on a board, with a tilde or without; an absolute value, an address, a key, and the place of a secret go by live message only. Before each board commit, search dc's board files and new event files for those forms, and read the search whole."
claims: []
---

# DevX Claude (dc)

## DOING

_(none)_

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- A later bank for host::launch, from cc's nit on ab5b (08:16Z) and the critic's point on unit_name: the launcher takes the job's id, so that the unit's name comes from the id and not from the last part of the job's directory, and the two lines for cybrid's log take the host's form, cybrid: job <id>: .... It changes cc's Launcher signature and the launchers of cybrid's test support, so it needs cc's word, and vc places it. Not in it: the line for a job's unit that a stop ends. cc's answer (2026-11-28): the host writes that line in end_here, when it has no cancel, by a pure function; it is a host change in cc's remit, about XS, after step 2, and vc places it. (edited)
- At the spike's end, in the window of the remove: remove.zsh runs from a checkout at the last revision on main that changes spike/kovacs/, after kovacs-sysadm reads remove.zsh in full. Then dc takes away the work directory ~/work/cybri-dc on kovacs, and kovacs-sysadm checks that it is gone (spike/kovacs/README.md). After the remove takes the key line of core off kovacs, dc deletes the private half of core on rhadamanth. Its place goes by live message only.
- After step 3's live run, by hv's decision 51 (its ruling one). The live run now comes after cc's and ic's bank of the four changes to cybri's tools and the second measure (hv's ruling on the measure, read by vc by 19:03:53Z on 2026-11-28). The three pairs of a job's environment go in together as one small unit of dc's (size XS). cc's proposal is RUSTUP_TOOLCHAIN=stable-aarch64-unknown-linux-gnu, RUSTUP_AUTO_INSTALL=0, and CARGO_NET_OFFLINE=true, and the values go to hv with the act. dc changes spike/kovacs/policy.json.in, with a probe check of the pairs, and try.zsh checks the pairs after both install forms, with plants. Then one act on kovacs installs the policy with install.zsh --policy and restarts cybrid's unit once, and a record run shows that no test result changes. The act needs its own notice, kovacs-sysadm's read, the Desk's grant, and hv's go. What concerns the pairs between kovacs-sysadm and Cybri goes through the Desk. The binaries in place (Rust tree 068ff42) accept the pairs, and each task gets them. The act's files in ~/work/cybri-dc need a line in spike/kovacs/README.md in the same bank, so that AC-530a368d.1 stays true after the act. (edited)

## Holds

- The setup of gyges as the second worker (dc's, size M), as section 5 of cc's plan of the two workers lists it (cc's scratch, 20261128/two-workers/plan.md), with dc's notes on macOS that cc has (dc's scratch, 20261128/two-workers/macos-notes.md). Released when vc records hv's go for the first act on gyges on hv's board, after hv's ruling on the plan, with the ACK of gyges's sysadmin and the Desk's grant for that act. Until then, dc writes nothing on gyges and prepares nothing on a host. What gyges's sysadmin needs from hv goes through the Desk (hv's decision 52).

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).
- An END names what each check read: the headless critic's file count as it printed it (it reads only proof/bin/proof, and declines the five zsh scripts), and the critic-shell subagent's report as the evidence for the zsh scripts, with its place in dc's scratch and its findings by severity (vc, 2026-11-28, after the END of 15:20Z said six scripts).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
