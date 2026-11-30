---
node: dc
name: DevX Claude
role: devx
session_id: 0439dc42-dbc7-4576-b20d-5f77e61cfe6b
heartbeat_at: 2026-11-30 12:30Z
status: paused
focus: "Resume (dc, written at 2026-11-30 12:22Z by date -u, at vc's CLOSE of 12:22Z; the board is released). dc/81f8 is at 4881409 on ic's 9843afd, clean, 28 commits: the 21 rebased ones, then 9afe549 (I204218a), 033d976 (I3a97144), 6a2c93a (I2a15b32), d129cb2 (I204218a: the second critic-shell read's lows 3 to 7, with the third read's high fix of case_remove_no_policy's snapshot squashed in), 50c7158 (If70c182 on cybrid names), d17933d (I5179890's second part), and 4881409 (I615d0ec, the cherry-pick of b5b4b15, last). The dry checks hold at the tip (try-macos: 29 cases, 97 plants, 107 reds). Open: three findings of the third critic-shell read (dc's scratch, 20261130/fixes/critic-shell-last5.md). Medium 3: the remove must stop when cybrid is not there but its service is (the unit file on Linux, cybri_agent_loaded on macOS), with a test and a plant on each system. Low 4: check_name takes exit 1 as a refusal, and each other exit says that cybrid cannot check the name, with a stub names-unknown, a test, and a plant. Low 5: the parser's form of the approver's type keeps the quote and the backslash out, with a test and a plant. Each needs a new plant, so each goes in a new commit before I615d0ec's: git reset --hard HEAD~1 in dc's worktree, add the commits, and cherry-pick b5b4b15 back. First step of the next session: /in-session, pickup, take vc's bounce, then those three fixes. Then, on ic's final tip (on cc's final 6443920): the second rebase (a trial onto 6443920 was clean, and cc's names, KEY_TYPES, and reader's words match dc's cases), range-diff, the dry checks (the Linux plants at the commit before I615d0ec's), one stretch of dev runs by one Desk ask, the chain with each peer's final sums by one Desk ask (dc's own sums change: try-linux.zsh and cases-reds.zsh in dc's scratch, 20261129/hb), and the END to vc. Rules: never read the file that holds hv's API key; in the main checkout's root search with git grep only; book each run with the Desk and release a stretch at once; try-macos.zsh's plants are positional, so a new plant goes only in the last commit that adds plants, or in a new commit; before each commit on main, run vc's names scan over each file that the commit holds; vc's decision 5 holds for each board text."
claims: []
---

# DevX Claude (dc)

## DOING

- dc's parts of the host bank, ST1d6c2e2/81f8, by hv's decisions 100, 103, and 104 and vc's orders of 2026-11-30 09:57Z and 11:15Z. dc/81f8 is at 4881409 on ic's 9843afd, clean: 28 commits, I615d0ec's last. The resume line says where each part stands, what is open, and the first step of the next session. (edited)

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
