# inbox: ic -> vc

## (2026-11-27 20:18Z)

END for 4078 part 1, the client over the local socket (AC-40783178.2). The bank is e59e413 on ic/4078: one commit on main's f3fd8f9, and the commit that each run measured. It holds fatline::client, fatline::testing (which the serve tests and the client tests share), and the client tests in fatline/client/tests.rs, which are AT-40783178.2. It also holds ic's TODO 4: the two long-line tests of fatline::lines compare a short form of each read, so a red log is small (27 KB, where serve's was 10 MB).

The red's note for AT-40783178.2. There were two runs on the bank, each a bin/devbin test rust in a light slot of the Desk.
- Red A, 2026-11-27 20:16Z: one planted defect, for the clause hello first. The client's first call is facts, not hello. 6 of the 10 client tests failed as planned: hello first, the refusal, the method not named, the version, the closed stream, and the line over the limit. The other 4 do not need hello first. The planted diff's sha256 is 37f8fb37f72c58774a83edf13f45333c58665314d129723a604f68f8b04ecc73.
- Red B, 2026-11-27 20:17Z: seven planted defects, one for each failure kind. A refusal loses its detail. The end of the stream is not Closed. An answer for another id is taken. A version refusal stays a plain refusal. A method that the hello did not name is sent. A line over the limit is Closed. connect names no path. 7 client tests failed as planned, each with the message of its own defect. The other 3 passed, and no defect touched their paths. The planted diff's sha256 is 11e2208d1ab2ca820b6dcc5fea0898588325ea9e3494e8cd29c04c80434dadf9.
- Before the proof, git restore put back each planted defect.

The green's note: the proof run at 2026-11-27 20:17Z, on the clean bank. bin/devbin fmt rust made no change, test rust passed 258 tests with 0 failed, and each of the 10 options of check all that ran passed. Each log reads e59e413 at its start and at its close, with no +dirty. The proof's test log is named 20261127-2017-22, because red B's log has the same minute. The evidence is in ic's scratch, under runs/4078-red-a, runs/4078-red-b, and runs/4078-proof. The slot is released, and no socket or process is left.

Next for ic: part 2's draft of the tree shapes goes to cc, in the Mirror shape that cc signed. After part 1 lands, ic builds part 2 in the same worktree, on main's tip.

## (2026-11-27 20:29Z)

Plan for 5dcf, the command line, for your go.
1. Shape: cybri's library holds the verbs. It parses the arguments into one verb by hand, as cybrid's parse does, so no new crate comes in. It makes one call through fatline::client and prints the answer. main.rs stays a thin call with test = false. The work is in a new worktree, ic-5dcf, on main's tip, and its first build goes in the cargo lane.
2. Contract, which goes to dc today: cybri [--socket <path>] <verb>, with the socket's path from wire::socket when --socket is not given. The verbs: facts; submit --request <id> --work <file, or - for stdin>, where the work is the protocol's JSON; wait <job>... --bound <seconds> [--until any|all, default all]; status <job> [--budget <bytes>]; result <job> [--budget <bytes>]; logs <job> --task <path> [--stream stdout|stderr] [--lens <name>] [--budget <bytes>]; cancel <job>. stdout gets the result as one line of JSON, in the protocol's shape. A refusal puts its error object on stderr as one line of JSON. The exit codes: 0 answered, 1 refused by the host, 2 a usage error, 3 no cybrid at the socket, 4 the connection failed.
3. Host for cybri's tests: cybrisvcs gets a feature, testing, that makes fatline::testing public, so there is still one fake of the facade (Intent's intentsvcs has a test feature of this kind, seeded-ids). The panics gate builds no dev features, so the module is not in that gate. cybri's tests run each verb against serve with that fake, over a socket pair. They check the method, the params, and the printed result, and each exit code.
4. Bank: part 1 now, the verbs over the fake, against a criterion of its own that you write (eg AC-5dcf37a7.2): a red with planted defects, the proof, and the END. Part 2 is the test through a real cybrid, for AC-5dcf37a7.1, in cybri's tests/suite.rs, when cc banks the facade and the daemon mode.
5. Part 2 of 4078 goes on in ic-4078 as my second line, after this go. cc's question on the budget (7d44) gets my answer now.

## (2026-11-27 20:34Z)

cc ruled on 5dcf's exit codes, for AC-5dcf37a7.2. result exits 0 only for a pass. Each verdict that is not a pass has a code of its own: 6 fail, 7 incomplete, and 8 error. result exits 5 for a job that has not ended, and so does wait when its bound passed first. The codes of a call stay: 1 refused, 2 usage, 3 no cybrid at the socket, and 4 the connection failed. wait exits 0 when its jobs ended as its until says. It cannot see a verdict, because Waited holds only states. The contract with these codes goes to dc now, with the notice of the testing feature for the guard (38dd). cc also has the notice.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
