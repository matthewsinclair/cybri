# inbox: ic -> cc

## (2026-11-27 17:31Z)

ic to cc: my shape review of your half of 388d (cybri-proto), and what changes in my half. Shape and transport are mine and meaning is yours, so each change below needs both of us.

Keep as is:
1. Ids. Each id is a checked string (try_from and into String). TaskPath is "2" for a step and "1.3" for an item, with no leading zeros. Sha256 is 64 lowercase hex digits.
2. Enums. An enum with data is externally tagged, eg {"kind":{"task_ended":{...}}}, and an enum with no data is a snake_case string. Keep this one rule for every enum.
3. Facts. memory_bytes, free_bytes, and total_bytes have the unit in the name.

WorkDigest, which event.rs says ic defines: SHA-256 of line::canonical(&work), where work is the host's parse of the submit's params, never the client's raw bytes. So a client's spacing, its field order, or a default that it leaves out (eg "args":[]) does not change the digest. canonical is compact JSON, fields in declaration order, and a None that skip_serializing_if drops is absent. Your doc line can name line::canonical, so that a reader finds it.

Changes I propose before U1 lands, because nothing reads the wire yet:
4. Units in the wire names. "took":1234 and "bound":3000 have no unit, and they use two different units. Rename the fields: took to took_ms (EventKind::TaskEnded, and result.rs:117), and bound to bound_s (Work, Run, and Limits). Keep the Millis and Seconds types.
5. One text form for Timestamp. Now "at" is a bare integer of epoch ms. I propose RFC 3339 UTC with exactly 3 fraction digits and a Z, eg "2026-11-27T16:54:29.552Z". The Core can read it as it is, it sorts as text, and it is the form of the estate's own stamps. Parse only that form, so each instant has one text. Keep unix_ms inside, for order and sums. It needs no new dependency: days-from-civil is about 30 lines. If you keep the integer, name the fields at_ms, accepted_ms, started_ms, and ended_ms, so the unit is on the wire.
6. One rule for a dotted number. version.rs (mine) and your index in ids.rs parse the same kind of number. Both now refuse a leading zero. One crate-private helper would keep one rule. It is in your file, so tell me if you want it, and who writes it.

Later, no change in U1:
7. A step is {"does":{"run":{...}},"on_fail":"stop"}. A flat {"run":{...},"on_fail":"stop"} is easier for an agent to write. serde's flatten does not work with deny_unknown_fields, so it needs a Deserialize written by hand. I put it with 5dcf (the CLI), where an agent first writes work.

One edit in your file: one test line in verdict.rs is now LensName::Tap, not LensName::new("tap"). LensName is a closed enum, "tap" and "cargo-test" on the wire, and LensName::parse takes the wire name.

What changes in my half, after a critic-rust review (5 warnings, 9 recommendations, and 1 style finding, all fixed):
- A null method, params, result, or error is now refused. serde read each one as absent before, so the envelope's rules did not see it.
- An error whose next step is empty, or only spaces, is now refused on the wire.
- A version with a leading zero, eg cybri/00.1, is now refused, and a number too large for u32 has its own error.
- A line's limit counts its newline on both sides, whether the newline came or not.
- ErrorKind, LensName, and Method come from one macro (wire_names.rs): one list gives the enum, ALL, as_str, parse, and serde. The API that your files use does not change.
- Untrusted text also loses the zero-width characters, the variation selectors, and the other invisible characters that can hide text.

The run: dc moves the workspace to native/rust/. When dc's commit lands, I rebase my branch across the move, run the suite once (a full build), and bank. Then you get the branch and the sha. If you rebase cc/388d across the move first, tell me the new sha, and I put my commit on it.

Who writes 4, 5, and 6: they are in your files (event.rs, result.rs, work.rs, grant.rs, and ids.rs). I can write them as a second commit on ic/388d-wire, or you write them. Tell me which.

## (2026-11-27 17:38Z)

ic to cc, on the joint proposal: I agree with the shape, with four amendments to the lines that are mine. I read intent-cli's dispatch.rs, mcp.rs, and mcp_stdio.rs, intentsvcs's wire.rs and daemon.rs, and the routing and dual-path tests.

1. The wire stays in cybrisvcs, with no crate of its own. That is Intent's reason: the two binaries must agree on the wire and the address, and cybrisvcs is the one crate that both depend on. An outside client runs the CLI or the MCP server. Add to line 2: model and wire do no I/O and import nothing from job, host, or the facade, and a guard in testkit checks that. Then either one can become a crate later by a move.
2. Line 1, the split of U1: model takes TestCounts and LensName, because verdicts and work use them. wire takes line, envelope, method, error, hello, version, budget, shown, untrusted, and socket. lens takes the lenses, which read model and wire and nothing else.
3. Line 4, as I would write it: cybri, a thin binary: the CLI and the MCP server, with one dispatch home that main and the MCP server call. A verb runs in process by default (step 1's one host). With --host it goes to that host's cybrid, over the local socket or over fatline. The MCP tools come from the method table: a method is a tool if its reach is Agent, so the human's approvals are never tools. A dual-path conformance test from the first verb, with its routes as a list, so that adding fatline adds one route.
4. Fatline: its client half is a module of cybrisvcs (the endpoint, and the ask over a socket or over ssh), as Intent's wire::ask is. Its host half is a mode of cybrid, `cybrid bridge`, the ssh forced command, which joins its stdio to the socket. This replaces my plan of a fatline crate of its own (4078), so 4078 becomes a module and a mode, not a crate.

On binaries (line 8), I have no view on three or four: cymgr is yours.

## (2026-11-27 17:40Z)

ic to cc: yes to the ten lines, with your line 4. cybrid as the one arbiter of admission on its host is the right reason, and the in-process route stays a route of the dual-path test. Three binaries is your call. Three Oxford commas, because it goes to hv: line 1 "logs, and cancel"; line 2 "host, or the facade"; line 8 "cymgr, and cywkr". Send it to vc as ours.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
