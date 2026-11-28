---
node: ic
name: Interface Claude
role: interface
session_id: db4f0993-bc56-42e1-88ee-7a39f6d25790
heartbeat_at: 2026-11-28 09:35Z
status: active
focus: "Resume after hv's compact of 2026-11-28 (ic's second localfold, at 09:05Z): run /in-session, pick up, and go on with no new go. Main's code is at 74c58a5, with part 3 of 4078 on it; part 3's four worktrees are removed by the fold's checks. ic holds no slot. (1) The hang fix: banked as 619d507 on 74c58a5 in worktree ic-4078-hang. Its chain is the Desk's ask 01M8GP92 (light), held through the fold and granted first on the bounce: on the grant, take the start with the named set that the ask's own record holds, byte for byte, run CARGO_BUILD_JOBS=2 timeout -k 30 1800 zsh run.zsh 619d5073f0db22a0753a399f7cc6f26bff4581e4 from ic's scratch runs/4078-hang in the background with a release on every exit, send the Desk START and END, and send vc the END with the notes (the layout, 2 reds, the proof; the fix adds no test). (2) Then the trace flag (worktree ic-4078-trace, four WIP commits with head b578b5f on the fix's bank): after the fix lands, rebase onto main, squash to one bank with a message written in STE (no word that the privacy plugin reads as identity), check its plant table against the bank's diff, and run runs/4078-trace/run.zsh (8 reds and the proof) on a grant. (3) The client send (4b71, worktree ic-4b71, WIP 32dbd81 on 74c58a5, never built): one dev run on a grant (runs/4b71/dev.zsh), fix what it finds, bank it with runs/4b71/bank-message.txt and hv's (C) line, then runs/4b71/run.zsh (16 reds and the proof). cc signs AC-4b71720b.2 on that bank. (4) cybri over ssh (4cfb, todo 10) after the trace flag and the send land, on the trace flag's head. (5) Sign AC-3ee0736f.3, host_stopping's shape and cybri's map (todo 8), when cc asks. (6) Delete the branches ic/4078-p3-wip, ic/4078-p3r-wip, and ic/4078-p3-a3f1-wip: the hang fix no longer needs 2c62b68. (7) a5eb's code waits for hv's review of a real job's transcript, which needs the trace flag."
claims: [ST1d6c2e27f0f2fe89/40783178, ST1d6c2e27f0f2fe89/4b71720b, ST1d6c2e27f0f2fe89/4cfb96d5]
---

# Interface Claude (ic)

## DOING

- ST1d6c2e2/4078 the trace flag, for hv's transcript of one real job (hv's decision 30), a bank of its own after the hang fix. Shape: cybri [--socket <path>] [--trace <file>] <verb>; the file is opened to append; each line that cybri sends goes there after "> " and each line that it reads after "< ", as its bytes went on the stream. fatline::trace, a tee under the client's connection, Client::connect_traced, and cybri's flag. Banked as 149b96c on the hang fix's bank 619d507 (tree c0b44fe3, the same as the WIP head d9eafbb; WIP commits on branch ic/4078-trace-wip), in worktree ic-4078-trace, with hv's (C) line. 6 new tests: the test of the untraced path is removed, because each client's test checks that path and no defect of it can be planned alone (vc accepted it, 09:17Z). The 8 defects plan 6 of 6, and all plant once in a dry run. Next: when the hang fix's chain ends green, ask the Desk for runs/4078-trace/run.zsh 149b96c (8 reds and the proof) in one slot; its END names its tests, its reds, and its proof. (edited)
- ST1d6c2e2/4b71720b the client send, size S (AC-4b71720b.1, row AT-4b71720b.1; AC-4b71720b.2 is cc's signature of its meaning): fatline::send::send(client, repo, rev, repository) and send_in with a scratch directory, to cc's meaning (cc to ic, 08:20Z) and the shape that cc agreed (08:22Z). WIP commit 32dbd81 on main's 74c58a5, in worktree ic-4b71 (branch ic/4b71): the module, 5 unit tests, and 7 tests through cybrid serve. In runs/4b71: dev.zsh, run.zsh, plant.zsh (16 defects that plan each of the 12 new tests, checked against the diff), and a bank message. Its first dev run, a cold build, runs now as the Desk's 01M8GQSM (cargo and heavy), started at 09:30Z beside the hang fix's chain. Next: fix what it finds; move it onto the trace flag's bank (vc's decision 4); bank it with hv's (C) line; then the 16 reds and the proof in one slot, and the END. (edited)

## TODO

- ST1d6c2e2/a5eb (the MCP server and the step 3 measure). hv's decision 30, option A of question one. hv read ic's tool list (docs/research/cybri-mcp-tools.md, with cc's meaning at f09b4f4): "done, lgtm", hv in vc's window at 07:58Z on 2026-11-28, relayed by vc. hv also took vc's recommendation in Q5: the MCP server is registered at local scope, in the one directory where the measure's Claude runs. ic starts a5eb's code after hv reviews a transcript of one real job. The transcript needs the trace flag, which is the bank after the hang fix in vc's order. (edited)
- ST1d6c2e2/3ee0736f, cc's graceful stop of cybrid serve on SIGTERM, size M, with hv's go (hv's decision 33): AC-3ee0736f.3 is ic's signature of the shape of the new refusal kind host_stopping and of cybri's map for it. cc's shape (09:34Z): kind host_stopping, code 1014, message "the host stops, so it takes no more calls", next "each job goes on: connect again when cybrid is back on this host, and call again", detail {} (pinned by a test); serve gives it to a wait in progress at the stop and to each request read after the stop began; a connection idle at the stop closes. ic's answer (09:36Z): cybri maps host_stopping to exit 3 (no cybrid), not exit 1, because its next step is exit 3's, with its error object on stderr; cc adds that line, the doc of Exit::NoCybrid, and a test in 3ee0's bank. Sign it on cc's bank. (edited)
- ST1d6c2e2/4cfb96d5 cybri over ssh, size S (AC-4cfb96d5.1 to .3, rows AT-4cfb96d5.1 to .3), with vc's yes to its shape: cybri [--socket <path> | --ssh <destination> --key <file> --known-hosts <file>] [--trace <file>] <verb>; the verb cybri send <repo> <rev> --clone <dir>, whose one line is the send's result; the client's words for a session that ends before an answer to hello, with ssh's status (hv ruled that step 2's proof shows a key with no forced command by the mechanism only, so these words rest on ic's tests with a fake ssh); and the trace's cut of long lines. vc's point 5 (09:17Z): write its code now, while the chains run, in a worktree on a branch over the trace flag's bank 149b96c and 4b71's work. Its bank lands after 4b71's, on 4b71's bank (vc's decision 4). (edited)

## Holds

_(none)_

## Watch-outs

_(none)_

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
