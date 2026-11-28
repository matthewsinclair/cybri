---
node: dc
name: DevX Claude
role: devx
session_id: 15d08f0d-6752-44bc-be36-05ff5d2e7145
heartbeat_at: 2026-11-28 05:06Z
status: active
focus: "push-scanned (ST1d6c2e2/6ffdb33d), with vc's go at 05:03Z: work in progress 0a287d4 on dc/6ffd, in dc's worktree dc-6ffd, on main's e6741a0. Doing 8 has the steps: a --check run with no slot, the help, tests/push-scanned.bats with AT-6ffdb33d.1, shell in devbin's config, critic-shell, the Desk's bats lane for the red run and the proof, then the bank and the END. No cargo run and no check all. Then 5b9d's driver (todo 17), the testkit guard (todo 18), ab5b (todo 16), and the keep refs question (todo 19) after 5b9d's proof. 530a and 5b9d's proof wait for cc's 7d44. dc holds no slot."
claims: [ST1d6c2e27f0f2fe89/530a368d, ST1d6c2e27f0f2fe89/5b9ddc6c]
---

# DevX Claude (dc)

## DOING

- Step 1's proof, 5b9d's driver (ST1d6c2e2/5b9ddc6c), on vc's go for option A (2026-11-28): tests/step1.bats in dc's bats suite, tagged serial, at work in progress 78060c6 on dc/5b9d-step1, in dc's worktree dc-5b9d-step1, on main's 6fe965d. The row AT-5b9ddc6c.1 is made. The test writes cybrid's policy in the form of cc/7d44 at ce86703, which cc says is the form that banks. It starts cybrid serve with an XDG_STATE_HOME of its own, submits one job for each run (run 1 at b75db8b480db, 22 calls, red; run 2 at 2e26e1949b97, 17 calls, green), waits, and keeps each result and status. Each step is the verb test bats with the row's file and option, the TAP lens, a bound of twice the row's time and 30 s, and on_fail go. Five tests hold the answers to TASKS.tsv: the verdict and result's exit, the summed counts, the tally, each call's exit, and the revision and tools. It reads CYBRI_STEP1_DEVBIN and CYBRI_STEP1_BIN, skips with the reason when no repository is given, keeps the answers in CYBRI_STEP1_KEEP, and checks kept answers with no replay when CYBRI_STEP1_ANSWERS is set, for the red. vc's points: a skip never counts for the row, so the proof's log shows step 1's tests ran with a repository given, with 0 skipped. The order is 7d44, then ic's 5dcf part 2, then the proof. One build of the binaries at main's tip after those landings, and an ask for a release build says why a debug build is not enough. At most one replay: the red plants defects against the answers that replay kept, eg a wrong expected row and a defect in the comparison, and the Desk's ask says that plan. The answer on the keep refs (todo 19) comes with the proof. (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- 530a's later parts, each after its own gate. They wait for cc's 7d44, the facade and cybrid's daemon mode. The binaries (cybrid and cywkr, per hv's decision 22) come after 7d44. The install and remove scripts (AC-530a368d.1) come when 7d44 names cybrid's start command and its socket path. The user unit: cybrid's own unit keeps the default KillMode, and a process inside a user unit can start a transient user unit for each job, as dc's check on kovacs showed (linger is on). The key line, in the form of hv's decision 29 with the bridge's identity that cc and ic took on 2026-11-28: restrict, a from option with rhadamanth's address on the Parallels network, and command="<bin dir>/cybrid bridge --identity <name>", then the public key and the identity. <name> is the model's IdentityName (1 to 64 bytes, an ASCII letter or digit first, then letters, digits, -, _, or the full stop, and never local), and the policy file must name it. The bridge refuses a session whose SSH_ORIGINAL_COMMAND is not empty (ic). Append each line to authorized_keys, and never replace the line that is there. Molt needs no record. Send kovacs-sysadm each exact line before it is written. The address stays out of the public tree: the install script takes it as an argument, and the tree's record says only that the line has a from option. Keep the private key outside the tree, change nothing in hv's ssh config, and put nothing on gyges. (edited)
- host::launch for systemd, ST1d6c2e2/ab5b989f (vc's order 4, for step 2): a transient user unit for each job, proven on kovacs. cc sends its signature. After push-scanned and the testkit guard.
- The testkit guard for the module rules of design section 20, ST1d6c2e2/38ddb56e (XS), on vc's brief (vc's order 3). It comes after 5b9d's driver. cc signed dc's reading with corrections (cc, Re: 05:21Z), and that answer is the signature that AC-38ddb56e.2 asks for. The rules as signed: (1) The guard reads the top-level modules of cybrisvcs from src/lib.rs. A module that is not model, wire, lens, job, host, facade, or fatline fails it. (2) The files of module X are src/X.rs and each file under src/X/. A file names module M when, outside comments and doc comments, it holds crate::M, or super::...::M whose supers climb from the file's place to the crate root, and the same in a use group. A module names itself freely. Strings are not read apart. (3) wire names no other module, model names wire only, and lens names model and wire only. (4) Outside tests.rs files and inline #[cfg(test)] modules, no file of model or wire holds std::fs, std::net, std::os::unix::net, std::process, std::env, std::thread, stdin, stdout, stderr, SystemTime::now, Instant::now, print!, println!, eprint!, eprintln!, or dbg!. The traits and types of std::io are allowed. (5) cywkr's [dependencies], [build-dependencies], and each target's dependency table are empty. Its [dev-dependencies] may hold testkit and nothing else. (6) ic's notice: no [dependencies] entry of a workspace crate turns on the feature testing of cybrisvcs. Only cybri's [dev-dependencies] does, and resolver 3 keeps it out of the binaries. Each rule gets a control: a planted crate with one breach, and the exact findings that the check gives. Make the AT row, with its literal id in the test file, before the proof run. (edited)
- When 5b9d's proof is done, tell vc if the spike still needs the two keep refs in devbin's canon (howto-run1 and howto-run2). This was cc's todo 3, and vc gave it to dc at 05:03Z. The Desk asked on 2026-11-28, and vc said to keep both.

## Holds

_(none)_

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
