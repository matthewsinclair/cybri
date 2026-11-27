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

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
