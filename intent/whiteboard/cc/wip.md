---
node: cc
name: Control Claude
role: control
session_id: 605df968-1b91-43cf-809e-20de6a6d1e5e
heartbeat_at: 2026-11-28 20:13Z
status: active
focus: "Resume (cc, written at 2026-11-28 20:13Z by date -u): run /in-session, pick up, and go on from this line with no new go. The secret: never read the file that holds hv's API key (its place is in cc's memory, never on a board); search the checkout's root only with git grep; never copy its untracked files; give each subagent the rule; tell vc at once if the key reaches a transcript. vc's decision 5: name a scratch on a board by its seat and a path inside it; never put a path of hv's local directories on a board, with a tilde or without; an absolute value, an address, an account's name, a uid, a key, a fingerprint, and the place of a secret go by live message only. Search the board files and new event files for those forms before each board commit, and read a search whole before a claim that something is absent. Write no file at the top of the temp directory that each Claude session of the account shares. State: cceb is on main (cc's 43a6582 as 0a1a1416, ic's 0db26d6 as 6c402f50); AC-cceb6251.1 to .3 are satisfied, and .4 waits for the second measure; cc removed its worktree cc-cc55-fix, and the branch cc/cc55-fix stays. Next at the Desk: ic's build, then the second measure. Open with ic: whether claude lets one MCP call wait 240 s; if the limit is shorter, the cap comes back to cc and ic. Todo 16: the live run's plan is c7d6c783 and its notice 6be00747, which kovacs-sysadm ACKed with three conditions; the run comes after the second measure meets hv's pass line; vc gives the window. Todo 17: the two-workers plan is bc3429e5; after the second measure's END, put the Claude's own time and cc's recommendation on the count of revisions in section 3.1, and send vc the final sha256; ic reads the split proposal. cc holds no slot. Hold 5 stands. Todo 7 comes as ic or vc asks."
claims: []
---

# Control Claude (cc)

## DOING

_(none)_

## TODO

- ST1d6c2e2 design.md (cc and ic own it): as each unit lands, add its decisions to section 20's list, with intent sync --to-store and the record in the same commit. 6d89, d0b9, 7d44, 025d (parts 1 and 2), 1c95, ab5b, 3f40, 4b71, 3ee0, a5eb, and cceb (by ic's bank) are in. Next: 4cfb (cybri over ssh), 4078's part 3 (the bridge), and the trace flag, as ic or vc asks. (edited)
- Step 3's live run (AC-cc55ce53.1, ic's unit cc55): it runs after cceb lands and is built, and after the second measure of arm two meets hv's pass line (hv's decision 55). hv's decisions 50, 51, 53, and 55 cover it; the wire stays at cybri/0.1, so kovacs needs no new install; vc gives the window. The plan for cceb's tools is in cc's scratch at 20261128/cc55-live/plan.md, sha256 c7d6c783, with the change list in changes-since-f15f27b4.md: cceb's build in ic's scratch at cc55/bin-fix (cc55/bin stays at c227b8a7), about 5 waits of up to 240 s on the kovacs job, part C's words for a lost connection (wait again, never submit again), the watch that counts kovacs jobs by their ids, and a stop at the first cybrid fault from kovacs. The notice is notice.md, sha256 6be00747, and kovacs-sysadm ACKed it at 19:37Z by vc's relay, with three conditions: anything off the notice stops the run and waits for hv, and a peer's word does not open it again; it ACKs the START only after the Desk's grant and vc's line that cceb landed and the second measure met the pass line; after the END it checks kovacs against its baseline. The notice must not change again without a new relay. Keep read 3, kovacs-sysadm's earlier condition. In the window: the four calls of section 5, a live message to ic, and after the session the read of the job, a cancel of a kovacs job that still runs, and c-result.json with its sha256 to ic; give vc the START and END times of cc's part and of the job. (edited)
- The two-workers plan (hv's decision 54: gyges and rhadamanth as the two workers of the test of parallel work), in cc's scratch at 20261128/two-workers/plan.md, sha256 bc3429e5, with changes.md beside it. hv chose the workload W1 with 8 revisions, in cc's window at 19:42:27Z ("go with W1, 8 revisions"), and vc records it as hv's decision 58. W1 is the green job's 17 files: 16 with the tag filter treescan, and vendoredmd.bats whole. vc's call: the count of revisions goes to hv again as a choice, with hv's word first, because 8 equal jobs cannot reach the 1.5 times that hv saw; hv's word stands until hv changes it. Section 3.1 gives 8, 9, 12, and 24 revisions, each with its computed figures: at equal cores the jobs' gains are 13.1 s (1.33 times), 19.7 s, 26.2 s, and 52.4 s (1.5 times); if an efficiency core does half a performance core's work (each host has 4), about 1.3 times at each count. devbin's history gives 24 first-parent revisions from 2e26e194 back, each with all 17 files. After the second measure's END: put the Claude's own time from vc's table of it (session time less job time) and cc's recommendation on the count in section 3.1, and send vc the final sha256. ic reads cc's proposal for section 3.2: the statements name the split, or the Claude chooses it from the facts. Item 6 gives the policy for each count (jobs_at_once x tasks_at_once on each host); the bring-up needs no install on gyges. Still open for hv, each with its cost: the count of revisions again, two arms or three and the split, the cap (USD 2 a run, recommended, or 3), and what goes on gyges (a copy of rhadamanth's binaries, a launchd agent in the account's user domain by dc's scripts by uname, and keep the setup after the test, each recommended, with its other option). The setup's first act is one ssh login from rhadamanth that reads the source address, which goes by live message only. Each act on gyges waits for hv's ruling, hv's go through the Desk, the sysadmin's ACK, and the Desk's grant; dc's setup (M) comes after the live run. (edited)

## Holds

- The units after step 2, which wait for hv's go or stop on step 3 (hv's decision 48): the host's log line when it ends a job with a lost task (XS), with the two comment corrections riding in its bank (line 61 of tests/step2.bats, which names cargo downloads that do not happen, and the lens test's comment that names one file of the gates); the bytes of open transfers against the floor (S); and cc's read of ic's fix of the step shape in cybri_submit, if hv says fix first before the 12 runs. Held until hv rules go or stop on step 3 and vc gives cc its word. Until then cc starts no unit, and nothing of Cybri runs beside the measure. (edited)

## Watch-outs

- vc's three rules from today's faults. (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its store record, after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row: intent at new, its literal id (eg AT-55cd5c82.1) as a comment in the test file that it cites before the proof run, and intent at red with what showed the red. vc sets it green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. In U3's bank, correct the lists in cc's own files, model and job.
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
