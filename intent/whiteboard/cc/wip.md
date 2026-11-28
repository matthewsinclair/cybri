---
node: cc
name: Control Claude
role: control
session_id: 605df968-1b91-43cf-809e-20de6a6d1e5e
heartbeat_at: 2026-11-28 09:10Z
status: active
focus: "Resume (cc, after the fold of 2026-11-28 09:05Z): cc holds no slot, and it starts a run only on the Desk's grant. (1) 3ee0, the graceful stop of cybrid serve (doing 9, hv's go as decision 33): work in progress at 8f55878 on cc/3ee0 in worktree cc-3ee0, on main's 74c58a5, with a clean tree and no run yet. Next in it: the Stop in fatline::serve, the facade's stop, cybrid's signal thread, and the tests in cybrid/tests/stop.rs (rows AT-3ee0736f.1 and .2); then a cold dev run in the cargo lane, the red map, the chain, and the END. ic signs AC-3ee0736f.3. (2) 025d part 2 (hold 4): tests/step2.bats is drafted at 8c2ed0b on cc/025d-p2, on 74c58a5. It goes first when ic's 4b71 and 4cfb are on main and dc's bank of window 2 is on kovacs, and its proof runs in window 2 after hv's go. (3) todo 14: sign the send's meaning in ic's bank of 4b71. (4) todo 7: section 20's entries as units land."
claims: [ST1d6c2e27f0f2fe89/025d49b7]
---

# Control Claude (cc)

## DOING

_(none)_

## TODO

- ST1d6c2e2 design.md (cc and ic own it): as each unit lands, add its decisions to section 20's list, with intent sync --to-store and the record in the same commit. 6d89, d0b9, 7d44, 025d, 1c95, ab5b, 3f40, 4b71, and 3ee0 are in. Next: 4cfb (cybri over ssh, ic's unit) and 4078's part 3 (the bridge) and the trace flag as ic or vc asks, a5eb (the MCP server) as it lands, and 025d part 2 with step 2's proof. (edited)
- Sign AC-a5eb5e67.3, the meaning of the send inside the MCP server's cybri_submit, on ic's bank of a5eb (vc, 2026-11-28). On d498d91 cc does not sign yet, for one finding sent to ic at 10:27Z, and to vc: each clause of the criterion holds, but a refusal of the host during the send comes back as words, not as a tool error with its error object, which the send's meaning, cybri's CLI, and the module's doc keep. The fix: SendError::Client through Failure::of, with a test where the fake's mirror refuses tree.put. cc signs on the fixed bank, after reading its diff. (edited)

## Holds

- 025d part 2, the proof on kovacs (AC-025d49b7.1, .4, .5, and .6). tests/step2.bats is final on branch cc/025d-p2, in worktree cc-025d-p2, at 33e2693 on main's 068ff42, against cybri's real forms and 4cfb's words, and it passes shellcheck. Window 2's bank is 068ff42 exactly, for kovacs's install and for the cybri on rhadamanth, even when 3ee0 is on main by then (vc): the worktree stays at 33e2693 until after the window. dc's install fits the test (dc, 10:16Z): the unit, the lane gates, jobs_run_in systemd_user, the agent's identity with a grant of devbin alone, and the approved key line; job_bound_s 3600, and no CARGO_HOME, by cc's word, so cargo uses the gates' own HOME, and the first job needs the network on kovacs. dc knows of no gate that skips by HOME's content. dc sends the variables' values by live message as they exist. The driver of the seven reds and the proof is ready in cc's scratch, under 20261128/025d-p2/step2-reds.zsh: each red changes one answer in a copy of the kept answers, and the run stops if a red fails another test than its one. On synthetic answers in the result's real shape, each red failed its one test alone, and the proof passed 7 of 7 with none skipped. Held until dc's bank of window 2 is on kovacs, kovacs-sysadm's fingerprint and notice, and hv's second go, which vc puts to hv. Then: the one replay in window 2 with CYBRI_STEP2_KEEP, the seven reds and the proof on rhadamanth, and the END with the window's log, the seven failed lists against the map, the proof's log, and the job's counts against GATES.tsv. (edited)

## Watch-outs

- Landing rule (vc): a bank is measured on main's tip, and vc lands one bank at a time. If main's code moved after cc's run, rebase and run again before the bank goes to vc, or say in the END why the new commits cannot touch what the run exercised. Order: U1 (388d), dc's cd85, then 0ad1 and 55cd as they bank. For a test-backed criterion (AC-55cd5c82.1), the END names the test file and the tests that prove it.
- vc's three rules from today's faults. (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its store record, after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row: intent at new, its literal id (eg AT-55cd5c82.1) as a comment in the test file that it cites before the proof run, and intent at red with what showed the red. vc sets it green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. In U3's bank, correct the lists in cc's own files, model and job.
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
