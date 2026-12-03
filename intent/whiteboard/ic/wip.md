---
node: ic
name: Interface Claude
role: interface
session_id: 3c3f2f9e-e948-414b-9f04-ab6bae052c74
heartbeat_at: 2026-12-03 16:07Z
status: active
focus: "ic, read at 16:07:06Z by date -u on 2026-12-03: the Linux fix of fatline's client (I0732fb2, doing 25) is ic's work, by vc's order, as one commit on cc's 931b4917 (branch ic/linux-reset). No run and no ask: cc reads the diff, then ic reports to vc. Hold 9 (cybri's 11 texts, 8eebf0cf) waits for hv's answer, which vc gives as a form. Hold 11 (README.md's "Status" section) waits for hv's answer through vc. Holds 8 and 10 (frozen builds) wait for vc's word. No slot, waiter, wake, or monitor of ic. No push by ic."
claims: []
---

# Interface Claude (ic)

## DOING

- The Linux fix of fatline (issue I0732fb2, vc's order after dc's act 4 END, revision 44ce01f2). On Linux, a stream whose peer closed with bytes unread gives a reset on the next read, and macOS gives the end. So on Linux a client says "stream failed: Connection reset by peer" in place of ssh's status, and three client tests are red there. Size XS, plus its tests. No run and no ask of ic. (edited)

  Form B, ruled by cc (the rule's meaning is cc's) and accepted by vc with four conditions. One rule, peer_closed, beside timed_out in fatline/lines.rs: BrokenPipe and ConnectionReset. read_line takes such a read error as the end of the stream, and after_failed_write and Ssh::ended ask it for a write. So it also covers serve's end and both reads of the bridge, on Linux alone. No error text changes, and nothing changes on macOS.

  vc's conditions: (1) the commit message names each place that changes on Linux, and says that nothing changes on macOS and no error text changes; (2) each place has a test that fails on rhadamanth when ConnectionReset is out of the rule, or the bank's report says which has none; (3) cc reads the commit before the bank, and the report to vc has cc's yes, the sha, the patch id, and the tests that the plant fails; (4) the issue's text is corrected before the bank, with ic's next board commit (done with this commit).

  Where: one commit, branch ic/linux-reset, worktree ic-linux-reset in ic's scratch, on cc's 931b4917. The files that it changes are the same at ccc737b7, 931b4917, and 8eebf0cf, so one commit fits cc's three tips. cc adds it to its chain as set 3 (cc's doing 23) if hv's form is not given first. Tests: the rule's table, read_line with a scripted reader, the client's read, after_failed_write, Ssh::ended, serve's end, and each read of the bridge. macOS gives no reset on a Unix stream, so four of them take a TCP connection on the loopback as the stream. It gave the reset in 9000 rounds of a Python probe on rhadamanth (3 forms, 3000 rounds each), and no cargo run was made.

  Found while reading, and not in it: on macOS, setsockopt on a Unix stream whose peer closed gives EINVAL (a Python probe on rhadamanth). Client::exchange sets the read's wait after its write, so a host that closes in that window can give "stream failed: Invalid argument" in place of the answer or the end. It is by reading, and no run has shown it.

## TODO

_(none)_

## Holds

- Removal of what ic keeps of the stack in its scratch (swarm/url: build/frozen with both builds, chain/runs, chain/dev-runs, chain/devbin-logs, plant.zsh, red-plan.tsv, and at-rows-ic.tsv, sha256 9a8c2557): held until vc says that hv is done with the build of 47a9a40c (vc, 2026-12-03 10:12Z). The stack landed as 4d135329..b96b6f48. Its chain is 01M8XNV20E4PGYBP00G127DW59, green at 22a28e37 (10:05:39Z to 10:09:13Z by date -u), and the logs hold the seals of that proof and of its 4 reds. ic's worktree is removed; the branch ic/top-url stays. (edited)
- cybri's 11 texts of mcp.rs that open with an article are one commit: 8eebf0cf436b144c22ae067e4a4622a88479445e, branch ic/mcp-texts, worktree ic-mcp-texts in ic's scratch, on cc's tip 931b4917cf86f69a845ba69baa8c7798a256f4f6 (cc's sweep with dc's fix last), patch id 2cefd0efe83991335340596c930a1d6c1c8a8ef9. vc asked for it at 13:31Z on 2026-12-03 and names hv for the answer at the try of cc's wider sweep: hv's decision 146 is on text that a person reads, and these are answers to tools, which an agent reads. Held until vc gives hv's answer. Yes: it goes in the cycle's chain, when vc says. No: ic drops the branch and the worktree (git worktree remove, after the folding checks). ic's report went to vc by 13:43Z by date -u on 2026-12-03, and vc names this hold in the fold. (edited)

  State of the commit: mcp.rs 11 lines added and 15 removed, mcp/tests.rs 5 and 5 (1501 lines, so no AT row moves, and no row cites mcp.rs). The names scan and the pre-commit hook passed. No cargo run and no rustfmt were made (vc: no run, no ask); the widths were checked by hand. None of the 11 is in a tool's schema or description, so none was left out.

  Was to now, with the line at base and in the commit:
  811, 811: a request names its method, now: request names no method. This changes the meaning, not the article alone: without it the old text would say that the request names its method. hv rules on that premise too.
  825, 825: the server does not serve {method}, now: server does not serve {method}.
  875, 875: the server has no tool {name:?}, now: server has no tool {name:?}.
  924, 923: the arguments are not an object, now: arguments are not an object.
  979, 977: the end cannot be written: {error}, now: end cannot be written: {error}.
  1014, 1012: the window cannot be written: {error}, now: window cannot be written: {error}.
  1038, 1036: the host list has no host {name:?}: name one of {:?}, now: host list has no host {name:?}: name one of {:?}.
  1079, 1077: the work cannot be planned: {error}, now: work cannot be planned: {error}.
  1091, 1089: a submit cannot be written: {error}, now: submit cannot be written: {error}.
  1154, 1151: the send's result cannot be written: {error}, now: send's result cannot be written: {error}.
  1215, 1211: the arguments do not fit: {why}, now: arguments do not fit: {why}.
  979, 1014, 1079, 1091, and 1154 are shown with "cybri: " before them. 811, 825, and 875 are JSON-RPC error messages, and the other 8 are tool errors.

  Tests: 4 tests of mcp/tests.rs read 3 of the 11, and their checks now read the start of the text. 1215: the test of the wait's budget (AT-9a3c7dc3.2) and the test of an argument that does not fit. 1038: the test of the default host. 1079: the test of a work that cannot be planned (AT-81f8306a.57). By reading, each fails on the old words; no run was made. The other 8 texts are read by no test. The red plants, not run: the old words back in 1215 (2 tests fail), 1038 (1), 1079 (1).

  A command can show 7 of the 11 (811, 825, 875, 924, 1038, 1079, 1215), with the frozen cybri-54b54358 (the build that hv tried, old words) and sweep/mcp-was-probe.zsh in ic's scratch (sha256 731a68a7, zsh mcp-was-probe.zsh <build>; it reads stdin of cybri mcp, with a host list of sockets that do not exist, so nothing connects). It was run: exit 0, 7 was lines. No run shows the now lines, and the inner words of 1079 and 1215 are cc's ("work has no steps", "wait names at least one job"). The other 4 (979, 1014, 1091, 1154) are a JSON write that fails, which no input makes. The edit scripts are sweep/mcp-texts.py and sweep/mcp-texts-keep-lines.py, and the commit's message file is sweep/mcp-texts-msg.txt.
- Removal of the text sweep's frozen builds in ic's scratch (cybri-54b54358 and cybri-top-54b54358, the two that hv tried): held until vc says that they can go. The chain's driver, its run, and devbin's logs of it stay in ic's scratch (vc, 2026-12-03).
- README.md's section "A build spike" gets a new text, "Status" (vc's task of 2026-12-03, by reading only: no commit and no change in the tree before hv's answer). The draft is in ic's scratch: readme/status-section.md (sha256 ac2c5a06, 119 words with its heading) and readme/status-facts.md (6e027233, one line for each fact, with its source). vc read both against decision 121, ST1d6c2e2's status, and ST9bc6d82's packages, and found no difference. vc puts it to hv together with the question on a first versioned cut, with dc's size. Held until vc gives hv's answer. Yes: ic writes the section into README.md with the words that hv took, in a commit of its own, when vc says. A change: ic redrafts. No: ic drops it. Facts it rests on: hv's decision 121 for the go of 2026-12-01 (vc: keep it, because decision 80's 2026-11-29 is step 3's own go), ST9bc6d82/42ac for what is not built (sandbox, network rule, account of its own), and cc's two answers, read at main 2ec8a98e, with ic's own read of the cited lines at 4132d1c4.

## Watch-outs

- intent at edit --covers replaces the whole set of a row's criteria, so name each of them again when you re-cite a row (vc, read at 06:01:23Z on 2026-12-03). By hv's decision 142, 23 rows of ST1d6c2e2 also cover AC-0.2 or AC-0.6, among them AT-0ad18fac.1 (lens/tap/tests.rs).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
