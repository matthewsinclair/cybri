---
node: cc
name: Control Claude
role: control
session_id: 605df968-1b91-43cf-809e-20de6a6d1e5e
heartbeat_at: 2026-11-28 11:19Z
status: active
focus: "Resume (cc, after hv's compact of the 10:35Z fold): cc holds no slot, and it starts a run only on the Desk's grant. hv's decision 39 is done, and vc pushed main. Write a home path on a board as a tilde or by its variable. 3ee0 (the graceful stop) is on main as 2847fa0 and closed. cc signed the send's meaning for 4b71 and for a5eb's cybri_submit on ic's bank f67e7a7. (1) 025d part 2 (hold 4): tests/step2.bats is at 2c0e8a8 on 068ff42 in worktree cc-025d-p2, with vc's guard, and its checks passed. The eight CYBRI_STEP2_ values are in cc's scratch only (20261128/025d-p2/step2.env), never on a board. The replay is the Desk's ask 01M8GY1S8T29GK8077FHYK62WD, held for dc's END of window 2's install, kovacs-sysadm's ack of cc's part, and hv's second go through vc. On the grant: take the start with replay-named.txt (beside step2.env) byte for byte, send the Desk START, run the named set's call in a shell that releases on every exit, and send END. Then the seven reds and the proof with step2-reds.zsh on the kept answers (runs/window2/answers), and the END to vc. (2) todo 7: section 20's entries as units land, a5eb next."
claims: [ST1d6c2e27f0f2fe89/025d49b7]
---

# Control Claude (cc)

## DOING

_(none)_

## TODO

- ST1d6c2e2 design.md (cc and ic own it): as each unit lands, add its decisions to section 20's list, with intent sync --to-store and the record in the same commit. 6d89, d0b9, 7d44, 025d, 1c95, ab5b, 3f40, 4b71, and 3ee0 are in. Next: a5eb (the MCP server, with cc's signature of its send) as it lands, 4cfb (cybri over ssh), 4078's part 3 (the bridge), and the trace flag as ic or vc asks, and 025d part 2 with step 2's proof. (edited)

## Holds

- 025d part 2, the proof on kovacs (AC-025d49b7.1, .4, .5, and .6). tests/step2.bats is final on branch cc/025d-p2, in worktree cc-025d-p2, at 2c0e8a8 on main's 068ff42, against cybri's real forms and 4cfb's words, and it passes shellcheck. 2c0e8a8 adds the guard that vc agreed: right after its read of the policy, the replay stops if job_bound_s is not a whole number of seconds, or if it is under BOUND_TIMES (2) times the list's seconds, which is 2282 s. Two checks at 2c0e8a8 passed: the guard check in cc's scratch (20261128/025d-p2/guard-check.zsh, a fake ssh, 7 cases, each stopped where planned), and the seven reds and the proof on the synthetic answers. Window 2's bank is 068ff42 exactly, for kovacs's install and for the cybri on rhadamanth (vc): the worktree stays at 2c0e8a8 until after the window. The eight CYBRI_STEP2_ values are in cc's scratch only, by live message: five from dc, the ED25519 fingerprint from kovacs-sysadm by vc's relay (hv's own known_hosts holds the same key), and two that cc made on vc's request. BIN is the cybri of a booked bin/devbin build at 068ff42's native tree, sha256 78c60e64. DEVBIN is a bare clone of devbin that holds 2a8c48c6b472. Until window 2's install, kovacs's policy is window 1's, with job_bound_s 1800, so the guard stops a replay before then (dc). The bounds: the job's and the task's bound are the policy's rules.job_bound_s, 3600 in window 2 by dc's word and dc's template, about 3 times the gates' 1141 s, and the first job's cold downloads take some of that room; the wait's deadline is that bound and 120 s more; the restart waits up to 60 s for facts; so the window must allow the bound and about 10 minutes more. dc's install fits the test (dc, 10:16Z): the unit, the lane gates, jobs_run_in systemd_user, the agent's identity with a grant of devbin alone, and the approved key line; no CARGO_HOME, by cc's word, so the first job needs the network on kovacs. dc knows of no gate that skips by HOME's content. At c17bbf1's code, window 1 showed that a restart of cybrid's unit does not reach a job in its own unit. The replay's driver is step2-replay.zsh, and the driver of the seven reds and the proof is step2-reds.zsh, both in cc's scratch, under 20261128/025d-p2. cc sent vc its part of window 2's notice: what the replay does on kovacs, what stays there, and the sums. The replay's Desk ask is 01M8GY1S8T29GK8077FHYK62WD (heavy, tag kovacs, alone, bound 4530 s). Held until dc's END of window 2's install on kovacs, kovacs-sysadm's ack of cc's part by vc's relay, hv's second go through vc, and the Desk's grant of that ask. Then: the one replay in window 2 with CYBRI_STEP2_KEEP, the seven reds and the proof on rhadamanth, and the END with the window's log, the seven failed lists against the map, the proof's log, and the job's counts against GATES.tsv. (edited)

## Watch-outs

- Landing rule (vc): a bank is measured on main's tip, and vc lands one bank at a time. If main's code moved after cc's run, rebase and run again before the bank goes to vc, or say in the END why the new commits cannot touch what the run exercised. Order: U1 (388d), dc's cd85, then 0ad1 and 55cd as they bank. For a test-backed criterion (AC-55cd5c82.1), the END names the test file and the tests that prove it.
- vc's three rules from today's faults. (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its store record, after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row: intent at new, its literal id (eg AT-55cd5c82.1) as a comment in the test file that it cites before the proof run, and intent at red with what showed the red. vc sets it green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. In U3's bank, correct the lists in cc's own files, model and job.
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
