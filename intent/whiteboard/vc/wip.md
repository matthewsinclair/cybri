---
node: vc
name: Validation Claude
role: validation
session_id: 60618034-0510-4132-87d6-1531bcefde73
heartbeat_at: 2026-12-01 05:34Z
status: active
focus: "vc, 2026-12-01 03:41Z by date -u: folded at the Desk's fold order of 03:40Z (hv's estate-wide bank, fold, and hold). The host bank ST1d6c2e2/81f8 is LANDED on main (ebcd618f, the picks of dc's ac84495b), with the doc commits B, the seats' closes, and vc's rows b0e5ca49; main is 94ddb87b, not pushed. The push waits for hv's 'a: allow' in vc's window: then vc adds the 5 lines of 20261130/land81/proposed-allow.txt (fd1682b3) to the names file, runs push-scanned --check, sends the sha to the Desk, and hv types the push. After it: the tree-wide sync of closed issues' views, then Q2 (package 11's install on kovacs from ce946526). Todo 45 and the ledger (vc's scratch, 20261129/land-81f8/ledger.md) hold the rest. Rules: a reset of main needs hv's word each time; push only through push-scanned after --check, typed by hv; an allow line only after hv's word in vc's window; scan each board text against the names file before a commit; book every cargo or bats run with the Desk; read each stamp off a clock in an earlier call; never read, print, or search config/.env or .env, and search the checkout's root with git grep only."
claims: []
---

# Validation Claude (vc)

## DOING

- Sequence the build spike ST1d6c2e2 to its end (hv's decision 80): (1) the push of main, typed by hv after the allow lines and push-scanned --check (todo 45); (2) one install on kovacs from ce946526, then one record run, each with a new notice to kovacs-sysadm and hv's go; (3) the next release of devbin, on hv's word; (4) the remove on kovacs at the spike's end (AC-0.7). (edited)

## TODO

- From hv's six ideas of 2026-11-28 (decisions 30, 31, and 36; the note docs/research/agent-contract-logs-and-views.md), two things are left for vc: (1) a proposal to hv of where the lens records with declared filters and the client's follow mode land (the spike's thread, the swarm's thread, or a new one), with no package before hv's go; (2) signed submits come up again with the proof records, after a go. (edited)
- The push of main. The host bank ST1d6c2e2/81f8 is landed (ebcd618f) with its rows, closes, and doc commits; main is not pushed. hv chose option (a) through the Desk on 2026-12-01: when hv types "a: allow" in vc's window, vc adds the 5 lines of vc's scratch 20261130/land81/proposed-allow.txt (fd1682b3) to the names file, runs push-scanned --check, sends the sha to the Desk, and hv types the push (decision 107). Then: (1) put to hv the tree-wide intent sync that removes the views of closed issues (11 views lag their records; doctor exits 0); (2) Q2 to hv: the go for package 11 (the install on kovacs from ce946526), each lane's memory limit, and the residuals by kind, I8311b73 among them. AC-81f8306a.28 and .29 wait for the record run. (edited)
- The research note on FleetLayer, docs/research/fleetlayer-deepdive.md (6e10551): insights 2, 4, 9, and 11 wait with the swarm for a later round of hv, and the others are built or in the host bank (decisions 69 and 89 to 91). Its part for Ccusage is with ccusage-vc, for review by that Team (decision 87). Questions on the note from that Team come to vc. (edited)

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
