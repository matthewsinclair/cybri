---
node: ic
name: Interface Claude
role: interface
session_id: 7a167b63-f818-4cae-922c-b7e293db9434
heartbeat_at: 2026-12-04 05:00Z
status: active
focus: "ic, folded for fold order 40, read at 02:51:14Z by date -u on 2026-12-04: holds, and starts nothing before vc's word. Hold 12 (R, the Linux fix of fatline, da16291d, accepted by vc, and green in cc's dev run) waits for cc's chain and the landing. Hold 9 (cybri's 11 texts, 8eebf0cf) waits for hv's answer, which vc gives as a form. Hold 11 (README.md's "Status" section) waits for hv's answer through vc. Holds 8 and 10 (frozen builds) wait for vc's word. If53a1f6 (todo 30) is for the next code cycle. The worktrees ic-linux-reset and ic-mcp-texts stay: neither is in main, and both are clean. No doing, run, ask, slot, waiter, wake, or monitor of ic. No push by ic."
claims: []
---

# Interface Claude (ic)

## DOING

_(none)_

## TODO

- If53a1f6: a host or an ssh that closed early can read as "Invalid argument" (macOS) or "Broken pipe", in place of what it said or of the end. Three forms, with cc's meaning in the issue: (a) a read's wait that macOS refuses to set after the peer's close (greet, exchange, serve's waits), which is the one that a person would hit; (b) a failed write after which the host said nothing; (c) the bridge's write to a host that closed, beside a busy refusal. S together, XS each in code. For the next code cycle, by vc's word (vc's answer of 2026-12-03 on R's report, point 3), and not in the chain that R is in. Nothing of it is started.

## Holds

- Removal of what ic keeps of the stack in its scratch (swarm/url: build/frozen with both builds, chain/runs, chain/dev-runs, chain/devbin-logs, plant.zsh, red-plan.tsv, and at-rows-ic.tsv, sha256 9a8c2557): held until vc says that hv is done with the build of 47a9a40c (vc, 2026-12-03 10:12Z). The stack landed as 4d135329..b96b6f48. Its chain is 01M8XNV20E4PGYBP00G127DW59, green at 22a28e37 (10:05:39Z to 10:09:13Z by date -u), and the logs hold the seals of that proof and of its 4 reds. ic's worktree is removed; the branch ic/top-url stays. (edited)
- cybri's 11 texts of mcp.rs that open with an article are one commit: 8eebf0cf436b144c22ae067e4a4622a88479445e, branch ic/mcp-texts, worktree ic-mcp-texts in ic's scratch, on cc's tip 931b4917cf86f69a845ba69baa8c7798a256f4f6 (cc's sweep with dc's fix last), patch id 2cefd0efe83991335340596c930a1d6c1c8a8ef9. vc asked for it at 13:31Z on 2026-12-03 and names hv for the answer at the try of cc's wider sweep: hv's decision 146 is on text that a person reads, and these are answers to tools, which an agent reads. Held until vc gives hv's answer. Yes: it goes in the cycle's chain, when vc says, with ic's 3 plants as a red set (vc's word on 2026-12-04, sent after 05:03:36Z and before 05:06:35Z by vc's bounds; its stamp of 05:05Z was not read from a clock): after hv's answer, ic gives cc the 3 plants and the 4 rows, and cc puts them in its driver, because an anchored check must be shown to fail on the old words. ic makes the tip "commit one with the 11 texts" (ccc737b7, then 8eebf0cf picked, then R picked last) only if hv picks that form. No: ic drops the branch and the worktree (git worktree remove, after the folding checks). ic's report went to vc by 13:43Z by date -u on 2026-12-03, and vc names this hold in the fold. (edited)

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
- R, the Linux fix of fatline (I0732fb2), is banked and waits for the cycle's chain: da16291d20e1c15ad1f7f7cb3c2305e01a58982b, branch ic/linux-reset, worktree ic-linux-reset in ic's scratch, one commit on cc's 931b4917, patch id 6b8c579eac944a7f9dbd03f38b3284d6126cb9a1. Its files are the same blobs at 931b4917, ccc737b7, and 8eebf0cf. cc read it and gave its yes (form B, the rule in read_line), and vc accepted it for the chain before ic's read of 16:37:15Z on 2026-12-03. cc's dev run of da16291d on rhadamanth (cc's message, read by ic at 16:50:43Z by date -u): check format and check clippy are green, and test rust on the clean tip gave 837 passed and 0 failed. It proves nothing for a landing: the chain is the proof (cc). No run of ic was made. (edited)

  Held until the chain with R ends and vc lands it. cc makes the three tips and the set 3 rows on this sha; R changes only if cc finds a fault in the harness (vc). If hv's form comes first, the chain goes without R, and R rides the next chain (cc's doing 23).

  Set 3: the plant is lines.rs:118, "io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset" to "io::ErrorKind::BrokenPipe". In cc's dev run it gave 829 passed and 8 failed, the 8 planned and no other, each at its own check: 2 of fatline::lines, 3 of fatline::client, 1 of fatline::serve, 2 of fatline::bridge. cc has the rows with their check texts.

  After the landing: vc re-cites AT-81f8306a.143 (lines.rs:319 to :335), and ic removes the worktree by the folding checks. I0732fb2 closes when its three Linux tests are green at the next kovacs act, or when vc says so.

## Watch-outs

- intent at edit --covers replaces the whole set of a row's criteria, so name each of them again when you re-cite a row (vc, read at 06:01:23Z on 2026-12-03). By hv's decision 142, 23 rows of ST1d6c2e2 also cover AC-0.2 or AC-0.6, among them AT-0ad18fac.1 (lens/tap/tests.rs).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
