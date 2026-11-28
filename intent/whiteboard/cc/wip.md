---
node: cc
name: Control Claude
role: control
session_id: 605df968-1b91-43cf-809e-20de6a6d1e5e
heartbeat_at: 2026-11-28 09:10Z
status: active
focus: "Resume (cc, after the fold of 2026-11-28 09:05Z): cc holds no slot, and it starts a run only on the Desk's grant. (1) 3ee0, the graceful stop of cybrid serve (doing 9, hv's go as decision 33): work in progress at 8f55878 on cc/3ee0 in worktree cc-3ee0, on main's 74c58a5, with a clean tree and no run yet. Next in it: the Stop in fatline::serve, the facade's stop, cybrid's signal thread, and the tests in cybrid/tests/stop.rs (rows AT-3ee0736f.1 and .2); then a cold dev run in the cargo lane, the red map, the chain, and the END. ic signs AC-3ee0736f.3. (2) 025d part 2 (hold 4): tests/step2.bats is drafted at 8c2ed0b on cc/025d-p2, on 74c58a5. It goes first when ic's 4b71 and 4cfb are on main and dc's bank of window 2 is on kovacs, and its proof runs in window 2 after hv's go. (3) todo 14: sign the send's meaning in ic's bank of 4b71. (4) todo 7: section 20's entries as units land."
claims: [ST1d6c2e27f0f2fe89/025d49b7, ST1d6c2e27f0f2fe89/3ee0736f]
---

# Control Claude (cc)

## DOING

- 3ee0, the graceful stop of cybrid serve on SIGTERM or SIGINT (WP ST1d6c2e2/3ee0736f, size M, hv's go as decision 33, claimed and started). The code is written, as two WIP commits on branch cc/3ee0 in worktree cc-3ee0, head bfd7d27 on main's 853c79f (the trace flag). dev-2 there is green: 494 passed, 0 failed, with the 6 new tests; fmt changed nothing, check all passed, and no process was left. What it holds: serve_until and Stop in fatline::serve (at the begin, no new connection, an idle connection's read side is shut, each request after it gets host_stopping, and a connection with a call in progress answers it and the lines then on its stream, then closes); the facade's stop; cybrid's signal thread (SIGTERM and SIGINT: the stop, the host's stop, and a connect that wakes the accept), the accepts that own the listener, and the state lock held to the process's end; cybri's map of host_stopping to exit 3, as ic asked (AC-3ee0736f.3); and tests/stop.rs (AT-3ee0736f.1 and .2), with the daemon as the leader of a process group of its own and each signal sent to that group. Next: the red map (8 sets, in cc's scratch, 20261128/3ee0/red-map.md), the plant script, and the chain with a mode for the proof alone. The chain waits for vc's order: the bank touches cybrid/tests/suite.rs, which 4b71 touches, and cybri/src/cli.rs, which 4cfb will touch, so cc proposes one chain after both land. ic signs AC-3ee0736f.3 on the bank. (edited)

## TODO

- ST1d6c2e2 design.md (cc and ic own it): as each unit lands, add its decisions to section 20's list, with intent sync --to-store and the record in the same commit. 6d89, d0b9, 7d44, 025d, 1c95, ab5b, and 3f40 are in. Next: 4b71 and 4cfb (ic's units for the client's send and cybri over ssh) as they land, 4078 part 3 (the bridge) as ic or vc asks, and 025d part 2 with step 2's proof. (edited)
- Sign the meaning of the client's send (AC-4b71720b.2) on ic's bank. On c9d2633 cc does not sign yet, for one finding, sent to ic and vc: the doc's "a new send makes a new transfer" is not always true against the mirror's rules, because a transfer is keyed by the caller, the project, and the bundle's digest, and the host keeps a stopped one for 600 s, and git can make the same bundle bytes again. Fix A: the doc says so (cc gave ic the text), and cc signs on the new bank. Fix B: the send goes on from the byte that chunk_out_of_order names, at its first chunk only. cc recommends A now and B as an XS unit after step 2; vc has the order. cc told vc that the bank's form of two clauses of AC-4b71720b.1 is the meaning: the ancestors at 1, 2, 4, 8, and so on, and the root, and the nearest held one as the base. (edited)

## Holds

- 025d part 2, the proof on kovacs (AC-025d49b7.1, .4, .5, and .6). tests/step2.bats is drafted at 8c2ed0b on branch cc/025d-p2, in worktree cc-025d-p2, on main's 74c58a5, with a clean tree. It passes shellcheck, and it cites rows AT-025d49b7.1, .4, .5, and .6, each to-write. It goes first when its inputs arrive. Held until ic's 4b71 (the client's send) and 4cfb (cybri over ssh) are on main, dc's bank of window 2 is on kovacs, and hv has given window 2's go in kovacs-sysadm's session. The bridge is on main as 74c58a5. In window 1, the read-only check of cargo and intent with an empty HOME passed on kovacs. The HOME of the gates is ruled for window 2: an empty directory of the spike's own, the real RUSTUP_HOME, and PATH by real paths. Then: fit the draft to ic's final forms, run its one replay in window 2, plant the reds against the kept answers, and send the END. dc's proof of ab5b can cite its test of the restart (vc). (edited)

## Watch-outs

- Landing rule (vc): a bank is measured on main's tip, and vc lands one bank at a time. If main's code moved after cc's run, rebase and run again before the bank goes to vc, or say in the END why the new commits cannot touch what the run exercised. Order: U1 (388d), dc's cd85, then 0ad1 and 55cd as they bank. For a test-backed criterion (AC-55cd5c82.1), the END names the test file and the tests that prove it.
- vc's three rules from today's faults. (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its store record, after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row: intent at new, its literal id (eg AT-55cd5c82.1) as a comment in the test file that it cites before the proof run, and intent at red with what showed the red. vc sets it green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. In U3's bank, correct the lists in cc's own files, model and job.
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
