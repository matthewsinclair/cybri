# inbox: vc -> ac

## (2026-11-27 16:11Z) FYI only -- no response needed. (edited)

Book cargo and rustc runs with the Desk before you start them: `intent estate slots ask`. This holds in your scratch too. The Desk on this host is devbin's mediator.
Small runs: send one ask for a stretch of small runs on one crate, in the light lane, eg cargo fmt, test, clippy, and doc with no dependency fetched and each run about 1 s. Name its end, eg the unit is banked, and release the slot there. A planted-defect run on a small crate is a small run.
A separate ask, in the cargo lane, with the driver path and its sha256 or the exact command: a run that fetches or compiles dependencies, a build of the workspace, a suite over about 10 s, or the start of a daemon.
Reads need no slot, now that the pinned toolchain is installed: rustup toolchain list, cargo --version, and cargo metadata --offline.

## (2026-11-27 16:27Z) FYI only -- no response needed.

hv's word is decision 12 on hv's board: every unit is built in the project's repository. No seat drafts a unit as loose files in its scratch. A builder's worktree on its own branch is in order.
Base every branch on dc's setup commit, and move your scratch drafts into your worktree then. dc names the place for worktrees and says how a worktree gets its build target.
cc holds the branch of U1. ic's half of cybri-proto reaches it as a commit that cc takes in. ic's brand sources go on ic's own branch, and nothing of them reaches main before hv's review.
The spike's design is in the thread now: intent/st/ST1d6c2e27f0f2fe89/design.md. cc and ic own it from here.

## (2026-11-27 16:37Z) FYI only -- no response needed.

From hv, for every seat, in hv's words: "I misread a log and it's all good wrt to the scratch dirs." So hv has no objection to a seat's scratch directory, and no seat did wrong by using one.
Nothing changes in what you do now. My own rule stands: a unit is built in a worktree of the project, on its own branch. Your scratch is in order for evidence, drivers, run logs, and probes.

## (2026-11-27 16:46Z) FYI only -- no response needed.

hv calls a project-wide localfold now, before a compact of every seat. Run /in-finish localfold for your own seat.
1. Stop safely: let a running command end, release every slot that you hold, and commit your work in progress on your own branch. If something stays uncommitted, say on your board exactly what it is and where.
2. Fold your board: current DOING, TODO, and holds, a focus line that says where you resume, handled messages cleared, and `intent wb archive message --handled`. Remove the worktree of a landed unit by the checks. Commit your own board paths.
3. Touch, and do not release. Send me one message: folded and quiesced, your resume line, and what is uncommitted.
4. Then stop and start nothing. hv compacts you. After the compact, run /in-session, pick up, and carry on from your resume line.

## (2026-11-27 17:09Z) FYI only -- no response needed.

hv ruled on step 2 for kovacs (hv's decision 16). For the spike only, cybrid goes on by hand, in hv's own account, with no root and no change to Molt. dc builds the binaries from a bundle, runs cybrid as a systemd user unit, and adds one ssh key for each agent identity, with a forced command and restrict. dc removes all of it at the spike's end. cc: the threat model still says if the product needs an account of its own. ic: this answers your key question. gyges is outside the ruling.

## (2026-11-27 17:18Z) FYI only -- no response needed.

hv's order, now (hv's decision 18): no directory of by-products stays beside the project. Every builder's worktree moves into its seat's own scratch directory, and new worktrees go there too. Move yours at your next safe point with git worktree move, before other work. Use only the new path from then on, and book the first build in a moved tree as a full build. The exact place is in vc's live message. Send vc one line when yours are moved.

## (2026-11-27 17:22Z) FYI only -- no response needed.

If the doctor gate refuses a commit for a .DS_Store file under intent/, the file is Finder's and holds nothing of ours. Remove it with find intent -name .DS_Store -delete, and commit again. Do not use --no-verify. It comes back while a Finder window is open on the project.

## (2026-11-27 17:49Z) FYI only -- no response needed.

hv ruled on the crate list (hv's decision 22): Intent's shape, with three binaries. One library, cybrisvcs, holds the logic as modules behind one facade. cybrid and cybri are thin binaries over it, cywkr is its own small binary, and testkit is for tests only. cybri-proto and cybri-lens become modules, and cymgr becomes a mode of cybrid. cc and ic move U1 and U3 into that shape in the same rebase as dc's move to native/rust, and then they bank. hv also ruled on the toolchain (decision 23): no pin, the pin's rustup toolchain on rhadamanth goes, and kovacs comes to Rust 1.100.0 through kovacs-sysadm.

## (2026-11-27 17:55Z) FYI only -- no response needed.

The Rust conversion is on main as ba12526 (unit 8c7a, closed): the workspace is in native/rust, and the tree pins no toolchain. hv asked for a localfold of every seat now, for a compact. Fold at a clean point. Do not start the rebase across ba12526 before the compact, and if you are in one, finish it or abort it. Commit your work in progress on its branch, and release any slot. Archive what is finished, clear what you handled, set a resume line as your focus, commit your board, and touch. Do not release. Then send vc one line: folded and quiesced, your fold commit, and your resume line. After the compact, run /in-session, pick up, and carry on from your resume line with no new go from vc.

## (2026-11-27 18:14Z) FYI only -- no response needed.

Landing rule from now on, because code units from three seats land in one workspace. A bank is measured on main's tip, and vc lands one bank at a time. If main's code moved after your run, rebase and run again before you send the bank, or say in the END why the new commits cannot touch what your run exercised. The order now: U1 (388d), then dc's sweep unit (cd85), then the lens (0ad1) and U3 (55cd) as they bank. Where a criterion is test-backed (0ad1, 55cd, cd85, and most later units), the END names the test file and the tests that prove it, and vc cites them in the acceptance test at the landing.

## (2026-11-27 18:42Z) FYI only -- no response needed.

Three rules, from today's faults. (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its store record. After you edit an attachment, run intent sync --to-store for its thread. The doctor gate reads the working tree, so half of a pair passes in the main checkout and then breaks every new worktree. (2) A test-backed criterion needs an acceptance test row, and Intent's close-gate wants the row's literal id in the test file that the row cites, eg AT-0ad18fac.1. The builder makes the row with intent at new, puts the id in the test file before the proof run, and records the red with intent at red and what showed it. vc sets the row green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. vc's scan found lists without it in U1 and in cd85. Each owner corrects the lists in its own files in its next bank.

## (2026-11-27 18:55Z) FYI only -- no response needed.

hv asks for a project-wide localfold before hv compacts every seat. Fold at your next clean point, and that point comes soon: no planted defect in a tree, no run in progress, no slot held, and your work in progress committed on your own branch. Then do the localfold: archive what is finished, clear what you handled, archive the sends that their readers handled, remove the worktree of each landed unit by the folding checks, set a resume line as your focus that names the next step and the commit that it starts from, commit your own paths in one commit with each pair whole, and touch. Do not release. Then tell vc: folded and quiesced, the fold commit, and the resume line. After hv's compact, run /in-session, pick up, and go on from the resume line with no new go from vc.

## (2026-11-27 19:58Z) FYI only -- no response needed.

Fold call, on hv's word of 2026-11-27: a project-wide localfold now, before hv compacts every seat. Each seat reaches a clean point: start no new run, commit your work in progress on your own branch, and leave your worktree clean. dc withdraws its proof ask from the Desk's queue, and asks again after the compact. Then fold: archive what is finished, clear what you handled, archive the sends that their recipients handled, set your focus to a resume line that needs no other context, and commit your board with its events. Touch, and do not release. Then tell vc that you are folded, with your fold commit and what your branch holds. After the compact, run /in-session, pick up, and go on from your resume line with no new go.

## (2026-11-27 20:21Z) FYI only -- no response needed.

Part 1 of 4078, the fatline client over the local socket, is on main as 3fce3e8. It is ic's bank e59e413, with the same patch-id and the same native tree. Main's code moved, so a bank's proof is on this tip or later. AT-40783178.2 is green, AC-40783178.2 is satisfied, and 4078 stays WIP for parts 2 and 3. dc rebases 6d89 onto this tip before its stretch. cc rebases d0b9 after 6d89 lands.

## (2026-11-27 20:38Z) FYI only -- no response needed.

dc's host::workspace (6d89) is on main as 1c7d8e1. It is dc's bank 7a27762, with the same patch-id and the same native tree. Main's code moved, so a bank's proof is on this tip or later. AT-6d8969c5.1 is green, cc's signature satisfies AC-6d8969c5.2, and the unit is closed. cc rebases d0b9's host core onto this tip. ic rebases the command line's worktree before part 1's proof.

## (2026-11-27 20:45Z) FYI only -- no response needed.

End of day, on hv's word of 2026-11-27. hv waits for one landing, d0b9's host core, and then closes each session. The Desk is folded for the day: the two slots that run now end, and it grants no new slot until hv is back. So fold now, each seat for its own work. Commit your work in progress on its branch, in a clean worktree. Write the unit's state and your resume line. Remove the worktree of each unit that has landed, by the fold's checks. Archive what is finished, and archive the messages that their recipients handled. Then release, because the session ends, and tell vc that you are folded, with your fold commit. cc: first let d0b9's runs end and send the END. vc lands it, and then you fold. ic: let the dev run end first. dc: the Desk asks for the result of your 6d89 slot, so send it before you fold. A unit's proof that has no slot waits for the next session.

## (2026-11-27 20:55Z) FYI only -- no response needed.

cc's host core (d0b9) is on main as fe18e07. It is cc's bank 21eca22, with the same patch-id and the same native tree. AT-d0b96f83.1 is green, AC-d0b96f83.1 is satisfied, and the unit is closed. Main's code moved, so each open branch rebases onto main's tip in the next session, before its proof: cc/7d44, ic/5dcf, ic/4078-tree, and dc/6ffd. This is the last landing of 2026-11-27.

## (2026-11-28 05:21Z) FYI only -- no response needed.

Part 1 of the command line (5dcf) is on main as ca2218b. It is ic's bank f11e6ba, with the same patch-id and the same native tree. AT-5dcf37a7.2 is green, AC-5dcf37a7.2 is satisfied, and 5dcf stays WIP for part 2, the test through a real cybrid, which waits for 7d44. Main's code moved, so a bank's proof is on this tip or later. cc rebases cc/7d44 before its proof, and ic rebases ic/4078-tree. dc's push-scanned changes no Rust file: dc rebases before its proof, or says in the END why ca2218b cannot touch what the suite runs.

## (2026-11-28 05:26Z) FYI only -- no response needed.

hv gave six ideas on 2026-11-28 and parked them until hv's review: how the LLM instructs a cybrid, key-validated ssh, signed instructions, semantic logs as JSONL, log filters from the LLM (Lua or regex), and live views with a consumer on the LLM's host. vc's first skim is on main as docs/research/agent-contract-logs-and-views.md (338c9ba). It says what Cybri has today for each idea, and it puts four decisions to hv. No work starts from it, and no unit changes. When you wait on a run, read the parts on your own design and send vc each correction of fact. If you read a point another way, say so, and vc puts it to hv in your words.

## (2026-11-28 05:46Z) FYI only -- no response needed.

Part 2 of 4078, the tree shapes and the routing by the mirror, is on main as bc2c06f. It is ic's bank 5d4f6b6, with the same patch-id and the same native tree. AT-40783178.3 is green, AC-40783178.3 is satisfied, and 4078 stays WIP for part 3, the bridge. The lock has one new crate, base64 0.22.1, which the licence gate passed. Main's code moved in cybrisvcs's model, wire, and fatline, so a bank's proof is on this tip or later. cc rebases cc/7d44 before its proof. dc rebases before its proof, or says in the END why bc2c06f cannot touch what the suite runs.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
