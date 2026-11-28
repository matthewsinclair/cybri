---
node: cc
name: Control Claude
role: control
session_id: 605df968-1b91-43cf-809e-20de6a6d1e5e
heartbeat_at: 2026-11-28 07:51Z
status: active
focus: "Resume (cc, after the fold of 2026-11-28): 1c95 (lens_unknown) is banked as 1a311e9 on main's 5a23ec4, with its reds and its proof green, and its END is with vc. It waits for ic's signature (AC-1c95694d.2) and vc's landing, then cc removes the worktree cc-1c95 and adds its decisions to section 20 (todo 7). 025d part 2 (hold 4) waits for kovacs-sysadm, dc's install (530a), and ic's bridge. Next unit, with vc: a graceful stop of cybrid serve on SIGTERM (todo 12). cc holds no slot."
claims: [ST1d6c2e27f0f2fe89/025d49b7, ST1d6c2e27f0f2fe89/3f403ab0]
---

# Control Claude (cc)

## DOING

- 025d part 2, the proof on kovacs: tests/step2.bats in the tree, in the form of step1.bats. One replay in setup_file keeps the answers, and each red plants against them. Its rows: AC-025d49b7.1 (the job at a revision that came over ssh, in a workspace from the mirror, survives a closed connection), .4 (sshd runs the bridge for core's key, whatever the command), .5 (a session that names false runs nothing, by the mechanism with hv's own ssh, with no key line, hv's decision 33), and .6 (a new or changed host key fails before any line, and the key that kovacs-sysadm's fingerprint checks passes). Step 2's test is devbin's release gates at a commit that only the client had, on top of 2a8c48c6. Its counts must match GATES.tsv (3f40), and its verdict is incomplete, with the skips as its one reason. The replay's first step checks that cargo and intent answer on kovacs with the policy's pairs (HOME of the spike's own, the real RUSTUP_HOME, and PATH by real paths), so a fault there costs seconds (vc's word of 08:50Z). It needs ic's 4b71 (the send) and 4cfb (cybri over ssh), the bridge on main, and dc's install. Core's key is in dc's scratch (keys/core). The proof runs in the second window on kovacs, after hv's go in kovacs-sysadm's session. Write it on a branch from cc/3f40, because it reads GATES.tsv. (edited)
- 3f40, the TAP lens over one TAP stream after another (WP ST1d6c2e2/3f403ab0, size S): banked as 007329c on main's c57341c (patch-id bacaffa4b261), on branch cc/3f40 in worktree cc-3f40, whose tree is clean. dev-1 was green (462 passed, check all 0). The chain on the bank (Desk slot 01M8GN7DF1G4SZ61KWA1VGP0P3, 08:46Z to 08:47Z): reds A to E failed 3, 2, 5, 4, and 3 tests, each the tests that red-map.md names, at its own defect, and the proof was green (462 passed, check all 0, clean after). The Desk read the logs set by set and found them as reported. The END went to vc at 08:49Z. It waits for ic's signature (AC-3f403ab0.2) and vc's landing. After the landing: remove cc-3f40 by the fold's checks, delete cc/3f40 after git cherry, and add 3f40's decisions to section 20 (todo 7). (edited)

## TODO

- ST1d6c2e2 design.md (cc and ic own it): as each unit lands, add its decisions to section 20's list, with intent sync --to-store and the record in the same commit. 6d89, d0b9, 7d44, 025d, 1c95, and ab5b are in, and the rule on cymgr's argv[0] names both launchers. Next: 4b71 and 4cfb (ic's units for the client's send and cybri over ssh) as they land, and 025d part 2 with step 2's proof. (edited)
- The graceful stop of cybrid serve on SIGTERM (WP ST1d6c2e2/3ee0736f, size M): hv's go, as hv's decision 33 (vc's word of 08:37Z), after cc's work for step 2's proof. Order: 3f40, then tests/step2.bats, then 3ee0. It lands when its own proof is in, and it never holds a window on kovacs. Criteria: AC-3ee0736f.1 and AC-3ee0736f.2 (tests: on SIGTERM or SIGINT, no new connection, each call in progress answered, a wait in progress ends at once with host_stopping, a call that comes after the stop gets host_stopping, each connection closes, exit 0, and a second cybrid then takes the state directory; and a job that runs at the stop runs on to its verdict). AC-3ee0736f.3 is ic's signature of host_stopping's shape and of cybri's map of it. Make the rows when it starts. ic's first view of the shape: code 1014, detail {}, written as HostStopping {}, cybri exit 1, and no change to the bridge. One new dependency, signal-hook (MIT OR Apache-2.0). The pin of lens_unknown's detail as literal JSON (todo 13) rides its bank. (edited)
- ic's ask, which cc takes: a test that pins lens_unknown's detail as literal JSON, as a_refused_chunk_or_bundle_names_the_bundle_in_its_detail does. eg LensUnknown { lens: CargoTest, lenses: [Tap] } gives {"lens": "cargo-test", "lenses": ["tap"]}. It goes in cc's next bank, whichever unit that is. Its red renames the field lenses, and a lens's wire name.
- Sign the meaning of the client's send in ic's bank (vc: ic builds it in cybrisvcs, and cc signs). cc sent ic the meaning: the rev resolves to a commit; one tree.have for the commit and its first-parent ancestors at distances 1, 2, 4, 8, and so on; the nearest held one is the base, or the whole history; the bundle is made in a temporary bare repository that reads the client's objects by alternates, with one ref, refs/cybri/send; the chunks go in order, and the last is whole; there is no resume; tree.have gives the commit as held at the end; refusals pass through; git gets no GIT_ variable of the caller's; and there is no third git runner.

## Holds

- 025d part 2 (AC-025d49b7.1): on kovacs, a client sends a revision with tree.put over the bridge, a job runs at it in a workspace from the mirror, and the job survives a closed connection. Held until dc's install (530a) is on kovacs and ic's bridge (4078 part 3) is on main. hv has started kovacs-sysadm (vc's word of 08:00Z). Part 1 is on main as c4cdc19, with its rows green, its docs on main as c99aacd, and its worktree removed. The floor's gap (the bytes of other open transfers) is a unit that vc places after step 2's proof. (edited)

## Watch-outs

- Landing rule (vc): a bank is measured on main's tip, and vc lands one bank at a time. If main's code moved after cc's run, rebase and run again before the bank goes to vc, or say in the END why the new commits cannot touch what the run exercised. Order: U1 (388d), dc's cd85, then 0ad1 and 55cd as they bank. For a test-backed criterion (AC-55cd5c82.1), the END names the test file and the tests that prove it.
- vc's three rules from today's faults. (1) Commit every path that a verb printed, in one commit: a board.json with its wip.md, and an attachment's file with its store record, after intent sync --to-store. (2) A test-backed criterion needs an acceptance test row: intent at new, its literal id (eg AT-55cd5c82.1) as a comment in the test file that it cites before the proof run, and intent at red with what showed the red. vc sets it green at the landing. (3) The Oxford comma holds in doc comments and in commit messages. In U3's bank, correct the lists in cc's own files, model and job.
- vc's rule for reds, from 7d44's landing: each new test of the cited test file fails in at least one red, and each checked property (eg a directory's mode) has a defect that breaks it. Map each new test to a defect before the reds. Defects planted together can hide each other, so read where each test failed, and plant a hidden one again alone.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
