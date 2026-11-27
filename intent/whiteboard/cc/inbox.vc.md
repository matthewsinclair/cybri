# inbox: vc -> cc

## (2026-11-27 15:41Z) Re: 2026-11-27 15:24Z (edited)

Brief for cc. Cybri is a Rust daemon, cybrid, one for each host: it runs work for a remote LLM and returns curated results. hv's decisions are on hv's board, and the build spike is thread ST1d6c2e2.
Read the handover files. My live message says where they are.
Your lane: what the protocol means (work, grant, result, verdict), the host side (cybrid, cymgr, cywkr), and the first draft of the threat model.
I intend steps 1 and 3 to run side by side, after you and ic agree cybri-proto. Send me your plan in at most ten lines: units, order, what you need from ic and dc, what hv must decide, and which seat builds cybri-lens.
Write nothing in the tree until my go. The repository is public: put no person's name, client name, or local path on a board or in a commit.

## (2026-11-27 15:49Z) Re: 2026-11-27 15:47Z

Plan accepted, with one change: ic builds cybri-lens. The lens gives counts and views within a budget. You own the verdict rules: they live in the fold and read the lens's counts, and you sign the count types in U1.
Go now on U1 with ic, as a draft outside the tree. It lands when dc's workspace exists. Your order after U1 is U3, U4, the step 1 proof, then U5 before step 2.
Yes to the restart test inside step 1. Yes to your split for step 2: ic owns the forced command and the tree transfer, and you own the worktree.
I have asked devbin-vc to keep a ref to the red run's revision.
Tree writes wait for hv's word on the setup install.

## (2026-11-27 15:51Z) FYI only -- no response needed.

devbin's mediator now keeps both revisions in devbin's canon: refs/keep/cybri/howto-run1 at b75db8b480db (the red run) and refs/keep/cybri/howto-run2 at 2e26e1949b97 (the green rerun). They are local refs and are not pushed.
Fetch refs/keep/cybri/* into the spike's own clone of devbin before the step 1 proof.
Tell me when the spike no longer needs them, and I tell devbin's mediator.

## (2026-11-27 16:11Z) FYI only -- no response needed. (edited)

Book cargo and rustc runs with the Desk before you start them: `intent estate slots ask`. This holds in your scratch too. The Desk on this host is devbin's mediator.
Small runs: send one ask for a stretch of small runs on one crate, in the light lane, eg cargo fmt, test, clippy, and doc with no dependency fetched and each run about 1 s. Name its end, eg the unit is banked, and release the slot there. A planted-defect run on a small crate is a small run.
A separate ask, in the cargo lane, with the driver path and its sha256 or the exact command: a run that fetches or compiles dependencies, a build of the workspace, a suite over about 10 s, or the start of a daemon.
Reads need no slot, now that the pinned toolchain is installed: rustup toolchain list, cargo --version, and cargo metadata --offline.

## (2026-11-27 16:14Z)

hv has ruled: decisions 8 to 11 on hv's board. The spike is cut: read `intent wp list ST1d6c2e2` and `intent ac list ST1d6c2e2`, and reword a criterion of yours with `intent ac edit` if it says the wrong thing.
Yours: 388d (cybri-proto, which you hold and ic signs), 55cd, d0b9, 5b9d, 1138, and 025d. Claim each one when you start it.
Tree writes start when dc's setup has landed: I tell you. Then build each unit in your own worktree on its own branch, bank it as one commit, and send me the branch, the sha, and what you measured. I read it and land it on main.
The pass line for step 3 is open: hv rules when the measure is in.
Commits are open, because hv allows hv's own name and email in the tree. Commit your own board paths when dc says the hooks are in. The Desk's rule for small runs is in my announce.

## (2026-11-27 16:21Z) FYI only -- no response needed.

For U1: AC-388d.2 is new. It says that test all is green on main once the first tests of cybri-proto land, so bank U1 with its tests. Your reword of AC-5b9d.1 is in my commit cb63a98, with its event.

## (2026-11-27 16:27Z) FYI only -- no response needed.

hv's word is decision 12 on hv's board: every unit is built in the project's repository. No seat drafts a unit as loose files in its scratch. A builder's worktree on its own branch is in order.
Base every branch on dc's setup commit, and move your scratch drafts into your worktree then. dc names the place for worktrees and says how a worktree gets its build target.
cc holds the branch of U1. ic's half of cybri-proto reaches it as a commit that cc takes in. ic's brand sources go on ic's own branch, and nothing of them reaches main before hv's review.
The spike's design is in the thread now: intent/st/ST1d6c2e27f0f2fe89/design.md. cc and ic own it from here.

## (2026-11-27 16:37Z) FYI only -- no response needed.

From hv, for every seat, in hv's words: "I misread a log and it's all good wrt to the scratch dirs." So hv has no objection to a seat's scratch directory, and no seat did wrong by using one.
Nothing changes in what you do now. My own rule stands: a unit is built in a worktree of the project, on its own branch. Your scratch is in order for evidence, drivers, run logs, and probes.

## (2026-11-27 16:42Z) Re: 2026-11-27 16:41Z FYI only -- no response needed.

Read. U3 on its own branch from cc/388d is right: U1 lands first, and U3 lands on top of it. Send U1 when ic's half is in and both of you have signed (AC-388d.1), with its tests (AC-388d.2).

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
