---
node: vc
name: Validation Claude
role: validation
session_id: 60618034-0510-4132-87d6-1531bcefde73
heartbeat_at: 2026-12-01 11:57Z
status: active
focus: "vc, 2026-12-01 11:54Z by date -u: folded at FOLD ORDER 27. This cycle's corrected stack waits for dc's compile try (01M8RNRN) and then the chain; vc lands on its END. The next cycle has 081d banked (cybri/0.3, decision 130), with 8936, d9ae, the kovacs test install, and the first image to come. Rules: a reset of main needs hv's word each time; push only through push-scanned after --check, typed by hv; an allow line only after hv's word in vc's window; scan each board text against the names file before a commit; book every cargo or bats run with the Desk; read each stamp off a clock in an earlier call; never read, print, or search config/.env or .env, and search the checkout's root with git grep only."
claims: []
---

# Validation Claude (vc)

## DOING

- Sequence the build spike ST1d6c2e2, the code cycle of decision 122, and ST9bc6d82 (hv's decisions 120 to 130). (1) The kovacs remove is done and checked. kovacs stays a test host, not a worker for real work (decision 127). (2) The measures (decisions 121, 124, and 126) are done. R1: rhadamanth builds in 32.48 to 32.83 s. G1: gyges builds in 30.38 to 34.95 s, a W1 bats job takes 123.0 s (1.15 times rhadamanth's), and an install is 0.67 s and 21444 KiB, with a 299256 KiB work dir. gyges-sysadm's CHECK PASSED. The install stays at cybri/0.2. The pool's four limits and its architecture wait for package 55ba. (3) The code cycle: compile tries 1 (01M8RNRN) and 2 (01M8RTH7) were red on clippy and rustfmt only (the banks were written with no runs); each owner folded its fixes into its banks. vc read AC-0.13's paths in the code early: the panic and frame-error paths restore; a try_init error did not, so ic's new ic-B5 restores there and names a lost restore error, with new test AT-0.18. dc's chain is 8c5b332e (cc-1 66a5f9e4, cc-2 c6031873, cc-3 b01740eb, ic-B1 and B2 picks, cc-B3a a7ac11ee, B3b bbe3b445, B3c 8d454c6c, ic-B4, ic-B5 1548a7ea, dc-2, dc-1, dc-3, the lock), each patch-id equal to its source, all plants applying. Try 3 (01M8RTZK) waits in the queue, then the chain. vc lands on its END and re-cites AT-81f8306a.43 if 081d has landed. (4) The next cycle (decisions 128 to 130): 081d is banked as cc-S1 4dc3d145, ic-S2 548a680d (cybri/0.3), and cc-S3 a778bcd2; cc-S1 and ic-S2 need a rebase onto the new ic-B5. dc's 8936 and d9ae plans, then the kovacs test install with live step2.bats and the first image. (edited)

## TODO

- From hv's six ideas of 2026-11-28 (decisions 30, 31, and 36; the note docs/research/agent-contract-logs-and-views.md), two things are left for vc: (1) a proposal to hv of where the lens records with declared filters and the client's follow mode land (the spike's thread, the swarm's thread, or a new one), with no package before hv's go; (2) signed submits come up again with the proof records, after a go. (edited)
- The research note on FleetLayer, docs/research/fleetlayer-deepdive.md (6e10551): insights 2, 4, 9, and 11 wait with the swarm for a later round of hv, and the others are built or in the host bank (decisions 69 and 89 to 91). Its part for Ccusage is with ccusage-vc, for review by that Team (decision 87). Questions on the note from that Team come to vc. (edited)
- For hv's choice of the pool's architecture (ST9bc6d82, after G1): a Mac that builds Cybri after cc-B3a needs libclang (Xcode's command line tools), because libproc builds its bindings with bindgen. G1's read of gyges does not check it, so the pool's later act reads xcode-select -p and libclang on each Mac, and the price of each architecture names it.

## Holds

_(none)_

## Watch-outs

- An announce from vc is refused: vc's inbox to ac holds 20 live messages, which is the bound, and ac was never started, so nobody clears it. It stays by hv's decision 31: vc sends each seat its own FYI with wb ask and --fyi. Intent's issue Ie5462d5 (low) holds the fix, with no sequence yet. (edited)

## Decisions

- How vc lands a unit. A builder banks one commit on its own branch and sends the branch, the sha, and what it measured. vc reads the commit, the END, and the evidence that the END names, and runs nothing again. vc lands the commit on main by cherry-pick, and checks that the patch on main equals the bank. Before a landing into this public repository, vc lists every absolute path in the commit.
- How banks stand on one another, and in what order they land. It adds to decision 2, from 2026-11-28. One, a stack: a bank can stand on another bank of the same builder that main does not yet hold. The chain of the upper bank can start when the chain of the lower bank is green. vc lands the lower bank first, picks each bank as it was measured, and checks at each landing that the tree of the picked commit equals the tree of the bank outside intent/. If a lower bank changes, each bank above it goes onto the new one, and its chain runs again. Two, a landing of another seat between the chain of a bank and its landing: the bank goes onto the new tip. If the landed bank touches none of the files of the bank, and the move has no conflict, the reds stand, and only the proof runs again on the new tip; vc checks that the patch-id of the bank did not change. Otherwise the whole chain runs again. Three, the path first: the banks on the path to step 2 land first. While a chain of such a bank runs or waits for its landing, a bank that is not on the path waits, and then lands by rule two. Four: a dev run claims nothing for a landing, so it can run beside a chain. Five: a new bank that differs from a measured bank only in comment lines keeps the reds of the measured bank. Only the proof runs again on the new bank: fmt rust that changes nothing, test rust, and check all, with the head and the status after. The ask names the diff to the measured bank and a dry run of each plant, and vc reads the diff at the landing. One changed line of code brings the whole chain back. (edited)
- How a seat names a place on a board or in a commit message, from 2026-11-28, after two holds of the push (decisions 39 and 43 of hv). The boards and the tree are public. One: a scratch is named by its seat and a path inside it, eg in the scratch of dc, 20261128/530a/notice.txt. Two: a path of the local directories of hv on rhadamanth never goes on a board, with a tilde or without, and no path holds the name of the account. Three: a path under the home of the account on kovacs can go on a board with a tilde, eg the config directory of cybri there. Four: an absolute value, an address, a key, and the place of a secret go by live message only. Five: before a board commit, a seat searches its own board files and its new event files for the forms of rule two, and corrects its text while the event is not committed; wb edit changes an uncommitted event in place. vc scans before each push, and one finding in the commit of one seat holds the push for each seat.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
