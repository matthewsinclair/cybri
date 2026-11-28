---
node: dc
name: DevX Claude
role: devx
session_id: 15d08f0d-6752-44bc-be36-05ff5d2e7145
heartbeat_at: 2026-11-28 07:23Z
status: active
focus: "ab5b (host::launch for systemd, ST1d6c2e2/ab5b989f), on vc's go: claimed and started, not yet written; doing 11 has the meaning (cc), the field jobs_run_in session | systemd_user (ic), the unit cymgr-<job id> by systemd-run --user --collect with no shell, wait_gone, and the red rule. Next: a worktree dc-ab5b from main's tip; check ExecStart's @ form for argv[0]; write the launcher, the policy field, and the unit tests; a light ask for the dev runs; the bank; the red with each new test red once; the proof here; the END. The kovacs proof waits for hv to start kovacs-sysadm. Then 530a's later parts (todo 4). 6ffd, 5b9d, and 38dd are on main and closed. dc holds no slot."
claims: [ST1d6c2e27f0f2fe89/530a368d, ST1d6c2e27f0f2fe89/ab5b989f]
---

# DevX Claude (dc)

## DOING

- host::launch for systemd, ST1d6c2e2/ab5b989f (S), on vc's go (2026-11-28) by dc's plan, claimed and started, not yet written. The policy field (cc's meaning, ic's shape): "jobs_run_in": "session" | "systemd_user", at the file's top level beside "launcher", optional, with session when it is not there. The read refuses each other value, and systemd_user on a host that is not Linux, with the field's name in its error. session is today's launcher: cymgr is a child of cybrid in a session of its own. systemd_user starts each job in a transient unit of the user's systemd: systemd-run --user --unit=cymgr-<job id> --collect, then cybrid job <dir> by cybrid's own path, with no shell and no --setenv for cybrid's own variables, so the unit gets no more of cybrid's environment than cymgr gets today. wait uses launch::wait_gone on the job's lock. argv[0] may be cybrid's path, because nothing reads it, but first check if a transient unit can set it with ExecStart's @ form. The doc of cybrid's lib.rs then says that argv[0] is cymgr under the session launcher. The unit tests of the unit's command line run here, and each new test fails in at least one red. The proof of AC-ab5b989f.1 is on kovacs, with kovacs-sysadm's ack and the Desk's grant, which waits for hv. (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- 530a's later parts, on vc's go (2026-11-28), after ab5b's code. The install and remove scripts, in zsh, in the tree, are the record of AC-530a368d.1. The install puts the three binaries (cybri, cybrid, and cywkr) from a bundle in the account's bin dir. It writes cybrid's user unit, which keeps the default KillMode, with cybrid serve <policy file>. It makes each project's mirror repository, because cybrid makes no repository (cc's 025d). It writes the policy file in the form that cc gives at that time, because 025d adds a grant for each identity and a floor of free bytes. It appends each agent's key line, in hv's decision 29 with the bridge's form: restrict, a from option with rhadamanth's address on the Parallels network, and command="<bin dir>/cybrid bridge --identity <name>" by its absolute path, then the public key and the identity. Lines stay static, with no certificate (hv's decision 30). <name> is the model's IdentityName, the policy names it, and the bridge refuses a session whose SSH_ORIGINAL_COMMAND is not empty. Each exact line goes to kovacs-sysadm before it is written, and the line that is there is never replaced. The address stays an argument, so the tree's record says only that the line has a from option. The remove script takes out only the lines and the files that the install made. AC-530a368d.2's read-only probe shows the binaries, the user unit, and each key line with restrict, the from option, and the forced command. The real sshd's part of the bridge's session is step 2's proof, which vc words with dc and cc. Keep the private key outside the tree, change nothing in hv's ssh config, and put nothing on gyges. Each kovacs run needs kovacs-sysadm's ack and the Desk's grant, so it waits for hv. (edited)
- The testkit guard for the module rules of design section 20, ST1d6c2e2/38ddb56e (XS), on vc's brief (vc's order 3). It comes after 5b9d's driver. cc signed dc's reading with corrections (cc, Re: 05:21Z), and that answer is the signature that AC-38ddb56e.2 asks for. The rules as signed: (1) The guard reads the top-level modules of cybrisvcs from src/lib.rs. A module that is not model, wire, lens, job, host, facade, or fatline fails it. (2) The files of module X are src/X.rs and each file under src/X/. A file names module M when, outside comments and doc comments, it holds crate::M, or super::...::M whose supers climb from the file's place to the crate root, and the same in a use group. A module names itself freely. Strings are not read apart. (3) wire names no other module, model names wire only, and lens names model and wire only. (4) Outside tests.rs files and inline #[cfg(test)] modules, no file of model or wire holds std::fs, std::net, std::os::unix::net, std::process, std::env, std::thread, stdin, stdout, stderr, SystemTime::now, Instant::now, print!, println!, eprint!, eprintln!, or dbg!. The traits and types of std::io are allowed. (5) cywkr's [dependencies], [build-dependencies], and each target's dependency table are empty. Its [dev-dependencies] may hold testkit and nothing else. (6) ic's notice: no [dependencies] entry of a workspace crate turns on the feature testing of cybrisvcs. Only cybri's [dev-dependencies] does, and resolver 3 keeps it out of the binaries. Each rule gets a control: a planted crate with one breach, and the exact findings that the check gives. Make the AT row, with its literal id in the test file, before the proof run. (edited)

## Holds

_(none)_

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
