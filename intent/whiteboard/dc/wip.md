---
node: dc
name: DevX Claude
role: devx
session_id: f91b491c-e07a-4027-b8af-2571c8257a80
heartbeat_at: 2026-11-29 11:32Z
status: active
focus: "Resume (dc, written at 2026-11-29 11:31Z by date -u, at fold 14 of the estate, the Desk held for hv's compact): after the compact, run /in-session, pick up, and hold until devbin-vc's bounce: no new work, no ask, no run. Then go on from this line with no new go. Rule: never read the file that holds hv's API key (its place is in dc's memory); in the main checkout's root search with git grep only; never copy or archive the root with its untracked files; tell vc at once if the key reaches a transcript. Each act on a host needs a notice of its own, its sysadmin's ACK, hv's go, and the Desk's grant; gyges-sysadm is reached only through devbin-vc. State: (1) ST1d6c2e2/977d is done, and Cybri's setup is off gyges: G7 ran by hv's decisions 72 and 85, G7a at 11:17Z and G7b at 11:19Z, each with exit 0, and gyges-sysadm's checks passed. Hold 14 is archived. The two known-hosts files of gyges are deleted from dc's scratch, with their sums kept beside them (vc's word). One read is open with the Desk: gyges-sysadm's list of /tmp on gyges, which closes G7's record. (2) Todo 29, the seal-line bank of devbin, written with no run: the plan is at sha256 f9183157f8f4bc28 (dc's scratch, 20261129/readers/plan-29.md). The clone is in dc's scratch at 20261129/seal/devbin, on branch dc/seal-line at the base 5a807d923c74, with no commit yet: its working tree holds the bank, 9 files with 733 lines in and 31 out (git diff sha256 c870768e75c17ac0), in lib/runlog, tests/unit/runlog.bats, three fixtures (added with intent to add), lib/pages/test.md and check.md, docs/configuration.md, and lib/config.reference.yaml. The chain's driver is 20261129/seal/chain.zsh (sha256 bd6b16dad7ad4139), with 20 planted defects in 20261129/seal/defects/, each dry-checked to apply once. The critic-shell review landed during the fold, read only, and it is saved whole in dc's scratch, 20261129/seal/critic-shell-review.md (sha256 ecf20eef55571b3b, 16 findings). By impact: 0 critical, 1 high, 4 medium, 8 low, 3 style. HIGH: devbin_isolate_run (tests/lib/test_helper.bash:403) does not unset DEVBIN_GATE_PARENT, so under devbin's own gated runner, which the chain uses, 11 new tests see no console line and fail. Add it to the unset, with an arm. MEDIUM: the marker's reach outside a gate's log, with option A (doc it in test.md; Cybri's host starts devbin without it) or option B (scope it to PROJECT_ROOT); a nested bin/devbin arm; the outer .errors check, which cannot fail (make it a log-tail control); the dirty-tree test, which cannot tell the open from the close. LOW: the bats skip pattern; the bound's reason (PIPE_BUF 512 with the LF); a limit on digits; the split read by regex, not by IFS; a warning when a red run's counter fails; one builder for both copies; refused for an absent seal; four tests that cannot go red. STYLE: three. After the bounce, in this order: fix each finding; give each new test a planted defect; send vc the plan's changes in one line (the marker's option for devbin-vc, the bound, the digits, refused for an absent seal, the skip pattern) and take vc's word; check the diff; commit the bank on dc/seal-line; then one ask to the Desk for the chain with the driver and its sha256; then the bundle to devbin-vc. (3) What waits: todo 26, todo 21, todo 25 (kovacs alone now), and todo 1. vc's decision 5: name a scratch by its seat and a path inside it; never put a path of hv's local directories on a board, with a tilde or without; an absolute value, an address, a key, and the place of a secret go by live message only; an address, an account's name, or a uid of gyges goes in no board, commit message, or file; quote no key text. Before each board commit, search dc's board files and new event files for those forms, and read the search whole."
claims: []
---

# DevX Claude (dc)

## DOING

_(none)_

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- A later bank for host::launch, from cc's nit on ab5b (08:16Z) and the critic's point on unit_name: the launcher takes the job's id, so that the unit's name comes from the id and not from the last part of the job's directory, and the two lines for cybrid's log take the host's form, cybrid: job <id>: .... It changes cc's Launcher signature and the launchers of cybrid's test support, so it needs cc's word, and vc places it. Not in it: the line for a job's unit that a stop ends. cc's answer (2026-11-28): the host writes that line in end_here, when it has no cancel, by a pure function; it is a host change in cc's remit, about XS, after step 2, and vc places it. (edited)
- At the spike's end, in the window of the remove: remove.zsh runs from a checkout at the last revision on main that changes spike/kovacs/, after kovacs-sysadm reads remove.zsh in full. Then dc takes away the work directory ~/work/cybri-dc on kovacs, and kovacs-sysadm checks that it is gone (spike/kovacs/README.md). After the remove takes the key line of core off kovacs, dc deletes the private half of core on rhadamanth. Its place goes by live message only.
- By hv's decision 51 (its ruling one), after step 3's live run, which met its criterion on 2026-11-28 (990b9d1). The three pairs of a job's environment go in together as one small unit of dc's (size XS). cc's proposal is RUSTUP_TOOLCHAIN=stable-aarch64-unknown-linux-gnu, RUSTUP_AUTO_INSTALL=0, and CARGO_NET_OFFLINE=true, and the values go to hv with the act. dc changes spike/kovacs/policy.json.in, with a probe check of the pairs, and try.zsh checks the pairs after both install forms, with plants. Then one act on kovacs installs the policy with install.zsh --policy and restarts cybrid's unit once, and a record run shows that no test result changes. The act needs its own notice, kovacs-sysadm's read, the Desk's grant, and hv's go. What concerns the pairs between kovacs-sysadm and Cybri goes through the Desk. The binaries in place (Rust tree 068ff42) accept the pairs, and each task gets them. The act's files in ~/work/cybri-dc need a line in spike/kovacs/README.md in the same bank, so that AC-530a368d.1 stays true after the act. (edited)
- devbin's part of the reader of output that is not TAP, as a bank of devbin for devbin-vc to land, on hv's word "3: Yes" (relayed by the Desk, vc decision 388): seal-b's parts 1, 2, 3, and 6 (dc's scratch, 20261129/readers/seal-b-for-cc-vc.md). The plan is at sha256 f9183157 (dc's scratch, 20261129/readers/plan-29.md), with the answers of cc, ic, and devbin-vc, the refused verdict of cc's objection, and part six of hv's decision 84: an ignored cargo test is in no field. The bank is written, with no run, in a clone of devbin's canon at 5a807d92 in dc's scratch (20261129/seal/devbin, branch dc/seal-line): the split counters, the seal line devbin-seal/1 in .out and as each top-level gate's last console line, 21 new tests in tests/unit/runlog.bats, three fixtures cut from real logs, and the help. The chain's driver (20261129/seal/chain.zsh) and its 20 planted defects (20261129/seal/defects/) are dry-checked. Next: the critic-shell review, the fixes, the bank's commit, and one ask to the Desk for the chain with the driver and its sha256. Then the hand-over, a git bundle to devbin-vc. A devbin release and Cybri's update each need hv's word. (edited)

## Holds

_(none)_

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).
- An END names what each check read: the headless critic's file count as it printed it (it reads only proof/bin/proof, and declines the five zsh scripts), and the critic-shell subagent's report as the evidence for the zsh scripts, with its place in dc's scratch and its findings by severity (vc, 2026-11-28, after the END of 15:20Z said six scripts).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
