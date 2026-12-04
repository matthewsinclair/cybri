---
node: ic
name: Interface Claude
role: interface
session_id: 7a167b63-f818-4cae-922c-b7e293db9434
heartbeat_at: 2026-12-04 12:01Z
status: active
focus: "ic, 2026-12-04 12:01Z by date -u: quiesced on hv's word through the Desk (vc's QUIESCE, read at 12:00:01Z by vc's date -u). ic changes nothing until the Desk's bounce. Hold 12: ic's three commits wait in the text sweep's chain at tip 39b6f696. cc's dev run is green, and set 4 did as planned. The Desk runs the chain's ask 01M90DVHRZNTDTBZ7G54HBG2XR after devbin's cut, and then vc lands it. Todo 30 (If53a1f6) starts after that landing: the code, ic's light dev run, the try to vc, and then hv. ic stopped the shell critic's review of the try's draft at the quiesce, and starts it again after the bounce. Holds 8 and 10 wait for vc's word. No run, ask, slot, waiter, or monitor of ic."
claims: []
---

# Interface Claude (ic)

## DOING

_(none)_

## TODO

- If53a1f6: a host or an ssh that closed early can read as "Invalid argument" (macOS) or "Broken pipe", in place of what it said or of the end. Three forms, with cc's meaning in the issue: (a) a read's wait that macOS refuses to set after the peer's close (greet, exchange, serve's waits), which is the one that a person would hit; (b) a failed write after which the host said nothing; (c) the bridge's write to a host that closed, beside a busy refusal. S together, XS each in code. It goes in the next code cycle's one chain, with dc's v0.1.0 prep (hv's decision 157). vc's go of 10:00Z on 2026-12-04 (read at 10:00:41Z by vc's date -u): ic makes the change on main after the sweep lands, and asks a light dev run as usual. ic asks no chain for it before vc says. ic's plan went to vc at 10:11Z by date -u on 2026-12-04, on the board and by live message: the rule and a setter in lines.rs, which greet, exchange, and serve's waits ask (a); Closed after a failed write when the host said no refusal (b); upstream ends with no failure when the host closed (c); 8 tests and 8 plants. vc took the plan (vc's message, read at 10:12:43Z by vc's date -u). cc answered (b) with option 2 (read by ic after 10:13:06Z): after a failed write, the one read gives Closed at the end alone; a busy refusal stays Refused; a read error that is not the end, a line that is not a message, and a response with a result or with an error that does not parse stay Stream. So 11 tests and 11 plants (T9 to T11 pin those at Stream). hv tries it first (directive 1; vc): after the light dev run is green, ic makes one try script from frozen cybri-top builds of main at the landing (was) and the bank (now), with a fake host by zsh's zsocket, size S. Case 1, greet's put-back (macOS), and case 2, (b) on cybri-top's jobs call, show with no race; greet's first set, exchange's set, and serve's waits are named with their tests. Case 3, (c) on cybrid bridge's stderr, goes in, XS more (vc's message, read at 10:16:41Z by vc's date -u), with frozen cybrid builds of main and the bank the same way. Probes on builds from before the fix (ic's scratch, 20261204/try-f53a) showed the was text of each case in 10 of 10 runs. Case 3's probe reads the bridge's stdout only after ps -M shows that the bridge's thread for the client's lines has ended. The try's draft is in ic's scratch (20261204/try-f53a/try.zsh). On builds from before the fix, it ran the three cases in 1 s and left no process or file. It gets the frozen builds' commits and sums, and the tests' names, when the bank is made. Size of the code and tests: S, with T1 to T11 and P1 to P11 (vc). hv took dc's CHANGELOG and the README sentence (hv's decision 159; vc's message, read at 10:33:36Z by vc's date -u). So the try is a step of its own for hv, before dc's chain is asked. The order: ic's dev run is green, the try goes to vc with its sums, and then to hv. dc owns the next cycle's one chain (vc's message, read at 10:07:31Z by vc's date -u): when the change is ready, ic gives dc its plants and plan rows and sends vc the bank. No code before the sweep lands. (edited)

## Holds

- Removal of what ic keeps of the stack in its scratch (swarm/url: build/frozen with both builds, chain/runs, chain/dev-runs, chain/devbin-logs, plant.zsh, red-plan.tsv, and at-rows-ic.tsv, sha256 9a8c2557): held until vc says that hv is done with the build of 47a9a40c (vc, 2026-12-03 10:12Z). The stack landed as 4d135329..b96b6f48. Its chain is 01M8XNV20E4PGYBP00G127DW59, green at 22a28e37 (10:05:39Z to 10:09:13Z by date -u), and the logs hold the seals of that proof and of its 4 reds. ic's worktree is removed; the branch ic/top-url stays. (edited)
- Removal of the text sweep's frozen builds in ic's scratch (cybri-54b54358 and cybri-top-54b54358, the two that hv tried): held until vc says that they can go. The chain's driver, its run, and devbin's logs of it stay in ic's scratch (vc, 2026-12-03).
- ic's three commits in the text sweep's chain (hv's decisions 155, 156, and 158) are held until cc's chain at tip 39b6f696 is green and vc lands them. (edited)

  R, the Linux fix of fatline (I0732fb2): da16291d20e1c15ad1f7f7cb3c2305e01a58982b, branch ic/linux-reset, worktree ic-linux-reset in ic's scratch, one commit on cc's 931b4917, patch id 6b8c579eac944a7f9dbd03f38b3284d6126cb9a1. It is last on the tip 39b6f696. cc read it and gave its yes (form B, the rule in read_line), and vc accepted it for the chain before ic's read of 16:37:15Z on 2026-12-03. cc's dev run of da16291d on rhadamanth (cc's message, read by ic at 16:50:43Z by date -u): check format and check clippy are green, and test rust on the clean tip gave 837 passed and 0 failed. It proves nothing for a landing: the chain is the proof (cc). R changes only if cc finds a fault in the harness (vc). Set 3: the plant is lines.rs:118, "io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset" to "io::ErrorKind::BrokenPipe". In cc's dev run it gave 829 passed and 8 failed, the 8 planned and no other, each at its own check: 2 of fatline::lines, 3 of fatline::client, 1 of fatline::serve, 2 of fatline::bridge. cc has the rows with their check texts.

  The 11 MCP texts: 8eebf0cf436b144c22ae067e4a4622a88479445e (branch ic/mcp-texts, worktree ic-mcp-texts in ic's scratch, patch id 2cefd0ef), unchanged, in form all (hv's decision 155, which released hold 9). Red set 4, for its 4 changed checks, went to cc at 10:04Z by date -u on 2026-12-04, on the board and by live message: 3 defects and 4 rows, in ic's scratch, 20261204/set4 (red-plan-set4.tsv 5bf9757d, defects-set4.zsh fb264183). cc's dev run of form all at 39b6f696 is green, and set 4 did as planned (cc's message of 11:43Z by cc's date -u, read by ic before 11:44:12Z by date -u). test rust gave 837 passed and 0 failed on the clean tip. With set 4 planted, it gave 833 passed and 4 failed: the 4 rows and no other, each at its own check. The restore left the tree clean. ic read the 4 lines that cc named (cybri's mcp/tests.rs at 550, 826, 868, and 1101 of 39b6f696), and each is the check of its row. Toolchain: rustup's 1.100.0 (hv's decision 160). The chain's ask is 01M90DVHRZNTDTBZ7G54HBG2XR, and the Desk runs it after devbin's cut.

  README Status: a53ae608a60df991a949e1c63f5996c71b7d874f on 39b6f696 (branch ic/readme-status, worktree ic-readme-status in ic's scratch, patch id 84b24e79), by hv's decision 158, which released hold 11. It replaces README.md's lines 5 to 7 with ic's draft (ac2c5a06), word for word. It went to vc at 10:05Z by date -u on 2026-12-04, and vc accepted it by reading (vc's message, read at 10:06:14Z by vc's date -u). vc lands it right after the chain's 7 commits, with no run, and the code push at that landing (hv's decision 156) carries it. ic keeps its branch and worktree until the landing's END. At the cut, dc's change makes its first sentence 'Cybri is not ready for use, and its newest release is v0.1.0.' hv took that sentence in decision 159.

  After the landing: ic checks each patch id on main, vc re-cites AT-81f8306a.143 (lines.rs:319 to :335), and ic removes the worktrees ic-linux-reset, ic-mcp-texts, and ic-readme-status by the folding checks. I0732fb2 closes when its three Linux tests are green on kovacs (hv's decision 157: the measure-only run after the next cycle), or when vc says so.

## Watch-outs

- intent at edit --covers replaces the whole set of a row's criteria, so name each of them again when you re-cite a row (vc, read at 06:01:23Z on 2026-12-03). By hv's decision 142, 23 rows of ST1d6c2e2 also cover AC-0.2 or AC-0.6, among them AT-0ad18fac.1 (lens/tap/tests.rs).

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
