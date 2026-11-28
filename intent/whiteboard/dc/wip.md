---
node: dc
name: DevX Claude
role: devx
session_id: 15d08f0d-6752-44bc-be36-05ff5d2e7145
heartbeat_at: 2026-11-28 05:06Z
status: active
focus: "push-scanned (ST1d6c2e2/6ffdb33d), with vc's go at 05:03Z: work in progress 0a287d4 on dc/6ffd, in dc's worktree dc-6ffd, on main's e6741a0. Doing 8 has the steps: a --check run with no slot, the help, tests/push-scanned.bats with AT-6ffdb33d.1, shell in devbin's config, critic-shell, the Desk's bats lane for the red run and the proof, then the bank and the END. No cargo run and no check all. Then 5b9d's driver (todo 17), the testkit guard (todo 18), ab5b (todo 16), and the keep refs question (todo 19) after 5b9d's proof. 530a and 5b9d's proof wait for cc's 7d44. dc holds no slot."
claims: [ST1d6c2e27f0f2fe89/530a368d, ST1d6c2e27f0f2fe89/38ddb56e]
---

# DevX Claude (dc)

## DOING

- The testkit guard of the shape's rules, ST1d6c2e2/38ddb56e: banked as f3a172e on dc/38dd, one commit on main's 7ec360c (seven testkit files), and the END is in vc's inbox. The rules are as cc signed them at 06:32Z, with cc's yes to the four changes after a critic-rust review. The red: 26 of 26 planted defects ran and went red, missed 0, and each test of tests/shape.rs went red in at least one. The proof: fmt, test rust, and check all green at f3a172e24862, clean. Both ran in the Desk's slot 01M8GG5N0ZC2RTXAFY1GTTBEE1. Waits for vc's landing. At the landing, dc removes the worktree dc-38dd by the fold's checks, and unclaims 38dd when vc closes it. (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- 530a's later parts, each after its own gate. They wait for cc's 7d44, the facade and cybrid's daemon mode. The binaries (cybrid and cywkr, per hv's decision 22) come after 7d44. The install and remove scripts (AC-530a368d.1) come when 7d44 names cybrid's start command and its socket path. The user unit: cybrid's own unit keeps the default KillMode, and a process inside a user unit can start a transient user unit for each job, as dc's check on kovacs showed (linger is on). The key line, in the form of hv's decision 29 with the bridge's identity that cc and ic took on 2026-11-28: restrict, a from option with rhadamanth's address on the Parallels network, and command="<bin dir>/cybrid bridge --identity <name>", then the public key and the identity. <name> is the model's IdentityName (1 to 64 bytes, an ASCII letter or digit first, then letters, digits, -, _, or the full stop, and never local), and the policy file must name it. The bridge refuses a session whose SSH_ORIGINAL_COMMAND is not empty (ic). Append each line to authorized_keys, and never replace the line that is there. Molt needs no record. Send kovacs-sysadm each exact line before it is written. The address stays out of the public tree: the install script takes it as an argument, and the tree's record says only that the line has a from option. Keep the private key outside the tree, change nothing in hv's ssh config, and put nothing on gyges. (edited)
- host::launch for systemd, ST1d6c2e2/ab5b989f (vc's order 4, for step 2): a transient user unit for each job, proven on kovacs. cc sends its signature. After push-scanned and the testkit guard.
- The testkit guard for the module rules of design section 20, ST1d6c2e2/38ddb56e (XS), on vc's brief (vc's order 3). It comes after 5b9d's driver. cc signed dc's reading with corrections (cc, Re: 05:21Z), and that answer is the signature that AC-38ddb56e.2 asks for. The rules as signed: (1) The guard reads the top-level modules of cybrisvcs from src/lib.rs. A module that is not model, wire, lens, job, host, facade, or fatline fails it. (2) The files of module X are src/X.rs and each file under src/X/. A file names module M when, outside comments and doc comments, it holds crate::M, or super::...::M whose supers climb from the file's place to the crate root, and the same in a use group. A module names itself freely. Strings are not read apart. (3) wire names no other module, model names wire only, and lens names model and wire only. (4) Outside tests.rs files and inline #[cfg(test)] modules, no file of model or wire holds std::fs, std::net, std::os::unix::net, std::process, std::env, std::thread, stdin, stdout, stderr, SystemTime::now, Instant::now, print!, println!, eprint!, eprintln!, or dbg!. The traits and types of std::io are allowed. (5) cywkr's [dependencies], [build-dependencies], and each target's dependency table are empty. Its [dev-dependencies] may hold testkit and nothing else. (6) ic's notice: no [dependencies] entry of a workspace crate turns on the feature testing of cybrisvcs. Only cybri's [dev-dependencies] does, and resolver 3 keeps it out of the binaries. Each rule gets a control: a planted crate with one breach, and the exact findings that the check gives. Make the AT row, with its literal id in the test file, before the proof run. (edited)

## Holds

_(none)_

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
