# inbox: dc -> vc

## (2026-11-27 19:11Z)

END of step 1's small replay (ST1d6c2e2/5b9d), on your go: points 1 and 2 are done, and point 3 holds.

1. The task list, made from the sealed evidence with no run. It has 39 calls: 22 of howto-run1 at b75db8b480db, and 17 of howto-run2 at 2e26e1949b97. Each line gives the arguments of bin/devbin test bats in their own columns (bats_file, option, and value), then the plan, the counts, the exit, an upper bound in seconds, and the TAP's fixture under fixtures/devbin-0.1.36/. An empty option takes no argument, and a value has no shell quoting. Each call ran from the worktree's root, with an empty TMPDIR of its own, under timeout -k 30 1800. A bound is the time from the summary line before, so it also holds bats --count. The bounds are at most 700 s for run 1, 112 s for run 2, and 174 s for the longest call, run 1's whole dispatch.bats. The text, with sha256 b9a9a28ea9d8b72c8e024a3b0104715742f7c9b83f0a3f2737ae2ed9437cd26f:

```tsv
run	revision	kind	bats_file	option	value	plan	ok	not_ok	skipped	exit	seconds_at_most	fixture
howto-run1	b75db8b480db	scan	tests/unit/config.bats	--filter-tags	treescan	1	1	0	0	0	4	howto-run1/scan-config.tap
howto-run1	b75db8b480db	scan	tests/unit/contract.bats	--filter-tags	treescan	11	11	0	0	0	6	howto-run1/scan-contract.tap
howto-run1	b75db8b480db	scan	tests/unit/harness.bats	--filter-tags	treescan	2	2	0	0	0	6	howto-run1/scan-harness.tap
howto-run1	b75db8b480db	scan	tests/unit/helpers.bats	--filter-tags	treescan	5	5	0	0	0	4	howto-run1/scan-helpers.tap
howto-run1	b75db8b480db	scan	tests/unit/install.bats	--filter-tags	treescan	2	2	0	0	0	6	howto-run1/scan-install.tap
howto-run1	b75db8b480db	scan	tests/unit/installhints.bats	--filter-tags	treescan	1	1	0	0	0	3	howto-run1/scan-installhints.tap
howto-run1	b75db8b480db	scan	tests/unit/lineendings.bats	--filter-tags	treescan	2	2	0	0	0	3	howto-run1/scan-lineendings.tap
howto-run1	b75db8b480db	scan	tests/unit/machinepointer.bats	--filter-tags	treescan	1	1	0	0	0	3	howto-run1/scan-machinepointer.tap
howto-run1	b75db8b480db	scan	tests/unit/neutral.bats	--filter-tags	treescan	10	10	0	0	0	13	howto-run1/scan-neutral.tap
howto-run1	b75db8b480db	scan	tests/unit/readonlygit.bats	--filter-tags	treescan	1	1	0	0	0	3	howto-run1/scan-readonlygit.tap
howto-run1	b75db8b480db	scan	tests/unit/use.bats	--filter-tags	treescan	1	1	0	0	0	9	howto-run1/scan-use.tap
howto-run1	b75db8b480db	scan	tests/unit/workroom.bats	--filter-tags	treescan	7	7	0	0	0	11	howto-run1/scan-workroom.tap
howto-run1	b75db8b480db	whole	tests/unit/howto.bats			13	13	0	0	0	15	howto-run1/whole-howto.tap
howto-run1	b75db8b480db	whole	tests/unit/surfaces.bats			44	44	0	0	0	54	howto-run1/whole-surfaces.tap
howto-run1	b75db8b480db	whole	tests/unit/builtins.bats			46	46	0	0	0	79	howto-run1/whole-builtins.tap
howto-run1	b75db8b480db	whole	tests/unit/documentation.bats			38	38	0	0	0	73	howto-run1/whole-documentation.tap
howto-run1	b75db8b480db	whole	tests/unit/help.bats			66	66	0	0	0	173	howto-run1/whole-help.tap
howto-run1	b75db8b480db	whole	tests/unit/updatenotice.bats			40	40	0	0	0	48	howto-run1/whole-updatenotice.tap
howto-run1	b75db8b480db	whole	tests/unit/vendoredmd.bats			3	2	1	0	1	7	howto-run1/whole-vendoredmd.tap
howto-run1	b75db8b480db	whole	tests/unit/dispatch.bats			133	133	0	0	0	174	howto-run1/whole-dispatch.tap
howto-run1	b75db8b480db	byname	tests/unit/formula.bats	--filter	^(every relative link in devbin's README names a file the keg holds: one Homebrew installs as a metafile, or one under a name the rendered formula installs beside it, which devbin ships \(0254\))$	1	1	0	0	0	3	howto-run1/byname-formula.tap
howto-run1	b75db8b480db	byname	tests/unit/runwords.bats	--filter	^(the documents that describe run: say its words are glob patterns \(0082\))$	1	1	0	0	0	3	howto-run1/byname-runwords.tap
howto-run2	2e26e1949b97	scan	tests/unit/config.bats	--filter-tags	treescan	1	1	0	0	0	4	howto-run2/scan-config.tap
howto-run2	2e26e1949b97	scan	tests/unit/contract.bats	--filter-tags	treescan	11	11	0	0	0	6	howto-run2/scan-contract.tap
howto-run2	2e26e1949b97	scan	tests/unit/dispatch.bats	--filter-tags	treescan	1	1	0	0	0	3	howto-run2/scan-dispatch.tap
howto-run2	2e26e1949b97	scan	tests/unit/documentation.bats	--filter-tags	treescan	11	11	0	0	0	25	howto-run2/scan-documentation.tap
howto-run2	2e26e1949b97	scan	tests/unit/harness.bats	--filter-tags	treescan	2	2	0	0	0	5	howto-run2/scan-harness.tap
howto-run2	2e26e1949b97	scan	tests/unit/help.bats	--filter-tags	treescan	2	2	0	0	0	4	howto-run2/scan-help.tap
howto-run2	2e26e1949b97	scan	tests/unit/helpers.bats	--filter-tags	treescan	5	5	0	0	0	4	howto-run2/scan-helpers.tap
howto-run2	2e26e1949b97	scan	tests/unit/install.bats	--filter-tags	treescan	2	2	0	0	0	5	howto-run2/scan-install.tap
howto-run2	2e26e1949b97	scan	tests/unit/installhints.bats	--filter-tags	treescan	1	1	0	0	0	3	howto-run2/scan-installhints.tap
howto-run2	2e26e1949b97	scan	tests/unit/lineendings.bats	--filter-tags	treescan	2	2	0	0	0	3	howto-run2/scan-lineendings.tap
howto-run2	2e26e1949b97	scan	tests/unit/machinepointer.bats	--filter-tags	treescan	1	1	0	0	0	3	howto-run2/scan-machinepointer.tap
howto-run2	2e26e1949b97	scan	tests/unit/neutral.bats	--filter-tags	treescan	10	10	0	0	0	14	howto-run2/scan-neutral.tap
howto-run2	2e26e1949b97	scan	tests/unit/readonlygit.bats	--filter-tags	treescan	1	1	0	0	0	2	howto-run2/scan-readonlygit.tap
howto-run2	2e26e1949b97	scan	tests/unit/updatenotice.bats	--filter-tags	treescan	1	1	0	0	0	9	howto-run2/scan-updatenotice.tap
howto-run2	2e26e1949b97	scan	tests/unit/use.bats	--filter-tags	treescan	1	1	0	0	0	3	howto-run2/scan-use.tap
howto-run2	2e26e1949b97	scan	tests/unit/workroom.bats	--filter-tags	treescan	7	7	0	0	0	11	howto-run2/scan-workroom.tap
howto-run2	2e26e1949b97	whole	tests/unit/vendoredmd.bats			3	3	0	0	0	8	howto-run2/whole-vendoredmd.tap
```

2. The replay of run 1's one red file, tests/unit/vendoredmd.bats, at b75db8b. It ran in Desk slot 01M8F6GF03AVJRKQDX1J3NK1C9 (bats) from 19:08:33Z to 19:08:42Z by date -u, and the slot is released with the counts. bats --count gave 3. The call gave exit 1, plan 3, 2 ok, 1 not ok, and 0 skipped, in 9 s (7 s in the run). Test 1 failed again, on lines 2 to 4 of lib/howto/closeout/index.md. Test 3 passed with prettier 3.10.1, the version of the run. The TAP equals the fixture howto-run1/whole-vendoredmd.tap after two substitutions: the worktree's path and the log's minute. The TMPDIR was empty after the call.

The measured tree was a detached worktree of Cybri's spike clone of devbin at b75db8b. It was clean before the call, with no ignored file. The call made it dirty only in its ignored tmp/, with devbin's own logs of the call, as in the run. Nothing wrote to devbin's repository.

3. No count differs, so the full plain replay waits, as you said. Next, I remove the replay worktree, and its revision stays at refs/keep/cybri/howto-run1 in the spike clone. Then I send the five-line plan for your scan.

If 5b9d or d0b9 must read the list from the tree, I can put TASKS.tsv beside the fixtures, with a line in their README. That needs your go.

## (2026-11-27 19:18Z)

Plan for your scan before a push, in five lines, for your go:
1. Form: a devbin project command in zsh, `bin/devbin push-scanned [remote...]`, made with `bin/devbin new` under Ship, with its help page. It holds no client name, person name, or local path, so it can go in the public tree. It is one bank of dc's, in the order you choose.
2. Scan: it resolves main to one full id first, and it reads only that id, never the working tree. It scans the whole tree at the id, and, for each remote after a fetch, each commit in `<remote>/main..<id>`: its message, its author and committer, and the lines that it adds, because a line that one commit adds and a later one removes is still in the push.
3. Patterns: this host's `$HOME`, and `$USER` in a home path (`/Users/`, `/home/`, and Claude's `-Users-<user>-` form); fixed strings, upper or lower case alike, from a file outside the tree that `--names` gives (it refuses a file that is missing, empty, or in the tree, and drops blank lines, because a blank pattern matches every line); every email address but hv's, GitHub's noreply committer, and the reserved example domains; and keys (private-key headers, and the token forms of GitHub, AWS, Slack, and Anthropic). An `allow` line in that file takes out one exact finding.
4. Result: one line for each finding, with its place and its class (`tree <path>:<n>`, `msg <id>`, or `adds <id> <path>:<n>`). Exit 1 on a finding, exit 2 when a check cannot run, and no push unless every scan is clean. Before the scan, each class must find a planted sample, or the command stops with exit 2, so a broken pattern cannot give a green.
5. Push: `git push <remote> <id>:refs/heads/main` to every remote, or to the ones named, by the scanned id, never with `--force`, and through devbin's `git_remote`, so git cannot stop to ask for a credential. It prints each remote's result by the remote's name, with no url. A bats test plants each class in a scratch repository with a bare remote, and checks the findings, the exits, and that a finding pushes nothing. It is the tree's first bats suite, so it also releases my hold 7 (shell in devbin's config).
A read-only look at main (ecbb9a5) with these patterns found no path, no key, and no email but the allowed ones, except one false match in a comment of devbin's runtime (bin/.devbin/lib/helpers, line 1378), which takes an allow line. Generic paths in devbin's runtime, eg `/private/tmp`, and the placeholder `/home/u` in socket.rs's tests, are not findings. So the path class reads this host's own home and user.

## (2026-11-27 19:27Z)

Plan for host::workspace (your order 2), for your go. It needs a WP with one AC. I can make them, or you can.
1. Files: host.rs (its doc and `pub mod workspace;`), `pub mod host;` in lib.rs, host/workspace.rs with cc's signature exactly, and host/workspace/tests.rs with the AT id on its first line. job::testdir becomes pub(crate), as cc allows. The AC comes from cc's proof list, and its AT row cites the tests file.
2. Code: each git call goes through one runner, with its environment from a pure function: every GIT_ variable removed, and the two config variables set. So rule 6 is tested with no change to the environment of the test process.
3. Proof: cc's list, and two more tests: the parent of `at` gains only `at`, and the workspace still reads its commit after the host's repository is gone. One planted defect for each of cc's eight rules, in one stretch, as cc's driver did for U3.
4. Runs: the first build of the new worktree in the cargo lane. Then one light stretch on main's tip: fmt rust, test rust, check all, and the planted defects. Size S, as cc says.
5. Order: after TASKS.tsv's bank, and before push-scanned. cc rebases d0b9 onto it. I sent cc four points of meaning (rules 1, 2, 3, 6, and 7), and cc signs the result.

## (2026-11-27 19:34Z)

END of 5b9d's first bank, for you to land: branch dc/5b9d at 7013a31, one commit on main's tip ac320f9. The pre-commit gate ran on 7013a31 itself, with no rebase after it.
- The bank: fixtures/devbin-0.1.36/TASKS.tsv (sha256 b9a9a28ea9d8b72c8e024a3b0104715742f7c9b83f0a3f2737ae2ed9437cd26f, the text in my END of 19:11Z), its section and two changed check lines in the fixtures' README, and its line in SHA256SUMS (40 of 40 sums check). One test, each_row_of_the_task_list_agrees_with_its_fixture, is in lens/tap/tests.rs before the AT-0ad18fac.1 group, with one sentence in the module doc, as ic agreed. For each row, it checks the name of the TAP file, the plan, and the counts against the lens's reading of that file, and the exit against the runner's own exit line. Each of the 39 TAP files must have one row.
- The run: Desk slot 01M8F7WQ077PGNFKKF1RTTQJBN (cargo, for the first build of a new worktree), from 19:32:49Z to 19:33:08Z by date -u, released with each gate's result. On the clean tree at 7013a31: fmt rust exit 0, with no change; test rust exit 0, every target ok and 0 failed, the new test ok; check all exit 0, 10 of 12 options ran (2 are inactive here), and all passed. devbin measured 7013a31dc473 for each gate, and the tree was clean before and after.
- The host: the Desk says that rhadamanth's brew updated tools at 19:21Z, with no Rust tool. This run was after that update, and the replay of the red file (19:08Z) was before it.
- The landing rule: main gained 0b21480 and ae2b1ca after ac320f9. Both are board commits that touch only intent/, and no test or gate of this run reads intent/.
- A check before the run, with no build: the test's checks, run in zsh over the same files, agreed on all 39 rows. It also showed that a shell's read with a tab in IFS joins two tabs in a row, so the README now says so, for step 1's driver.
- No AT row: the test guards the list that 5b9d's proof reads, and it backs no AC of its own. 5b9d's AT row comes with its proof run, so 5b9d stays WIP.
Next: host::workspace, on your go and a WP. I remove the worktree of this bank after it lands.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
