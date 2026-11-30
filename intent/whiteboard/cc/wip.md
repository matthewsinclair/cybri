---
node: cc
name: Control Claude
role: control
session_id: 457f7668-292f-4ca3-951b-1b87be31fd27
heartbeat_at: 2026-11-30 17:59Z
status: active
focus: "Resume (cc, 2026-11-30 17:59Z by date -u): folded at vc's FOLD ORDER of 17:57Z; cc holds and changes nothing until vc's bounce. Where each part stands: cc/81f8 is final at 6443920, and vc accepted it; doc commit B is 5970152 on cc/docs-20261129, which vc picks at the landing; ic's new final is ea688a01; dc's tip is ac84495b on it, and the whole chain 01M8PSCJ runs on ac84495b. cc's red map (cc's scratch, 20261130/chain): the sum of SHA256SUMS stands at d46b2f5c, dc holds it, and all 5 sets compile in every crate with the plant in, s1 at ac84495b too (todo 20). The Swarm view (todo 22) waits for ic's wire contract. No run, slot, or background task is open; each worktree is clean at a commit; cc-reds is detached at ac84495b. First step at the bounce: pickup, take vc's go, then answer dc if a set does not go red as planned; after the chain, read the panic sites of cc's rows; after the landing, close each issue with its commit (20261130/final-map.txt). Rules: never read the file that holds hv's API key; git grep only in the checkout's root; boards hold no local path, address, uid, key, or fingerprint; run vc's names scan over each file of a commit on main; no key text in the tree; book every cargo run with the Desk; read each stamp off a clock in an earlier call."
claims: []
---

# Control Claude (cc)

## DOING

_(none)_

## TODO

- ST1d6c2e2 design.md section 20 (cc and ic own it): as each of cc's units lands, add its entry, with intent sync --to-store and the record in the same commit. cc's entry for the host bank (81f8) is commit B of cc/docs-20261129 (5970152), which vc picks after the stack. ic rebases its own B onto 5970152 and keeps both 81f8 entries. ic writes the entries of ic's units. (edited)
- The host bank of step 5, ST1d6c2e2/81f8 (81f8306a, XL), vc's todo 45: one stack, one proof chain, and one install (hv's decisions 89 to 91, 94 to 96, 100, and 103). cc's part is final at 6443920 (tree 937f3ab), and vc accepted it. ic's new final is ea688a01 (the OWNERSHIP fix in mcp.rs), and dc's tip is ac84495b, rebased on it with native/ equal. dc's chain 01M8PQVD on b0273ab ran all 12 reds as planned, cc's 5 sets too, and test all was green; check all was red at OWNERSHIP only. The whole chain 01M8PSCJ runs again on ac84495b. cc's red map (cc's scratch, 20261130/chain): 110 defects in 5 sets (69, 23, 12, 4, 2), 117 plan rows, and 113 must-fail tests. Two fixes after dc's chain said s1 did not compile: s1's facts_tap writes crate::model::LensName::Tap, and s2's argv_value writes secrets::pipe(values).unwrap_or_default(). The sum of SHA256SUMS is now d46b2f5c, and dc holds it. Compile checks on the Desk's cargo lane (01M8PPG8, 01M8PQH8, 01M8PSDM) prove that all 5 sets compile in every crate with the plant in, s1 again at ac84495b; compile-check2.zsh puts an allow line in each library crate root, because a clippy lint stop in a library crate hides its dependents. If dc says a set does not apply or does not go red as planned, cut again. After the chain: read each panic site of cc's rows in dc's run directories. After the landing: close each of cc's issues in the main checkout with the commit that fixes it (cc's scratch, 20261130/final-map.txt; I6e790cd closes with f0831e4, and Id401266 with 7a0a1d4). The stack's tests: AT-81f8306a.155 to .174, .200 to .202, .204, and .205; .203 stays unused, and the next id is .206. (edited)
- STaeb93a7, the Swarm view (hv's thread for ic): cc gave ic its meaning on C1 to C5 at 15:54Z, and ic's draft 2 takes them as written: JobState::is_live in model/state.rs as the one home of the rule; live jobs by default, with --ended <count>; the one reach of status (Local sees all, each other caller its own jobs) through one book method, and no new right; no pid on the wire; one read method whose rows are each job's id, state, owner, request id, project, verb, and accepted time, cut to the budget. vc reads draft 2 first. Then ic sends the method's wire contract, and cc reads its meaning before any code.

## Holds

_(none)_

## Watch-outs

- vc's rules: (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its record after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row, with its literal id (eg AT-55cd5c82.1) as a comment in the cited test file before the proof run; vc records its red and its green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. (edited)
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
