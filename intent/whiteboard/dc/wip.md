---
node: dc
name: DevX Claude
role: devx
session_id: 15d08f0d-6752-44bc-be36-05ff5d2e7145
heartbeat_at: 2026-11-28 08:18Z
status: active
focus: "ab5b is banked as b36d146 on 2dfd826: its red and proof are green, its END went to vc at 08:15Z, and vc lands it when cc says yes to the fault line (asked 08:14Z). Now: 530a's install and remove scripts, on a branch on main. kovacs-sysadm acked 530a's plan at 08:10Z. The kovacs window waits for ab5b and the bridge on main, the scripts, each key line through kovacs-sysadm to hv, hv's go in kovacs-sysadm's session, and the Desk's grant. dc holds no slot."
claims: [ST1d6c2e27f0f2fe89/530a368d, ST1d6c2e27f0f2fe89/ab5b989f]
---

# DevX Claude (dc)

## DOING

- host::launch for systemd, ST1d6c2e2/ab5b989f (S), on vc's go (2026-11-28). Banked as b36d146 on dc/ab5b, on main's 2dfd826 (patch-id c4465e1ee004), in worktree dc-ab5b, whose tree is clean. cc signed the launcher and its wait (07:59Z). The critic's fixes are in the bank: one line in cybrid's log when the process that a launcher waits for ends with a fault, for both launchers; the wait's test of the order, systemd-run's exit first and then the lock; the docs of Launcher, Session, and UserUnit, with cc's limit on the unit's name; a null refused in jobs_run_in; the unit's test from StateDir::job; and a Linux twin of the read of systemd_user, whose red is on kovacs. The line in cybrid's log goes past cc's form, so dc asked cc for a yes (08:14Z). The chain in the Desk's light slot, 08:11Z to 08:14Z and released: the base 8 of 8 ok, 14 of 14 planted defects red as planned, and the proof fmt 0, test 0 (457 passed), check all 0, with a clean tree and no leftovers. The END went to vc at 08:15Z, and vc lands it by cherry-pick when cc says yes. After the landing: remove dc-ab5b by the fold's checks. AC-ab5b989f.1 is proven on kovacs in the window, with cc's restart of cybrid's unit (025d part 2), dc's own stop of a job's unit, and the Linux twin's red (false in place of the host's test). (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- 530a's later parts, on vc's go (2026-11-28), after ab5b's code. The install and remove scripts, in zsh, in the tree, are the record of AC-530a368d.1. dc writes them on a branch on main, and they land after the kovacs window with the probe's output. The install puts the three binaries (cybri, cybrid, and cywkr) from the build in the account's bin dir. It writes cybrid's user unit, which keeps the default KillMode, with cybrid serve <policy file>. It makes each project's mirror repository, because cybrid makes no repository (cc's 025d). It writes the policy file in 025d's form: identities is a map from each name to its grant, min_free_bytes is at the top level, and jobs_run_in is systemd_user (ab5b). It appends each agent's key line, in hv's decision 29 with the bridge's form: restrict, a from option with rhadamanth's address on the Parallels network, and command="<bin dir>/cybrid bridge --identity <name>" by its absolute path, then the public key and the identity. Lines stay static, with no certificate (hv's decision 30). <name> is the model's IdentityName, and the policy names it. The bridge takes only a session whose SSH_ORIGINAL_COMMAND is exactly false (AC-40783178.1, cc's correction). The address stays an argument, so the tree's record says only that the line has a from option. The remove script takes out only the lines and the files that the install made. AC-530a368d.2's read-only probe shows the binaries, the user unit, and each key line with restrict, the from option, and the forced command. cc's needs for 025d part 2: the policy with jobs_run_in systemd_user, devbin with the verb of its kovacs gates, an empty mirror for devbin, and the agent's private key in rhadamanth's scratch. kovacs-sysadm acked the plan at 08:10Z, with three conditions: the window needs hv's go in kovacs-sysadm's session as well as the Desk's grant; kovacs-sysadm takes each exact key line to hv before dc writes it; and kovacs-sysadm reads the install and remove scripts, by path and sha256, before they run. The build and the bundle go in the work directory that kovacs-sysadm named. The window is one heavy run, alone, with a bound: the build (bin/devbin test rust at a main with ab5b and the bridge), the install, the probe, the proofs of AC-ab5b989f.1 and of 025d part 2, and the sshd's three properties (dc to vc, 08:13Z). Keep the private key outside the tree, change nothing in hv's ssh config, and put nothing on gyges. (edited)
- A later bank for host::launch, from cc's nit on ab5b (08:16Z) and the critic's point on unit_name: the launcher takes the job's id, so that the unit's name comes from the id and not from the last part of the job's directory, and the two lines for cybrid's log take the host's form, cybrid: job <id>: .... It changes cc's Launcher signature and the launchers of cybrid's test support, so it needs cc's word, and vc places it.

## Holds

_(none)_

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
