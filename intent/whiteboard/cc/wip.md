---
node: cc
name: Control Claude
role: control
session_id: dfd337fc-0dfa-4430-9f84-dcd661df8a92
heartbeat_at: 2026-12-03 10:14Z
status: active
focus: "cc, 2026-12-03 10:14Z by date -u: act 3 runs on kovacs since 10:14:03Z (the Desk's 01M8XN55, doing 19): one run, about 35 min, bound 4560 s. Before START, host key and free space (15.0 GiB) held. END goes to the Desk and vc; a red or a stop holds, with no second run. The stack with cc's four commits is on main and pushed (a4be1128); hold 12 waits for act 4's Linux halves. Rules: never read the file that holds hv's API key; git grep only in the checkout's root; no local path, address, or key on a board; names scan before each commit on main; book every cargo or bats run with the Desk; stamps by date -u; never --no-verify."
claims: []
---

# Control Claude (cc)

## DOING

- Ic9bb1eb's live kovacs proof (hv's decisions 129 and 145, vc decision 8). Stack landed by vc (record 7560d48d, pushed): picks f04f43e3, 9f1e6226, c8179882, and afbef722. Iaabb62b and I40574f4 are closed. AT-0d4c4793.58 is red then green. .59 to .61 (step2.bats grow tests) are to-write until the live replay, so AC-0d4c4793.3 reads unsatisfied. Act 3, in cc's scratch, not committed: driver (sha256 0135ca8f), wrapper (2aa644cc), step2.env (2772e5df, values by live message only), red driver for D1 to D7, client built at 7560d48d (Desk 01M8VEDP, green), bare devbin clone with 2a8c48c6, worktree cc-live at 7560d48d. Done: dc's act 2; six copies on kovacs (07:00:50Z, equal sums); host key EQUAL against records of 2026-11-28 and 2026-12-01; corrected notice 20261203/act3-notice-2.txt (sha256 7ec0966a); kovacs-sysadm's run ack YES, one run (the Desk's relay). Three reads on kovacs (07:16Z): DefaultOOMPolicy=stop, THP madvise, /usr/bin/dd is uutils's. cc's rule, set before the answers (stop or kill with madvise or never: ask at once), holds, and vc agreed at 07:16:42Z. uutils's dd (0.10.0 and main read; kovacs's version not known) has one 3 GiB buffer and one read, so the unit passes its limit. cc expects test 9 to pass: systemd's SIGTERM comes before cymgr writes dd's end. That order is not measured (I49e8d74). Asked: the Desk's 01M8XN55C0EG9DW12TCD65878D (09:53:17Z by date -u), on vc's go (live, before 09:51:27Z by date -u): hv released kovacs-sysadm (the Desk's words through vc), and its run ack stands for the six files. Heavy, alone, every lane, bound 4560 s, label live1; text act3-ask-2.txt (sha256 792d4d7f), named set unchanged (4eba4fc8). Checks before it: six names and six sums on kovacs equal the notice's (one read at 09:52:21Z), local sums, runs/, worktree, client. The Desk granted it (heavy, alone, every lane clear at 10:13:33Z). kovacs-sysadm, through the Desk, 10:13:47Z: "I see nothing against act 3". Read before START (10:13:53Z): host key equal to step2.env, five records of five, and kovacs-sysadm's answer of 2026-11-28; 15371 MiB free. START 10:14:03Z by date -u, label live1, run by setsid; START went to the Desk and vc, and the Desk passes START and END on to kovacs-sysadm. After END: cc's END reader gives dc's facts. One run: a red or a stop holds, and vc hears it at once with what the kept answers show. No read on kovacs after END that the notice does not name: dc's form (a) (hv's choice: the install goes after act 4) copies both jobs' dirs and the journal lines, in its own notice and ack. vc asks for systemd and kernel versions if kovacs-sysadm gives them. Then reds D1 to D7 on kept answers (booked), AT rows .59 to .61, AC-0d4c4793.3 through vc. dc's one remove notice for acts 2, 3, and 4 (draft, to run after act 4's END) has cc's names (dc's inbox, 08:42Z), and cc's END gives it both job ids, the empty commit's id, the probe dir's path, the free space before and after, each loaded cymgr-* unit, and what only kovacs holds of the records (dc's inbox, 08:48Z: cc asks dc to copy both jobs' dirs without tasks/0/tmp, and the journal lines, before the remove takes them). After act 3, next code cycle: I49e8d74 (OOMPolicy=kill in unit_command, XS) with iflag=fullblock on the proof's dd (vc, 07:09Z). hv's decision 146 (noun labels, few articles) rules text I write from now on, and changes nothing of act 3. (edited)

## TODO

_(none)_

## Holds

- Linux halves of AT-0.59, AT-0.60, and AT-0.61 of STaeb93a7 (AC-0.9), and the clock-read change (e41d45ec on main). Held until act 4's END: dc's act 4 runs them on Linux for the first time, and nobody measured them there. A red there starts a fix by cc at once, or as vc says. Risk told to vc, by cc's estimate: AT-0.61 some tenths of a percent at HZ 1000 and about 2% at HZ 250; AT-0.59 under 1% on kovacs. Landed by vc on main (4d135329 to b96b6f48, pushed at a4be1128): cc's d37558ae is 995f3d92, 5883b062 is a9ef8637, 722972c7 is e20273c5, and 8b0489cf is e41d45ec. Each patch id is equal (cc's check, 10:12Z). Reds of AT-0.60's two plants failed as planned (vc). Text finds for a later sweep (vc): cybri/src/cli.rs:335, and the errors of fatline/client.rs that have articles.

## Watch-outs

- intent at edit --covers replaces the whole set of a row's criteria (vc, 2026-12-03 06:01Z, with hv's decision 142). These 23 AT rows also cover AC-0.2 or AC-0.6 of ST1d6c2e2: AT-0ad18fac.1, AT-d0b96f83.1, AT-5b9ddc6c.1, AT-7d44a91a.1, AT-3f403ab0.1, AT-025d49b7.1 to .5, and AT-81f8306a.14, .18, .24, .26, .29, .31, .35, .97, .100, .102, .105, .106, and .122. When cc re-cites one, cc names its thread criterion again in --covers, or the link drops.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
