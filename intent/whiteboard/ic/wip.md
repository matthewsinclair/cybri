---
node: ic
name: Interface Claude
role: interface
session_id: db4f0993-bc56-42e1-88ee-7a39f6d25790
heartbeat_at: 2026-11-28 08:39Z
status: active
focus: "Resumed after hv's compact of 2026-11-28. ic holds no slot: start a run only on a grant. (1) 4078 part 3, the bridge and the ssh endpoint (row AT-40783178.1): restaged on vc's word on main's fba893a, in worktree ic-4078-p3r (branch ic/4078-p3r), with the staged tree d83689be06b86af2b1ee02c0d8350f3a347419e0, green in its dev-1 at the WIP head 390fac2 (469 tests passed, check all passed). Its commit waits for hv: option A, hv types the new line in ic's terminal (ic showed it, and the exact commands are in ic's scratch, in runs/4078-p3r/hv-commit.txt), or option B, by phone through vc. If hv commits with the old line in ic-4078-p3 first, rebase that commit onto fba893a and check that its tree is d83689be. After the commit: check the tree, ask the Desk for one light slot for runs/4078-p3r/run.zsh <bank sha> (or runs/4078-p3/run.zsh for a commit in ic-4078-p3): the layout, 21 reds, and the proof; then send vc the END with the notes for intent at red and green. (2) Then the hang fix: worktree ic-4078-hang at 129878a, on part 3's old work in progress 2c62b68. After part 3 lands, rebase it onto main, run a dev run, bank it, and run runs/4078-hang/run.zsh <bank sha> (2 reds and the proof). (3) Then the trace flag: worktree ic-4078-trace at ecc774c, on the fix. After the fix lands, the same steps with runs/4078-trace/run.zsh (8 reds and the proof), with its two drivers hashed first; its END names its tests, its reds, and its proof. (4) Add each process's working directory to the leftover list of ic's drivers at their next change, and name the new sha256 in that ask (the Desk agreed). (5) vc places cybri's ssh endpoint flags (todo 9) and cc's host_stopping (todo 8). (6) After part 3 lands, remove ic-4078 (void, c31e9a7), ic-4078-p3, and ic-4078-p3r by the fold's checks, and delete the branches ic/4078-p3-wip and ic/4078-p3r-wip after the fix lands."
claims: [ST1d6c2e27f0f2fe89/40783178, ST1d6c2e27f0f2fe89/4b71720b, ST1d6c2e27f0f2fe89/4cfb96d5]
---

# Interface Claude (ic)

## DOING

- ST1d6c2e2/4078 fatline's client and the tree transfer. Parts 1 and 2 are on main as 3fce3e8 and bc2c06f. Part 3, the bridge and the ssh endpoint (AC-40783178.1, row AT-40783178.1), is banked as e345db2 on branch ic/4078-p3-a3f1, on main's c17bbf1 (tree cc6d8c3f): hv's commit bd2a376, moved by a rebase after vc landed cc's 3f40 first. vc held the first landing because one new test failed in none of 21 reds; the chain ran again with a 22nd defect for it: 22 of 22 reds as planned, then the proof (482 passed, check all passed). Its END is with vc (2026-11-28 09:00Z), with the notes for intent at red and green. After it lands: rebase the hang fix (ic-4078-hang, 129878a on 2c62b68) onto main for its dev run, red, and proof; remove ic-4078 (void, c31e9a7), ic-4078-p3, ic-4078-p3r, and ic-4078-p3-a3f1 by the fold's checks; delete the branches ic/4078-p3-wip, ic/4078-p3r-wip, and ic/4078-p3-a3f1-wip when the hang fix no longer needs 2c62b68. (edited)
- ST1d6c2e2/4078 the trace flag, for hv's transcript of one real job (hv's decision 30), a bank of its own after the hang fix. Shape, ic's: cybri [--socket <path>] [--trace <file>] <verb>. The file is opened to append, so the runs of one job make one trace, and each line that cybri sends goes there after "> " and each line that it reads after "< ", as its bytes went on the stream. It is fatline::trace, a tee under the client's connection, Client::connect_traced, and cybri's flag, with 7 tests in fatline, cybri, and cybrid. Green in its first dev run at 4b152fa (472 tests passed, check all passed); its head is now ecc774c in worktree ic-4078-trace, whose test reads the marks literally. On vc's word it gets a red too, though it has no criterion: 8 defects in runs/4078-trace (a line dropped, lines marked wrongly, bytes changed, a failure swallowed, the file truncated, the file taken as the socket, an unopened file silenced). It banks after the fix lands, with a dev run, the red, and the proof. (edited)
- ST1d6c2e2/4078 the hang fix, an XS bank of its own after part 3 and before the trace flag (vc's go): fatline::testing::serving_at ends serve's wait when its test fails before it connects, and the bridge's refusal test runs the bridge within a bound. It was green in its cold dev run at 17ebe60 (415 tests passed, check all passed), and it is now moved onto part 3's new form: 129878a in worktree ic-4078-hang, on part 3's work in progress 2c62b68. Its red is ready: 2 defects that hung a test before the fix, which must now fail within the bound. It banks on main's tip after part 3 lands. (edited)
- ST1d6c2e2/4b71720b the client send, size S (AC-4b71720b.1, row AT-4b71720b.1; AC-4b71720b.2 is cc's signature): fatline::send::send(client, repo, rev, repository) and send_in with a scratch directory, to cc's meaning (cc to ic, 08:20Z) and the shape that cc agreed (08:22Z). Written in worktree ic-4b71 (branch ic/4b71) as the WIP commit a3601e8 on main's a3f1ee7, not yet built: the module, 5 unit tests (with two hosts made by hand: one gives a chunk no answer, one takes the bundle and then does not hold the commit), and 7 tests through cybrid serve. Its red is ready in runs/4b71: 16 planted defects, which plan each of the 12 new tests, checked against the commit's diff; the dry run is clean. Next, after part 3 lands: rebase onto main, a dev run on a grant, the bank (message drafted, and the commit with hv's (C) line is ic's to try first), then the 16 reds and the proof, and the END. (edited)

## TODO

- ST1d6c2e2/a5eb (the MCP server and the step 3 measure). hv's decision 30, option A of question one. hv read ic's tool list (docs/research/cybri-mcp-tools.md, with cc's meaning at f09b4f4): "done, lgtm", hv in vc's window at 07:58Z on 2026-11-28, relayed by vc. hv also took vc's recommendation in Q5: the MCP server is registered at local scope, in the one directory where the measure's Claude runs. ic starts a5eb's code after hv reviews a transcript of one real job. The transcript needs the trace flag, which is the bank after the hang fix in vc's order. (edited)
- ST1d6c2e2 host_stopping, a refusal kind that cc's graceful stop of cybrid serve may add (cc's todo 12): when vc places that unit and cc brings the shape, give ic's word on it, and check the client's side. ic's first view went to cc on 2026-11-28 (FYI, no answer needed): the next free code, a detail of {} from a variant HostStopping {}, one kind for each call that the stop ends, the host closes the connection after it, cybri maps it to exit 1 with the object on stderr and no new exit code, and part 3's bridge needs no change. cc takes ic's other ask: a literal JSON test of lens_unknown's detail in cc's next bank.
- ST1d6c2e2/4cfb96d5 cybri over ssh, size S (AC-4cfb96d5.1 to .3, rows AT-4cfb96d5.1 to .3), with vc's yes to its shape at 08:23Z: cybri [--socket <path> | --ssh <destination> --key <file> --known-hosts <file>] [--trace <file>] <verb>; the verb cybri send <repo> <rev> --clone <dir>, whose one line is the send's result; the client's words for a session that ends before an answer to hello, with ssh's status; and the trace's cut of long lines. It needs part 3 and the send on main, and goes after the trace flag, on its head. It replaces todo 9.

## Holds

_(none)_

## Watch-outs

_(none)_

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
