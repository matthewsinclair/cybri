# FleetLayer against Cybri: a detailed study, and what Cybri can take from it

Date: 29 November 2026.

A subagent of vc wrote this note on hv's brief of 29 November 2026. hv asked for a detailed study of FleetLayer, and for an evaluation against what Cybri is trying to do. hv asked: "Are there any insights that we can take from FleetLayer to bring into Cybri?" hv then added FleetLayer's guide to Claude accounts, for Cybri and for hv's project Ccusage. The recommendations go into the next round of Cybri's work, unless one must come first (section 4). The sources are FleetLayer's public docs and repository at its release v0.4.5, and Cybri's own tree. The project writes its name "Fleetlayer". This note writes "FleetLayer", as hv does. This note marks an inference of its author with "(inference)". It marks a fact that no page states with "not checked". vc proposes where each insight lands. hv's word of the same day (hv's decision 65) gives a go to plan, build, and test the useful insights, and devbin-vc rules on each under the pen while hv is away. A section number is a section of the spike's design note, unless the text names another file.

## Answer first

FleetLayer joins the coding-agent sessions that one person runs on several machines and accounts into one fleet. A daemon on each machine, the node, starts plugins. The node keeps one outbound link to a control plane, which the person runs. The control plane relays messages, events, shared tools, and encrypted secrets. It checks each request against one access policy. FleetLayer is a Rust project. Its licence, FSL-1.1-ALv2, makes it source-available. Each release becomes available under Apache 2.0 two years after it ships. Its public repository dates from 26 November 2026. The project says that it is early.

FleetLayer does not do Cybri's job. Its builds go to a build host through a shell script over ssh, under a lease for a build slot. The agent gets the output raw, with no verdict and no budget.

Cybri can take eleven insights from FleetLayer (section 3). Three matter most:

1. Measure the time that jobs lose to waits. FleetLayer's leases report the agent-hours lost in each queue, beside the cost of one more slot. Cybri's comlog already records when the host accepted a job, admitted it, and made its workspace, and when each task ran. So a run's report can give each job's wait with no new run (insight 1).
2. Make parallel work safe on a host. FleetLayer runs each build in a memory scope with no swap. It can also start work only while a host has room. Its guide names the incident behind this: a host ran out of memory, and every service on it stalled. Cybri's lanes limit only how many jobs run at once. A task's only other limit is its time bound (insights 3 and 4).
3. Give each verb typed arguments, and show each identity its own verbs. FleetLayer's shared commands give each parameter a type. They refuse a value that starts with a dash. An agent sees only the commands that it may run. Step 5 plans an argument check, and no code for it exists yet (insight 5).

Nothing in FleetLayer blocks the batch of measure runs, hv's go or stop on the spike, or the host bank of step 5 (section 4).

## 1. What FleetLayer does

### Purpose

- FleetLayer connects the Claude Code and Codex sessions on a person's laptop, home server, and VPS, under every account that the person uses ([README](https://github.com/fleetlayer/fleetlayer)).
- Its sessions message each other and share the person's signed-in browser and files. They work under rules that the person sets ([README](https://github.com/fleetlayer/fleetlayer)).
- Its draft problem statement is about many agents that one person sees and directs. Each agent has its own machine or Unix user, and its own permissions ([problems.md](https://github.com/fleetlayer/fleetlayer/blob/main/docs/problems.md), which the site does not publish).
- The draft states one aim for every part: no lock-in to one vendor of models or agents ([problems.md](https://github.com/fleetlayer/fleetlayer/blob/main/docs/problems.md)).

### The parts

- A node runs on each machine, or on each Unix user of a shared machine. It starts the plugins, delivers messages into sessions, updates itself from releases, and reports a heartbeat ([How it fits together](https://fleetlayer.ai/docs/concepts/)).
- Plugins are separate programs that the node starts. They speak JSON-RPC 2.0 on stdio, one message to a line ([Plugin protocol](https://fleetlayer.ai/docs/protocol/)).
- The plugin protocol is the Agent Client Protocol (ACP) version 1, with extensions that follow ACP's own rules ([Plugin protocol](https://fleetlayer.ai/docs/protocol/)).
- A plugin takes roles, eg a session manager, a harness for one agent program, an event source, or a sync source or target ([Plugin protocol](https://fleetlayer.ai/docs/protocol/)).
- The protocol also names a runner role. A runner does typed actions with no AI tokens, and wakes an agent only when a task needs judgement. FleetLayer has no code for it yet ([Plugin protocol](https://fleetlayer.ai/docs/protocol/), section 7).
- The control plane is one program with a SQLite database. It knows every node and session, relays messages, and routes webhooks and events. It checks each request against the access policy ([How it fits together](https://fleetlayer.ai/docs/concepts/)).
- The gateway gives each local service its own address and checks each one's health. It says when a service stops ([How it fits together](https://fleetlayer.ai/docs/concepts/)).

### How a person or an agent drives it

- `fleetlayer up` starts every piece on one machine. For several machines, the control plane gives each node a token of its own ([Getting started](https://fleetlayer.ai/docs/getting-started/)).
- An agent that can run a shell command uses the same command line, `fleetlayer`, as the person ([Requirements](https://fleetlayer.ai/docs/requirements/)).
- Skills teach agents what FleetLayer gives them. The node installs the skills on every machine ([AGENTS.md](https://github.com/fleetlayer/fleetlayer/blob/main/AGENTS.md)).
- The core skill for agents has 28,536 bytes at v0.4.5, by this note's author's count ([SKILL.md](https://github.com/fleetlayer/fleetlayer/blob/main/skills/fleetlayer/SKILL.md)).
- Each session has an address of the form `<tab>@<node>` ([How it fits together](https://fleetlayer.ai/docs/concepts/)).
- A node can share a stdio or remote MCP server with sessions on other machines. The control plane checks access, joins the two nodes' streams, and logs each connection ([Getting started](https://fleetlayer.ai/docs/getting-started/)).
- With `check_calls: true`, the node asks the policy about each tool call before the server sees it. A call can wait for the person's approval ([Access control](https://fleetlayer.ai/docs/access-control/)).
- `fleetlayer me` lists what a session may use. It leaves out what a rule refuses, so a restricted agent learns neither the tool nor the rule's name ([The node's link](https://fleetlayer.ai/docs/link/)).
- `fleetlayer commands` lists the commands that a session may run, and what each parameter takes ([Run approved commands on another machine](https://fleetlayer.ai/docs/guides/shared-commands/)).
- A node can declare commands for agents on other machines: a fixed program, typed parameters, and no shell. By default, each run asks the person first ([Run approved commands on another machine](https://fleetlayer.ai/docs/guides/shared-commands/)).
- A webhook, eg a CI result, goes to the session that subscribed to its branch or its commit. The session gets one message, marked as outside data: a short line and a few fields. It never gets the raw payload ([CI results to the agent that pushed](https://fleetlayer.ai/docs/guides/ci-results/)).

### How it runs builds

This is the part of FleetLayer nearest to Cybri.

- Agents send big builds to a build server. FleetLayer's own script for this, `scripts/on-dev`, has about 100 lines of shell ([Notes for agents that build software](https://fleetlayer.ai/docs/guides/agents-building-software/)).
- The script copies the checkout's working tree to the build host with rsync, by content. It leaves out what git ignores. Each checkout has its own copy and its own `target/` there ([scripts/on-dev](https://github.com/fleetlayer/fleetlayer/blob/main/scripts/on-dev)).
- It takes a build slot, then runs cargo under `nice`, pinned to 8 cores, in a memory scope of systemd ([scripts/on-dev](https://github.com/fleetlayer/fleetlayer/blob/main/scripts/on-dev)).
- It runs cargo with `-q`, and gives back cargo's exit code. cargo's output goes to the agent as it is, less each line that holds `setlocale` ([scripts/on-dev](https://github.com/fleetlayer/fleetlayer/blob/main/scripts/on-dev)).
- A build slot is a lease from the leases plugin. One authority on an always-on machine keeps every lease for the fleet ([Many agents, a few build machines](https://fleetlayer.ai/docs/guides/shared-build-machines/)).
- A lease has a queue, a reason, and a time limit. It ends when its holder's process or session ends ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).
- Commands that link (build, test) take one kind of slot. Commands that do not link (fmt, check, clippy) take another kind, with a smaller memory limit ([Many agents, a few build machines](https://fleetlayer.ai/docs/guides/shared-build-machines/)).
- The memory scope sets `MemoryMax` and `MemorySwapMax=0`. A build at its limit fails inside its scope, and the rest of the host continues to run ([Many agents, a few build machines](https://fleetlayer.ai/docs/guides/shared-build-machines/)).
- The guide lists the incidents behind this. In one, several release builds linked at once beside a CI VM. Every service on the host stalled for ten minutes ([Many agents, a few build machines](https://fleetlayer.ai/docs/guides/shared-build-machines/)).
- For each kind of lease, the plugin publishes the last hour's and day's waits and the agent-hours lost. The person can name the cost of one more slot, and the dashboard shows the two together ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).
- A kind can start leases only while a machine has room, by the capacity plugin's readings. With no reading, or a stale one, nothing starts ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).
- `--or` waits in the queue of each kind that it names. It takes the first slot that starts, and leaves its other queues ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).
- The capacity plugin looks at each machine every 15 seconds. It reads CPU, memory, swap, disks, power, pressure stall information on Linux, and the memory pressure level on macOS ([fleetlayer-capacity](https://fleetlayer.ai/docs/plugins/capacity/)).
- It gives each machine one state, `ok`, `busy`, `strained`, or `critical`, with the reasons in words ([fleetlayer-capacity](https://fleetlayer.ai/docs/plugins/capacity/)).
- No page that this note's author read describes a filter or a budget for the build output that reaches a model. The author did not read FleetLayer's crates for it: not checked.

### State and logs

- Each piece keeps all its state in one folder and its settings in one file ([How it fits together](https://fleetlayer.ai/docs/concepts/)).
- `fleetlayer move` moves one piece to another machine. It prints its plan, copies the files encrypted, and checks each file's SHA-256 on the target machine ([Moving a piece to another machine](https://fleetlayer.ai/docs/guides/moving/)).
- It removes the old copy only after the piece is healthy on the target machine. It keeps a journal, so a move that stopped can resume or roll back ([Moving a piece to another machine](https://fleetlayer.ai/docs/guides/moving/)).
- The control plane keeps event bodies for 30 days by default, and session status for at most 7 days. It passes on the text of messages between sessions, and it does not store that text ([Installing and trusting Fleetlayer](https://fleetlayer.ai/docs/trust/)).
- The leases plugin writes its state file whole, and keeps the state before the last change as a backup. It logs the start and the end of each lease as JSONL ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).
- Its events wait in an outbox in the state file. The plugin sends them in order until the control plane takes them ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).

### Backups

The backups guide takes one home server as its example ([Backups for a fleet of agents](https://fleetlayer.ai/docs/guides/backups/)).

- One host does the upload. Other machines put the data to keep where that host can read it ([Backups](https://fleetlayer.ai/docs/guides/backups/)).
- The example uses restic to an S3-compatible object store, with one restic repository for each source. A fault in one repository does not stop the others ([Backups](https://fleetlayer.ai/docs/guides/backups/)).
- Each repository keeps 7 daily, 4 weekly, and 12 monthly snapshots ([Backups](https://fleetlayer.ai/docs/guides/backups/)).
- FleetLayer's own state is a short list, because each piece has one folder and one settings file. The node's key, its tokens, and the signing keys go only into an encrypted backup ([Backups](https://fleetlayer.ai/docs/guides/backups/)).
- The guide leaves out what code rebuilds or a download replaces, eg build output. It says to write each such choice down ([Backups](https://fleetlayer.ai/docs/guides/backups/)).
- Each backup job sends a heartbeat when it ends. Each job that stages data for it sends its own heartbeat too ([Backups](https://fleetlayer.ai/docs/guides/backups/)).
- A scheduled check restores one known file to a private folder, and compares its SHA-256 with the live copy. The guide says: "A backup you haven't restored isn't a backup." ([Backups](https://fleetlayer.ai/docs/guides/backups/)).
- Each new service gets its backup decision in the same change that adds it. Agents never hold the backup credentials ([Backups](https://fleetlayer.ai/docs/guides/backups/)).

### Security and trust

- The project says that it is young, and that AI agents wrote much of it under one person's direction ([Installing and trusting Fleetlayer](https://fleetlayer.ai/docs/trust/)).
- The installer checks a download against the release's `SHA256SUMS`. A build attestation can show that the release workflow built a tarball from the tagged source ([Installing and trusting Fleetlayer](https://fleetlayer.ai/docs/trust/)).
- A node that the installer put in place updates itself every 6 hours by default. It checks no attestation, and no signature with a key that it trusts ([Installing and trusting Fleetlayer](https://fleetlayer.ai/docs/trust/)).
- The trust boundary is a Unix user. Each process of one user can read that user's files and act as any of its sessions ([Installing and trusting Fleetlayer](https://fleetlayer.ai/docs/trust/)).
- So an agent that reads strangers' text, eg email, runs as a Unix user of its own, with its own node ([Run an agent that reads strangers' text](https://fleetlayer.ai/docs/guides/untrusted-input/)).
- One policy file in git decides whom each agent may message, which tools and calls it may use, and what it may read ([Access control](https://fleetlayer.ai/docs/access-control/)).
- A deny always wins. A new rule can run in an audit mode first. `acl test` checks a file of expected decisions offline ([Access control](https://fleetlayer.ai/docs/access-control/)).
- A rule can carry an expiry. A role can stay off until the person approves a timed window for it ([Access control](https://fleetlayer.ai/docs/access-control/)).
- The control plane writes each decision to the audit log before the act. If it cannot write the entry, it refuses the act ([Access control](https://fleetlayer.ai/docs/access-control/)).
- Each audit entry carries an HMAC over its content and the hash of the entry before it. An optional anchor, which the control plane writes outside its database each hour, also shows a removal of the newest entries ([Access control](https://fleetlayer.ai/docs/access-control/)).
- The control plane holds no credentials. A secret travels encrypted to the target node's key. The sender pins that key the first time ([Credentials](https://fleetlayer.ai/docs/credentials/)).
- A node removes each secret that it delivered from all that it sends the control plane. It matches the raw value and several encoded forms of it ([Credentials](https://fleetlayer.ai/docs/credentials/)).
- A match counts as a leak. The node logs it by reference. It fails its heartbeat for a day, with a message to rotate the secret ([Credentials](https://fleetlayer.ai/docs/credentials/)).
- On Linux, the egress plugin keeps a role's agents to a list of hosts. It uses a firewall rule for each Unix user, and a proxy that reads host names and never decrypts ([Network access per role](https://fleetlayer.ai/docs/egress/)).
- Egress starts in a mode that only logs. After a week of work, a command writes the list that the work needed ([Network access per role](https://fleetlayer.ai/docs/egress/)).

### Transport

- Each node keeps one outbound WebSocket to the control plane, so the node needs no open port ([The node's link to the control plane](https://fleetlayer.ai/docs/link/)).
- The node sends its token as a bearer token. The control plane keeps only the token's SHA-256 ([The node's link](https://fleetlayer.ai/docs/link/)).
- The link carries JSON-RPC 2.0, one message to a frame, with requests in both directions ([The node's link](https://fleetlayer.ai/docs/link/)).
- The control plane pings each node every 30 seconds. It drops a link after three missed pings ([The node's link](https://fleetlayer.ai/docs/link/)).
- A node drops a link that is silent for 100 seconds, because a broken connection can stop with no close message. It connects again with a backoff from 1 second to a minute ([The node's link](https://fleetlayer.ai/docs/link/)).
- The control plane pairs streams between two nodes, for a shared tool, a terminal, or a shared command ([Plugin protocol](https://fleetlayer.ai/docs/protocol/), section 12).

### Claude accounts

The guide sets up many Claude accounts for agents on many machines ([Many Claude accounts on many machines](https://fleetlayer.ai/docs/guides/claude-accounts/)). The plugin's page gives its design ([The Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)). This part describes mechanisms only.

- **Why shared sign-ins break.** The guide says that each refresh of a normal claude.ai sign-in returns a new refresh token and revokes the old one. So two holders of one sign-in sign each other out ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- The guide says that a normal sign-in ends after 30 days, however often Claude Code refreshes it ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- **Setup tokens.** So the agents use setup tokens. `claude setup-token` makes a token that lasts a year, never refreshes, and has only the inference scope ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- A setup token loses what needs a full claude.ai sign-in, eg claude.ai connectors. The guide says that artifacts, Remote Control, and cloud sessions very likely stop working too ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- A setup token cannot read the account's profile or its usage: both answer 403 ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- **Where the credentials live.** One hub on an always-on machine holds each account's normal sign-in and its setup token. It runs under a Unix user of its own ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- The hub uses the normal sign-ins only to read usage and identity. It signs in and refreshes by running Claude Code's own binary ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- The person does each sign-in on the hub's web page, from the person's own browser ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- The hub's node encrypts the setup tokens to each node's key. The hub signs the bundle, and a node applies only a bundle signed by the key that it saw first ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- Each node writes each token into an account slot: the login keychain on macOS, or a file of mode 0600 on Linux ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- The plugin updates each keychain item in place. Its page says that a delete and an add leaves a moment with no item. A session that reads in that moment takes the account as signed out ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- Each token is in the node's registry of secrets, so the node removes it from all that it sends the control plane ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- **Health.** Each node checks each slot with one small `claude -p`. It checks when the slot is new or changed, after each upgrade of Claude Code, each day, and an hour after a failure ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- **How it tracks usage.** Sessions report the five-hour and seven-day figures from response headers as they work. The hub also polls each account every five minutes ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- Each reading carries its own time, and the newest whole reading wins ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- **How it chooses an account.** A Claude Code mod, the account rotator, reads those figures. It moves each session to another account before the session's account runs out ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- **Checks.** The hub compares the organisation of a new token with its account's. It refuses a token made for another account ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- The hub takes each normal sign-in's end from the stored credential, or counts 30 days from the sign-in. It warns from day 25, and a month before a setup token's year ends ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- `fleetlayer-claude-accounts` prints the accounts in the account-list format of the claude-swap tool. A macOS menu bar app for usage limits reads that format ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- **Isolation.** The agent users on the hub's machine cannot read the hub's sign-ins. Root on that machine can ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/)).
- On a node, only the node's own Unix user can read each slot ([Credentials](https://fleetlayer.ai/docs/credentials/)). So each session of that user can read the token of every account there (inference). The pages describe no other isolation between accounts: not checked.
- The plugin's page says that it has not tested how fast a revoked setup token stops working ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).

### Licence

- FleetLayer is under the Functional Source License, version 1.1, with the Apache 2.0 future licence: FSL-1.1-ALv2 ([LICENSE](https://github.com/fleetlayer/fleetlayer/blob/main/LICENSE)).
- It allows use, copies, changes, and redistribution for any purpose other than a competing use ([LICENSE](https://github.com/fleetlayer/fleetlayer/blob/main/LICENSE)).
- A competing use means making the software available to others in a commercial product or service. That product or service substitutes for the software, or offers the same or substantially similar functions ([LICENSE](https://github.com/fleetlayer/fleetlayer/blob/main/LICENSE)).
- The terms apply to all copies, changes, and derived works ([LICENSE](https://github.com/fleetlayer/fleetlayer/blob/main/LICENSE)).
- Each release becomes available under Apache 2.0 two years after it ships ([LICENSE](https://github.com/fleetlayer/fleetlayer/blob/main/LICENSE)).
- FleetLayer's contributor rules let it borrow MIT and Apache 2.0 code, with its notices ([AGENTS.md](https://github.com/fleetlayer/fleetlayer/blob/main/AGENTS.md)).
- The home page says that a hosted control plane is possible, and that the project has decided nothing yet. It gives no price ([fleetlayer.ai](https://fleetlayer.ai/)).

### Maturity

- The README says: "Early, built in public, and running one person's fleet of agents every day. Expect breaking changes." ([README](https://github.com/fleetlayer/fleetlayer)).
- Agent sessions commit, push to main, release, and deploy as they go, without asking the owner first ([AGENTS.md](https://github.com/fleetlayer/fleetlayer/blob/main/AGENTS.md)).
- GitHub dates the repository from 26 November 2026. On 29 November 2026 it had 523 commits by one contributor, 23 stars, and 2 forks (GitHub's API).
- The changelog lists 26 versions, from v0.1.0 on 26 November 2026 to v0.4.5 on 29 November 2026 ([Changelog](https://fleetlayer.ai/docs/changelog/)).
- GitHub lists 36 releases, and 10 of them are pre-releases (GitHub's API).
- The crates and plugins hold about 127,000 lines of Rust at v0.4.5, by this note's author's count.
- No page gives figures for load or scale: not checked. No page names a review by a third party: not checked.

## 2. FleetLayer against Cybri

| Aspect                     | FleetLayer                                                                                                  | Cybri                                                                                                                   |
| -------------------------- | ----------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| The problem                | One person's many agent sessions, on many machines and accounts, under one set of rules                     | One agent directs many build and test runs on remote hosts, for fewer tokens and less time                              |
| The unit of work           | An agent session, and a message, a tool call, a command's run, or a lease                                   | A job: a work of steps, each a project verb, at a revision                                                              |
| Who drives it              | A person and the person's agent sessions. Webhooks and monitors send events                                 | One coding agent. The human writes each host's policy                                                                   |
| The interface to an agent  | The `fleetlayer` command line, which skills teach, and MCP servers that nodes share                         | Seven MCP tools with short descriptions, and the same calls on a command line                                           |
| How output reaches a model | Raw for a build. A shared command streams its output, up to 4 MiB by default. A CI result is one short line | Counts first, then failures. Each list says what it left out. The default budget is 2048 bytes                          |
| Isolation                  | A Unix user and a node for each role. A memory scope for each build                                         | A workspace at a commit for each job, and a process group for each task. A sandbox is planned                           |
| Policy and authority       | The control plane decides by one policy file. The machine that runs a shared command declares it            | A policy file on each host, which the human writes and no verb changes. cybrid decides on its host                      |
| Transport                  | One outbound WebSocket from each node to the control plane, with a bearer token                             | ssh to a forced command, or a local socket. The client dials. No cybrid listens on a port                               |
| State and recovery         | One folder and one settings file for each piece. A move that checks each file. A backups guide              | The job directories are the registry. The comlog is on disk before each act. After a restart, cybrid continues each job |
| Multi-host and pools       | A fleet of long-lived machines. Leases and capacity readings share the build hosts                          | The client dials each host now. The target is a pool of N identical workers that a session starts and ends              |
| The licence                | FSL-1.1-ALv2. Each release becomes available under Apache 2.0 two years after it ships                      | MIT                                                                                                                     |
| Maturity                   | v0.4.5, in daily use on one person's fleet. The project expects breaking changes                            | A build spike, and not for use on a host that matters                                                                   |

The FleetLayer column comes from the pages of section 1. The Cybri column comes from Cybri's README, the spike's design (sections 5, 6, 8, 16, and 20), its threat model, the swarm's design, and `docs/research/cybri-mcp-tools.md`.

### Where they overlap

- Both are Rust projects, and both speak JSON-RPC in lines.
- Both mark outside text as data that is not trusted. FleetLayer marks the messages of an agent that reads untrusted input ([How it fits together](https://fleetlayer.ai/docs/concepts/)). Cybri marks a run's output (section 5, rule 6).
- FleetLayer's shared commands and Cybri's verbs keep one rule: a fixed program, with arguments as a list, and never a shell ([Run approved commands](https://fleetlayer.ai/docs/guides/shared-commands/); section 16).
- Both bring a result to the agent that asked. FleetLayer routes a webhook to a subscribed session. Cybri's `wait` blocks until a job changes state (section 5).
- FleetLayer's runner role does typed actions with no AI tokens, and FleetLayer has no code for it yet. cybrid does that for build and test jobs (inference).
- Both reach one conclusion on trust: the Unix user is the boundary ([Installing and trusting Fleetlayer](https://fleetlayer.ai/docs/trust/); Cybri's threat model, T1 to T3).

### Where they differ

- FleetLayer connects agent sessions. Cybri runs jobs for one agent, with no inference on the host.
- FleetLayer's build output reaches the agent raw. Cybri's host fits each result to a budget.
- FleetLayer's builds run in a copy of a checkout's working tree. Cybri's jobs run in a workspace made at a commit, so a result names its inputs.
- FleetLayer decides access in one control plane for the fleet. Cybri's policy lives on each host, and cybrid is the one arbiter there (section 20).
- FleetLayer's machines are long-lived. Cybri's target is a pool of workers that a session starts and ends (the swarm's design, section 4).

### How one could use the other

- FleetLayer could carry Cybri. A node can share a stdio MCP server, so a FleetLayer user could share `cybri mcp` with sessions on other machines. The keys to Cybri's hosts would then stay on that one node (inference from [Getting started](https://fleetlayer.ai/docs/getting-started/); not tested).
- Cybri could take the place of `scripts/on-dev` for a project with verbs. The agent would then get a verdict in a budget, and no raw log (inference).
- Cybri should not give its lanes to FleetLayer's leases. A host's admission needs one owner, and the spike's design gives it to cybrid (section 9).
- Cybri takes no code from FleetLayer. Section 3 gives the reason, under "What Cybri should not take".

## 3. Insights for Cybri

The insights are in the order of their value to hv's thesis (hv's decision 54). The thesis has two parts: fewer tokens, by filtering output in the host, and less time, by parallel work on workers. The insights for authority come next, because step 5 needs them before a product exists. Each insight lands now, in the host bank of step 5, or in the swarm after the spike.

| #   | Insight                                                          | Size            | Seat   | Lands                                                         | Premise                        |
| --- | ---------------------------------------------------------------- | --------------- | ------ | ------------------------------------------------------------- | ------------------------------ |
| 1   | The time that jobs lose to waits, from the comlog                | XS now, S later | cc, ic | Now, as a read. The host bank, as a view                      | Not tested                     |
| 2   | Placement by the first free lane                                 | M               | ic, cc | The swarm (70b3). One more choice for the test on two workers | Not tested                     |
| 3   | A memory limit for each lane                                     | S               | dc, cc | The host bank of step 5                                       | Not tested                     |
| 4   | Admission only while the host has room                           | S               | cc     | The swarm (42ac)                                              | Not tested                     |
| 5   | Typed arguments for each verb, and each identity's own verbs     | M               | cc, ic | The host bank of step 5                                       | Not tested                     |
| 6   | A parked approval for one exact request                          | S               | cc, ic | The host bank of step 5                                       | Not tested                     |
| 7   | A scrubber for each encoded form of a secret                     | S               | cc     | The host bank of step 5                                       | Not tested                     |
| 8   | Liveness on the client's ssh                                     | XS              | ic     | The host bank of step 5                                       | The code shows the gap. No run |
| 9   | A store key that is unique across workers, and a read-back check | XS              | cc, dc | The swarm (e682)                                              | Not tested                     |
| 10  | A file of expected policy decisions                              | S               | cc, dc | The host bank of step 5                                       | Not tested                     |
| 11  | Egress rules for the account that runs tasks                     | L               | dc, cc | The swarm (42ac)                                              | Not tested                     |

### Insight 1. The time that jobs lose to waits, from the comlog

- **Today.** The comlog records the time of each event: accepted, admitted to a lane, workspace ready, and each task's start and end (`model::event`). No view gives a job's wait for its lane. The measure counts API calls, USD, and wall time (`intent/wip.md`).
- **FleetLayer.** The leases plugin publishes each kind's waits and agent-hours lost, beside the cost of one more slot (section 1, How it runs builds). It keeps a week of finished waits, and it gives the typical and the longest wait ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).
- **Change.** A run's report gives each job's time from accepted to admitted, from admitted to workspace ready, and in its tasks. For the test on two workers, the report adds the times up for each host. Later, a result's view carries the same split.
- **Size, seat, lands.** XS now, for a read of the comlogs in the report (ic's harness). S at the host bank, for a view (cc's meaning, ic's shape), with the wire at `cybri/0.2`.
- **Premise.** Not tested: that a lane's wait is large enough to matter in the test on two workers. The same figure also informs hv's choice of a pool's size, which nothing sets by load (the swarm's design, section 4).

### Insight 2. Placement by the first free lane

- **Today.** `facts` gives each lane's capacity and its count in use (`model::facts`). The client places no job by itself. hv still rules on who chooses the split of the jobs between the two workers (`intent/wip.md`).
- **FleetLayer.** `--or` takes the first slot that starts in any queue that it names (section 1, How it runs builds).
- **Change.** In the swarm, the client's queue places each job on the first host with a free lane, by `facts`. hv's decision 28 puts the queue in the client. For the test on two workers, this is one more choice for hv's ruling on the split, beside a fixed split.
- **Size, seat, lands.** M: ic for the client, and cc for the rule. The swarm's package 70b3. In the test, the choice costs the agent's calls to `facts`, which the test counts.
- **Premise.** Not tested. With 8 equal jobs, no placement passes cc's limit of 1.33 times (`intent/wip.md`). A placement by the first free lane helps only a workload of more and smaller jobs (inference).

### Insight 3. A memory limit for each lane

- **Today.** A lane limits how many jobs run at one time (`host::policy`). On Linux, the `systemd_user` launcher runs each job in a transient unit of its own (section 20, ab5b). The threat model names `MemoryMax`, `TasksMax`, and `CPUQuota` for T7, and the spike sets none of them.
- **FleetLayer.** Each build runs in a memory scope with no swap. Builds that link and checks that do not link take different kinds of slot (section 1, How it runs builds). The scope also pins the CPUs, and the build's job count fits them ([Many agents, a few build machines](https://fleetlayer.ai/docs/guides/shared-build-machines/)).
- The guide adds a check of the worst case. Every slot full at its limit, and all else on the host, must fit in memory with room to spare ([Many agents, a few build machines](https://fleetlayer.ai/docs/guides/shared-build-machines/)).
- **Change.** The policy gives each lane its memory limit and its CPUs. The unit launcher passes them to the job's unit, with swap off. The policy's check refuses a policy whose lanes at their limits do not fit the host's memory with a reserve.
- **Size, seat, lands.** S: dc for the unit's properties, and cc for the policy's meaning and its check. The host bank of step 5.
- **Premise.** Not tested: that the user manager of systemd on Cybri's Linux host applies `MemoryMax` to a user unit. FleetLayer's guide says that recent systemd delegates the memory controller to user sessions. macOS has no cgroups, so insight 4 is the control there.

### Insight 4. Admission only while the host has room

- **Today.** Admission checks a lane's count. The first chunk of a bundle checks a floor of free disk, `min_free_bytes` (`host::policy`). `facts` gives the total memory and the load, and no figure of free memory or of pressure (`model::facts`).
- **FleetLayer.** The capacity plugin gives each machine a state with reasons. A lease kind with `admit` starts work only while a fresh reading shows room (section 1, How it runs builds).
- **Change.** cybrid holds a queued job while the host is strained, and `status` says why. `facts` adds the free memory and the state. A host with no fresh reading admits no new job.
- **Size, seat, lands.** S, cc. The swarm's security package, 42ac, or the host bank if hv wants it there.
- **Premise.** Not tested: that cybrid's user can read pressure stall information on the Linux host. FleetLayer's page says that any user may read `/proc` and `/sys/fs/cgroup` ([fleetlayer-capacity](https://fleetlayer.ai/docs/plugins/capacity/)).

### Insight 5. Typed arguments for each verb, and each identity's own verbs

- **Today.** The policy lists each project's verbs, and a work that names another verb gets `verb_unknown` (`host::policy`). A run's arguments go to the verb as a list, with no shell. A comment in `model::work` says that step 5 checks them against the verb's declared shape. A search of the code found no such check.
- The submit tool's schema offers the lenses that a host reads. It gives the project and the verb as plain text (`model::work::schema`).
- **FleetLayer.** A shared command gives each parameter one of four types. They are a choice from a list, short text, a pattern that must match the whole value, and a file. Text may hold no control or hidden characters ([Run approved commands](https://fleetlayer.ai/docs/guides/shared-commands/)).
- No value may start with `-` unless its parameter allows it, because a program can read such a value as an option. Each value is one argument ([Run approved commands](https://fleetlayer.ai/docs/guides/shared-commands/)).
- An agent sees only what it may use, through `fleetlayer me` and `fleetlayer commands` (section 1, How a person or an agent drives it).
- **Change.** The host's policy gives each verb the shape of its arguments, in those four types. The shapes go beside the lens that the host bank names for each verb. `Policy::place` refuses a work whose arguments do not fit, and the refusal names the shape.
- The host also gives each identity its own projects, verbs, and shapes. The submit tool offers them as closed lists, as it offers lenses today. An agent still learns nothing of a project outside its grant (section 20, 025d).
- **Size, seat, lands.** M: cc for the meaning, and ic for the shape and the schema. The host bank of step 5, with the wire at `cybri/0.2`.
- **Premise.** Not checked: whether a devbin verb reads an argument with a leading `-` as an option. Not tested: that closed lists reduce the calls that a host refuses, and what the lists cost in the tools' tokens, which step 3 counts.

### Insight 6. A parked approval for one exact request

- **Today.** Step 5 has one parked approval, tied to the exact request (section 6, rule 6). No code for it exists yet. Each job already has a digest: the SHA-256 of the canonical line of its work (`model::event`, `WorkDigest`).
- **FleetLayer.** FleetLayer ties the approval of a shared command's run to a hash of the command, its arguments, and each file's SHA-256. By default the approval holds for one run ([Run approved commands](https://fleetlayer.ai/docs/guides/shared-commands/)).
- FleetLayer refuses a request too long to show the person whole, so the person never sees a shortened request ([Access control](https://fleetlayer.ai/docs/access-control/)).
- The page also says what the hash does not cover: the program on disk, which can change before the run ([Run approved commands](https://fleetlayer.ai/docs/guides/shared-commands/)).
- **Change.** cybrid ties the parked approval to the work's digest, and the approval holds for one job. cybrid refuses a work too long to show whole, and the agent splits it.
- The approval's text says what the digest covers: the work, its revision, and so the verb's program in the workspace. The text also says what the digest does not cover, eg the host's tools.
- **Size, seat, lands.** S: cc for the meaning, and ic for the shape. The host bank of step 5.
- **Premise.** Not tested. That the digest covers the program is an inference: a project's program is a path in the workspace, at the job's revision (`host::policy`).

### Insight 7. A scrubber for each encoded form of a secret

- **Today.** Step 5 has one secret by name, removed from logs (section 6, rule 5). No code for it exists yet. The threat model asks how a secret stays out of every log. The TAP lens reads output a chunk at a time (section 20, 0ad1).
- **FleetLayer.** The node removes exact matches of each value that it delivered (section 1, Security and trust). It matches the value with and without a trailing newline, JSON escapes once and twice, URL encoding, and base64 in both alphabets at any offset ([Credentials](https://fleetlayer.ai/docs/credentials/)).
- For a value of 32 characters or more, it also matches a long prefix. It skips values under 8 characters, and lists them ([Credentials](https://fleetlayer.ai/docs/credentials/)).
- The node scrubs a shared command's output line by line. At each split of the output, it keeps enough text to find a secret that crosses the split ([Run approved commands](https://fleetlayer.ai/docs/guides/shared-commands/)).
- **Change.** Step 5's removal takes FleetLayer's forms as its list of tests. It keeps text back at the end of each chunk. A match goes into the result as an item, with the next step "rotate the secret". cc decides whether the scrub comes before the raw log's seal, or only in the views.
- **Size, seat, lands.** S, cc. The host bank of step 5.
- **Premise.** Not tested.

### Insight 8. Liveness on the client's ssh

- **Today.** The client starts ssh with no keepalive option, and ssh reads no config file (`fatline::client`, `Ssh::args`). After hello, the client reads each answer with no time limit.
- So a `wait` on a connection that broke with no close message can block past its bound. It ends only when the system's TCP ends the connection (inference from the code).
- **FleetLayer.** The node's link drops a silent connection after 100 seconds, for the reason that section 1 gives under Transport.
- **Change.** The client gives ssh `ServerAliveInterval` and `ServerAliveCountMax`. It reads each answer within the call's bound and a margin. A broken connection then ends in a connection error, and the job continues to run, as section 8 says.
- **Size, seat, lands.** XS, ic. It changes no wire, so the host bank's install can include it.
- **Premise.** The code shows the gap. No run has lost a connection.

### Insight 9. A store key that is unique across workers, and a read-back check

- **Today.** The swarm's store keeps a job's record under the job id. A job counts as done only when its record is in the store (the swarm's design, sections 5 and 7).
- cybrid's job id is unique only in one state directory, because it is milliseconds and a count (section 20, ab5b). The comlog's accepted event records the request id and the identity (`model::event`).
- **FleetLayer.** The leases plugin puts a random epoch for each state file into each event's key, so a fresh state file never repeats a key ([fleetlayer-leases](https://fleetlayer.ai/docs/plugins/leases/)).
- A move checks each file's SHA-256 on the target machine before it removes the source. The backups guide proves a backup by a restore and a compare of SHA-256 (section 1, State and logs, and Backups).
- **Change.** Package e682 keys a record by a value that is unique across workers, eg the identity and the request id. A record counts as stored only when each log, read back from the store, matches its seal's SHA-256.
- **Size, seat, lands.** XS: cc, with dc. The swarm's package e682.
- **Premise.** Not tested. A clash of two workers' job ids is an inference from section 20.

### Insight 10. A file of expected policy decisions

- **Today.** `Policy::place` and `Policy::reach` are pure functions with tests of their own (`host::policy`). The read of a policy file checks its shape and its rules. A search of the tree found no file of expected decisions for a host's real policy.
- **FleetLayer.** `acl test` checks a file of expected decisions against a policy file, offline, and it exits non-zero on a mismatch. `acl explain` names the rules behind a decision ([Access control](https://fleetlayer.ai/docs/access-control/)).
- A test checks that each request that the control plane handles maps to a verb, so a request with no verb fails closed ([Access control](https://fleetlayer.ai/docs/access-control/)).
- **Change.** A host's policy comes with a file of cases: an identity, a project, a verb, a lane, and the expected answer. The install checks the cases against the file. A test holds each method of the protocol to the right that it needs.
- **Size, seat, lands.** S: cc for the cases, and dc for the install's step. The host bank of step 5.
- **Premise.** Not tested.

### Insight 11. Egress rules for the account that runs tasks

- **Today.** The threat model asks for a network rule in each grant (T4). The swarm's design asks for an egress list, and for the cloud's metadata service closed to a task (section 8 of that design). The spike's hosts have no such rule.
- **FleetLayer.** Section 1 gives the shape, under Security and trust. It has a firewall rule for each Unix user, a proxy that reads host names, and a first mode that only logs. A resolver also refuses the names off the list ([Network access per role](https://fleetlayer.ai/docs/egress/)).
- The proxy refuses private ranges, the tailnet, and the cloud's metadata address by default ([Network access per role](https://fleetlayer.ai/docs/egress/)).
- **Change.** The worker image applies the same shape to the account that runs tasks. A project's list starts in log mode, from real jobs, and then the image enforces it.
- **Size, seat, lands.** L: dc for the image and the firewall, and cc for the grant's meaning. The swarm's package 42ac.
- **Premise.** Not tested. The firewall needs root once. The worker image has root, and hv's own hosts do not give it to cybrid.

### Smaller points, after the spike

| Point                         | FleetLayer                                                                                                                                                 | What Cybri would do                                                                                                            | Size and seat                 |
| ----------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ | ----------------------------- |
| A comlog chained by hash      | It chains its audit entries by HMAC, with an optional anchor outside its database each hour ([Access control](https://fleetlayer.ai/docs/access-control/)) | Each comlog entry carries the SHA-256 of the entry before it. The newest hash goes to the client's follow file or to the store | S, cc, with the proof records |
| A timed grant for any command | A timed window, and rules with an expiry ([Access control](https://fleetlayer.ai/docs/access-control/))                                                    | The grant to run any command (section 16) gets an end that the host enforces                                                   | S, cc, for the product        |
| Cybri as a shared tool        | A node can share a stdio MCP server ([Getting started](https://fleetlayer.ai/docs/getting-started/))                                                       | One page on how a FleetLayer user shares `cybri mcp` through FleetLayer's gate for MCP calls                                   | XS, ic, after a go            |

### What the Claude accounts guide means for Cybri

- **Today in Cybri.** cybrid uses no inference (Cybri's README), so it needs no model key. A task gets only the policy's variables and `TMPDIR`, with nothing from cybrid's own environment (`host::policy`).
- A Claude drives cybrid through cybri's MCP tools, on that Claude's own credential. The measure's harness runs headless claude on an API key of hv's (`intent/wip.md`).
- **What it means.** None of FleetLayer's accounts design belongs in cybrid or in the protocol. Model accounts are on the agent's side of Cybri.
- In the swarm, a worker runs no inference (the swarm's design, section 12). So a worker needs no model credential.
- Many agents on one pool can meet their accounts' limits before the pool's limits. A tool beside Cybri handles that, eg hv's project Ccusage, or a hub such as FleetLayer's (inference).
- Cybri can use two of FleetLayer's mechanisms for a secret that a grant names. One is a delivery encrypted to the host's key, with that key pinned on first use. The other is a registry of the delivered values, for the scrubber (insight 7).

### What Cybri should not take

| What                                                   | Why Cybri does not take it                                                                                                                                                                                                                                                                        |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The control plane, and an outbound link from each host | cybrid is the one arbiter on its host. The client dials, and no cybrid listens on a port (sections 8 and 20; hv's decision 28). A relay that decides access would put policy in a second place                                                                                                    |
| Raw output to the agent                                | That output is the cost that Cybri's result contract removes (section 5)                                                                                                                                                                                                                          |
| A copy of the working tree                             | A workspace at a commit lets a result name its inputs and become a proof (section 7). FleetLayer's guide records a fault of the copy: rsync's file times can make cargo skip a changed file ([Notes for agents that build software](https://fleetlayer.ai/docs/guides/agents-building-software/)) |
| Self-update by default                                 | FleetLayer's node trusts a release as it is published, with no check of a signature ([Installing and trusting Fleetlayer](https://fleetlayer.ai/docs/trust/)). Cybri installs through Molt, or through the worker image (the swarm's design, question 4)                                          |
| A policy engine                                        | FleetLayer compiles its YAML policy to Cedar ([Access control](https://fleetlayer.ai/docs/access-control/)). Cybri's policy is a small pure function. An engine would add a large dependency for no rule that Cybri needs now (inference)                                                         |
| An HMAC chain for proofs                               | A seat that checks another seat's green needs a public key (section 7). An HMAC needs the host's secret key                                                                                                                                                                                       |
| More agent sessions as the unit that grows             | FleetLayer caps the agent sessions on each machine, because idle sessions hold memory ([Many agents, a few build machines](https://fleetlayer.ai/docs/guides/shared-build-machines/)). Cybri's thesis is one agent and many runs (section 3)                                                      |
| A web dashboard and a phone app now                    | hv's decision 30 chose the client's follow mode first. Its note puts a web UI on the list of what is too much for now                                                                                                                                                                             |
| FleetLayer's code                                      | FleetLayer's licence applies to all copies and derived works ([LICENSE](https://github.com/fleetlayer/fleetlayer/blob/main/LICENSE)). Cybri takes the ideas only                                                                                                                                  |

## 4. Before proceeding

Nothing in FleetLayer must come before the next steps. The insights can wait for the next round, as hv asked.

| Next step                    | What bears on it                                                                                                                                                                                                                                                                                                |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The batch of measure runs    | No run needs a change. If hv wants it, the batch's report can give two more times for each job, from its comlog (insight 1). They are the wait for a lane and the time to make the workspace. That adds no run and no spend                                                                                     |
| hv's go or stop on the spike | FleetLayer runs builds for many agents through a shell script and a lease. The agent gets the output raw. No page that this note's author read gives a verdict or a budget for that output. So FleetLayer does not answer the question of step 3's measure, and it gives no reason to stop or to go (inference) |
| The test on two workers      | Insights 1 and 2 are inputs to hv's open ruling on that test. The report can give each job's wait. Placement by the first free lane is one more choice for the split                                                                                                                                            |
| The host bank of step 5      | No insight must join the bank. Insights 3, 5, 6, 7, 8, and 10 are proposals for step 5, for hv to place. The bank's install can include insight 8                                                                                                                                                               |

## 5. For Ccusage

Ccusage is hv's project: a command line in Rust for the usage of one or more Claude Code accounts. It has explicit account selection and a compact terminal dashboard. The text under "Today" comes from its README and its release document, which this note's author read in its public repository on 29 November 2026. The author did not read its code.

What Ccusage does today, by its README:

- Each named profile is a whole Claude config directory. In shared mode, one config directory holds one live login, and the other profiles' logins wait in their own stores.
- `ccusage run` starts claude on the selected account. It removes inherited overrides of an API key or an OAuth token.
- It reads usage from an endpoint that is not documented, through a cache of five minutes. After a 429, it waits at least 30 minutes.
- Claude Code keeps the credentials. Ccusage renews a token on demand, and it coordinates with Claude Code's locks for refresh and for storage.
- `which` names the next account to use, and `predict` projects the allowance that would go unused. Neither makes a model request.
- It needs no daemon in the background.

| #   | Insight                                           | Size |
| --- | ------------------------------------------------- | ---- |
| 1   | Warn before a login's 30 days end                 | S    |
| 2   | Write each Keychain item in place during a switch | XS   |
| 3   | An account list for a menu bar app                | S    |
| 4   | Say who can read the logins                       | XS   |
| 5   | Say where a setup token fits                      | XS   |
| 6   | A second source of usage, from the sessions       | M    |
| 7   | Serve an account rotator's coordinator            | M    |

### Ccusage insight 1. Warn before a login's 30 days end

- **Today.** A revoked or expired refresh token needs `ccusage login NAME`. The README describes no warning before that.
- **FleetLayer.** The hub warns from day 25 of a normal sign-in (section 1, Claude accounts). The guide and the plugin's page say that a refresh does not move a sign-in's end ([Claude accounts guide](https://fleetlayer.ai/docs/guides/claude-accounts/); [Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- **Change.** Ccusage takes each login's end from its stored credential when the credential holds one, or counts 30 days from `ccusage login`. It shows the days left in `usage`, the dashboard, and `doctor`. It adds a field to `which --json`, and by the README an added field keeps that contract's version.
- **Size.** S. Premise: the fixed end of 30 days is FleetLayer's statement, and this note's author did not check it.

### Ccusage insight 2. Write each Keychain item in place during a switch

- **Today.** A renewal updates an existing item with `security -i`, and never makes one. In shared mode, `use` parks the active login and seats another. The README does not say how the seat step writes.
- **FleetLayer.** The plugin updates each keychain item in place, for the reason that section 1 gives under Claude accounts.
- **Change.** Check that each step of a switch updates its item in place. Add a test on the disposable keychains of the release document: it reads the shared item during a switch.
- **Size.** XS. Premise: not checked in Ccusage's code.

### Ccusage insight 3. An account list for a menu bar app

- **Today.** Ccusage has a terminal dashboard and a Herdr panel. It prints JSON with `usage --all --json` and `which --json`.
- **FleetLayer.** `fleetlayer-claude-accounts --list --json` gives the list of section 1, at schema version 1. The macOS menu bar app that reads it is CodexBar ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- The list says that it cannot switch accounts. It rounds each reset time to whole seconds. It drops a time that it cannot read, because the app refuses the whole list for one bad time ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- Each account has a status: `ok`, `token_expired`, `relogin_required`, or `unavailable` ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- **Change.** A command that prints the same list from Ccusage's profiles and its cache.
- **Size.** S. Premise: the schema comes from FleetLayer's page. This note's author did not check it against claude-swap or the app.

### Ccusage insight 4. Say who can read the logins

- **Today.** Every profile is under one Unix user, in directories of mode 0700 and files of mode 0600. On macOS, the logins stay in the Keychain.
- **FleetLayer.** The trust boundary is a Unix user. So the hub runs under a Unix user of its own (section 1, Security and trust, and Claude accounts).
- **Change.** One paragraph in the README. An agent that runs as the same user can read the login of every profile. An agent that reads untrusted text belongs under another user.
- **Size.** XS. Premise: an inference from FleetLayer's rule and Ccusage's README. Not tested.

### Ccusage insight 5. Say where a setup token fits

- **Today.** Ccusage targets subscription logins. Accounts with Console or API billing are outside its usage model.
- **FleetLayer.** A setup token can run Claude, and it cannot read usage. So the hub keeps a normal sign-in for each account only to read usage (section 1, Claude accounts).
- **Change.** One paragraph in the README. Ccusage shows no usage for a session on a setup token. An account's usage counts the work of all its sessions. So one normal login on one machine can show that usage for all machines (inference from FleetLayer's design).
- The same paragraph says never to copy a profile's login to a second machine. By FleetLayer's guide, the two copies sign each other out at a refresh.
- **Size.** XS. Premise: FleetLayer's statements. Not checked.

### Ccusage insight 6. A second source of usage, from the sessions

- **Today.** Only Ccusage asks the usage endpoint, through its cache. Its timers ask at most once in five minutes for each account.
- **FleetLayer.** Sessions report usage from response headers as they work, beside the hub's poll (section 1, Claude accounts).
- **Change.** Ccusage takes the readings that a session posts, eg from a hook, as a second source between its polls. The cache keeps the newest reading and its time.
- **Size.** M. Premise: not tested. FleetLayer's page says that it saw the figures in Claude Code's `rate_limit_event`, and has not yet confirmed them through the rotator ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)). Where Ccusage would read them: not checked.

### Ccusage insight 7. Serve an account rotator's coordinator

- **Today.** `which` names the next account, and `which --use` switches to it. The dashboard does not switch by itself.
- **FleetLayer.** Each node serves the coordinator of the account rotator, the Claude Code mod of section 1. In that mode the node polls nothing, and the sessions post their readings ([Claude accounts plugin](https://fleetlayer.ai/docs/plugins/claude-auth-manager/)).
- **Change.** Ccusage serves the same interface, so that the mod moves each session by Ccusage's figures and Ccusage's rule.
- **Size.** M. Premise: not tested. The interface's shape comes from FleetLayer's page only.

### What Ccusage should not take

| What                   | Why Ccusage does not take it                                                                                                                                                |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A check by `claude -p` | FleetLayer checks each setup token by one model request, because a setup token cannot read usage. Ccusage's fetch of usage already proves each login, with no model request |
| A hub and a daemon     | FleetLayer's hub needs an always-on machine and a node. Ccusage needs no daemon, by its design                                                                              |

## Sources

FleetLayer. The site builds its docs from the Markdown in the repository's `docs/` folder (README). This note's author read each page below as Markdown in the repository, at commit `bc51314`, the release v0.4.5. The author also read the pages marked "fetched" on the site, where the fetch tool gave summaries only.

- https://fleetlayer.ai/ (fetched)
- https://fleetlayer.ai/docs/getting-started/ (fetched)
- https://fleetlayer.ai/docs/guides/backups/ (fetched)
- https://fleetlayer.ai/docs/guides/claude-accounts/ (fetched)
- https://fleetlayer.ai/docs/concepts/
- https://fleetlayer.ai/docs/trust/
- https://fleetlayer.ai/docs/requirements/
- https://fleetlayer.ai/docs/protocol/ (sections 1 to 3, and 7 to 13)
- https://fleetlayer.ai/docs/link/
- https://fleetlayer.ai/docs/access-control/ (all but the part on decks and inboxes)
- https://fleetlayer.ai/docs/credentials/
- https://fleetlayer.ai/docs/egress/ (the first part)
- https://fleetlayer.ai/docs/guides/shared-build-machines/
- https://fleetlayer.ai/docs/guides/agents-building-software/
- https://fleetlayer.ai/docs/guides/shared-commands/
- https://fleetlayer.ai/docs/guides/ci-results/ (most of it)
- https://fleetlayer.ai/docs/guides/monitoring/ (the first part)
- https://fleetlayer.ai/docs/guides/moving/ (the first part)
- https://fleetlayer.ai/docs/guides/untrusted-input/ (the first part)
- https://fleetlayer.ai/docs/plugins/leases/
- https://fleetlayer.ai/docs/plugins/capacity/
- https://fleetlayer.ai/docs/plugins/claude-auth-manager/
- https://fleetlayer.ai/docs/plugins/spend/ (the first part)
- https://fleetlayer.ai/docs/claude-code/ (the first part)
- https://fleetlayer.ai/docs/changelog/ (its list of versions)
- https://github.com/fleetlayer/fleetlayer (the README, the LICENSE, AGENTS.md, and the layout of the code)
- https://github.com/fleetlayer/fleetlayer/blob/main/docs/problems.md
- https://github.com/fleetlayer/fleetlayer/blob/main/scripts/on-dev
- https://github.com/fleetlayer/fleetlayer/blob/main/scripts/fleetlayer-dev-slot
- https://github.com/fleetlayer/fleetlayer/blob/main/skills/fleetlayer/SKILL.md (the first part)
- GitHub's API, for the repository's dates, commits, contributors, stars, forks, and releases, on 29 November 2026.

Cybri, in this tree:

- `README.md`
- `intent/st/ST1d6c2e27f0f2fe89/design.md` and `intent/st/ST1d6c2e27f0f2fe89/threat-model.md`: the spike's design and its threat model
- `intent/st/ST9bc6d82d9ee0aa40/design.md`: the swarm's design
- `docs/research/agent-contract-logs-and-views.md`, `docs/research/cybri-mcp-tools.md`, and the outline of `docs/research/agentic-build-swarm.md`
- `intent/wip.md`
- The code on main: `host::policy`, `model::work`, `model::event`, `model::facts`, and `fatline::client`

Ccusage: hv's project Ccusage, its README and its release document, read in its public repository on 29 November 2026.
