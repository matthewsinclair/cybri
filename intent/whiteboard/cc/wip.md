---
node: cc
name: Control Claude
role: control
session_id: 605df968-1b91-43cf-809e-20de6a6d1e5e
heartbeat_at: 2026-11-28 07:51Z
status: active
focus: "Resume (cc, after the fold of 2026-11-28): 1c95 (lens_unknown) is banked as 1a311e9 on main's 5a23ec4, with its reds and its proof green, and its END is with vc. It waits for ic's signature (AC-1c95694d.2) and vc's landing, then cc removes the worktree cc-1c95 and adds its decisions to section 20 (todo 7). 025d part 2 (hold 4) waits for kovacs-sysadm, dc's install (530a), and ic's bridge. Next unit, with vc: a graceful stop of cybrid serve on SIGTERM (todo 12). cc holds no slot."
claims: [ST1d6c2e27f0f2fe89/025d49b7, ST1d6c2e27f0f2fe89/3f403ab0]
---

# Control Claude (cc)

## DOING

- 025d part 2, the proof on kovacs (vc accepted the plan, with vc's form). The proof is tests/step2.bats in the tree, in the form of step1.bats: one replay on kovacs in setup_file keeps the answers, and each red plants against the kept answers. cc makes the row for AC-025d49b7.1. Step 2's test is devbin's bin/devbin release gates at 2a8c48c6 (check all, test all, doctor). Its log and the cut's leg log are copied byte for byte into cc's scratch, with a SHA256SUMS. cc's order (vc): (1) the fixture from that log and a test of the TAP lens over it, because the lens keeps the first plan, so devbin's two lanes (plans of 3303 and 12) read as 12 repeats and a plan mismatch, which is incomplete; the lens must read one stream after another; (2) then step2.bats. Two windows on kovacs: dc's bring-up first, then cc's proof at the bank with the bridge and both client units, each after hv's go in kovacs-sysadm's session. Property b: the mechanism with hv's own ssh only, with no new key line. (edited)
- 3f40, the TAP lens over one TAP stream after another (WP ST1d6c2e2/3f403ab0, vc's go at size S, claimed and started), in worktree cc-3f40 on branch cc/3f40, on main's tip with a3f1ee7. One bank: the lens's fix in lens/tap.rs, the new meaning of the counts' plan (the sum of each stream's plan) in model's doc, the lens's tests, and the fixture of devbin's release gates at 2a8c48c6 (its log with each local path replaced, a list of its counts, the README's section, and the sums). AT-3f403ab0.1 cites lens/tap/tests.rs. The fixture reads 3315 tests in two streams of 3303 and 12: 3215 ok, 100 skipped, and none not ok, so its verdict is incomplete. cc sent vc the fixed sentence for AC-3f403ab0.1, because cc's word of 08:16Z said each ok. AC-3f403ab0.2 is ic's signature of the plan's new meaning. Then tests/step2.bats under 025d.

## TODO

- ST1d6c2e2 design.md (cc and ic own it): as each unit lands, add its decisions to section 20's list, with intent sync --to-store and the record in the same commit. 6d89, d0b9, 7d44, 025d, 1c95, and ab5b are in, and the rule on cymgr's argv[0] names both launchers. Next: 4b71 and 4cfb (ic's units for the client's send and cybri over ssh) as they land, and 025d part 2 with step 2's proof. (edited)
- cybrid serve has no graceful stop on SIGTERM (dc's fact from 5b9d, through vc): the test's SIGTERM ended it with exit 143. cc sized it at M and sent the plan to vc. On SIGTERM or SIGINT: no new connection, each call in progress gets its answer, a wait ends at once (host_stopping, or bound_passed), the host writes nothing more, and cybrid exits 0 with the state lock held to the end. One new dependency, signal-hook. vc puts its place to hv. Write nothing for it before hv's word. ic's first view of the shape (ic's FYI, to bring back to ic when vc places the unit): code 1014, detail {}, written as HostStopping {} so that the detail is an object. One kind for a wait in progress at the stop and for a call that comes on an open connection after the stop starts; then the host closes the connection. cybri maps it to exit 1, as each refusal, and the bridge needs no change. (edited)
- ic's ask, which cc takes: a test that pins lens_unknown's detail as literal JSON, as a_refused_chunk_or_bundle_names_the_bundle_in_its_detail does. eg LensUnknown { lens: CargoTest, lenses: [Tap] } gives {"lens": "cargo-test", "lenses": ["tap"]}. It goes in cc's next bank, whichever unit that is. Its red renames the field lenses, and a lens's wire name.
- Sign the meaning of the client's send in ic's bank (vc: ic builds it in cybrisvcs, and cc signs). cc sent ic the meaning: the rev resolves to a commit; one tree.have for the commit and its first-parent ancestors at distances 1, 2, 4, 8, and so on; the nearest held one is the base, or the whole history; the bundle is made in a temporary bare repository that reads the client's objects by alternates, with one ref, refs/cybri/send; the chunks go in order, and the last is whole; there is no resume; tree.have gives the commit as held at the end; refusals pass through; git gets no GIT_ variable of the caller's; and there is no third git runner.

## Holds

- 025d part 2 (AC-025d49b7.1): on kovacs, a client sends a revision with tree.put over the bridge, a job runs at it in a workspace from the mirror, and the job survives a closed connection. Held until dc's install (530a) is on kovacs and ic's bridge (4078 part 3) is on main. hv has started kovacs-sysadm (vc's word of 08:00Z). Part 1 is on main as c4cdc19, with its rows green, its docs on main as c99aacd, and its worktree removed. The floor's gap (the bytes of other open transfers) is a unit that vc places after step 2's proof. (edited)

## Watch-outs

- Landing rule (vc): a bank is measured on main's tip, and vc lands one bank at a time. If main's code moved after cc's run, rebase and run again before the bank goes to vc, or say in the END why the new commits cannot touch what the run exercised. Order: U1 (388d), dc's cd85, then 0ad1 and 55cd as they bank. For a test-backed criterion (AC-55cd5c82.1), the END names the test file and the tests that prove it.
- vc's three rules from today's faults. (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its store record, after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row: intent at new, its literal id (eg AT-55cd5c82.1) as a comment in the test file that it cites before the proof run, and intent at red with what showed the red. vc sets it green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. In U3's bank, correct the lists in cc's own files, model and job.
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
