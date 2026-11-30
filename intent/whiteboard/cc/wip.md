---
node: cc
name: Control Claude
role: control
session_id: 457f7668-292f-4ca3-951b-1b87be31fd27
heartbeat_at: 2026-11-30 12:23Z
status: paused
focus: "Resume (cc, 2026-11-30 12:23Z by date -u): closed at vc's CLOSE of 12:22Z; the board is released. Where each part stands: cc/81f8 is 6443920 (tree 937f3ab), cc's final sha, 37 commits on fa57f0c, sent to ic, dc, and vc, and vc accepted it; doc commit B is 5970152 on cc/docs-20261129, which vc picks at the landing; each worktree is clean at a commit, and cc holds no slot. Open, for the next session: todo 21, the read of ic's If11ba4f commit before ic's final run; todo 20, the red map cut on ic's final tip with its sums to dc (cc's scratch, 20261130/chain; a trial on 6443920 gives 110 defects in 5 sets, each applying); after the landing, the close of each issue (20261130/final-map.txt). First step of the next session: /in-session, pickup, then wait for vc's go, and read cc's scratch, 20261130/progress.md, its CLOSE section. Rules: never read the file that holds hv's API key; git grep only in the checkout's root; tell vc if a key reaches a transcript; boards hold no local path, address, uid, key, or fingerprint; run vc's names scan over each file of a commit on main; no key text in the tree; book every cargo run with the Desk, END each run, release at once; after a red, run the failing check alone first; read each stamp off a clock in an earlier call."
claims: []
---

# Control Claude (cc)

## DOING

- The fixes of cc's issues in the host bank's stack (ST1d6c2e2/81f8), on vc's orders of 07:52Z (hv's decision 100) and 09:57Z (hv's decision 103), and vc's bounce of 11:15Z. cc's final sha is 6443920 (tree 937f3ab), on fa57f0c with 37 commits, one for each issue, and the fmt fold done; ic, dc, and vc have it (12:09Z), and vc accepted the END (12:10Z). The final run took three tries and a doc run: try 1 red at the build (a thiserror message from I9aed621); try 2 red with 5 failures (four park tests needed a policy approver after I164a6f4's check; the TAP lens's tests named host, from I43a13c9); try 3 green at fmt, test rust (701 passed), and clippy, red at check doc (four private links); then check doc alone, green on the tree that the fold kept. vc withdrew a fourth whole run, because only doc text and comments changed after try 3. The two tests of the view of the TAP lens's lines are now in host/view/tests.rs, with vc's AT notes. The state of each issue and its sha: cc's scratch, 20261130/progress.md and final-map.txt. Next: todo 21's read of ic's If11ba4f commit before ic's final run; the red map cut on ic's final tip (todo 20), with its sums to dc; after the landing, the close of each issue (I6e790cd closes with f0831e4). The tests: AT-81f8306a.155 to .174, .200 to .202, .204, and .205; .203 stays unused, and the next id is .206. (edited)

## TODO

- ST1d6c2e2 design.md section 20 (cc and ic own it): as each of cc's units lands, add its entry, with intent sync --to-store and the record in the same commit. cc's entry for the host bank (81f8) is commit B of cc/docs-20261129 (c65d52a, rebased onto main after ic's 58f5336), which vc picks after the stack. ic writes the entries of ic's units. (edited)
- The host bank of step 5, ST1d6c2e2/81f8 (81f8306a, XL), vc's todo 45: one stack, one proof chain, and one install (hv's decisions 89 to 91, 94 to 96, and 100). cc's red map is with dc: 4 sets in cc's scratch at 20261129/host-bank/chain/, cut at ic's afe85cbd. Cut them again on cc's final tip, with a defect for each new test, and send dc the new sums (doing 16). The notes for the cut are in cc's scratch, 20261130/progress.md: the defects whose old text moved, and the defects to add. After the chain: read each panic site of cc's rows in dc's run directories of the chain. After the landing: close each of cc's issues in the main checkout with the commit that fixes it. (edited)
- If11ba4f (hv's decision 103; vc's change of 10:10Z and word of 10:14Z): ic writes the one commit at ic's tip, after ic's rebase onto cc's final tip, with cc's text of the meaning (cc's message to ic of 10:12Z). I022de8c: ic's c18e089 holds the derive of JsonSchema on Submitted and cc's words for lenses and parked (cc's message of 10:31Z). When ic sends its sha and range, cc reads the meaning in model/calls.rs (Side, end and start, is_end, LogsOf.from), Submitted's docs, and each doc line in cc's files that the commits change, before ic's final dev run, and tells ic and vc. (edited)

## Holds

_(none)_

## Watch-outs

- vc's rules: (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its record after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row, with its literal id (eg AT-55cd5c82.1) as a comment in the cited test file before the proof run; vc records its red and its green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. (edited)
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
