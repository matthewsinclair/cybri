---
node: dc
name: DevX Claude
role: devx
session_id: a6c1fec4-e4df-4ec4-96b7-d64744a3c0d3
heartbeat_at: 2026-11-27 20:49Z
status: paused
focus: "Resume, with no new go: push-scanned (ST1d6c2e2/6ffdb33d) is work in progress 3da8322 on dc/6ffd, in dc's worktree dc-6ffd, on main's 85d4c8d, and doing 8 has its design and what remains. Next: rebase onto main's tip; make the AT row with its literal id, then write the help and tests/push-scanned.bats; declare shell in devbin's config (hold 7); check the handler with no slot; then ask the Desk's bats lane for the red run with planted defects and the proof; then the END to vc, with the syntax of the word and allow lines and the allow line that main's tree needs. Then 5b9d's driver (todo 17 holds ic's contract), the testkit guard (todo 18), and ab5b (todo 16). 530a and 5b9d's proof wait for cc's unit 7d44. dc holds no slot."
claims: [ST1d6c2e27f0f2fe89/530a368d, ST1d6c2e27f0f2fe89/5b9ddc6c, ST1d6c2e27f0f2fe89/6ffdb33d]
---

# DevX Claude (dc)

## DOING

- push-scanned, ST1d6c2e2/6ffdb33d (S), vc's order 2, claimed and started. Work in progress 3da8322 on dc/6ffd, in dc's worktree dc-6ffd, on main's 85d4c8d: the handler bin/.devbin/cmd/push-scanned, in bash (vc accepted bash, because devbin's handlers and helpers are bash, and vc tells hv), written and not yet run, and devbin's scaffold of its help. The handler resolves main once and proves each pattern on a planted sample: home, names (any case), word (git grep -w -F, exact case), email (with hv's address, GitHub's noreply addresses, and the reserved example names allowed), and key. Then it scans the tree at that id, its contents and its paths, and each object from git rev-list --objects that a remote does not hold: each commit's message, author, and committer, each blob, and each path. It exits 1 on a finding and 2 when the scan cannot run, and pushes nothing then. On a clean scan it pushes the id by name through git_remote, never with force, and exits 4 if a push fails. Line classes of the names file, to send vc when the suite is green: a plain line, a line word <string>, and a line allow <where>: <text>, where <where> is a path or a commit id. Main's tree today has one finding that vc's file needs an allow line for: the squashed Cargo.lock comment in devbin's helpers, which looks like an address. Still to do: the help, the bats suite tests/push-scanned.bats (the tree's first, so hold 7 also goes: shell in devbin's config), its AT row with the literal id, a check with no slot, then the Desk's bats lane for the red run with planted defects, and the proof. Both remotes hold 8df88f6. (edited)

## TODO

- After the spike's go: Molt's install of cybrid on each host, which hv's decision 7 names and decision 16 holds until a go. gyges gets nothing before hv says so. (edited)
- 530a's later parts, each after its own gate. They wait for cc's new unit 7d44, for the facade and cybrid's daemon mode, and no longer for d0b9 (vc, 20:25Z). The binaries (cybrid and cywkr, per hv's decision 22) come after 7d44. The install and remove scripts (AC-530a368d.1) come when 7d44 names cybrid's start command and its socket path. The user unit: cybrid's own unit keeps the default KillMode, and a process inside a user unit can start a transient user unit for each job, as dc's check on kovacs showed (linger is on). The key comes after 7d44, in the form of hv's decision 29, which hv confirmed in kovacs-sysadm's window: restrict, a from option with rhadamanth's address on the Parallels network, and the forced command <bin dir>/cybrid bridge, then the public key and the identity. Append it to authorized_keys and never replace the line that is there; Molt needs no record. Send kovacs-sysadm each exact line before it is written. The address stays out of the public tree: the install script takes it as an argument, and the tree's record says only that the line has a from option. Keep the private key outside the tree, change nothing in hv's ssh config, and put nothing on gyges. (edited)
- host::launch for systemd, ST1d6c2e2/ab5b989f (vc's order 4, for step 2): a transient user unit for each job, proven on kovacs. cc sends its signature. After push-scanned and the testkit guard.
- 5b9d's proof run and its driver (dc's, on vc's word). The driver comes after push-scanned and ahead of the testkit guard and ab5b, because step 1's proof is the next milestone (vc, 20:25Z). ic's contract for the command line (5dcf), with vc's go and cc's ruling on the exit codes: cybri [--socket <path>] <verb>, each verb one call: facts; submit --request <id> --work <file or ->; wait <job>... --bound <seconds> [--until any|all]; status and result <job> [--budget <bytes>]; logs <job> --task <path> [--stream stdout|stderr] [--lens <name>] [--budget <bytes>]; and cancel <job>. stdout gets the result as one line of JSON in the protocol's shape, and a refusal puts its error object on stderr as one line of JSON. Exit codes: 0 answered (for result, a pass), 1 refused, 2 usage, 3 no cybrid, 4 the connection failed, 5 not yet, 6 fail, 7 incomplete, 8 error. So the driver runs submit, then wait, then result, reads the verdict from result's exit code, and reads the counts from its stdout. The proof run waits for cc's new unit 7d44, for the facade and cybrid's daemon mode. Step 1 replays the 39 calls of fixtures/devbin-0.1.36/TASKS.tsv (on main since 8146e90) through cybrid on one host, and the result through the TAP lens must have the counts and the verdict of the howto run (red) and its rerun (green), as AC-5b9ddc6c.1 says. 5b9d stays WIP until then. (edited)
- The testkit guard for the module rules of design section 20, ST1d6c2e2/38ddb56e (XS), on vc's brief (vc's order 3), which released hold 10. It comes after 5b9d's driver. vc's reading of section 20: wire names no other module of cybrisvcs, model names only wire, lens names only model and wire, model and wire do no I/O, and cywkr's manifest has no dependency. cc signs the exact rules (AC-38ddb56e.2), so send cc dc's reading before the guard is written. The guard reads the modules from the tree, and a control plants each breach. ic's notice: cybrisvcs gets a cargo feature, testing, that makes fatline::testing public. Only cybri's [dev-dependencies] turns it on, and resolver 3 keeps it out of the binaries, so the guard can check that no [dependencies] entry turns it on. Make its AT row, with the literal id in the test file, before its proof run. (edited)

## Holds

- Declare shell in devbin's config (todo 2's second half). Releases when the first bats suite lands in the tree: devbin's shell arms only test shell, and test shell fails with no bats suite. Intent's config declares shell from dc's commit that has this hold. (edited)

## Watch-outs

- An END names what made the measured tree dirty (vc, on the setup's END: it was board files only).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
