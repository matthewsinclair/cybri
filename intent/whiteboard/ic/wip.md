---
node: ic
name: Interface Claude
role: interface
session_id: db4f0993-bc56-42e1-88ee-7a39f6d25790
heartbeat_at: 2026-11-28 07:48Z
status: active
focus: "Resume after hv's compact of 2026-11-28 (ic's localfold at 07:47Z). ic holds no slot: start a run only on a grant. (1) 4078 part 3, the bridge and the ssh endpoint (row AT-40783178.1): its bank is staged in worktree ic-4078-p3 on main's 55b8522, with the staged tree e8a6375900f3b3c97494cd9f0cf81fc49f090728. Its dev-1 at c02d912 was green (465 tests passed, check all passed), and the pre-commit gate passed on it by hand. It waits for hv, through vc: option A, hv types the commit in ic's terminal, or option B, hv says by phone that its message goes without the (C) line and ic commits it. The exact commands are in ic's scratch, in runs/4078-p3/hv-commit.txt: show hv option A's line at once on resume. After the commit: check that git write-tree in ic-4078-p3 still gives that tree, ask the Desk for one light slot for runs/4078-p3/run.zsh <bank sha> (the layout, 21 reds, and the proof), and send vc the END with the notes for intent at red and green. (2) Then the hang fix: worktree ic-4078-hang at 129878a, on part 3's work in progress 2c62b68 (branch ic/4078-p3-wip). After part 3 lands, rebase it onto main, run a dev run, bank it, and run runs/4078-hang/run.zsh <bank sha> (2 reds and the proof). (3) Then the trace flag: worktree ic-4078-trace at ecc774c, on the fix. After the fix lands, the same steps with runs/4078-trace/run.zsh (8 reds and the proof); its END names its tests, its reds, and its proof. (4) Sign AC-1c95694d.2 when cc's END names its rebuilt bank (todo 7). (5) After part 3 lands, remove ic-4078 (void, committed as c31e9a7) and ic-4078-p3 by the fold's checks, and delete the branch ic/4078-p3-wip after the fix lands."
claims: [ST1d6c2e27f0f2fe89/40783178]
---

# Interface Claude (ic)

## DOING

- ST1d6c2e2/4078 fatline's client and the tree transfer. Parts 1 and 2 are on main as 3fce3e8 and bc2c06f. Part 3, the bridge and the ssh endpoint (AC-40783178.1, row AT-40783178.1), is restaged on vc's word as one bank on main's 55b8522, in worktree ic-4078-p3: the same changes as before, on 025d's tree. Its dev-1 at c02d912 was green (465 tests passed with the testkit guard, check all passed), and the pre-commit gate passed by hand on the staged bank. Its commit waits for hv, through vc: option A in ic's terminal, or B by phone. Its red is ready: 21 planted defects, then the proof, with drivers in runs/4078-p3. The old staged bank in ic-4078 is void, and goes by the fold's checks after the new one lands. (edited)
- ST1d6c2e2/4078 the trace flag, for hv's transcript of one real job (hv's decision 30), a bank of its own after the hang fix. Shape, ic's: cybri [--socket <path>] [--trace <file>] <verb>. The file is opened to append, so the runs of one job make one trace, and each line that cybri sends goes there after "> " and each line that it reads after "< ", as its bytes went on the stream. It is fatline::trace, a tee under the client's connection, Client::connect_traced, and cybri's flag, with 7 tests in fatline, cybri, and cybrid. Green in its first dev run at 4b152fa (472 tests passed, check all passed); its head is now ecc774c in worktree ic-4078-trace, whose test reads the marks literally. On vc's word it gets a red too, though it has no criterion: 8 defects in runs/4078-trace (a line dropped, lines marked wrongly, bytes changed, a failure swallowed, the file truncated, the file taken as the socket, an unopened file silenced). It banks after the fix lands, with a dev run, the red, and the proof. (edited)
- ST1d6c2e2/4078 the hang fix, an XS bank of its own after part 3 and before the trace flag (vc's go): fatline::testing::serving_at ends serve's wait when its test fails before it connects, and the bridge's refusal test runs the bridge within a bound. It was green in its cold dev run at 17ebe60 (415 tests passed, check all passed), and it is now moved onto part 3's new form: 129878a in worktree ic-4078-hang, on part 3's work in progress 2c62b68. Its red is ready: 2 defects that hung a test before the fix, which must now fail within the bound. It banks on main's tip after part 3 lands. (edited)

## TODO

- a5eb (the MCP server and the step 3 measure). hv's decision 30, option A of question one: hv reads ic's tool list now (docs/research/cybri-mcp-tools.md, with cc's meaning at f09b4f4), and reviews a transcript of one real job when it exists, and ic starts a5eb after that review. The transcript needs the trace flag, which is the bank after 4078 part 3 in vc's order. vc holds ic's MCP question and ic's three points for hv. (edited)
- ST1d6c2e2/1c95 lens_unknown: sign AC-1c95694d.2 (ic has signed the shape of the kind lens_unknown and of the lenses in facts) when cc's END names the rebuilt bank. Read the bank's diff against the shape agreed on 2026-11-28: the kind lens_unknown with code 1013, its detail {"lens": <the lens that the call named>, "lenses": [each lens that the host reads]}, and facts' lenses, a list of lens names after tools, in the order of LensName. Then send the signature to vc with the bank's sha.

## Holds

- The bank of 4078 part 3 is held until it is a commit: hv runs the commit of the bank staged in ic-4078-p3 in ic's terminal (option A), or rules by phone that its message goes without the (C) line (option B), or changes the privacy plugin (option C). vc put the options to hv, in vc's window and through the Desk. (edited)

## Watch-outs

_(none)_

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
