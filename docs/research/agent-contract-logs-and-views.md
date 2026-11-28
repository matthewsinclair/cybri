# The agent's contract, logs, and views: hv's six ideas, and a first skim

Date: 28 November 2026.

hv gave six ideas on that day, and parked them until hv's review. vc wrote this skim from the spike's design note, the threat model, the swarm thread's design, and the code on main at bc2c06f. cc, ic, and dc sent corrections of fact on 28 November 2026, and they are in this text. hv ruled on the four questions on the same day, and chose option A in each (hv's decision 30). No work starts from this note: vc proposes where each ruling lands, and hv gives each package its go. The spike is the build spike (ST1d6c2e2), and the swarm is the thread Agentic Build Swarm (ST9bc6d82). A section number is a section of the spike's design note, and T1 to T11 are the threats of the threat model.

## Answer first

Most of the six ideas are in the spike's design already, and parts are built.

| Idea                              | What Cybri has today                                             | The gap                                            | vc's first reading                                                |
| --------------------------------- | ---------------------------------------------------------------- | -------------------------------------------------- | ----------------------------------------------------------------- |
| 1. How the LLM instructs a cybrid | Designed. Most of it is built or in progress                     | hv has no real exchange to read                    | Review a transcript of one real job, before the MCP server starts |
| 2. Key-validated ssh              | Designed. The bridge and the keys are not built                  | On kovacs, the check stops only an honest client   | Static key lines in the spike. hv chooses when certificates come  |
| 3. Signed instructions            | Not in the design. The channel is the proof                      | "Who asked" is the host's claim alone              | Decide it with the proof records, after the spike                 |
| 4. Semantic logs as JSONL         | Built. The comlog is JSONL, and a lens counts tests              | No record for each test or each diagnostic         | Each lens writes records, apart from the comlog                   |
| 5. Filters from the LLM           | Designed as regex in a declared pipeline. Named lenses are built | The pipeline with an agent's patterns is not built | Regex is enough to start. Lua only on a measured need             |
| 6. Live views and a consumer      | Designed as three views. The comlog is built                     | No call gives the events after a cursor            | The client in a follow mode, after step 3                         |

Four decisions come out of the six. Ideas 2 and 3 interact, because they use the same keys. Ideas 4 and 5 interact, because a filter reads what the logs hold. The questions are at the end of this note.

1. When hv reviews how a Claude instructs a cybrid, and if the MCP server waits for that review (idea 1).
2. Keys and signatures (ideas 2 and 3).
3. Semantic records and filters (ideas 4 and 5).
4. The consumer side (idea 6).

hv asked: "Or am I overcooking this?" No, if the consumer side is the client that Cybri already builds, in a follow mode, and not a new service.

## 1. How the LLM instructs a cybrid

hv: "I want to review how the LLM talks to the cybrid to instruct it to do tasks."

**Today.** The design is in sections 5, 8, 16, and 20. The LLM never talks to cybrid itself. It uses the client `cybri`, which is the command line and the MCP server (hv's decision 22). Fatline carries lines of JSON-RPC: through cybrid's local socket on the host, or through ssh with the forced command `cybrid bridge`. Each side says its version in hello, and the host's hello names the methods that the host answers.

The calls are facts, submit, wait, status, result, logs, and cancel. submit takes a work and a request id, and gives a job id. The same request id gives the same job. wait takes jobs, a condition (any or all), and a bound. status and result each take a job and a budget. logs takes a job, a task, a stream, a lens, and a budget. tree.have and tree.put move a tree to a host as a git bundle. Their shapes and their routing are on main, and the host's mirror, which keeps the bundle, comes with step 2.

A work is a workspace (a project at a commit), a lane, a bound, and steps in order. A step runs one project verb once, or once for each item of a list, with a limit on how many run at one time. Each run is a verb and its arguments, never a command line, and no shell reads an argument. The host reads a verb's effect class from the project, never from the request. With 7d44, each project lists its verbs in the host's policy, so a work that names another verb gets the refusal `verb_unknown`.

Section 5 has six rules for every result. A default result fits a small budget. A result says what it left out. A verdict states what it rests on. Raw logs stay on the host, whole and sealed. A submit can be repeated safely, and an error says what to do next. Output from a run is data, and it is marked as not trusted.

On main: the model and the wire, the TAP lens, cymgr and cywkr, serve, the client over the local socket, the workspace, the host core, the command line's seven verbs over a fake of the facade (5dcf part 1), and the shapes and the routing of the tree methods (4078 part 2). In progress today: the facade and cybrid's daemon mode (7d44). Part 2 of the command line, the test through a real cybrid, comes after 7d44. Not started: the MCP server (a5eb).

**The gap.** hv has no real exchange to read yet. The design gives tables, and the code gives shapes.

**Options.** They are in question 1 of the decisions.

**vc's first reading.** The best review is a transcript of one real job: each command, each line on the wire, and each answer. vc can give it when the command line runs through a real cybrid (5dcf part 2). A transcript with each line on the wire needs a way to see the request lines, because `cybri` prints only the answer on stdout, or the error object on stderr. ic can add a trace flag in 5dcf part 2 that writes each line that `cybri` sends and reads to a file (XS, ic's). vc then makes the transcript from one run, with no other tool. The MCP server fixes the tools that a Claude sees, so the review is worth most before a5eb starts.

ic wrote a proposal for those tools, with no code: `docs/research/cybri-mcp-tools.md`. It has seven tools, one for each method of the facade, each with the method's params and the method's result. One server serves each host of the client's own list, which the human writes, and each tool takes a host by its name in that list, so a Claude can give no endpoint, no path, and no key. `cybri_submit` sends the tree itself when the host lacks the revision. cc gave its word on the meaning of both, and the proposal holds it. The host list gives no right: the host's policy alone decides, the human writes the list, and no tool changes it. A submit sends only the commits that its work's revision needs, from the listed clone, once, and only after the host said that it lacks the revision. ic puts two points to hv with it: a cap of 50 s on the bound of `cybri_wait`, because a tool call that waits longer than the Claude's client allows fails on the client's side, and the whole work as the argument of `cybri_submit`, with a smaller tool for one verb as a later choice.

## 2. Key-validated ssh

hv: "I want the ssh connection to be key validated so that each cybrid can only talk to and take instructions from a know LLM agent. How does that work?"

**Today.** The design has this in section 6 (rule 1) and in section 8. The threat model has it in B1, T1, T2, and T10. hv ruled on it in decisions 16 and 29. It works in six steps:

1. Each agent identity has one ssh key pair. The client calls the system's OpenSSH, and Cybri links no ssh library.
2. On the host, `authorized_keys` has one line for each identity: `restrict`, a `from` option, the forced command `cybrid bridge`, then the public key and the identity. The line names cybrid by its absolute path, the bin directory and then `cybrid bridge`. sshd runs a forced command through the account's shell, and that shell's PATH need not hold the bin directory.
3. sshd checks the key. The forced command means that the key can only start the bridge, whatever the client asks to run.
4. The bridge names the identity of its forced command in hello, and refuses a client's hello that names one.
5. cybrid's server gives that identity to each call, and no params carry one.
6. The host's policy file is hv's: hv writes it, and no verb changes it. It comes with 7d44, and there it names the identities that the host takes, and no more. Each identity has every call on the jobs that it submitted, and the host's own user has each job. A grant for each identity, which says what that identity can do, comes with step 2.

In the other direction, the client checks the host's key, so the agent knows which cybrid it talks to. No cybrid listens on a network port in the first version. A cybrid dials no one: the client dials, and hv's decision 28 keeps that for a pool. serve is on main (662b), and cybrid's listener comes with 7d44. The daemon mode makes the socket's directory and the socket, with their modes. It also holds a lock on its state directory, so a second cybrid on the same state directory is refused. The bridge (4078 part 3) and the key on kovacs (530a) belong to step 2, and they are not built. So the exact form of the bridge is not in code yet.

**The gap.** On kovacs, a task runs as cybrid's user (decision 16). So a task can open the socket (T1) or change `authorized_keys` (T2), and the key check stops only an honest client. That holds until tasks run under another user or in a sandbox, and the keys are in a file that no task can write. The threat model lists both under what the product needs.

**Options.**

- (a) Static key lines, as decision 29 says. This is the spike's plan.
- (b) Agent certificates. hv's certificate authority signs each agent's key, with the agent's name as its principal. A certificate can carry a forced command, a source address, and a validity time. This needs no sshd config and no root. One line in the account's own `authorized_keys`, with the option `cert-authority` and with `principals` that names the agents, trusts the authority for that account alone. That line also takes `restrict` and `from`, and sshd applies the most restrictive union of the line and the certificate. So (b) fits kovacs under decision 16, with no root and no Molt, and a new agent needs a new certificate and no new line. One limit: with no root, the bridge cannot read which certificate signed in, because that needs `ExposeAuthInfo` in sshd's config. So each certificate carries its own forced command with its agent's identity, and the line names no command.
- (c) Host certificates from the same authority. The client can then prove a new worker, which the swarm's design calls the identity of a new worker. The host's side needs sshd's config (`HostCertificate`), so it needs root or the worker image. The client's side is an `@cert-authority` line in its own `known_hosts`, with no root.

**vc's first reading.** (a) is enough for the spike, and dc agrees that this reading can stand. (b) does not need the swarm: it fits kovacs in the spike, so its time is hv's choice, and dc's reading is option D of question 2. (c) belongs to the swarm, where workers are made and removed often, and where the worker image can hold sshd's config.

## 3. Signed instructions

hv: "Should we tighten up the execution contract with signed instructions? How might that work?"

**Today.** The design has three proofs, and none is built. The host signs its append-only log and each proof record (section 6, rule 8, and section 7), after the spike. The human approves a parked step with a key that no agent holds, and the approval is bound to that exact request (section 6, rule 6, in step 5). ssh proves the channel (idea 2). An instruction itself has no signature: the host trusts the identity of the connection.

A signature can use what is on main. Each submit has a request id. The host makes the work's digest, which is the SHA-256 of the canonical line of the work as the host read it. The comlog's first event, accepted, records the request id, the identity, and the digest. A tree is named by its commit, and a bundle by its SHA-256. So content is bound by hash already, and only the origin is not.

**The gap.** A signed submit adds three things. One: a later reader can check the comlog's "who asked", which today is the host's claim alone. Two: with a manager cybrid, later, a worker can check that an instruction came from the agent, and not only from the manager. Three: a task that opens the socket cannot forge a submit, if the policy asks for a signature. Against a replay, the signed text names the host, the identity, the request id, the work's digest, and an expiry.

**Options.**

- A. No signature. The channel is the proof.
- B. The agent's own ssh key signs. `ssh-keygen -Y sign` makes the signature, and `ssh-keygen -Y verify` checks it, with a namespace and an allowed-signers file made from the same keys. It adds no crypto library, and it costs one small process for each submit on each side. It is S to M: cc says what is signed, and ic adds the field to submit.
- C. Signatures inside the protocol, with ed25519 keys that `cybri` manages. Section 17 names the crate ed25519-dalek for signatures. It costs key management, and a dependency through the licence gate.
- D. Grants that hv signs and the agent presents, so policy travels with the request. This suits fresh workers. It is M to L, and it changes the rule that policy lives on the host.

**vc's first reading.** Signed instructions do not belong in steps 1 to 3 of the spike. Decide them with the proof records, because both need one answer on the keys, on the signed text, and on where a signature is kept. B is the first form, at the lowest cost. A signature becomes necessary when a manager is between the agent and a worker.

## 4. The log format and semantic logs

hv: "What's the log format? Should we get the cybrids to do some algorithmic processing to generate semantic logs? As jsonl events, maybe? Something like that?"

**Today.** This is built, and it is on main. Each job has three logs: the comlog, the raw output of each task, and `cymgr.log`, which holds cymgr's own output. The comlog is the semantic log, and it is JSONL: one JSON object to a line, with `seq`, `at` (RFC 3339, in UTC), and `kind`.

The kinds are accepted, admitted, workspace ready, task started, task ended, log sealed, cancel asked, and job ended. task ended records how the task ended, the time taken, and the counts of its test lens. log sealed records the task, the stream, the length, the count of lines, and the SHA-256. job ended records the verdict.

Each entry is on disk before the next act. After a crash, the code finds a torn last line and cuts it off. cybrid folds the comlog again to get the verdict, so no second result file exists.

The raw output of each task, stdout and stderr, stays on the host, whole, and it is sealed when the task ends. A lens does the algorithmic processing: it reads raw output and makes a view. A test lens also counts tests, and its counts go into task ended and into the verdict. The TAP lens is built. cargo-test is named, and it has no reader yet. The design also names cargo's JSON messages, JUnit XML, compiler diagnostics, and panics.

**The gap.** The processing gives counts and a view. It gives no record for each test or for each diagnostic.

**Options.**

- A. As today.
- B. Each lens also writes JSONL records of what it recognises: a test's end, a diagnostic, or a panic. Each record names the range of raw lines that it came from. The records go in a file beside the raw log, made when the log is sealed. result and logs then answer from records, and a filter becomes a query on fields. The first lens is M, with the record's meaning cc's and its shape ic's, and each later lens is S.
- C. As B, and the lens writes the records while the task runs. A live view of test progress needs this, and it costs more in cymgr.

One rule to keep, from T8 and T9: a task can forge what it prints. So records made from output stay apart from the comlog, which holds only what the host saw, and they stay marked as not trusted.

**vc's first reading.** B, with that rule. Decide after step 3's measure shows what a result costs today.

## 5. Filters from the LLM: Lua or regex

hv: "Should it be possible for an LLM to send over programmatic log filters that the cybrid can run over the logs for it? Lua, perhaps? Or is regex enough?"

**Today.** The design's answer (section 5) is regex in a declared pipeline, and no code. A lens is a small declared pipeline: select (task, stream, range), match (patterns, or a known format), window (context, first or last N), reduce (count, collapse repeats, group), and budget. The agent sets a lens at submit, or asks with one later. Patterns run on Rust's regex engine in linear time, so a pattern from an agent cannot hang the daemon. Built: the TAP lens, and the shape of the logs call, which takes a task, a stream, a lens by its name, and a budget. The host's side of logs comes with 7d44. With 7d44, a logs call through a lens that the host has no reader for, which is cargo-test today, gets the refusal `internal`.

**The gap.** The pipeline with an agent's patterns is not built.

The case for code is state across lines, structured formats, and arithmetic. The case against is verbs only (hv's decision 4, section 16), which exists because an agent that reads a run's output can be misled by it. A filter program is code from that agent, inside the process that holds identities and policy. A sandbox bounds the harm, and it adds an interpreter, a dependency, and an entry in the threat model.

**Options.**

- B1. The declared pipeline with regex. S to M.
- B2. Field filters over the records of idea 4. They need no code.
- B3. A lens that a project defines in its own tree, at the revision. A person reviews it, as a person reviews a verb. The agent names it and sends no code.
- B4. Lua from the agent, under a grant of its own. The grant is off by default, as the right to run any command is. The program runs in a process with no rights, with limits on steps and memory. M to L.

**vc's first reading.** Regex is enough to start. Build B1, then B2 and B3. Lua comes only when a measure shows a need that those cannot meet, and then as B4. Lua fits hv's estate, which has a Lua rule pack.

## 6. Live views, one view of a swarm, and a consumer on the LLM's host

hv: "I want to be able to see both a per-cybrid live view (not LiveView, necessarily, just a live view) of the logs as well as a synthesised/aggregated view of all cymgrs and cywkrs under a single swarm in some kind of unified way; is it possible to make some kind of consumer side functionality that runs on the same host as the LLM that will stream the logs back and offer them up sensibly to both LLM and human users? Or am I overcooking this?"

**Today.** The design (section 18, hv's decision 7) has three ways to see a cybrid's state, built in this order. First, the client's verbs, which are also MCP tools: status for a host, jobs, logs with follow, and config. Second, a terminal view of all hosts, from the same calls. Third, a read-only web page that cybrid serves on localhost, after the spike.

The verbs of the first view are the design's, and they are not built. What is built differs. `cybri`'s status takes a job and gives that job's tasks, and a host's load, lanes, and disk come from facts. jobs, config, and a follow for logs are not built: serve answers neither jobs nor config, and `cybri` refuses both as unknown verbs.

For a swarm, hv's decision 28 says that the client dials each worker and holds the queue and the leases for a session, and that a manager comes later. The comlog is built. The model's Event has a field `host_seq`, the event's place among all the events on the host, and its doc says that a client gives wait the last one that it has. That doc is ahead of the code. The host assigns no `host_seq`, the comlog's entries have only their `seq` in the job, and wait takes no cursor. cc corrects the doc in 7d44's bank. So the events call of this idea is the first use of `host_seq`.

**The gap.** No call gives the events after a cursor yet: wait today gives each job's state. The host gives an event no place among all its events yet. No merged view of many hosts exists.

**vc's first reading.** It is not "overcooked", if it is the client in a follow mode. The shape:

- On each host, one call gives the events after a cursor, with a bound, as wait does.
- `cybri follow` holds one connection to each host, and keeps a cursor for each. It appends every event to one local JSONL file, with its host, its job, and its task.
- A person reads that file with a terminal view.
- The MCP tools answer a Claude from that file, within a budget, eg "what changed since my last look". One local call at a low cost then replaces a poll of each host.
- Raw lines are not streamed by default. They stay on the host, or in the store for a pool. A tail of one task is asked for with a lens and a budget.

What would be "overcooked" now: a web UI, a metrics database, a second protocol for push, and raw logs shipped all the time.

Three points are open. Where does the follower's state live when the Claude session ends? Is one ssh connection for each host enough? Who may see whose jobs? T10 says that each call checks the identity, so a person's view across agents needs a read-only grant for an observer.

**Options.**

- A. The client in a follow mode, after step 3, in three small parts: the events call, follow with the merged file, and the terminal view.
- B. Only section 18's views for each cybrid, with no merged stream.
- C. A manager cybrid aggregates. This brings the swarm's manager mode earlier, at M to L, against decision 28.

## Decisions for hv

Each question says first what it is for. The option that vc recommends is first.

**Ruled.** On 28 November 2026, hv chose option A in each of the four questions. hv's words: "All A is fine." The record is hv's decision 30.

**Question 1, idea 1: the review of how a Claude instructs a cybrid.** It is for hv's confidence in that contract before the tools that a Claude sees are fixed. To decide: when hv reviews it, and if the MCP server (a5eb) waits for the review.

- A (recommended). hv reads ic's tool list now (`docs/research/cybri-mcp-tools.md`), and reviews a transcript of one real job when 5dcf part 2 lands. ic starts a5eb after the review. `cybri` prints only the answer or the error object, so ic adds a trace flag in 5dcf part 2, which writes each line that `cybri` sends and reads to a file. vc makes the transcript from one run. Cost: XS for ic's flag, a5eb waits, and ic has 4078's bridge meanwhile.
- B. hv reviews now, from section 1 of this note, ic's tool list, and the code's shapes. Cost: hv reads no real line. a5eb does not wait.
- C. hv reviews after step 3's measure, with the MCP tools in the review. Cost: a change then is S to M of rework for ic.

**Question 2, ideas 2 and 3: keys and signatures.** It is for a cybrid that takes work only from a known agent, and for a record of who asked that a later reader can check.

- A (recommended). The spike stays on static key lines (decision 29), which are enough for it. Certificates come with the swarm: host certificates need the worker image (package 2bc7), and agent certificates wait by choice, because they need no root. Signed submits by the agent's ssh key are decided and built with the proof records, after a go. Cost: nothing changes in the spike. dc agrees that this recommendation can stand.
- B. Signed submits join step 5 of the spike. Cost: S to M for cc and ic, and the spike's stop conditions do not measure them.
- C. No signed instructions. Cost: a worker under a manager trusts the manager, and "who asked" stays the host's claim.
- D (dc's reading). In dc's words: "agent certificates can come in the spike on kovacs, at S for dc, with the authority's key outside the tree and in hv's hands, if hv wants them before the swarm." In step 2, the account's `authorized_keys` then gets one `cert-authority` line in place of a line for each agent, and each agent gets a certificate with its own forced command. Cost: S for dc, and hv makes and keeps the authority's key. The bridge (4078 part 3) and the key (530a) are step 2's either way. This option changes the keys alone, and signed submits stay as in A.

**Question 3, ideas 4 and 5: semantic records and filters.** It is for a Claude that reads less text and learns more from a run.

- A (recommended). Each lens writes records, apart from the comlog. Filters are the declared pipeline with regex, and field filters over the records. A project can define a lens in its own tree, and the agent sends no code. Cost: M for the first lens and S for each later one, for cc and ic, after step 3's measure.
- B. As A, and Lua from the agent, under a grant of its own, in a process with no rights. Cost: M to L more, with an interpreter and an entry in the threat model.
- C. Today's design only: named lenses and the regex pipeline, with no records. Cost: a result's detail stays as text, and a filter stays a pattern over lines.

**Question 4, idea 6: the consumer side.** It is for one view of a swarm that a person and a Claude can both read.

- A (recommended). The client in a follow mode, after step 3: the events call, follow with the merged file, and the terminal view. Cost: three small parts, with the call's meaning cc's, and the client and the view ic's.
- B. The views of each cybrid only, as section 18 has them. Cost: an agent polls each host, and no merged view exists.
- C. A manager cybrid aggregates. Cost: M to L, and it brings the swarm's manager mode earlier, against decision 28.

## What happens next

- vc makes no thread and no work package from this note.
- After hv's rulings, vc proposes where each one lands: the spike's thread, the swarm's thread, or a new one.
- cc, ic, and dc sent their corrections of fact, and this text holds them. dc reads one point of question 2 another way, and it is there as option D, in dc's words. A seat that reads another point another way says so to vc, and vc puts it to hv in the seat's own words.
- Step 3's measure of the spike gives the token cost that questions 3 and 4 need.
