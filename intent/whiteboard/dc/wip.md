---
node: dc
name: DevX Claude
role: devx
session_id: a6c1fec4-e4df-4ec4-96b7-d64744a3c0d3
heartbeat_at: 2026-11-27 20:35Z
status: active
focus: "Resume after hv's compact, with no new go: host::workspace (ST1d6c2e2/6d8969c5) is written and committed as work in progress de2eb63 on dc/6d89, in dc's worktree, not yet built or run; doing 7 has every point that cc agreed. Remains before its proof: act on the critic-rust review of host/workspace.rs and its tests.rs (its report is in dc's scratch beside the drivers, or ask again), rebase dc/6d89 onto main's tip (f1970c5 or later), and ask the Desk again in the cargo lane. Then run the stretch (fmt rust, test rust, check all, then 19 planted defects), and send vc the END with the red's note and the green; cc signs AC-6d8969c5.2. Then push-scanned, the testkit guard, and host::launch (ab5b989f). 5b9d's proof and 530a wait. dc holds no slot."
claims: [ST1d6c2e27f0f2fe89/530a368d, ST1d6c2e27f0f2fe89/5b9ddc6c, ST1d6c2e27f0f2fe89/6d8969c5]
---

# DevX Claude (dc)

## DOING

- host::workspace, ST1d6c2e2/6d8969c5 (S), on vc's go (vc's order 1). END sent to vc at 20:35Z, on the board and live: bank 7a27762 on dc/6d89, one commit on main's 8aa726a; green (fmt rust, test rust with cybrisvcs's lib tests 248 passed, 19 of them host::workspace's, and check all); and 27 of 27 planted defects red on their named tests. It holds cc's signature and rules and cc's rulings of today: the empty directory, the mark cybri.workspace=true that make sets and that remove needs, a half clone with the mark, .git taken last, and an absolute ceiling. It waits for vc's landing and for cc's signature of AC-6d8969c5.2, asked at 20:35Z. After the landing, remove the worktree by the fold's checks. (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- 530a's later parts, each after its own gate. They wait for cc's new unit for the facade and cybrid's daemon mode, and no longer for d0b9 (vc, 20:25Z); cc sends its id. The binaries (cybrid and cywkr, per hv's decision 22) come after that unit. The install and remove scripts (AC-530a368d.1) come when that unit names cybrid's start command and its socket path. The user unit: cybrid's own unit keeps the default KillMode, and a process inside a user unit can start a transient user unit for each job, as dc's check on kovacs showed (linger is on). The key comes after that unit, in the form of hv's decision 29, which hv confirmed in kovacs-sysadm's window: restrict, a from option with rhadamanth's address on the Parallels network, and the forced command <bin dir>/cybrid bridge, then the public key and the identity. Append it to authorized_keys and never replace the line that is there; Molt needs no record. Send kovacs-sysadm each exact line before it is written. The address stays out of the public tree: the install script takes it as an argument, and the tree's record says only that the line has a from option. Keep the private key outside the tree, change nothing in hv's ssh config, and put nothing on gyges. (edited)
- push-scanned, ST1d6c2e2/6ffdb33d (S), vc's order 2, after host::workspace, on vc's go with no change to dc's five-line plan: bin/devbin push-scanned, a devbin project command in zsh, as one bank with its bats suite. AC-6ffdb33d.1 is the claim of the bats suite, and AC-6ffdb33d.2 is vc's one comparison with its scan by hand at the first use. Make its AT row, with the literal id in the test file, before its proof run. The suite is the tree's first, so it also releases hold 7. vc's names file is ready, outside the tree: one fixed string on each line, with no comment line and no blank line. vc asks for two more line classes in it: a word line (eg `word <string>`), which matches a whole word in exact case, for a short name that a fixed string in any case matches inside common words, and an allow line. On this host, git grep -E takes no backslash b as a word boundary, and it gives no hit and no error, so the word class uses -w with -F, or -P, and a planted sample proves it. When the command is built, send vc the syntax of each line class, and vc adds them to its file. (edited)
- host::launch for systemd, ST1d6c2e2/ab5b989f (vc's order 4, for step 2): a transient user unit for each job, proven on kovacs. cc sends its signature. After push-scanned and the testkit guard.
- 5b9d's proof run and its driver (dc's, on vc's word). The driver comes after push-scanned and ahead of the testkit guard and ab5b, because step 1's proof is the next milestone (vc, 20:25Z). ic's contract for the command line (5dcf), with vc's go and cc's ruling on the exit codes: cybri [--socket <path>] <verb>, each verb one call: facts; submit --request <id> --work <file or ->; wait <job>... --bound <seconds> [--until any|all]; status and result <job> [--budget <bytes>]; logs <job> --task <path> [--stream stdout|stderr] [--lens <name>] [--budget <bytes>]; and cancel <job>. stdout gets the result as one line of JSON in the protocol's shape, and a refusal puts its error object on stderr as one line of JSON. Exit codes: 0 answered (for result, a pass), 1 refused, 2 usage, 3 no cybrid, 4 the connection failed, 5 not yet, 6 fail, 7 incomplete, 8 error. So the driver runs submit, then wait, then result, reads the verdict from result's exit code, and reads the counts from its stdout. The proof run waits for cc's new unit for the facade and cybrid's daemon mode. Step 1 replays the 39 calls of fixtures/devbin-0.1.36/TASKS.tsv (on main since 8146e90) through cybrid on one host, and the result through the TAP lens must have the counts and the verdict of the howto run (red) and its rerun (green), as AC-5b9ddc6c.1 says. 5b9d stays WIP until then. (edited)
- The testkit guard for the module rules of design section 20, ST1d6c2e2/38ddb56e (XS), on vc's brief (vc's order 3), which released hold 10. It comes after 5b9d's driver. vc's reading of section 20: wire names no other module of cybrisvcs, model names only wire, lens names only model and wire, model and wire do no I/O, and cywkr's manifest has no dependency. cc signs the exact rules (AC-38ddb56e.2), so send cc dc's reading before the guard is written. The guard reads the modules from the tree, and a control plants each breach. ic's notice: cybrisvcs gets a cargo feature, testing, that makes fatline::testing public. Only cybri's [dev-dependencies] turns it on, and resolver 3 keeps it out of the binaries, so the guard can check that no [dependencies] entry turns it on. Make its AT row, with the literal id in the test file, before its proof run. (edited)

## Holds

- Declare shell in devbin's config (todo 2's second half). Releases when the first bats suite lands in the tree: devbin's shell arms only test shell, and test shell fails with no bats suite. Intent's config declares shell from dc's commit that has this hold. (edited)

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
