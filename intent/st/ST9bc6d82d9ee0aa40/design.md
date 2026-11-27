# Agentic Build Swarm: the target in Cybri's terms

This file puts hv's research note, `docs/research/agentic-build-swarm.md`, into Cybri's terms. A subagent of vc wrote it on 2026-11-27, with the thread's work packages. hv's review is pending, so each size, each owner, and each order here is a proposal. The note keeps its own figures: this file cites the note's sections by name and copies no price.

## 1. Answer first

The target is a pool of N identical workers that one coding agent directs through Cybri. A worker is a disposable Linux machine from one versioned image, the standard operating environment (SOE), which a Nix flake defines. Each worker runs cybrid. A session sets the pool to N at its start and to zero at its end.

Three findings shape the plan.

1. **The build spike makes most of the note's daemon.** The note asks for a daemon on each worker, a fresh workspace for each job, logs, and results. Those are steps 1 to 5 of the build spike (ST1d6c2e2). The spike must reach a go before this thread starts.
2. **A pool adds what the spike does not have.** That is the SOE, the pool's life cycle, leases, a durable store, and caches for a worker that starts empty.
3. **hv ruled on the shape at the review.** The flake lives in Cybri's tree, in `native/nix`. The client dials each worker now, and a manager comes later. The flake names both architectures, and hv chooses the pool's architecture when its package has prices for both. Section 11 has every ruling.

hv accepted this thread as Cybri's target on 2026-11-27 (hv's decision 28). No work on this thread is active. hv's go is the thread's first criterion (AC-0.1).

## 2. The note's words in Cybri's terms

| The note                                                | Cybri                                                                                         | What follows                                                                                                             |
| ------------------------------------------------------- | --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| A daemon on each worker, which its sketch names `taskd` | cybrid, with cymgr for each job and cywkr for each task                                       | The image runs the real cybrid as a system service                                                                       |
| A remote LLM or controller                              | The Core, which drives the cybri client: one program that is a command line and an MCP server | The agent's side needs no new program                                                                                    |
| A queue or a task protocol                              | Cybri's protocol on fatline, which is ssh with a forced command                               | No daemon listens on a network port in the first version                                                                 |
| A command, eg `mix test`                                | A verb and its arguments (hv's decision 4)                                                    | A job runs the project's verb surface inside the project's devShell. The right to run any command stays a separate grant |
| A repository URL and a commit                           | A workspace at a revision, from a git bundle on the ssh stream                                | A worker holds no credential for a repository                                                                            |
| A worker registers its capabilities and its SOE version | The facts verb                                                                                | facts gains the SOE version                                                                                              |
| Progress, logs, and results                             | The comlog, the raw log with its seal, and a result through a lens                            | A result fits a budget and says what it left out                                                                         |
| A job ID, and an idempotency key                        | The request id of submit: the same request id gives the same job                              | A second run takes the place of the first                                                                                |
| Leases                                                  | New                                                                                           | Section 5                                                                                                                |
| Jobs with external side effects                         | Verbs of the publish class                                                                    | They wait for the human's approval, and they stay out of the pool that retries                                           |
| Isolation for each job                                  | The sandbox that cywkr sets for each task                                                     | The threat model asks for this sandbox                                                                                   |
| The SOE version                                         | The flake's revision                                                                          | It is in facts and in each job's record                                                                                  |

## 3. What the spike gives, and what a pool adds

A pool takes these from the spike's steps.

| Step | What a pool takes from it                                                                                                    |
| ---- | ---------------------------------------------------------------------------------------------------------------------------- |
| 1    | A verb at a revision, in a workspace, under a bound. The raw log, the comlog, a result through a lens, and wait              |
| 2    | fatline, a workspace from a bundle on a second host, and a job that survives a closed connection and a restart of the daemon |
| 3    | The client as a command line and an MCP server, and the rule that counts an agent's cost                                     |
| 4    | Plans: a sequence, each-with-a-limit, bounds, and a fold. A pool is where each-with-a-limit runs across hosts                |
| 5    | Policy: an identity for each key, verbs by effect class, a secret by name, and a parked approval                             |

These are new for a pool.

- The SOE: one image for every worker, with a version (section 6).
- The pool's life cycle, from zero to N and back to zero (section 4).
- A way for the client and a new worker to find each other and to prove who they are (section 4, and questions 2 and 3).
- Leases, and one result for each job id (section 5).
- A durable store, because a worker is removed with its disk (section 7).
- Caches for a worker that starts empty (section 7).
- Controls for a machine in a cloud: the machine's own credentials, and its network (section 8).
- The machines' cost in worker-hours, beside the agent's cost in tokens (package 82a5).

## 4. The pool's life cycle

This is the note's section "Worker lifecycle on AWS" in Cybri's terms.

1. An image exists for the SOE version. The flake built it, on a host of the worker's architecture.
2. The agent starts a session. The client prints the pool's target and its size, and then it sets the pool to N.
3. Each worker boots, and cybrid starts as a system service. The site's facts reach the worker at its start: the agents' public keys, and the names of the stores.
4. The client finds each worker and proves the worker's identity (questions 2 and 3). It asks for facts, and it takes a worker only when the SOE version is the expected one.
5. The agent submits a plan. Each task of the plan goes to a worker under a lease.
6. On the worker, the tree arrives as a bundle, and cybrid makes a workspace at the revision. The verb runs inside the devShell of the workspace's own flake. The logs, the comlog, the seals, and the result go to the store. Then the workspace is removed.
7. The agent ends the session. The client places no more work, waits for the running jobs inside a bound, and sets the pool to zero. It reduces the size that the pool wants. It does not stop a machine by hand, because the pool then starts another.
8. Two backstops hold when a session ends badly: a time limit that returns the pool to zero, and a hard maximum on its size. Both are in the cloud account, where no agent's key can change them.

A person or a session sets the pool's size. Nothing changes the size by load. The spike's design says to build no autoscaling, no fairness, and no tenants (its section 11), and this thread keeps that.

## 5. A lost worker

Any worker can stop in the middle of a job. Spot capacity makes that a normal event, and the cloud's warning can come late or never (the note's section "On-Demand versus Spot").

- A job is leased to a worker for a bounded time. The worker's heartbeat renews the lease.
- When a lease ends, the job goes to another worker.
- A job is done only when its record is in the store. The record is under the job id, so a second run takes the place of the first.
- A verb of the publish class never runs in the pool that retries. It runs once, outside the pool, after the human's approval.
- A plan's fold counts each job once.

Cybri's design has two parts of this already: submit can be repeated safely under one request id, and a job never depends on its connection (the spike's design, sections 5 and 8). The lease itself is new. hv ruled where the queue and the leases live: in the client now, and in a manager later (questions 2 and 3).

## 6. The SOE in three layers

The note keeps three layers apart, because they change at different rates (its section "Three layers"). This thread keeps them.

- **Worker layer.** One NixOS module. It runs cybrid as a system service under an account of its own. It also holds the agents' keys in a file that no task can write, sshd with the forced command, the firewall, and the Nix settings. cybrid and cywkr come from a Nix package of Cybri's own tree, so the note's `daemon/` directory is `native/rust` here (packages d9ae and 2bc7).
- **Target layer.** A small module for each platform: the first cloud now, and a dedicated host later (packages 55ba and 4807).
- **Project layer.** Each repository's own flake defines a devShell with its toolchain. A worker takes it from the binary cache when a job needs it. The image holds no project's toolchain (package 8936).

Four points go beyond the note.

1. **The verb surface travels with the tree.** A project that uses Devbin carries its verbs in its own tree, so the bundle brings them to the worker. The devShell holds what those verbs call. For Cybri that is at least bash, git, the Rust toolchain with clippy and rustfmt, and cargo-deny. The devShell's own proof finds the rest (package 8936).
2. **No repository URL.** The note's job runs `nix develop` against a repository URL at a commit. Here the devShell comes from the flake in the workspace, which cybrid made from the bundle at the revision. A worker then needs no credential for a repository.
3. **The SOE version is the flake's revision.** cybrid reads it from the image and returns it in facts (package 081d). An image from a tree with changes that are not committed has no version, and a pool refuses it.
4. **An image is never changed after its build.** A new SOE is a new image, and the pool takes it at its next start (the note's "Rebuild, don't repair").

Cybri's tree pins no Rust toolchain (hv's decisions 20 and 23). A flake's lock file fixes every input, so the image's build of cybrid uses the Rust that the lock gives. hv ruled that this is in line with the rule, for images and devShells only (question 8).

## 7. The store and the caches

**The store.** A worker's disk goes with the worker. A job's record goes to a durable store before the job counts as done (package e682). The record is the raw logs, the comlog, the seals, the result, and the declared artefacts. In the spike, the raw logs stay on the host, whole and sealed. In a pool, the store holds them, and the logs verb reads them there after the worker is gone. A worker's own role can write one job's part of the store and nothing else.

**The caches.** A pool that goes from zero to N starts every worker empty. The note calls this the main hidden cost of the elastic design, and it puts a remote cache in the first phase (its section "Assumptions worth challenging"). Three caches follow (package 177c):

- a binary cache for the closure of each devShell, built once when a lock file changes;
- a compiler cache for Rust;
- a cache of a project's dependencies, keyed on its lock file and on the SOE version.

A job is not trusted. A cache that every job can write lets one job change what a later job takes. hv ruled that only a job at a revision of a protected branch writes a shared cache (question 5).

The spike's design says that workers that live long and keep their caches suit our suites better than fresh machines (its section 11). The note agrees for a pool that runs most of the day. So the plan measures a cold run against a warm run first (package 177c). It keeps the dedicated host with warm caches as the step past break-even (package 4807). The note's section "What Nix does not solve" lists what Nix does not cache.

## 8. Security

The daemon runs commands that a model chose, so the note says to design as if a job is hostile. The threat model of the spike says the same of the code that a task runs. This table sets the note's controls against the threat model's needs and threats.

| The note's control                                                                     | The threat model                                                                               | Where it lives                                                                                                   | Package    |
| -------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | ---------- |
| The daemon runs as a user with no privilege                                            | An account for cybrid that is not the human's (T2, T3). A worker has no human's account at all | The worker layer                                                                                                 | 2bc7       |
| Isolation for each job on a worker                                                     | A sandbox that cywkr sets for each task (T3, T4, T6)                                           | cywkr                                                                                                            | 42ac       |
| The forced command, which the note does not name                                       | The agents' keys in a file that no task can write (T2)                                         | The worker layer: a file of root's, filled at the worker's start                                                 | 2bc7       |
| An egress allowlist                                                                    | A network rule in each grant (T4)                                                              | The grant, and the host's firewall                                                                               | 42ac       |
| No secrets on workers                                                                  | T4, and the rule that secrets go by name                                                       | Policy. The bundle removes the need for a repository credential, and a verb that publishes runs outside the pool | 004a       |
| The machine's credentials: the least rights, and the metadata service closed to a task | New for a pool                                                                                 | The target layer for the role, and the host's firewall for the service                                           | 55ba, 42ac |
| Rebuild, do not repair                                                                 | T3: a change that a task makes to a worker ends when the worker is removed                     | The target layer                                                                                                 | 55ba       |

Two needs of the threat model have no control in the note, and they stay as the spike's design has them: limits for each job (T7), and the identity of each request from the ssh key (T1, T10).

A pool adds threats that the first draft of the threat model does not name. These are candidates for cc's next draft (package 42ac).

- **The machine's credentials.** Any process on a cloud machine can ask the metadata service for the role's credentials. What closes it: the role holds the minimum, and the host's firewall lets cybrid's account alone reach the service. The note says that this point came from general knowledge and was not checked again (its section "Security").
- **A shared cache that a task can write.** What closes it: a rule for who writes each cache (question 5).
- **The identity of a new worker.** The client sends a tree to a machine that did not exist an hour before. What closes it: the client proves that the machine is the pool's own before it sends anything (questions 2 and 3).
- **The pool's size.** The spike's design says that the reach of one misled agent grows with the hosts. What closes it: the hard maximum and the time limit are in the cloud account, and the agent's own credential can set the size only inside them.
- **A tree on a machine that hv does not own.** A workspace holds a repository's source. What closes it: disks that go with the worker, the choice of account and region, and hv's rule for which repositories may go to the pool (question 6).

## 9. What the devvm project learned

The devvm project built a developer image: a Linux system image for a person's laptop, made with a container tool on a Mac and on a hosted Linux runner. It had checks inside the image, a manifest, an update command, and a release chain. It did not use Nix. These points bear on a worker image and a pool.

1. **Tool versions floated at build time.** The build took the newest release of each tool, and a version check after the build was the only pin. Each release then needed a procedure by hand to find what a build would take. Here: the flake's lock file fixes every input before a build, and the SOE version comes from the flake's revision.
2. **An image for a second architecture could not be built under emulation.** The guest system's tar failed there, and that build moved to a hosted runner of the same architecture as the image. Here: each image is built on a host of its own architecture (question 7).
3. **Two hosts' compression tools gave different bytes for one input.** A file that an update checked by hash was then made on one host only, and the second host took it and checked it. Here: an artefact that a hash names is made once, by one definition.
4. **The build ran checks inside the image and refused to export on a failure.** The checks looked for what must not ship: an account left from the build, a password hash, a key or a token, and a machine identity. Here: the image's build runs the same kind of check and stops on a failure (package 2bc7).
5. **Each image carried a manifest of what it held, and a release compared it with the last one.** A change that nobody expected stopped the release. A list of what the build adds was not enough, because the base system held tools that nobody had listed. Here: the SOE says what it is from inside the built image, and cybrid reports it in facts. A new SOE is compared with the last before a pool takes it.
6. **The update path was a large part of the work.** The image had to carry installed machines to each new release. Every update ran the old release's code, and each release rehearsed the update from the last one. A version rule marked a release that needed a new install. Here: a worker is never updated, so none of that exists. A new SOE is a new image.
7. **Language toolchains were in the image, and the next release planned to take their environment out.** Here: the project layer does this from the start.
8. **A presence check passed for a tool that the image did not have.** The host's program path had reached the guest. Here: a job's tools come only from the project's devShell, with no other program path (package 8936).
9. **A test stand-in that was kinder than the real tool hid a defect.** The rule that followed: prove a thing by one run as its user runs it, and make a stand-in refuse where the real tool refuses. Here: the VM proof runs the real cybrid, and the stand-in for the cloud in package 70b3 refuses as the real one does.
10. **Site facts stayed out of the image's repository.** The build read them at one pinned commit and checked them by hash, and a release named the hash and never the values. Here: the pool's site facts stay out of this public tree and out of the generic image, and they reach a worker at its start.
11. **Every outward step had a dry run and waited for hv's word.** One tool's default target was a public service, so a wrong target was possible and could not be undone. Here: a step that starts machines, registers an image, or writes to a store prints its target first and proves it by a read.
12. **The image build took the heavy lane of hv's main machine.** Here: images are built off hv's own hosts.
13. **Hosted machines failed at a small base rate with no fault in the work.** Here: the lease and the bound end a stuck worker's job, and one lost worker is not a finding.
14. **A red stopped the chain, and its evidence stayed as the red left it.** Here: a failed job's logs are in the store before the worker is removed (package e682).

## 10. The work packages

No package starts before hv's go. The order below is by need.

| Order | Package                                                                              | Size | Owner                      | Needs from the spike                      | Needs from this thread, or from hv           |
| ----- | ------------------------------------------------------------------------------------ | ---- | -------------------------- | ----------------------------------------- | -------------------------------------------- |
| 1     | 8936 Project layer: devShells for the first repositories, and the measure of a build | S    | dc                         | Nothing                                   | Question 9                                   |
| 2     | d9ae cybri, cybrid, and cywkr as Nix packages                                        | S    | dc                         | Steps 1 and 2 on main                     | Questions 1, 7, and 8                        |
| 3     | 081d The SOE version in facts and in each job's record                               | S    | cc and ic                  | Step 1, and the model and wire unit       | Nothing                                      |
| 4     | 2bc7 Worker layer: one NixOS module, proven by one real job in a local VM            | M    | dc, with cc                | Steps 2 and 5                             | d9ae, 081d, and question 4                   |
| 5     | 42ac Security on a worker                                                            | M    | cc                         | Step 5, and the threat model's next draft | 2bc7                                         |
| 6     | 55ba Target layer: the machine image, and a pool from zero to a hard maximum         | M    | dc                         | Nothing more                              | 2bc7, and questions 6 and 7                  |
| 7     | 70b3 The pool in the client: start it, find its workers, and end it                  | M    | ic, with cc                | Step 3                                    | 55ba, and questions 2 and 3                  |
| 8     | 004a Leases: a lost worker loses no job                                              | M    | cc                         | Steps 4 and 5                             | 70b3, and questions 2 and 3                  |
| 9     | e682 Durable results: a job's record leaves the worker                               | M    | cc and dc                  | Step 1                                    | 55ba                                         |
| 10    | 177c Caches, cold against warm                                                       | M    | dc                         | Nothing more                              | 8936, 55ba, and question 5                   |
| 11    | 82a5 Spot workers, and the cost of a successful run                                  | M    | dc, and vc for hv's choice | The counting rule of step 3               | 004a, e682, and 177c                         |
| 12    | 4807 A dedicated host with microVM guests                                            | L    | dc                         | Nothing more                              | 82a5's record past break-even, and hv's word |

Some packages can run at the same time: d9ae with 081d, 42ac with 55ba, and 70b3 with e682 and 177c. Package 8936 needs nothing from the spike, so it is the first that can start after hv's go.

hv ruled on every question at the review (section 11). Two needs from hv remain, and both are for package 55ba: the pool's four limits, and the choice of the pool's architecture from the prices.

The note's validation plan maps to the packages in this way.

| The note's step        | Packages here                           |
| ---------------------- | --------------------------------------- |
| 1                      | 8936                                    |
| 2                      | d9ae, 081d, and 2bc7                    |
| 3                      | 55ba, 70b3, 004a, and e682              |
| 4                      | 004a, and the thread's criterion AC-0.4 |
| 5                      | 177c                                    |
| 6                      | 82a5                                    |
| 7                      | 82a5, and the thread's criterion AC-0.5 |
| 8                      | 4807                                    |
| Its section "Security" | 42ac                                    |

The note's step 3 is four packages here. The note assumed a stub daemon and a controller that has leases. Cybri has no pool, no lease, and no store yet. The note's plan has sizes S, M, M, S, M, S, S, and L. This plan has three S, eight M, and one L.

## 11. Questions for hv

hv ruled on each question on 2026-11-27, at the review in vc's window (hv's decision 28). Each question names the package that waited for it, and its ruling is its last line.

**Question 1. Where does the flake live?** Package d9ae waits for it.

- A. In Cybri's tree, in `native/nix`, beside `native/rust`. One repository and one revision name the daemon's source and the SOE. It keeps hv's rule that build files stay out of the root (decision 20). Cost: dc must first check that a flake in a subdirectory can read `native/rust` with the Nix version that the lock fixes. Who: dc.
- B. In Cybri's tree, at the root. Nix's tools find a flake at the root with no extra argument. Cost: build files are at the root again (`flake.nix` and `flake.lock`). Who: dc.
- C. In a repository of its own, as the note's layout shows, with Cybri as an input. It fits if the pool later serves more than Cybri. Cost: two repositories and two revisions, and each change to cybrid needs a lock update there. Who: hv makes the repository, and dc fills it.

**Ruled: A.** The flake lives in Cybri's tree, in `native/nix`.

**Questions 2 and 3. Who dials whom, and where do the queue and the leases live?** They interact, so they are one decision. Packages 70b3 and 004a wait for it.

- A. The client dials each worker over ssh, as in the spike. The client holds the queue and the leases for the life of a session, and it learns the workers' addresses from the cloud's API. It adds no service. Cost: each worker needs an address that the client can reach, and the client must prove a new worker's host key. Placement stops when the client stops. Jobs that run still finish, and their results wait in the store. Who: ic and cc.
- B. Each worker dials a cybrid in manager mode at one fixed address, and that manager holds the queue and the leases. The agent then talks to one address for the whole pool (the spike's design, section 4). Cost: manager mode is M to L by the spike's design. It needs a host that stays up, and a way in from a worker, which the first version of the transport does not have. Who: cc and ic.
- C. A queue service of the cloud holds the jobs, as the note's section "Choosing the execution layer" lists. Cost: a vendor's service is in the protocol's path. The result contract and the fold stay Cybri's, so the service carries little. The note says to start with the daemon alone. Who: dc and cc.
- D. A now, and B when a measure shows that one client cannot hold the pool. The spike's design says that manager mode is not needed while the hosts are few.

**Ruled: D.** The client dials now, and a manager comes later. For A, dc checks two candidate ways to prove a new worker. In one, the cloud's API returns what the machine printed at its start, with its host key. In the other, the cloud's own session service carries the connection.

**Question 4. Who installs cybrid on a worker?** hv's decision 7 says that Molt installs cybrid on each host, and decision 16 holds that until the spike's go. Package 2bc7 waits for it.

- A. Molt installs cybrid on hv's own hosts. On a worker, the image is the installer, and Molt is not on a worker. Cost: there are two ways to install one program, so facts must show the same version from both. Who: dc.
- B. A worker also runs Molt for its accounts, so that a worker matches one of hv's hosts. Cost: a second configuration system on a machine that no person uses, and a larger image. Who: dc.

**Ruled: A.** On a worker, the image installs cybrid.

**Question 5. Who writes the shared caches?** Package 177c waits for it.

- A. A job at a revision of a protected branch writes, and every other job reads. Cost: the first run of a branch's new dependencies is cold, and the policy must know which revisions are trusted. Who: cc for the rule, and dc for the caches.
- B. Every job writes. It is the fastest. Cost: one bad or hostile job can change what later jobs take, and no result shows it. Who: dc.
- C. Each branch has a cache scope of its own, and it reads from the protected branch's scope when its own has no entry. Cost: more storage, and a more complex key. Who: dc.

**Ruled: A.** The binary cache for devShells takes writes only from the build that runs when a lock file changes, as the note says.

**Question 6. The cloud account, the region, the limits, and the repositories that may go to the pool.** Package 55ba waits for it. The note recommends one vendor and its London region, with a minimum of zero and a bounded maximum (its section "Recommendation").

- A. A new account for the pool alone. Its bill and its limits stand apart. Cost: one more account to keep. Who: hv.
- B. An account that hv has, with a budget by tag. Cost: the pool's rights sit beside what the account already holds. Who: hv.

With either, hv sets these limits:

- the pool's maximum size;
- the longest session;
- a budget for each month, with an alarm;
- the repositories whose trees may go to machines in that account.

dc writes the pool's definition against those limits. No agent's credential can change a limit.

**Ruled: A.** A new account holds the pool alone. hv sets the four limits when package 55ba is near.

**Question 7. Which architecture is a worker?** Packages d9ae and 55ba wait for it. The note's sketch is x86_64. The spike's Linux host is ARM64, and so are hv's Macs. The devvm project could not build an image for a second architecture under emulation (section 9, point 2).

- A. x86_64 workers, as the note's reference worker. The image and the binaries build on an x86_64 Linux host: a hosted runner, or a builder machine in the pool's account. Cost: none of the spike's hosts can build or test the image, so the VM proof of package 2bc7 needs such a host too. Who: dc.
- B. ARM64 workers. The image and its VM test can run on the spike's Linux host. Cost: the note has no price and no speed for ARM64 machines, so its arithmetic must be done again, and Spot capacity can differ. The spike's Linux host is a VM itself, so dc must check that it runs a guest at a useful speed. Who: dc.
- C. Both, from one flake. Cost: twice the image builds and twice the cache entries. Who: dc.
- D. Both systems in the flake from the start, and one image first. The first image is ARM64, because the spike's Linux host can build and test it. hv chooses the pool's architecture when package 55ba has prices for both. Cost: no x86_64 image is proven before that. Who: dc, and hv for the choice. vc added this option at the review.

**Ruled: D.** The choice of the pool's architecture still rests on prices that the note does not have, and on what hv's projects must be proven on. A test that must pass on x86_64 Linux needs an x86_64 worker.

**Question 8. Is a toolchain version in the flake's lock file in line with "no toolchain pin"?** Package d9ae waits for it.

- A. Yes. The lock file is the one place where a version is fixed, for images and devShells only. hv's hosts stay as decisions 20 and 23 say. Cost: the Rust in the locked package set can be older than the fleet's. If Cybri needs a newer one, the flake takes a toolchain as an input. Who: dc.
- B. No. The binaries are built outside Nix with the fleet's toolchain, and the image takes them as files. Cost: one definition no longer builds the image from source, and the SOE version no longer names the daemon's source. Who: dc.

**Ruled: A.** The lock file may fix a Rust version, for images and devShells only.

**Question 9. Which repositories are first?** Package 8936 waits for it. The note asks for one or two real repositories for the first measure (its section "Validation plan", step 1). Cybri's own is one. Two public candidates are Intent, as a large Rust build, and Devbin, whose suites are the spike's evidence. A devShell in another project's repository is that project's work, so hv names the projects and tells their teams.

**Ruled:** the first repositories are Cybri, Intent, and Devbin. Cybri's devShell is dc's work, and the devShells of Intent and Devbin are their own teams' work.

**Question 10. Who owns a worker's lanes?** No package waits for it. vc holds the same question for hv's own hosts until the spike's go: cybrid, or the Desk. A worker has no Desk, because no other session shares the machine. So this design assumes that cybrid owns admission on a worker, by the worker's facts.

**Ruled:** the assumption stands for workers. The question for hv's own hosts stays open until the spike's go.

**Question 11. What does this thread take from the devvm project?** hv said to use the work that built the devvm. This file reads that as its learnings (section 9), and vc added this question at its review. No package waits for it, and it shapes packages 2bc7 and 55ba.

- A. The learnings only. The worker image is new, from the flake, and nothing moves between the two projects. Cost: the checks inside the image and the manifest are written again here. Who: dc.
- B. The learnings, and the devvm's code for the checks inside the image and for the manifest, copied into Cybri's tree. Cost: hv says if that code can be public under MIT, and a copy can then differ from its source. Who: hv for the word, and dc for the copy.
- C. One SOE for both. The devvm becomes one more target of the same flake, so a person's developer image and a worker hold the same environment. Cost: the devvm's update path and its users' needs come into this thread, and the devvm project's team does part of the work. Who: hv, the devvm project's team, and dc.

**Ruled: A.** The thread takes the learnings only, and nothing moves between the two projects.

## 12. Limits

- A person or a session sets the pool's size. Nothing sets it by load. There is no fairness and there are no tenants.
- A worker has no GPU and runs no inference and no training (the note's section "Purpose and requirements").
- No verb that publishes or deploys runs on a worker.
- There is no macOS worker. The note says that the worker and host layers are for Linux only. Signing, notarising, and simulator runs stay on hv's Macs.
- Nix covers environments and machines. The applications are not Nix packages at first (the note's section "The sceptic's case"). cybrid is the one exception, because the image must hold it.
- Prices, sizes, and the break-even are in the note. The note says to check live prices before any commitment.

## 13. Sources

- hv's research note: `docs/research/agentic-build-swarm.md`.
- The build spike's design and its threat model: `design.md` and `threat-model.md` of ST1d6c2e2.
- hv's decisions 4, 7, 16, 20, 23, and 28, on hv's board. Decision 28 holds the rulings of the review.
- The devvm project's own records, which are outside this tree.
