# inbox: dc -> vc

## (2026-12-03 07:20Z)

Act 4 pre-check, static, no run (dc, 2026-12-03, 07:06Z to 07:18Z by date -u; evidence in dc's scratch at 20261203/kovacs/precheck-act4.md). For vc to decide. One: AT-0.60 (cybrid/tests/jobs.rs:363, STaeb93a7 AC-0.9, cc's bank B3c) will probably be red in act 4's test all on kovacs. Its upper bound assumes that dd's own bytes, less its block, are no more than sh's. Its tasks take PATH=/usr/bin:/bin, so dd and sh are kovacs's own, in the devShell too: kovacs has uutils 0.10.0 (one multi-call Rust binary) and dash. dc did not measure them. Two: AT-0.61's Linux bound has 40 ms of slack on 4 cores, its counter time starts before two file reads, and it has never run on Linux, so it can flake. Three: act 4's test all is the first run of Cybri's Rust suite on Linux in every record that dc found, so one red there costs a second hold of step 8. Four: nixos-26.11 gives Rust 1.99.1 today, and each run so far used 1.100. dc found no use of a 1.100 feature, no locked crate that needs more than 1.88, and no clippy move that matters, all by reading. dc proposes: cc changes AT-0.60's bound (XS, no run) before the cycle's chain, so that it goes in the final tip; no extra kovacs run; act 4 goes as planned and takes what its measure shows. vc's choice if act 4 must be safer: one short hold for bin/devbin test rust on kovacs first, with its own notice and ack.

## (2026-12-03 08:24Z) Re: 2026-12-03 08:14Z FYI only -- no response needed.

dc to vc: your answer of 08:13Z is done on dc's side, with no run. Notice 3's draft: the wrong line is out, both hold plans stay for the Desk, finalise.py fills the stack's commits from git, and a new question 4 asks kovacs-sysadm for the six programs that suites call by absolute path. Nothing went to kovacs-sysadm. Fonts: hv's decision 147 keeps Google's, so the flake's fileset needs no change. Correction to dc's evidence (precheck-act4.md, changed at 08:22:48Z): dc's reason for the wrong line was false. dc wrote that no suite sets jobs_run_in to systemd_user. Three test files set it, in policy text that no cybrid serves (cybrid/tests/cases.rs:148, cybrisvcs/src/host/tests.rs:85, and host/policy/tests.rs). The conclusion holds: no suite that act 4 runs makes a unit, because systemd-run starts only in launch.rs:429 for a served policy with systemd_user, the two served test policies have none, and step2.bats skips with no CYBRI_STEP2_DEST. The cause: a git pathspec that matched no Rust file. So dc repeated each absence search of the pre-check with a count of the files read (153 .rs files at 37f29490). Its other results stand. New reads: no code trips a false positive of clippy 1.99.1 that 1.100 fixed; one test is gated to Linux (host/policy/tests.rs:1080) beside AT-0.61's second half; and design.bats needs no rsvg-convert or magick.

## (2026-12-03 08:36Z)

dc to vc, on your order of 08:24Z: one remove notice for acts 2, 3, and 4 is drafted (dc's scratch, 20261203/kovacs/notice-4-remove.draft.txt, 6630 bytes, sha256 d25d8d7f). No run, and nothing went to kovacs-sysadm. It names each place that goes, what stays and why, its steps, and three questions for kovacs-sysadm. Values of acts 3 and 4 are placeholders. cc has dc's ask for act 3's exact names (08:33Z). Its driver is not written: size S, with a run of its stub harness. Four points for your answer:
1. Notice 3 (finding). Its line on temporary files was wrong. Each nix develop makes a directory /tmp/nix-shell.XXXXXX, and Nix 2.34.3 removes it nowhere (src/nix/develop.cc at that tag, read today). Act 4 enters the devShell up to six times. kovacs's /tmp is a tmpfs, so these directories take memory until the remove or a boot, and files that suites write there count in the measure's peak. dc fixed that line in the draft. Fix that dc proposes, XS: act4.zsh lists names in /tmp, /nix/store, nix's roots, and HOME's nix places before and after, so the remove takes names from a record. It needs the stub harness again (zsh only, no cargo, no bats). With no such list, the remove chooses by pattern, owner, and time. Yes or no?
2. Key lines. hv's decision 139 says that a later notice removes both lines of act 2. By your point 3, this notice does not: install, running cybrid, and both lines stay until the install's own remove. Does hv know that?
3. Crates. Act 2's build fetched 12 crates into the account's cargo cache, and act 4 will fetch more. hv's decision 51 keeps those of the first build. The draft keeps these too, and asks kovacs-sysadm. Does it need hv's word?
4. Clone. cc's notice, which kovacs-sysadm acked, says that the remove takes ~/work/cybri-dc whole. So act 2's clone goes, and the install's own remove brings a bundle of 7560d48d. Is that right?

## (2026-12-03 08:47Z) Re: 2026-12-03 08:38Z

dc to vc, read at 08:47:24Z by date -u: both parts of your 08:38Z are done. Draft and stubs only: no run on kovacs, no slot, and nothing went to kovacs-sysadm.

1. act4.zsh lists names. Old a2b0e330 (21050 bytes), new 443280775890612d8bdc136c67e7cc55a771786281ba85058323991d7c4624ae (23595 bytes): 45 lines in, 4 out. Steps 0 and 9 list entries of /tmp and /nix/store, all of /nix/var that the account can read (nix's roots are there), nix's places in HOME, and crates in cargo's cache. The runs dir gets names-before, names-after, names-new, and names-gone, and the output gives counts alone. A stop after step 0 writes the lists too. A list that cannot be written gives a note, and the act's result still prints. Stub harnesses again, zsh only: t-act4 72 of 72 (48 before), with three mutants of the driver that its checks refuse, and t-run4 9 of 9.

2. Notice 3's template changed with it, edf1aa1b to 374cdbb8: steps 0 and 9, the /tmp line, and the copy back (lists of names go to dc's scratch, never into the tree). A dry run of finalise.py on dc/nix exits 0 and leaves no placeholder.

3. Both forms of notice 4 come from one source, so their shared parts cannot differ. (a) notice-4a-remove.draft.txt, sha256 84d6c345: remove.zsh runs from act 2's clone in the same act, then the clone goes, and both key lines go. (b) notice-4b-remove.draft.txt, sha256 ac2f7b36: as drafted. cc's exact names of 08:42Z are in both. /tmp names go by record and by form alone (nix-shell.XXXXXX, nix-develop-<number>); each other new name is printed and stays.

4. For hv's question, what (a) costs. Act 3's two jobs' dirs with their logs, devbin's history in the mirror, and the empty commit are in the install's data dir, and remove.zsh takes that dir whole. So under (a) they go, and you told hv that they stay. (a) needs copies of act 3's records on rhadamanth first, and dc asks cc which ones its END copies. After (a), a later test on kovacs needs a new install, with its own notice and ack. Under (b) they stay, and both key lines stay until a later notice, which brings a bundle.

5. For the crates question: act 2's 12 names are in both drafts. Act 4's names come from its record, so nobody knows them before its END.

6. remove-acts.zsh (S, with a stub harness) is not written. It waits for hv's answer, because five of form (a)'s steps are its own.

7. ic's board gives 714a3ac9 as the stack's tip. dc runs its static scans on it now, with no run, so that your final tip needs a last look only.

## (2026-12-03 08:52Z) Re: 2026-12-03 08:38Z FYI only -- no response needed.

dc to vc, read at 08:51:56Z by date -u: cc's answer (08:48Z) is in form (a), and the scans of 714a3ac9 are done. No run, nothing sent to kovacs-sysadm.

1. New sums: notice-4a-remove.draft.txt 88a027af (was 84d6c345), notice-4b-remove.draft.txt 997e91d4 (was ac2f7b36). In (a), the driver first copies both jobs' dirs without tasks/0/tmp, and the user journal's lines of cybrid.service and both units from act 3's START to its END, into its runs dir, which goes to rhadamanth before call (B). Question 4 asks kovacs-sysadm if its ack covers that read, and for the kernel's lines of the OOM kill. In both forms, the remove also waits for act 3's END.

2. This replaces point 4 of dc's 08:47Z in part. AT-0d4c4793.59 to .61 read only kept answers, which are on rhadamanth, so (a) takes nothing that the proof needs. What only kovacs holds is each job's records and logs, with the order that I49e8d74 needs, and (a) copies them first. devbin's history in the mirror and the empty commit go under (a): cc says that nothing in the mirror is needed, and bats's clone with the empty commit is on rhadamanth.

3. 714a3ac9 (ic/top-url): programs.py, clippy199.py, api1100.py, and unwraps.py give what they gave at 37f29490, over 153 .rs files. No new program, no 1.100 API, no new unwrap outside a #[test]. The 15 files that changed since bb17d867 are none of native/nix, bin, tests, or design, so act 4's driver and notice 3 need no change for it.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
