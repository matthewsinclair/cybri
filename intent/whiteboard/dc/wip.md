---
node: dc
name: DevX Claude
role: devx
session_id: 0439dc42-dbc7-4576-b20d-5f77e61cfe6b
heartbeat_at: 2026-11-30 10:11Z
status: active
focus: "Resume (dc, written at 2026-11-30 10:00Z by date -u, after vc's BOUNCE of 09:57Z): run /in-session and pick up, then go on with doing 16, the steps of vc's order of 09:57Z on hv's decision 103, in their order. The plan of the three fixes on cc's commands is in dc's scratch, 20261130/fixes/plan-last3.md, and vc has it (dc's ask of 09:59Z). After the landing: close each issue with its commit, then todo 33, then package 11 (todo 26). Rules: never read the file that holds hv's API key; in the main checkout's root search with git grep only; book each run with the Desk and release a stretch at once; try-macos.zsh's plants are positional, so a new plant goes only in the last commit that adds plants, or in a new commit; before each commit on main, run vc's names scan over each file that the commit holds; vc's decision 5 holds for each board text."
claims: []
---

# DevX Claude (dc)

## DOING

- dc's parts of the host bank, ST1d6c2e2/81f8, by hv's decisions 100 and 103 and vc's order of 2026-11-30 09:57Z (the BOUNCE), which changes vc's order of 07:52Z so that dc does not wait for ic's final tip. dc/81f8 is c93f2a6 on ic's old tip 29e501f: dc's four earlier commits, then one commit for each of 16 issues (Ic7791e0, I8bba013, Ia2ade11, Ibd2a6e1, I5179890, I1856652, Iceea221, Ic0fe1ff, I5332267, Ie3ad352, I8bbf8ba, I63c3dca, I63cfff2, If70c182, Ib58d7af, Ie2a5ac0), and one more for Iceea221's read of its record. New tree files: spike/kovacs/helpers.zsh, traps.zsh, load.zsh, and tests/replay.bash. Test ids so far: AT-81f8306a.175 to .179 (vc's ranges .175 to .189, then .340 to .369). The middle dev run 01M8NT58MTEM6NZN9X46XG5PPH was green, and its red-text faults are fixed. Now, in this order: (1) rebase onto ic's 9843afd (21 commits), then range-diff and the dry checks; (2) I204218a, I3a97144, and I2a15b32 on cc's cybrid running and cybrid places, with the new calls in the stub cybri and cybrid; (3) If70c182: read whether install.zsh and probe.zsh can ask cybrid for the form of a name, and tell vc and cc; the copy of the reserved name goes in either case; (4) the chain driver with the sums at hand, zsh -n, and the second critic-shell read. On ic's final sha: one more rebase, range-diff, and the dry checks; then I5179890's second part (cc cut KEY_TYPES to ssh-ed25519 in 1c72217, and the install's own check of the approver key's type goes, with a case that shows cybrid's reader refuses another type before any change); then I615d0ec as the last commit of the stack (hv's decision 104): one helper in helpers.zsh for the check of a recorded file, in place of cybri_layout_recorded and cybri_macos_recorded, with the tests at the tip that cover it; package 11 and the remove at the spike's end run from the commit before it (todos 25 and 26); then one stretch of dev runs (cargo and heavy, plus bats), the chain driver with each peer's final sums, one Desk ask for the chain, and its END to vc (todo 32). Tell vc of any other issue of dc's whose fix keeps a second copy. (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- A later bank for host::launch, from cc's nit on ab5b (08:16Z) and the critic's point on unit_name: the launcher takes the job's id, so that the unit's name comes from the id and not from the last part of the job's directory, and the two lines for cybrid's log take the host's form, cybrid: job <id>: .... It changes cc's Launcher signature and the launchers of cybrid's test support, so it needs cc's word, and vc places it. Not in it: the line for a job's unit that a stop ends. cc's answer (2026-11-28): the host writes that line in end_here, when it has no cancel, by a pure function; it is a host change in cc's remit, about XS, after step 2, and vc places it. (edited)
- At the spike's end, in the window of the remove: remove.zsh runs from a checkout at the commit before I615d0ec's, the last commit of the host bank's stack (hv's decision 104). That is the commit that package 11's install runs from, and the install's binaries record names it, so its layout.zsh is the one whose sha256 the install recorded. kovacs-sysadm reads remove.zsh in full first. Then dc takes away the work directory ~/work/cybri-dc on kovacs, and kovacs-sysadm checks that it is gone (spike/kovacs/README.md). After the remove takes the key line of core off kovacs, dc deletes the private half of core on rhadamanth. Its place goes by live message only. (edited)
- Package 11: the one install of the whole stack of the host bank on kovacs (hv's decisions 89 to 91 and 94 to 96, and 90's one install): install.zsh --binaries --policy from the commit before I615d0ec's, the last commit of the stack (hv's decision 104), then one restart of cybrid's unit, and one record run that shows that no test result changes. The notice names that commit in place of the tag cybri/0.2: I615d0ec's commit changes layout.zsh, whose sha256 the live install on kovacs recorded, so the second form from the tag would stop. That commit has the same Rust as the tag. The new policy gives devbin's tasks the env pairs of package 10 (RUSTUP_TOOLCHAIN=stable-aarch64-unknown-linux-gnu, RUSTUP_AUTO_INSTALL=0, CARGO_NET_OFFLINE=true; hv's decision 51), each lane's memory limit, and the approver with its public key; the install makes the empty secrets' directory, and runs the policy's cases before its first change. The work dir's list in spike/kovacs/README.md gets the act's files (AC-530a368d.1). It is an act: its own notice (notes in dc's scratch, 20261129/hb/p12-design.md), kovacs-sysadm's read and ACK, the Desk's grant, and hv's go at its time. It waits for the stack's landing. (edited)
- Closes with the END of the stack's proof chain (vc, 2026-11-29): devbin-vc's sweep bc13f2b put devbin 0.1.37, the release that carries the seal line (devbin issue Ia5810c1, landed on devbin's main as 5dda4aa3), on Cybri's main as the last step of the release that ran on hv's go. The chain's test all, on the stack moved onto main's tip, shows the seal line on Cybri's own gates, and dc names it in the END. (edited)
- When the Highlander fixes of the host bank go in: record vc's ruling of 2026-11-29 in the four issues Iceea221, I204218a, Ic0fe1ff, and I5332267, with intent issues edit in the main checkout. The ruling (dc's proposal, vc's yes): remove.zsh may source helpers from the checkout (the cleanup traps, the newline test, and the job query), and the install's record names its temp files, so that a newer remove finds an older install's files. vc also asks cc to close I6a5b4a4 and I29dc607 as duplicates of I204218a and of I3a97144 with If70c182.

## Holds

_(none)_

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).
- An END names what each check read: the headless critic's file count as it printed it (it reads only proof/bin/proof, and declines the five zsh scripts), and the critic-shell subagent's report as the evidence for the zsh scripts, with its place in dc's scratch and its findings by severity (vc, 2026-11-28, after the END of 15:20Z said six scripts).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
