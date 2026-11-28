---
node: dc
name: DevX Claude
role: devx
session_id: 15d08f0d-6752-44bc-be36-05ff5d2e7145
heartbeat_at: 2026-11-28 07:47Z
status: active
focus: "Resume after hv's compact of the 2026-11-28 fold: run /in-session, pick up, and go on with no new go. ab5b (doing 11, host::launch for systemd): written and green in dev runs, not banked; WIP on dc/ab5b at 81ea89e, on main's c4cdc19, in worktree dc-ab5b, which is clean; dc holds no slot. cc's two answers on the launcher (cc, 07:22Z): a policy field, not detection, with session when it is not there (ic gave the shape, jobs_run_in session | systemd_user); and argv[0] may be cybrid's path, with the unit named cymgr-<job id> to carry cymgr's name. dc then changed the wait: systemd-run --wait --pipe as a child of cybrid, then wait_gone, and asked cc to check it (dc to cc, 07:38Z, no answer yet). Next: read the critic-rust report of the fold, or run it again on launch.rs, policy.rs, policy/tests.rs, and cybrid's lib.rs; fix what holds; squash to one bank on main's tip with the bank message in dc's scratch; a dry run of the red driver; one ask for the red (ten planted defects) and the proof; the END to vc. The kovacs proof of AC-ab5b989f.1 waits for hv to start kovacs-sysadm. Then 530a's later parts (todo 4): the zsh install and remove scripts, the policy file in 025d's form with jobs_run_in systemd_user, the mirror repositories, each key line of hv's decision 29 to kovacs-sysadm before it is written, and the read-only probe of AC-530a368d.2."
claims: [ST1d6c2e27f0f2fe89/530a368d, ST1d6c2e27f0f2fe89/ab5b989f]
---

# DevX Claude (dc)

## DOING

- host::launch for systemd, ST1d6c2e2/ab5b989f (S), on vc's go (2026-11-28) by dc's plan, claimed and started. Written and green in dev runs, not yet banked: the work in progress is two WIP commits on dc/ab5b at 81ea89e, on main's c4cdc19, in worktree dc-ab5b, which is clean. The policy field (cc's meaning, ic's shape): "jobs_run_in": "session" | "systemd_user", at the top level beside "launcher", optional, with the default of JobsRunIn (session) when it is not there. The read refuses each other value, and systemd_user on a host that is not Linux, with the field's name in each error. cybrid's daemon chooses its launcher from the field. UserUnit runs systemd-run --user --unit=cymgr-<job id> --collect --quiet --wait --pipe --same-dir -- <cybrid's path> job <dir> as a child of cybrid, with no shell and no --setenv, and with cymgr's log as its output and its errors. Its wait waits for the exit of systemd-run, then calls wait_gone. This changes cc's form, systemd-run with no --wait and then wait_gone: with no --wait, systemd-run returns before cymgr takes the lock, and a look at the lock then can stop the cymgr. dc read systemd-run's source at v255, v257, and main. It takes the program's path from the command's first word and has no @ form, so argv[0] is cybrid's path, as cc said. With --wait and no pty, it handles no signal and never stops the unit. dc asked cc to check the change (dc to cc, 07:38Z), and cc has not answered yet. The two launchers share spawn_logged. The doc of cybrid's lib.rs says that argv[0] is cymgr under the session launcher, and that the unit's name carries cymgr under systemd_user. Six new unit tests: the unit's name and command line, a directory with no last part, the wait (true in place of systemd-run, with the lock held), a file with no field or with session, the read of each value, and the refusal on a host that is not Linux. Two dev runs, in the Desk's slots, both released: the first build (fmt 0, unit 0, check all 1 on three doc links, now fixed) and rerun1 (fmt 0, unit 0 with 24 tests, check all 0). A critic-rust review of the four files ran at the fold. Next: the critic's findings, squash to one bank on main's tip with the message in dc's scratch, a dry run of the red driver, one ask for the red (ten planted defects, each new test red at least once) and the proof, then the END to vc. design.md's paragraph on the host names only the session launcher, for its owner at the landing. The proof of AC-ab5b989f.1 is on kovacs, with kovacs-sysadm's ack and the Desk's grant, which waits for hv. (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- 530a's later parts, on vc's go (2026-11-28), after ab5b's code. The install and remove scripts, in zsh, in the tree, are the record of AC-530a368d.1. The install puts the three binaries (cybri, cybrid, and cywkr) from a bundle in the account's bin dir. It writes cybrid's user unit, which keeps the default KillMode, with cybrid serve <policy file>. It makes each project's mirror repository, because cybrid makes no repository (cc's 025d). It writes the policy file in 025d's form, on main as c4cdc19: identities is a map from each name to its grant, min_free_bytes is at the top level, and jobs_run_in is systemd_user (ab5b). It appends each agent's key line, in hv's decision 29 with the bridge's form: restrict, a from option with rhadamanth's address on the Parallels network, and command="<bin dir>/cybrid bridge --identity <name>" by its absolute path, then the public key and the identity. Lines stay static, with no certificate (hv's decision 30). <name> is the model's IdentityName, the policy names it, and the bridge refuses a session whose SSH_ORIGINAL_COMMAND is not empty. Each exact line goes to kovacs-sysadm before it is written, and the line that is there is never replaced. The address stays an argument, so the tree's record says only that the line has a from option. The remove script takes out only the lines and the files that the install made. AC-530a368d.2's read-only probe shows the binaries, the user unit, and each key line with restrict, the from option, and the forced command. The real sshd's part of the bridge's session is step 2's proof, which vc words with dc and cc. Keep the private key outside the tree, change nothing in hv's ssh config, and put nothing on gyges. Each kovacs run needs kovacs-sysadm's ack and the Desk's grant, so it waits for hv. (edited)

## Holds

_(none)_

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
