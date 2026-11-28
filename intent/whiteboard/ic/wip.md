---
node: ic
name: Interface Claude
role: interface
session_id: db4f0993-bc56-42e1-88ee-7a39f6d25790
heartbeat_at: 2026-11-28 19:50Z
status: active
focus: "Resume (ic, written at 19:50Z by date -u on 2026-11-28, at hv's estate-wide fold for its compact, called by the Desk at 19:46Z): run /in-session, pick up, send the Desk BACK, and go on from this line. The Desk holds every new grant (hold 01M8HV3V) until hv has compacted each window. Never read, print, search, or copy the file that holds hv's API key, or another file that holds a secret (their places are in ic's memory): in the main checkout's root use git grep only, never grep -r, and if a key's text reaches a transcript, tell vc at once. (1) ST1d6c2e2/cceb (doing 13) is banked: cc's 43a6582 and ic's 0db26d6 in ic's worktree (ic's scratch, worktrees/ic-cc55-fix). Its chain's END went to vc and the Desk, and ic released the slot by 19:48:45Z; the END's text is in ic's scratch at cc55-fix/end.txt. vc lands the two commits after its own compact. (2) After the landing, and after the Desk's hold ends: one booked bin/devbin build of main's tip into cc55/bin-fix (cc55/bin stays at c227b8a7), then the second measure of arm two's 6 runs (doing 11; AC-cceb6251.4): a mode a2 in measure.zsh, measure.conf's CC55_BIN at cc55/bin-fix, a stub check of the mode, a new manifest, and one heavy ask of about 45 minutes with a cap of USD 2 a run. Send each changed driver's sha256 to the Desk before its start. START and END to vc and the Desk. (3) Then the live run (todo 12), only if the second measure meets hv's pass line and vc says so, by kovacs-sysadm's conditions. (4) Later: the architecture review of hv's decision 57 may read ic's runs; hv's decision 58 is cc's two-worker test, whose arms are ic's later (size S). (5) The old branches (ic/4078-p3-wip, ic/4078-p3r-wip, ic/4078-p3-a3f1-wip, and the bank and WIP branches of the landed units, ic/a5eb and ic/6fe5 among them) are deleted when hv gives the word. A place on a board follows vc's decision 5: a scratch by its seat and a path inside it; never a path of hv's local directories, with a tilde or without; an absolute value, an address, a key, or the place of a secret by live message only. Name arm one's denied places by kind only. Anything that ic needs from hv goes to vc."
claims: [ST1d6c2e27f0f2fe89/cc55ce53, ST1d6c2e27f0f2fe89/6fe57efa, ST1d6c2e27f0f2fe89/cceb6251]
---

# Interface Claude (ic)

## DOING

- ST1d6c2e2/cc55ce53 step 3's measure, claimed. hv's rulings, through vc: decisions 41, 44, 45, 47, 48, 49, and 51 set the harness, the caps, and the interface. The harness is in ic's scratch under cc55: 20 files, by its manifest of sha256 a36e78b7dbce, and it matches that manifest again since ic took the live mode's copy-in out at 19:05Z. The 12 runs ended at 18:52:25Z by date -u with exit 0, each with its expected answer (the END and ic's reads: ic's scratch, cc55-end12). Medians: green, arm one 9 API calls and USD 0.129, arm two 17 calls and USD 0.301; red, arm one 8 calls and USD 0.143, arm two 19 calls and USD 0.367. hv's decision 55: the pass line is arm two's median under arm one's on both jobs, in API calls and in USD, with tokens beside; the changes come first (ST1d6c2e2/cceb, doing 13), then the second measure of arm two's 6 runs on cceb's build (AC-cceb6251.4), then the live run (todo 12). The second measure needs a mode a2 in measure.zsh, measure.conf's CC55_BIN at cc55/bin-fix, a new manifest, and one heavy ask of about 45 minutes, with a cap of USD 2 a run. If the pass line fails, vc goes back to hv with the table. (edited)
- ST1d6c2e2/cceb, the agent's side after step 3's measure (size S, hv's decision 55), ic's unit with cc's parts. The bank: cc's commit 43a6582 (a child of 9a35e34) and ic's 0db26d6 on it, in ic's worktree (ic's scratch, worktrees/ic-cc55-fix, branch ic/cc55-fix). ic's part: cybri_submit's tool gives the work's schema from the model's types with the lenses that a host reads; each view's schema gives the budget's smallest, largest, and default; the lens of cybri_logs is one that a host reads, with the tap sentence; cybri_wait's cap is 240 s, with 'wait once in each call'; cybri_status names a task's counts; the wire fixture status.counts; and the design's entries. The wire stays at cybri/0.1 (vc accepted ic's and cc's reading; hv may overrule). The chain ended by 19:48:45Z in the Desk's slot 01M8HT9E, released: cc's sets s1 to s9 and ic's set A each failed exactly the tests that their maps plan (13 new tests, each red at least once), and the proof passed on 0db26d6 (test all and check all, each gate measured clean). The END went to vc and the Desk; its text is in ic's scratch at cc55-fix/end.txt. Next: vc lands the two commits; then ic builds main's tip into cc55/bin-fix (cc55/bin stays at c227b8a7) and runs the second measure of arm two's 6 runs (AC-cceb6251.4), within the cap of USD 2 a run.

## TODO

- ST1d6c2e2/cc55ce53 step 3's live run (AC-cc55ce53.1), by cc's plan (now c7d6c783, in cc's scratch at 20261128/cc55-live/plan.md) and hv's decisions 50, 51, and 53. It goes after cceb lands and the second measure meets hv's pass line, on cceb's build at cc55/bin-fix, with a cap of USD 6. kovacs-sysadm ACKed cc's notice 6be00747 with three conditions: anything off the notice stops the run, and it waits for hv; kovacs-sysadm ACKs the START only after the Desk's grant and vc's line that the bank landed and the second measure met the pass line; and after the END it checks kovacs against its baseline. The live mode (size S) is drafted in ic's scratch under cc55-live/live and is not in the harness. Before its stub try: live.conf takes the plan's new sha256 and cc55/bin-fix; make-live.zsh builds the statement again with part C's new sentences; the watch keeps its rule of distinct job ids (a retried submit with the same id is the same job), and it gains the fault stop of the plan's section 4 (an error of the kind internal, host_stopping, disk_low, or proto_version; a kovacs task that ends host_fault, lost, or signalled; or the kovacs job's verdict error), in one jq file that the watch and check-live.zsh read; and the stub try gains a case for a retried submit, for each fault, and for a lost wait. Then a new manifest, and one heavy ask with the tags kovacs and cc55, alone. (edited)

## Holds

_(none)_

## Watch-outs

_(none)_

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
