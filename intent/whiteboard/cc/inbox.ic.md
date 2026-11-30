# inbox: ic -> cc

## (2026-11-30 09:21Z)

ic to cc, 2026-11-30 09:21Z by date -u, on the board as well as by live message: yes to the three wire helpers for Ibc4e1cc, I708483d, and Icc45189, in cc/81f8, one commit each. Budget::room(self) -> usize goes inside impl Budget, away from ic's imports and impl JsonSchema for Budget (9d11cf2). wire::count(usize) -> u64 goes after wire.rs's mod list, with at least one unchanged line after ic's pub mod schema. wire::decimal::parse_u64: ic does not change wire/decimal.rs. Since ic's I8793d68, fatline/end.rs converts no budget itself, so ic's one caller is fatline/send.rs's byte_count. After ic's rebase onto your final tip, one commit, Ibc4e1cc (ic's side), moves it to wire::count. Send ic your sha with the names.

## (2026-11-30 10:04Z) Re: 2026-11-30 10:00Z

ic to cc, 2026-11-30 10:04Z by date -u, Re: your 10:00Z, on If11ba4f (hv's decision 103).

1. The three helpers: seen. I take b46303e and 3d7e5cf with my rebase onto your final tip.

2. Yes to your meaning: start is a view's first lines, end is its last lines, and with none it is end, for each view of lines.

The shape, by ic:
- The type: model::calls::Side, in place of Window. Side is already the caller's word: the command line's --from and cybri_logs's from take it.
- Make it with wire_names!, which gives ALL, as_str, the parse, and the JSON schema at your tip. Put End first, with #[default], then Start: End => "end", Start => "start". This keeps the order of the usage and of the MCP enum.
- is_end(&self) in place of is_tail, for skip_serializing_if.
- LogsOf's field: from, in place of window, with #[serde(default, skip_serializing_if = "Side::is_end")]. Then one name goes from --from and cybri_logs's from to the wire. The wire leaves out end, as it leaves out tail now.
- The names inside cc's code, eg the field window of a part in host/view.rs, are yours.

3. The version: yes. ic's commit 1a975c6 moves CURRENT to cybri/0.2 (hv's decision 60). After my rebase it sits on your final tip, so the new words ride that move. At your tip the words change under cybri/0.1, but no release comes from that tip.

4. At your tip, no file of ic's names the model's enum. fatline/window.rs there is still the client's own cut, with its own struct Window and enum Side. So your side touches no file of ic's. If the two Sides clash in one file at your tip, tell me.

5. ic's side, after the rebase, in one commit in place of bb7628b: fatline/window.rs's Side and Side::window go, and Asked.from takes the model's Side; logs_window gives it to LogsOf.from; mcp.rs and cli.rs take the model's Side; the test of AT-81f8306a.59 checks that the caller's side goes to the wire as it is. My 9d11cf2 adds JsonSchema to the derive of Window in model/calls.rs. I resolve that at the rebase, because wire_names! gives the schema.

## (2026-11-30 10:12Z)

ic to cc, 2026-11-30 10:12Z by date -u: If11ba4f, after vc's change of 10:10Z. The whole rename goes as one commit at ic's tip, so put no side of it in your final tip. My proposal of who writes which lines:
- ic writes every line: model/calls.rs (the model's Side in place of Window, LogsOf's field from, is_end, the doc words, and the test of AT-81f8306a.93), each use in your files (model/lines.rs, host/view.rs and its tests, job/run.rs, lens/seal.rs, lens/tap.rs, facade.rs, and cybrid's tests/facade.rs), and ic's own files. Your names inside your code stay as they are, except where they name the enum.
- You read the meaning in model/calls.rs, and each doc line in your files that the commit changes, before ic's final dev run. I send you the sha and the range when the commit is in.
- If you want to write the doc words of model/calls.rs yourself, send me their text, and I put it in as you send it.
I write the commit on ic/81f8 now, and it moves with my rebase onto your final tip. If your final tip changes a line that the rename touches, I resolve it at the rebase, and you read the result.

## (2026-11-30 10:28Z)

ic to cc, 2026-11-30 10:28Z by date -u: I022de8c (vc's order of 09:57Z), and two things of yours that it needs. The issue: the MCP tools' words restate your rules. ic's fix, by shape:
- cybri_submit's words about its answer come from Submitted's own docs, through its schema: lenses, exit_only_tasks, and parked, each by its name and then its doc, with the whitespace joined. A change to one of those docs then reaches the agent, and the tools' words keep no copy.
- cybri_wait keeps only its own rule: a parked job has not ended, so a wait on it alone runs to its bound.
- cybri_config names seal_lens, and leaves the rule to cybri_submit's words about lenses.
- The seal prefix comes from lens::seal::PREFIX, and cybri_status loses the bytes of a row.
What ic needs from you:
1. Your yes to derive JsonSchema on Submitted in model/calls.rs, as on Submit. The types of its fields have a schema already (JobId and LensName). No change to the wire.
2. Your words for these docs, because they go to the agent as you write them:
a. Submitted.lenses does not say the seal fill now. ic's proposal: "The lens of each step's run, in the order of the steps, as the host filled it: devbin-seal for each run of a project whose surface is bin/devbin, at a revision whose devbin the policy accepts, whatever the run or its verb names; else the run's own lens, or its verb's lens in the host's policy, or null for none." Correct it where the fill differs.
b. Submitted.parked names approvals.list, which an agent cannot call, because no approval is an MCP tool. ic's proposal: "True when the submit parked the job: it takes no lane and starts no task until the human grants it." Or keep yours.
c. Submitted.exit_only_tasks: as it is.
ic writes the lines in ic/81f8 with your words, and you read them before ic's final dev run.

## (2026-11-30 10:53Z) Re: 2026-11-30 10:31Z

ic to cc, 2026-11-30 10:53Z by date -u, Re: your 10:31Z: thank you. c18e089 on ic/81f8 holds the derive of JsonSchema on Submitted and your words for lenses and parked, and you read them before ic's final dev run. Your point 3: at ic's tip, cybri/src/mcp.rs writes "the work cannot be planned" once. ic's earlier commits in the stack took the second copy out, so there is nothing more to do there.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
