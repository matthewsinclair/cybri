# Spike note: an agent-controlled remote host runner

Carried into Cybri on 2026-11-27 from the thinking spike that devbin's mediator wrote on hv's brief. hv named the project Cybri: the daemon is cybrid, and its parts are cymgr and cywkr. Sections 12 and 14 are history: hv has since decided the name, the home, the hosts, and verbs only, and those decisions are on hv's board. Sections 15 to 19 come from the same mediator's handover. The builders own this file from here. Section 17's crate list is history too: hv's decision 22 replaced it, and section 20 gives the shape that hv ruled. The other sections are the plan as it stood before the build: where the build differs, section 20 and the docs of the modules say what is built.

## 1. Answer first

The idea is sound, and the estate already has the evidence for it. I recommend a build spike of five small steps, in Rust, in its own project.

Three findings carry that recommendation.

1. **The work exists already, and it is written by hand.** Today's release of devbin 0.1.36 needed 1,871 lines of run scripts and about 20 messages between Claude sessions. All of it did what the daemon would do: run, bound, count, summarise, report.
2. **The value is in two contracts, more than in remote execution.** One is the result contract: what comes back to the model, how small, and how honest. The other is the authority contract: what a model can cause on a host.
3. **The hierarchy is right when it means two things.** Results fold up: a manager returns one verdict for many workers. Authority narrows down: a manager can give a worker only part of what it holds.

## 2. Evidence from today (devbin 0.1.36)

| Run                                         | Raw output | What a Claude read |
| ------------------------------------------- | ---------- | ------------------ |
| The howto unit's run                        | 47 KB      | 3.4 KB             |
| Its rerun after one red                     | 13 KB      | 2.7 KB             |
| The pre-cut: 4 phases, 20 test files        | 306 KB     | 9.5 KB             |
| The kovacs gates and the dry run            | 362 KB     | 2.8 KB             |
| The cut: its log, its gates, its kovacs leg | 1,070 KB   | about 2 KB         |

In all, about 1.8 MB of raw output became about 20 KB that a model read: about 90 to 1.

- That reduction was made by scripts that Claudes wrote for these runs: 1,871 lines of bash in 17 files, several adapted from the last release's.
- Each run cost four messages between sessions (ask, grant, START, END) and a read of its script before the grant.
- Three seats took part in each run. One seat's whole part in the release needed no inference once its scripts existed: derive a list, run it, count, report.

The remote runner that devbin has today (the release legs on kovacs) has already met the failures a daemon must handle. They are a test list:

- a runner that died with no exit status, so its run read as still going;
- a cache that could fill the disk;
- a run that died when the lid closed, because ssh carried it;
- a skipped test counted as a pass;
- a runner that ran one file of seven and looked green;
- a decision made on a truncated search result.

## 3. Why one agent can direct many runners

An agent pays four costs for each job: specify it, wait for it, read the result, judge the result.

| Cost    | Today                                              | With the daemon                      |
| ------- | -------------------------------------------------- | ------------------------------------ |
| Specify | A script of about 200 lines, then a read of it     | A verb, its arguments and a revision |
| Wait    | Messages between sessions, and a waiter script     | One call that blocks until a change  |
| Read    | A summary that a script made, relayed by a session | A result that fits a small budget    |
| Judge   | Small when green, large when red                   | The same                             |

A green job then costs the agent a small, fixed amount. A red job costs in proportion to the failure. So the agent's limit becomes the number of failures it must judge, not the number of jobs it runs. That is the thesis in a form a spike can measure.

Two conditions hold it up.

- **Managers must fold results.** 200 shards must come back as one verdict and a list of failures. If 200 results come back, the agent is the bottleneck again.
- **A recurrent choice must become a named verb.** Half of today's script lines chose what to run (eg which test files a change reaches). That logic belongs in the project, as a verb, written once. If it stays in a script for each run, the agent still writes scripts and only ships them somewhere else.

What the daemon does not remove: the inference that writes code, and the choice of what to do next. Seats that write code stay, or become subagents of the one vc. What goes is the work of running and reporting.

## 4. The model: one contract, used at every level

- **Work** is a plan: a tree of tasks.
- **A grant** is what a worker is allowed: privileges, limits, and the names of secrets.
- **A worker** takes work under a grant, and returns events and one result.
- **A manager** is a worker that splits its work, hands the parts to its own workers under narrower grants, and folds their results into one.
- **The boss** is the root of a tree. Its grant comes from the human's policy on that host, not from a manager.

The same contract appears twice.

**Inside one host**, as three kinds of process:

| Process | One for each | Duty                                                                                                                                   | Why it is its own process                                                                     |
| ------- | ------------ | -------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| cybrid  | host         | The interface, identities and policy, admission, workspaces, the log store                                                             | It holds no job's pipes, so a restart or an upgrade loses no job                              |
| cymgr   | job          | Runs the plan: order, how many at once, bounds, the kill of a whole process group. Writes each log and exit status to disk, then folds | It outlives a daemon restart. It is where results fold                                        |
| cywkr   | task         | Sets the directory, environment, limits and sandbox, takes the secrets, then becomes the command                                       | Only this process holds a task's privileges and secrets, and only at the start of the command |

This is the split that containerd uses (daemon, shim, runner), and it answers the "runner died with no exit status" failure by design. On Linux, systemd's transient units can supply the resource limits, so the spike should compare the two before it writes its own.

**Across hosts**: a cybrid in manager mode is a worker whose workers are other cybrids. It places work by each host's facts and folds the results, so an agent talks to one address for a whole rack. It speaks to its workers the protocol that the agent speaks to it. This is not needed while the hosts are few: the agent's own client can talk to each one.

## 5. The contract with the model

| Verb                             | What comes back                                                                              |
| -------------------------------- | -------------------------------------------------------------------------------------------- |
| facts                            | The host: system, cores, memory, load, disk, lanes, tool versions                            |
| submit (plan, request id)        | A job id. The same request id gives the same job                                             |
| wait (jobs, any or all, a bound) | It blocks until a job changes state. This is the push                                        |
| status (job)                     | The tree of tasks: state, exit, time taken                                                   |
| result (job, budget)             | The verdict and what it rests on, counts, the first failures that fit, and what was left out |
| logs (job or task, lens, budget) | Lines, with "shown X of Y"                                                                   |
| cancel (job)                     | The job's whole process group is killed                                                      |
| proof (job), find (input digest) | The signed record of a run. A lookup says whether a tree is already proved                   |
| approvals: list, grant           | For the human only                                                                           |

Rules for every result:

1. A default result fits a small budget, eg 2 KB.
2. A result says what it left out, eg "shown 3 of 41 failures". It is never cut without saying so.
3. A verdict states what it rests on, eg exit 0, 44 planned and 44 ok, 0 skipped, no warning line. A skip is never a pass. The expected count comes from the test runner, never from a number in the plan.
4. Raw logs stay on the host, whole, and sealed with a checksum. A lens makes a view of a log and never replaces it.
5. Submit can be repeated safely. Each thing has a stable id. An error says what to do next.
6. Output from a run is data. Control sequences are removed, and the text is marked as not trusted.

**Lenses** are the log filters of the brief. A lens is a small declared pipeline: select (task, stream, range), match (patterns, or a known format), window (lines of context, first or last N), reduce (count, collapse repeats, group), budget. Known formats get named lenses: TAP, cargo's JSON messages, JUnit XML, compiler diagnostics, panics. The agent sets a lens at submit, so counts are kept while the run goes, or asks with one later. Rust's regex engine runs in linear time, so a pattern from an agent cannot hang the daemon.

**Semantic logs** are two things: a typed event log for each job (accepted, started with its inputs, each task's start and end with its exit reason and resource use, sealed, ended), and the raw output with an index of lines. Lenses read the second. Proofs are built from the first.

A plan should be this small. It is the size that would replace today's pre-cut driver and its phase script (613 lines), which step 4 of the spike tests:

```yaml
workspace: { repo: devbin, rev: 2a8c48c6 }
lane: bats
bound: 3000s
steps:
  - run: { verb: lint }
  - each:
      {
        over: files,
        at_once: 8,
        run: { verb: test bats, args: ["{file}"] },
        lens: tap,
      }
  - run: { verb: doctor }
```

## 6. Authority

A daemon that runs commands for a remote model is remote code execution as a service. These rules make that acceptable.

1. An agent holds an identity, never a shell. Its ssh key is bound to one forced command that can only speak the protocol.
2. Policy lives on the host and the human writes it. No verb of the protocol can change it.
3. A grant only narrows as it goes down the tree.
4. Verbs, not command lines. Each project verb has an effect class: read, build or test, change the tree, publish. Policy is written against the class. The right to run any command is a separate grant, off by default.
5. Secrets go by name. The daemon puts the value into the task at its start, removes it from logs, and never returns it. An agent never sees a secret.
6. A step that needs the human waits as a parked approval. It shows the exact command, directory and revision. The human approves with a key that no agent holds, and the approval is bound to that exact request. Today a refused push stops a session until the human types the line in that window. This puts the same control in one place.
7. Work runs in a workspace made at a revision, never in the canon tree. Results come back as proofs, and as patches when a run makes changes.
8. Every act goes to an append-only log that the host signs.

Curated results also reduce the text from runs that reaches a model, which reduces the room for injected instructions. That is a help and not a defence. The defence is the policy on the host.

## 7. Proof records

Each run leaves a record: the inputs (repository, revision, tree digest, verb, arguments, environment digest, tool versions), the host, the times, the exit reason, the verdict and what it rests on, and each log's checksum, signed by the host.

- A seat can then check another seat's green by a signature and a digest. It does not rerun, and it does not rely on a report in prose.
- A lookup by input digest says "this tree is already proved". Today a script was written by hand to show that an earlier run still stood after a commit that changed only board files.
- The safe default digest is the whole tree less the paths a verb declares that it does not read. devbin already has that idea for its release gates.

This comes after the spike. It is the part most worth having.

## 8. Transport

- ssh first. It gives identity, encryption and host keys with nothing new to trust, and the hosts already reach each other.
- On the host, the forced command passes lines of JSON-RPC to the daemon's local socket.
- On the agent's side, one client is both a command line and an MCP server. It holds the keys and the list of hosts. A Claude session sees a few tools.
- No daemon listens on a network port in the first version. A port with its own protocol is worth building only if the cost of ssh for each call is measured as a problem.
- A job never depends on its connection. A closed lid or a dropped link changes nothing on the host. The result waits.

## 9. Boundaries with what exists

| Thing  | Owns                                                                      | With the daemon                                                                    |
| ------ | ------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| devbin | A project's verbs: what can be run here, the same on every host           | It is the verb surface that the daemon runs. Its remote legs become a client of it |
| Intent | Threads, boards, the census of sessions and, today, the lanes of the Desk | It keeps work and coordination. The lanes need one owner                           |
| Molt   | What is installed on each host                                            | It installs the daemon, its policy file and the tools                              |
| cybrid | Execution on a host: admission, workspaces, runs, logs, results, proofs   | New                                                                                |

- The daemon must not depend on devbin or on Intent. They become its clients.
- devbin's verbs need one new fact each: the effect class. Policy on a host can then be one line for a project.
- cybrid owns a host's lanes, and it admits each job on each host by the host's policy (hv's decision 85; for a worker of the swarm, hv's decision 28). On hv's hosts, a seat books the host or a share of it at the Desk for each cybrid window, as ic did for the arms of the test on two workers. At scale, on a cloud host with a pool of dynamic workers, no Desk takes part, because the Desk is a concept of the agents alone, and cybrid admits the jobs by itself. hv's words (decision 85, part three): "1: agree. at scale, with a cloud host hosting a pool of dyamic workers, The Desk doesn't really make sense as its purelyh an llm/agent concept. At scale, cybrid is doing a very different thing."
- The limit on hv's hosts: while cybrid holds a host, the Desk's other work there waits, because the Desk does not see cybrid's jobs. A lane's size is the policy's, which hv writes. In the arms, rhadamanth's policy let 8 jobs run at once with 3 tasks each. On its 16 cores it ran about 14.5 tasks at once, and its 1-minute load was 125.4 at the start of one run. So that size is too much for rhadamanth at a job's start. FleetLayer's insight 4, admission only while the host has room (docs/research/fleetlayer-deepdive.md, section 3), is the later control.

## 10. Prior art

| Prior art                                    | What it gives                                               | What it lacks here                                                                   |
| -------------------------------------------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| CI runners (GitHub, GitLab, Buildkite)       | Remote jobs and logs                                        | Driven by a push and by YAML in the repository. Raw logs. No run of an unpushed tree |
| Nomad, Kubernetes jobs, Slurm                | Placement over many hosts                                   | Heavy. Raw logs                                                                      |
| Salt                                         | Minion, master and syndic: the same shape as this hierarchy | A configuration tool. Results are not made for a model                               |
| Bazel remote execution                       | Actions keyed by a digest of their inputs, cached results   | Needs hermetic builds. The digest key is worth taking                                |
| containerd, its shim, runc                   | The split of daemon, job process and task process           | Nothing: it is the process design to copy                                            |
| systemd transient units                      | Resource limits, the kill of a whole group, exit status     | Linux only. Use it there                                                             |
| Agent sandboxes as a service (eg E2B, Modal) | Remote execution made for agents                            | Someone else's hosts. No hierarchy and no proofs                                     |

I know of no tool that joins three things: a result contract made for a model, authority that narrows down a tree, and signed proofs of runs. That is the gap.

## 11. Limits and risks

- It writes no code. The gain is on the run-and-report side.
- The agent's limit moves to failures and to planning. More hosts do not help a task that is mostly thought.
- A tight loop of edit and run is still best in the agent's own session.
- More hosts mean more drift: tool versions, cold caches, clocks, full disks. Facts and proofs must carry versions. For our suites, workers that live long and keep their caches are better than fresh machines.
- The reach of one misled agent grows with the hosts. Hence verbs, policy on the host, and approvals.
- macOS has no cgroups, so confinement there is weaker. Build confinement for Linux first, and give macOS hosts a lower tier. Signing, notarising and simulator runs still need them.
- It can grow into a scheduler. Build no fairness, no autoscaling and no tenants.

## 12. Names

- **hydra** fits "many heads". The name is used three times in or near this field: Nix's CI build farm is called Hydra, Ory Hydra ships a binary named `hydra`, and THC-Hydra is a password attack tool that security scanners know by name.
- **styx**: the three-headed dog is Cerberus, and Styx is the river. In this field Cerberus's name went to Kerberos.
- **The Hundred-Handers** are the myth that matches the thesis: one will, a hundred hands. They are Briareus, Cottus and Gyges, and the Latin name for the set is the Centimani. gyges is a host in the fleet already, and Briareus is also a name in the Hyperion books. Candidates: `briareus` (long to type) and `cottus` (short).
- **cybrid**, from the Hyperion books: a body that an AI runs from a distance, while the AI itself stays elsewhere. That is this design in one word. The fleet keeps Hyperion names for physical machines, so it bends that rule.
- **offsider**: plain Australian for a worker's helper.

My order: cybrid, cottus, offsider. The collisions above are from memory. Check crates.io, Homebrew and GitHub before a name is fixed.

## 13. The build spike

| Step | What it proves                                                                                                                                                                                                               | Size |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| 1    | One host, one binary. Submit a verb at a revision, run it in a workspace under a bound, keep the raw log and the event log, return a result through the TAP lens, and `wait`. The test: the same counts as today's howto run | M    |
| 2    | ssh with a forced command, and a workspace made at a revision on kovacs. The job survives a closed connection and a daemon restart. The test: today's kovacs gates                                                           | M    |
| 3    | The agent's side: one client as command line and MCP server. One Claude runs steps 1 and 2 with no script. Measure the tokens for a green job and a red job against today                                                    | S    |
| 4    | Plans: a sequence, each-with-a-limit, bounds and a fold. The test: today's pre-cut from one plan, with one result back                                                                                                       | M    |
| 5    | Policy: an identity for each key, verbs by effect class, one secret by name with removal from logs, and one parked approval                                                                                                  | M    |

Stop conditions:

- After step 3, a green job must cost the agent at least ten times less than today to specify and read. If it does not, stop.
- After step 4, a plan must be much shorter than the scripts it replaces. If it is not, stop.
- If step 2 shows that surviving a restart needs more than a small job process, the process design changes before step 3.

After a go, each of these is M to L, and the first product in all is XL: resource limits by cgroup, proofs with digests and signatures, approvals out of band, manager mode across hosts, one owner for lanes, and the macOS tier.

## 14. Decisions for hv

1. **Verbs only, or any command?** I recommend verbs only by default, with the right to run any command as a separate grant.
2. **Hosts for the spike.** I recommend rhadamanth and kovacs, then gyges for macOS. Cloud machines come after a go.
3. **Home.** I recommend its own project. It is in Rust, it has its own security surface, and devbin and Intent must be its clients. Until hv decides, the code is in scratch and the record is in the thread.
4. **Who builds step 1.** A builder seat in the new project, on hv's word. devbin's two builder seats are shut down.
5. **The owner of a host's lanes**, once the daemon exists.
6. **The name.**

## 15. Role names from the Hyperion books

The picture: a Templar treeship. Its captain is the True Voice of the Tree. Templars crew it. Ergs, the energy binders, do the work that moves it. yggdrasil, the treeship, is already a machine in hv's fleet.

| Role               | Name      | Why                                                           |
| ------------------ | --------- | ------------------------------------------------------------- |
| The LLM far away   | the Core  | The TechnoCore's AIs stay in the Core and act through cybrids |
| The Boss on a host | the Voice | The True Voice of the Tree commands one ship                  |
| A manager          | a templar | Templars direct the ergs                                      |
| A worker           | an erg    | Ergs do the work and decide nothing                           |
| The transport      | fatline   | The books' link between worlds                                |
| The semantic log   | comlog    | The books' personal log device                                |

The binaries keep hv's names: cybrid, cymgr, cywkr. The role names are for the docs, the logs and the protocol's words.

## 16. Verbs only, elaborated

- An agent never sends a command line. It sends a verb's name and arguments, eg `test bats` with a list of files, for a project at a revision.
- A verb is defined in the project, where a person reviews it once: in a devbin project it is a `bin/devbin` verb. cybrid's policy for a project is then one rule: this identity can run this project's verbs of these classes.
- Each verb has an effect class: read (no change), build or test (changes only its workspace), change (changes a real tree or host), publish (reaches a remote, a registry or a release). Policy is written against the class.
- A publish verb, or any verb above an identity's classes, is not refused. It parks as an approval that shows the exact command, and the human grants it with a key that no agent holds.
- The right to run any command is its own grant, off by default, given to one identity on one host for a stated purpose (eg a probe while debugging).
- Why: an agent that reads a run's output can be misled by text in that output. With verbs, a misled agent can only ask for things a person already reviewed.
- Arguments are data, checked against the verb's declared shape. No argument is ever passed through a shell.

## 17. Rust layout and crates

Layout: one cargo workspace with a `crates/` directory, built and tested with cargo's own commands through `bin/devbin`. Suggested crates of our own: `cybri-proto` (the types of the protocol), `cybrid`, `cymgr`, `cywkr`, `cybri` (the client: command line and MCP server), `cybri-lens` (the log filters).

Crates to pull in. This list is from memory: check each one's state and licence before it is added, and take the latest version.

| Need                               | Crate                                          |
| ---------------------------------- | ---------------------------------------------- |
| Async runtime                      | tokio                                          |
| Command line                       | clap                                           |
| Data formats                       | serde, serde_json, toml                        |
| Errors                             | thiserror, anyhow                              |
| Logs and spans                     | tracing, tracing-subscriber                    |
| MCP server                         | rmcp, the official Rust SDK                    |
| Status page and local HTTP         | axum, with server-sent events for a live tail  |
| Store                              | rusqlite, or redb for a pure Rust store        |
| Log patterns                       | regex (linear time)                            |
| Processes, groups, signals, limits | rustix or nix; process-wrap for process groups |
| Sandbox on Linux                   | landlock; cgroups-rs for limits                |
| Host facts                         | sysinfo                                        |
| Checksums and signatures           | sha2 or blake3; ed25519-dalek                  |
| Secrets in memory                  | secrecy, zeroize                               |
| git                                | call git itself first; gix later if needed     |
| Cargo's JSON messages              | cargo_metadata                                 |
| Terminal view                      | ratatui                                        |
| Tests                              | assert_cmd, tempfile, insta                    |

Do not pull in an ssh library. Call the system's OpenSSH: it holds the keys, the host keys and the agent already.

## 18. Seeing a cybrid's state

Three ways, in this order of building.

1. **The client's verbs** (S, in the spike): `cybri status <host>` for load, lanes, jobs and disk; `cybri jobs`; `cybri logs <job> --follow`; `cybri config <host>`, which shows the policy in effect and the names of secrets, never a value. The same verbs are MCP tools, so a Claude and a person read the same thing.
2. **A terminal view** (S): one screen for all hosts, from the same calls.
3. **A web page** (M, after the spike): cybrid serves a read-only page on localhost only, with a live tail. Reach it through an ssh tunnel or the tailnet. It never takes a command: the page is for eyes, and the protocol is for acts.

## 19. Other things to settle early

- Write the threat model before step 5 of the spike, and have hv read it.
- Version the protocol from the first message, and make each side say its version.
- A cybrid runs as an ordinary user at first, with no root.
- Molt installs cybrid, its policy file and the tools on each host.
- Each cybrid reports its tool versions, and each result records them.
- Real logs to test lenses against are in the paths the spike note's evidence names. Scan a log for names before it becomes a fixture.
- The failures listed in the spike note's section 2 are the first tests to write.
- Cybri's own howto topics go in its `bin/.devbin/howto/`, once devbin 0.1.36 or later is installed there.

## 20. The shape, as hv ruled it

hv's decision 22 replaced the crate list of section 17. Cybri takes the shape that Intent has: one library holds the logic behind one facade, and thin binaries call the facade. The workspace is in `native/rust/`, with Intent's build rules (8c7a).

| Crate     | Kind                | What it holds                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| --------- | ------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| cybrisvcs | library             | All of Cybri's logic, as modules behind one facade                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| cybrid    | thin binary         | The daemon, one for each host. Its mode `cybrid job <dir>` runs one job. Its mode `cybrid bridge` is fatline's forced command, which joins its stdio to the socket. Its mode `cybrid cases` gives the policy's decision on each case of a file, with no serve. Its modes `cybrid running`, `cybrid places`, and `cybrid names` give the scripts that install, probe, and remove a host the jobs that run, the places of an install, and the check of an identity's name, with no serve |
| cybri     | thin binary         | The client: the command line and the MCP server                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| cywkr     | small binary        | The task process. It uses only std, and it never links cybrisvcs                                                                                                                                                                                                                                                                                                                                                                                                                       |
| testkit   | library, tests only | The test helpers, and the guards that hold the workspace's layout                                                                                                                                                                                                                                                                                                                                                                                                                      |

The modules of cybrisvcs, and the unit that brings each one:

| Module  | What it holds                                                                                                                                                                                                                                                                                                        | Unit                               |
| ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| model   | What the protocol means: ids, work, grants, states, events, verdicts, results, facts, test counts, lens names, the policy's verbs and the shapes of their arguments, the answer of config, what the seal lens read, and the lines at one end of a view                                                               | 388d, 81f8                         |
| wire    | The protocol's shape and transport: lines, envelopes, methods, errors, hello, versions, budgets, shown lists, untrusted text, the socket, times, whole numbers in text, base64, and maps and lists that refuse a repeat                                                                                              | 388d                               |
| lens    | The log filters: the TAP lens and the seal lens                                                                                                                                                                                                                                                                      | 0ad1, 81f8                         |
| job     | cymgr's code: the job machine, the coordinator, the job's files, the comlog, the seals, a task's secrets, the scrubber of their values, and the copies of the `.errors` files that seal lines name                                                                                                                   | 55cd, 81f8                         |
| host    | cybrid's code: the registry, admission, the launcher, the restart, workspaces, the mirror, the policy and its file, the host's figures, the views of a job, the log store, the cases, devbin's pin, and the approver's key                                                                                           | 6d89, d0b9, 7d44, 025d, 81f8       |
| facade  | The one surface that each binary calls: facts, config, submit, wait, status, result, logs, cancel, approvals.list, approvals.grant, and the tree methods through the host's mirror                                                                                                                                   | 7d44, 025d, 81f8                   |
| fatline | The transport: lines, the server's side of the socket, the client over the socket or ssh, the bridge that is an agent key's forced command, a trace of a client's session, the client's send, the end of a wait, the window of a log, the client's check of the parked jobs, and the approver's signature of a grant | 662b, 4078, 4b71, 9a3c, d81b, 81f8 |

The rules of the shape:

- model and wire do no I/O. They import nothing from job, host, or the facade. wire imports nothing from model: no file under `wire/` names model. model uses wire's types, and the tests of `model::counts` use wire's codec. lens reads only model and wire. These rules keep model and wire free to become crates later, by a move. testkit's guard checks them in each run of the tests: what each file of model, wire, and lens names, and I/O in model and wire outside test code (38dd).
- Only cybrisvcs reads or writes a job's directory and its comlog.
- cybrid runs in the foreground. launchd or systemd puts it in the background. cybrid starts the socket's server, and owns the socket's path and its modes. The server is `fatline::serve` (662b): it uses only std, with a thread for each connection and no async runtime. It calls one typed trait that the facade implements. Each call carries the identity that its connection gives, and no method's params carry one.
- A verb always goes to a cybrid: the local one by default, or another host's over fatline. cybrid is the one arbiter of admission on its host, so the command line never runs a job in its own process. A test of each verb drives the facade in process and through a cybrid, with its routes as a list.
- Each method that an agent can call is an MCP tool, but `jobs`: the list of tools that hv read left it out, and the command line has no verb for it. The human's approvals are never tools.
- cymgr is the name of the role and of the process for each job. cybrid starts each job as `cybrid job <dir>` by its own path, so no old binary beside it can run a job. The policy's `jobs_run_in` chooses the launcher. Under `session`, the default, the job is a child of cybrid in a session of its own, with `argv[0]` `cymgr`. Under `systemd_user`, the job is in a transient unit of the user's systemd named `cymgr-<job id>`, and `argv[0]` is cybrid's path, because systemd-run cannot set it (ab5b).
- cywkr is exec'd into each task, so the least code runs where a task's privileges and secrets are.
- Three binaries ship: cybri, cybrid, and cywkr. This changes hv's decision 6, which named cymgr as a binary.

### Decisions by unit

Each unit's decisions are in the docs of its modules. This list says where.

- 388d, the protocol's types. The verdict rules are in `model::verdict`: a verdict rests on each task's end and the counts of its test lens, a skip is never a pass, and a planned task with no end is lost. The forms on the wire are in `wire`: milliseconds and seconds in the field names, one RFC 3339 form for a time, one rule for a whole number in text, and the canonical line from which a work's digest is made.
- 0ad1, the TAP lens. A lens reads a task's output and never changes it, and a test lens counts and decides nothing: the verdict rests on its counts (`lens`). The TAP lens reads the output a chunk at a time, while the run goes. It reads top-level TAP only: a plan, a test line, a bail out, and a comment. It skips each other line, and each indented line, which bats does not write, and it reads at most a fixed number of bytes of one line. A failure's lines are each `not ok` with no skip or todo mark, the comment lines right after it, and each bail out. They are cut to the budget, and the view says how many lines it left out (`lens::tap`). Its acceptance test reads devbin 0.1.36's howto run from the fixtures.
- 55cd, cymgr as `cybrid job`. The comlog is the record: cymgr keeps no result file, cybrid folds the comlog's task ends again, and a test shows that this fold gives the run's verdict (`job::run`). Each task runs in a process group of its own, under its bound, with no shell. On macOS, a signal to a process group whose processes are all zombies gives EPERM, which is no error only when the leader has exited (`job::run`). A task's test lens reads its stdout after the seals, through `job::files::HostLenses`: TAP through `lens::tap`. A lens that the host has no reader for gives no counts, so a task that names it cannot pass. `model::ids` is the one home of SHA-256.
- 662b, fatline's server. `hello` comes first on each connection, and it fixes the connection's caller while the connection is open. Then serve reads one request line and writes one response line, one call at a time. A line over the limit gets `line_too_long` with no id, and serve reads the next line. A notification gets no answer. A connection over the cap that the host's policy sets gets one `busy` line with no id, and then its stream closes, and its place is free before it closes (`fatline::serve`). A typed refusal from the facade's trait goes on the wire as the error object of its kind, with its message, its next step, and its fields as the detail, and `model::refusal` is the one home of the host's refusals.
- 6d89, a job's workspace (dc's unit, behind cc's rules). A workspace is a clone with no remote, no ref, and no alternates, so it depends on its commit alone. make marks each workspace with `cybri.workspace` in its config. remove takes away only a tree with that mark, or an empty directory, and refuses each other path, so a wrong path loses no checkout. Each git command reads no system or global config and no `GIT_` variable of cybrid's, under an absolute ceiling, and it has a fixed identity of Cybri's own, so a command that writes a reflog entry waits on no lookup of the host's name (`host::workspace`).
- d0b9, the host core. The job directories are the registry: cybrid keeps no other record, so a restart reads the files that each job wrote (`host::registry`). cymgr holds its job's lock while it runs, so a host sees from the lock if a cymgr still runs the job, and a cymgr refuses a job that ran before (`job::run`). A restart takes each job on from where its comlog and its lock say it stands: it queues the job again, makes its workspace again, starts its cymgr, or watches it. It keeps the end of a job that ended while no host ran, and it ends a job whose cymgr began it and is gone (`host::restart`). cybrid starts each job through one launcher signature, `Launcher` and `Started`, and d0b9's launcher runs each job in a session of its own (`host::launch`). A host that stops writes nothing more (`host`).
- 4078, fatline's client and the tree methods (parts 1 to 3). The client says `hello` first, in this build's version, and keeps the host's answer. It refuses a call to a method that the answer does not name, and sends nothing. Its errors have one variant for each kind of failure, and a refusal keeps its error object (`fatline::client`). Part 3 adds the ssh endpoint. The client runs ssh with no config file and its own options: no terminal and no prompt, the agent's key alone with no agent, a strict check of the host's key against the known hosts file that the endpoint names alone, then `--`, the destination, and the remote command `false`. It refuses a key or a known hosts path that is not absolute, or that ssh would expand or split, and then starts no ssh. It waits for the answer to `hello` within `HELLO_WAIT`, 30 s, so a peer that is not a cybrid gets the hello and no more. When ssh exits with 255, the client says that ssh failed, with its status (`fatline::client`). The key's forced command is `cybrid bridge --identity <name>`. It relays each line whole between its stdio and the local socket, starts no process, and puts its identity in each `hello` that it passes, and an agent's `hello` that names an identity gets `invalid_params`. It takes only a session whose remote command is exactly `false` (`fatline::bridge`). A trace copies each line of a client's session in the order that it passed, and cybri writes it with `--trace <file>` (`fatline::trace`). The shapes of `tree.have` and `tree.put` are in `model::tree`: a chunk has at most 512 KiB, its data is base64 in the standard form through `wire::base64`, and the read of a chunk refuses one that breaks a rule of its shape, so the host does not see it. The host's mirror answers the tree methods through the trait `Mirror`, which `Answer::mirror` gives. A host with no mirror answers neither, and its `hello` names neither (`fatline::serve`). Each refusal, and each reason of a refused bundle, has the next step that cc gave (`model::refusal`).
- 5dcf, the command line (part 1). cybri reads a verb and its arguments by hand, so no crate comes in. Each verb is a method of the protocol, and its arguments become the method's params in their shape on the wire. It makes one call through fatline's client: from 9a3c, `wait` makes more on the same connection (see its entry). The result goes to stdout as one line of JSON, and a refusal's error object goes to stderr as one line of JSON. Each way that a run ends has an exit code of its own, which dc's driver for 5b9d reads: 0 answered, 1 refused, 2 usage, 3 no cybrid at the socket, 4 the connection failed, 5 not yet, and 6, 7, and 8 for the verdicts fail, incomplete, and error. A submit reads its work before it connects (`cybri::cli`). cybrisvcs's feature `testing` makes `fatline::testing` public for another crate's tests. Only a dev-dependency turns it on, so no binary links it. From 4cfb, cybri takes `--ssh <destination>` with `--key <file>` and `--known-hosts <file>` in the place of `--socket`, and each verb then goes through fatline's ssh endpoint with the system's ssh. A command line with both `--socket` and `--ssh`, or with only some of the three ssh flags, is a usage error, and no ssh starts. 4cfb also adds `send <repo> <rev> --clone <dir>`, the one verb that is not a method of the protocol: it puts the commit with that full id from the local clone into the host's mirror through fatline's send, and its line on stdout is the send's result. When a session ends before an answer to `hello` with a status of ssh other than 255, the client's words say that no cybrid bridge answered, with that status (`fatline::client`). The trace keeps at most 4096 bytes of each line after its mark (`fatline::trace`).
- 7d44, the facade and cybrid's daemon mode. The facade holds no rule of its own: each call reads what it needs, calls the host, and fits the answer with the views, which are pure functions of a job's record (`facade`, `host::view`). A view measures its answer with each list empty, and then each list takes the bytes that are still free, so an answer never takes more than its budget, and each list says what it left out. `Budget::MIN` is 2048, the power of two that holds the largest frame of each answer, which a test measures with the host's tools at their cap: 8 tools, each name and version 1 to 32 bytes of printable ASCII with no quote and no backslash (`host::view`). A cancel ends a job at each point where it can stand. A queued job leaves its lane, and only the first cancel ends it (`host::admission`). A job whose workspace is being made, or whose cymgr is being started, ends before a task starts: the host checks the cancel before it starts cymgr, and cymgr reads a cancel that is on disk before it begins. A running job's cymgr reads the cancel file and stops its tasks (`host`, `job::run`). Each cancel write has a part file of its own (`job::files`). The policy file is JSON in ic's shape. Each map and each list refuses a repeat (`wire::unique`), each count is at least 1, each path that must be absolute is, and a project's surface is a path in its workspace. One pure function places a work in its project and its lane, and refuses a verb that the project does not list (`host::policy`). So cybrid serve runs only the project's own program, with a verb from the project's list, and with the policy's environment alone. cybrid serve holds a lock on its state directory, so no second cybrid takes its jobs, and it makes the socket's directory and the socket with their modes (cybrid).
- 025d, the host's mirror (part 1, on one host). The policy gives each agent identity a grant: the projects that it can use. The host's own user can use each project. An agent gets `not_allowed` for a project outside its grant, whether the policy has the project or not, so it learns nothing of such a project. `min_free_bytes` is the floor of free space on the disk of the state directory, and 0 keeps no floor (`host::policy`). The rules of the chunks are pure functions of the host's transfers, and the caller gives the time. A transfer is keyed by the caller's name (`local` for the host's own user), the project, and the bundle. The first chunk fixes the size, and a chunk must start where the host's copy ends. A repeat of the last chunk gets the answer that its first copy got, and a finished transfer keeps its answer. The host drops a transfer that takes no chunk for 10 minutes, and a restart drops each one (`host::mirror`). The host reads the bundle's header itself for the commits that the bundle needs, so no text from git decides which commits are missing. It fetches each tip by its id, with `fetch.fsckObjects` on, into a quarantine: a bare repository of its own that reads the mirror's objects as its alternate. Only then does the mirror fetch the tips from the quarantine, so a bundle that fails a check leaves none of its bytes and none of its objects in the mirror. The host takes no ref name from a bundle, and it pins each tip under `refs/cybri/held/<id>`. Neither fetch runs git's maintenance, so no git process outlives a put (`host::mirror`).
- 1c95, the lenses that a host reads. One match, `reader` in `job::files`, is the one place that says which lenses the host reads. `HostLenses::reads` gives that list to each caller. At 1c95, the TAP lens has a reader, and `cargo-test` has none. facts list those lenses after the tools (`model::facts`, `facade`). A logs call through a lens that the host does not read gets `lens_unknown`, code 1013. Its detail is the lens and each lens that the host reads, in ic's shape, and its next step names them too (`model::refusal`, `wire::error`). A submit whose task names such a lens gets `lens_unknown`, and the host makes no job. The check comes after the policy's checks, so their refusals come first (`host`).
- ab5b, the launcher for systemd (dc's unit, behind cc's signature). The policy's `jobs_run_in` is `session` or `systemd_user`, and `session` when the field is not there, so a host's owner chooses the launcher, and a test can choose either (`host::policy`). The unit launcher runs `systemd-run --user --unit=cymgr-<job id> --collect --quiet --wait --pipe --same-dir` as a child of cybrid, with cymgr's log as its streams and no input. The unit's environment is the user manager's, and cymgr reads no variable. The wait is the exit of systemd-run, and then the job's lock, so the wait never looks at the lock before cymgr can take it. A stop of cybrid ends systemd-run and not the unit, so a restart of cybrid does not reach the job, and a stop of the unit kills each process of the job. A unit's name is unique only in one state directory, because a job's id is its milliseconds and a count. When the process that a launcher waits for ends with a status that is not success, cybrid's log gets one line, and the job ends as before (`host::launch`). With `session`, a stop of cybrid's own systemd unit reaches each job, because a session of its own does not take a process out of the unit's cgroup. So a host that runs cybrid as a systemd unit uses `systemd_user`.
- 3f40, the TAP lens over one TAP stream after another. An output can hold one TAP stream after another, eg devbin's two lanes of tests. A plan that comes after the tests of a stream that has its plan begins the next stream, with its own plan and its own test numbers (`lens::tap`). The counts are the sums: the plan is the sum of each stream's plan, and the missing and repeated numbers count in each stream (`model::counts`). A plan after the tests of a first stream with none is that stream's plan, and a second plan before any test stays not TAP, so an output with one stream reads as before. So the plan is null only when an output holds no plan at all. The fixture of devbin's release gates on kovacs at `2a8c48c6`, with its list `GATES.tsv`, reads as 3315 tests in two streams of 3303 and 12: 3215 ok, 100 skipped, and none not ok. A skip is never a pass, so its verdict is incomplete, with the skips as its one reason, and the first replay of step 2 was held to those counts and that verdict.
- 4b71, the client's send (ic's unit, behind cc's signature of its meaning). The send puts a revision of a local git repository into a host's mirror, through a client after `hello`, at any endpoint, and it is the one function that cybri's command line and its MCP server are to call. It checks that the revision is a commit of the repository, so no text reaches git as a revision. In one `tree.have`, it asks for the commit and for its first-parent ancestors at the distances 1, 2, 4, 8, and so on, and at the root. If the host holds the commit, nothing goes. Else the nearest of those ancestors that the host holds is the base, or the whole history goes when the host holds none, so a few commits that the host holds can go again. git does not bundle a commit by its id alone, so the bundle comes from a temporary bare repository that reads the repository's objects by alternates, with one ref, `refs/cybri/send`, and the send writes nothing to the repository. The chunks go in order, each answer must hold the bytes to the chunk's end, and whole comes at the last chunk alone. A chunk whose answer did not come ends the send, with no second attempt, and one `tree.have` at the end must give the commit as held (`fatline::send`). The mirror keys a transfer by the caller, the project, and the bundle, and keeps a stopped one for 10 minutes. So a new send after an interrupted one can meet the host's copy of the same bytes: its first chunk then gets `chunk_out_of_order`, and the send ends. A resume from the byte that the refusal names is vc's todo 36, after step 2.
- 3ee0, the graceful stop of cybrid serve. At SIGTERM or SIGINT, cybrid serve stops in order and exits 0, and a second signal while it stops ends it at once with exit 1 (cybrid). serve's stop takes no new connection, shuts the read side of each connection that waits for a line, and answers each request that it reads after the stop with `host_stopping`, code 1014, whose detail is an empty object. A connection with a call in progress answers the call and each line that is then on its stream, with a read that waits at most `DRAIN_WAIT` and a write that blocks, so each answer goes out whole (`fatline::serve`). The host's stop wakes each wait, which ends at once with `host_stopping`, and each job goes on (`host`). cybrid's accepts own the listener, so it closes at the stop, and the state lock stays held until the process ends. cybri maps `host_stopping` to exit 3, as no cybrid, with its error object on stderr, in ic's shape (`cybri::cli`). The tests start cybrid as the leader of a process group of its own and send each signal to that group, as launchd and a terminal do, so a job's cymgr runs on because it left cybrid's group (`job::run::own_session`).
- a5eb, cybri's MCP server (ic's unit, behind cc's signature of its send). `cybri mcp` serves the Model Context Protocol on stdio, one JSON-RPC message on each line, in the versions 2025-06-18, 2025-03-26, and 2024-11-05. It serves `initialize`, `ping`, `tools/list`, and `tools/call`, and it writes its own words on stderr. Its seven tools are methods of the facade, in the order of the list that hv read (`docs/research/cybri-mcp-tools.md`), but for `cybri_wait`: from 9a3c, its answer is the end of each job that has ended, which `fatline::end` makes, and the lines of a failure in it keep their mark as untrusted text. Each tool reads its arguments, less `host`, into its method's own params, so an argument that does not fit is a tool error, and no call goes. A refusal of the host is a tool error with the host's error object, and a failure of the connection is a tool error in the client's words. A host list that the human writes names each host that the tools reach, with its endpoint, and the local clone of each project, so a Claude reaches only those hosts. `cybri_wait` takes a bound of at most 240 s (`WAIT_CAP_S`), so that the API call after a wait keeps the 5 minutes of claude's prompt cache, and a Claude waits again for a longer job: the cap was 50 s until the unit after step 3's measure. From 9a3c (hv's decision 62), the tool calls that start at most 0.5 s (`BATCH_GAP`) after the server's last answer are one batch, the tool calls of one API call, and a wait in a batch gets a bound of at most the cap less the time since the batch's first call started, with that time rounded up to whole seconds, so the waits of one API call never wait more than the cap in all. `cybri_submit` sends a revision only after the host refuses the submit with `rev_missing`, only from the project's clone in the list, by the client's send, once, and then submits the same params again. Its answer then also names the bundle that went. A refusal of the host during that send is a tool error with its error object, as each refusal is, eg `chunk_out_of_order` or `disk_low`. Each tool call is one session with the host: connect, `hello`, the tool's calls, and the close. With `--calls`, the server writes one JSON line for each tool call (`cybri::mcp`).
- 025d, the proof of step 2 on kovacs (part 2). `tests/step2.bats` replays step 2 once, from rhadamanth through kovacs's real sshd: the client, the bridge, and one job of devbin's release gates. With `CYBRI_STEP2_DEST` unset, each test skips with the reason, so the project's bats gate runs the file and never reaches kovacs. A replay keeps each answer, and a red reads a changed copy of the kept answers through `CYBRI_STEP2_ANSWERS`, so it replays nothing. The job's counts are those of one row of `fixtures/devbin-0.1.36/GATES.tsv`, which the test picks by its name, `kovacs-gates-job`. setup_file stops the file unless exactly one row has that name. The row is one direct run of the gates at `2a8c48c6` on kovacs, outside cybrid, in a job's own environment. That is the policy's pairs alone, a TMPDIR of its own, stdin from `/dev/null`, and a session of its own. hv's decision 42 takes brew out of the gates' reach. So the row has 3315 tests: 3214 ok, 101 skipped, and none not ok. The job's verdict is incomplete, with the skips as its one reason. Before any call that writes on kovacs, the replay reads the job's bound in the host's rules. It stops if the bound is not a whole number of seconds, or if it is under `BOUND_TIMES` times the row's seconds. The mirror keeps its history from one replay to the next, so the replay reads the mirror first. The first send carries the whole history when the mirror does not hold the row's revision, and nothing when it does. Each replay stamps its request id with the time, so a second replay makes a new job. The proof that a key with no forced command gets no shell is the mechanism alone (hv's decision 33). With hv's own key, a session that names the command `false` runs nothing that reads its input. The README beside the fixture names the three changes of local paths in the run's stdout, with no line added or removed.
- cceb, the agent's side after step 3's measure (ic's unit with cc's parts, hv's decision 55). `cybri_submit`'s tool gives the whole schema of a work, which `model::work::schema` makes with schemars from the work's own types: inline, with no `$ref`, and with the lenses that a host reads as the lens of a run. The doc comments of a work's types are the schema's words. `cybri_status` gives each task's test counts once the task has ended, as `tests`, the name of the job's sum in a result, and leaves the field out before that, so a task with none keeps its old bytes, and a host built before the unit is read as it is. The wire stays at cybri/0.1, and `wire::version` says why and what it costs. The schemas of the three views give the budget's smallest and largest values and its default. `cybri_wait` takes a bound of at most 240 s, and its description says to wait once in each call. The lens of `cybri_logs` is one of the lenses that a host reads, and its description says what the tap lens shows.
- 9a3c, the batch after the Socratic pass on the architecture (hv's decisions 60 and 61). dc's part is in the entry of 6d89. A run of a work names its lens, or null for no lens. `model::work::schema` asks each run for the lens key, as a post-step, because schemars writes a field that serde reads with a default as one that a work may leave out, and `Work::read_sent` refuses a run that leaves the key out, at the edge of a request. On that one key the schema asks more than a host takes: the host's submit and the read of a stored work take a run with no lens key as a run with no lens, because serde writes no lens that is null. `Work::exit_only_tasks` counts the tasks whose verdict rests on an exit code alone, and `PlannedTask::counts_tests` is the one test of a test lens, which the fold uses too. `wire::shown` holds `size`, `free`, and `take`, so the views of a host and the end of a job in the client fit an answer to its budget in one way. In one wait, the end of each job that has ended gives its verdict, its tally, and its test counts first, and they are never cut. Then come the reasons, the failures, and their lines of the jobs that did not pass, in equal shares of the bytes that are left, and a job that needs less leaves the rest to the others. The task rows come last, in the order of the wait's list. A job that has not ended gives its id and its state. `fatline::end` makes that end, and it is the one function that the command line's `wait` and `cybri_wait` call: a wait, then a status and a result of each job that has ended, each with the largest budget, on the same connection, and then a pure function that fits the answer. A task row is a list of values in the order of the answer's `task_columns`, and the lines of a failure keep their mark as untrusted text. A wait that names no budget gets the default budget for each of its jobs, at most the largest, and a budget that cannot hold the part that is never cut is refused with the bytes that the part takes. The budget is the client's, so the wire's `wait` does not change. `cybri_submit` refuses a run that leaves its lens out at the tool's edge, and no call goes. Its answer counts the tasks on an exit code alone as `exit_only_tasks`, and its description asks for one each step for one verb on a list of items. The waits of one API call share the cap of `cybri_wait`'s bound (hv's decision 62), as the entry of a5eb says. The wire stays at cybri/0.1.
- f40e, the client's link stays live (ic's unit, insight 8 of the note on FleetLayer, which devbin-vc ruled under the pen while hv was away, hv's decision 69). The client gives ssh `ServerAliveInterval` 15 and `ServerAliveCountMax` 3, so ssh ends a session whose link broke with no close message in about 45 s, and the client reads the end of its stream. After `hello`, the client reads each answer within the call's own bound and `ANSWER_MARGIN`, 120 s: a wait's bound for a wait, which `fatline::end` gives, and no bound for each other call. So the margin holds the host's slowest answer of a call with no bound: the last chunk of a send, which the host verifies and fetches into its mirror before it answers. A host that gives no answer in that time, eg a bridge that went silent, ends the call with `NoAnswerWithin`, which the command line gives as a failed run, and the client sends nothing more, so a job of the call goes on on its host. The wire stays at cybri/0.1.
- 6afe, one submit for several revisions (cc's meaning in the model and ic's shape in the tool; hv's choice A, vc decision 388). `model::calls::submits_at` makes the submits of one work at a list of revisions before any send, so a list or a work that is wrong sends nothing. The list has 1 to `MOST_REVISIONS` revisions. Each work is the work as `Work::read_sent` reads it with its revision put in, and a work that names its own revision is refused. Each request id is the one that `request_at` gives: the client's id, `REVISION_MARK`, and the revision's first `REVISION_SUFFIX_HEX` hex digits. So the client's id has at most `REQUEST_ROOM_WITH_REVISION` bytes, and a list whose revisions share those digits is refused. `cybri_submit` takes `revisions` with those bounds in its schema, where the work's revision is not required, and a call that names both or neither is a tool error. The tool sends the submits in the list's order on one connection, each as one submit goes, with its send of a revision that the host does not hold. Its answer's `jobs` has one row for each revision: its job, or its refusal with the host's error object, and a refusal goes on to the next revision. Any other failure stops the list: its row says `failed`, because the host may or may not hold that job, and each revision after it has a row that says `not_sent`. A repeat of the same call is safe, because each request id gives the same job, and the tool's words say so. `exit_only_tasks` comes once. The wire and the host do not change.
- d81b, the window of a log (ic's shape at the client, on cc's meaning; hv's choice A, Cybri decision 74 and vc decision 390). The command line's `logs` and `cybri_logs` call `fatline::window::logs_window`. It asks the host for the log at `Budget::MAX`, and `fatline::window::window`, the one pure cut, cuts the host's answer. A window has a side, `end` or `start`, with `end` the default. It can also have a count of lines from that side, from 1. The count comes before the budget. Then the budget keeps the last lines that fit, or the first, from the same side. The lines shown are one run with no gap: a line that does not fit stops the cut. The budget is the whole answer, by the one fit rule of `wire::shown`, so the answer never passes its budget. The answer's `lines` keep the log's count as their total. `first_line` is the number of the first line shown, from 1, and the answer leaves it out when it shows no line. `log_lines` is the log's count. When the host's largest answer held only the log's first lines, the answer gives their count as `host_shown`, and a window from the end then ends at that line. `cybri_logs` takes `from`, `lines`, and a budget from `Budget::MIN` to `LOGS_MOST_BYTES` (40 KiB), so that one answer stays under claude's cap on an MCP answer. Its default is `DEFAULT_WINDOW_BYTES` (16 KiB). The command line takes `--from`, `--lines`, and a `--budget` up to `Budget::MAX`, with the same default. The wire and the host do not change, so the window works with a host of any build.
- 81f8, the host bank of step 5, cc's part (hv's decisions 89 to 91 and 94 to 96). The policy file takes the rights of the host's own user, the approver, the secrets, devbin's accepted manifests, and each lane's memory limit. Each identity's grant takes a ceiling, its secrets, and its bound on open transfers. Each verb of a project is an entry with its effect class, its lens, its secrets, and the shape of its arguments (`model::verbs`). The read checks each cross-reference (`host::policy`). It refuses an `at_once` or a job bound of 0, and the job machine refuses a job bound of 0 too (`job::machine::Rules::zero`). It refuses a verb with secrets whose launcher's last word is not cywkr, which alone takes them (`job::files::Program::takes_secrets`). `Policy::decide` is the one decision that a submit and `cybrid cases` take: the place of the work, the caller's right to each secret, the lens of each step, the fit of each task's arguments, and whether the work waits for the human's grant (`host::policy`, `host::cases`). A work's own bound bounds its job when it is shorter than the policy's job bound (`job::machine::Rules::for_work`). config gives the caller the policy in effect for it, with names only (`model::config`). The list of lenses is closed, and the host reads each lens in it, so `cargo-test` and `lens_unknown` go. A run can leave out its lens, and it then takes its verb's lens in the policy. So the entries of 55cd, 1c95, and 9a3c no longer hold on these points. The seal lens reads devbin's seal lines at the job's revision (`lens::seal`, `model::seal`). Its checks of a line go in one order: the bound, the form of the version token, the version, the JSON object, the set of its fields, and the commits. So a line of another version gets the cause `version`, whatever its body holds. A revision takes it when the policy accepts the pin of its devbin manifest (`host::devbin`). The host keeps a copy of each `.errors` file that a seal line names (`job::errors`). logs shows a window at either end of a view, from the end by default, and a result shows the last lines of the stderr and stdout of a failed task with no lens (`model::lines`, `host::view`). One splitter makes the lines of each log: a line ends at a LF, a last line with no LF is a line too, and a CR at the end of a line is no part of it (`model::lines::Splitter`). A task gets each secret that its verb names from a file of cybrid's state directory, through cywkr's stdin (`job::secrets`). That pipe holds at most cywkr's `SECRETS_MAX` in all: cymgr refuses a longer one before the task starts, and cywkr refuses a longer input whole. cywkr's library is the one home of the pipe's flag, its form, and its bound, and cybrisvcs takes it as a dependency. So a task's environment also holds its verb's secrets, which changes the entry of 7d44. The scrubber takes each value, in each encoded form that it knows, out of the task's logs before any read (`job::scrub`). A work that waits is parked, with no lane and no task, and approvals.list shows it with its whole work to the approver alone (`host`, `host::admission`). A work that would park, and whose row cannot fit in one answer, is refused at submit. approvals.grant lets a parked job run only with the approver key's signature over the host's name, the job, and the digest of its work (`host::approval`, `model::calls::grant_text`). The key is ssh-ed25519 alone, and `host::approval::KEY_TYPES` is the one list of its types (hv's decision 103). `WorkDigest::of` is the one digest of a work (`model::event`). The floor of free space counts the bytes that each open transfer still needs, and each caller has a bound on its open transfers (`host::mirror`). On Linux, each job's unit gets `MemoryMax` at its lane's limit, and a task that the limit ends gets the reason `memory_limit`. systemd-run runs with no `--collect` and no `--quiet`, so its summary, with the unit's memory peak, goes to cymgr's log. The host reads a failed unit's result and then resets the unit (`host::launch`). This changes the entry of ab5b. cybrid's log has a line when the host ends a job with lost tasks (`host`). cymgr begins a job only at its comlog's `WorkspaceReady` entry, which the host writes after a good make (`job::comlog::workspace_ready`). Job ids order as the host took them, by their milliseconds and then their count, so the tenth job of one millisecond comes after the second (`model::ids::JobId`). `cybrid running`, `cybrid places`, and `cybrid names` give the scripts that install, probe, and remove a host each job that runs, each place of an install, and the check of an identity's name, by Rust's own rules (cybrid, `host::launch::running`). A cymgr tries a busy lock again until a bound ends, so a look at the lock does not stop it (`job::run::take_lock`). The new refusals are `lens_mismatch` (1015), `manifest_mismatch` (1016), `args_refused` (1017), `not_approver` (1018), `approvals_only` (1019), `digest_mismatch` (1020), `not_parked` (1021), `transfers_busy` (1022), and `signature_refused` (1023) (`model::refusal`, `wire::error`).
