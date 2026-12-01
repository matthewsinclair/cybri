# Cybri threat model: fourth draft

The fourth draft for the build spike (ST1d6c2e2), by cc. It records hv's answers on step 5's design (hv's decision 91): where the approval's key lives, and how a secret reaches a task. hv's decision 90 puts step 5 in the host bank, beside the readers of output, so one install brings both. T9 now says that a seal line is the project's own report (devbin-cc's F4), and T7 and T13 name the host bank's units that close part of each. hv's decisions 94 and 95 then corrected the approval: the first form of this draft said that the host refuses a grant from the local socket, which the code did not do. With the host bank on main, what it built takes the place of the plan in T7, T8, T9, T13, the controls, and step 5's design, and hv's decision 96 lets the approver's key have a passphrase. The third draft brought three places up to date, and hv read it before step 5 (hv's decision 7, AC-0.4). It answers one question for hv: does the product need an account of its own (hv's decision 16)?

## The answer

Yes, for the product. A task must not run with the rights of the account that holds the agents' keys, cybrid's own files, and the human's files. For the spike on kovacs, hv accepted that limit (decision 16). The setup on gyges for the test on two workers was in hv's own account too (decision 72), until G7 removed it (decision 85). The product needs three things:

1. An account for cybrid that is not the human's.
2. A sandbox for each task, which cywkr sets before it becomes the task's program.
3. The agents' keys in a file that no task can write.

The rest of this draft gives the reasons and the options.

## What is at stake

- A1. The host's account and what it holds: ssh keys and `authorized_keys`, git and registry credentials, and the human's files.
- A2. cybrid itself: its binaries, its unit file, its socket, and its state (the job directories, the comlogs, and the seals).
- A3. The truth of a result: a verdict, its counts, its logs, and its comlog. A proof is worth only as much as these.
- A4. The repositories and their workspaces.
- A5. The secrets that a grant names, from step 5 in the host bank.

## Who acts

- The Core: an agent far away. It sends verbs through fatline, which is ssh with one key for each agent identity and a forced command on each key.
- The code that a task runs: the repository's code at a rev, with its tests and its dependencies. Cybri runs that code, so Cybri treats it as untrusted.
- hv: writes each host's policy. No verb of the protocol changes the policy.
- Others on the network: they see only ssh.

## The boundaries

- B1. The Core to cybrid: ssh, then the forced command, then cybrid's local socket.
- B2. cybrid to cymgr to cywkr to the program: authority only narrows on the way down. cybrid admits a work only within the caller's grant in the host's policy (`Policy::decide`), cymgr runs only the spec that cybrid writes for the job, and cywkr runs only its task's program, with that task's variables and secrets.
- B3. A task's output on its way back to the Core: the output is data, never an instruction.

## The threats, and where the spike stands

- T1. A task opens cybrid's socket and claims any identity.
  - Today: a task runs as cybrid's own user. The socket's modes (0600, in a directory of 0700) stop only other users.
  - What closes it: tasks run as a user that cannot open the socket, and each request's identity comes from the ssh key's forced command, never from the client.
- T2. A task changes `authorized_keys`, to keep its access or to remove a forced command.
  - Today: a task can do this on kovacs (decision 16), as it could on gyges until G7 (decisions 72 and 85). On each host, the agent's key line is at the end of the account's own `authorized_keys`, which a task can write. The forced command stops only an honest client.
  - What closes it: the agents' keys in a file that only root or the human can write (sshd's `AuthorizedKeysFile`), and tasks under another user or in a sandbox.
- T3. A task changes cybrid's binaries, its unit file, or a job's directory, to change a later verdict or another job's record.
  - Today: a task can do this on kovacs, as it could on gyges until G7, because it runs as cybrid's own user.
  - What closes it: cybrid's files belong to a user that the tasks are not, and a sandbox lets a task write only its workspace, its tmp, and declared caches.
- T4. A task reads the account's secrets, eg ssh keys or tokens, and sends them out on the network.
  - Today: a task can do this on kovacs, as it could on gyges until G7. It has the files of hv's account and the whole network.
  - What closes it: another user or a sandbox for files, and a network rule in each grant (no network, or a list of hosts).
- T5. A task leaves its process group, eg by `setsid`, and outlives its job.
  - Today: on macOS, cymgr's kill of the group does not reach it. rhadamanth runs macOS, and so did gyges, the second worker of the test on two workers. On a Linux host whose policy sets `jobs_run_in` to `systemd_user`, as kovacs's does, each job runs in a transient systemd unit of its own, and a stop of the unit kills its whole cgroup (cc's choice for step 2). The default, `session`, gives no unit.
  - What closes it: the unit on Linux. On macOS, a user of its own for the tasks, whose processes cybrid can find and kill.
- T6. A set-user-ID program in a task's group does not get cymgr's signals (EPERM), so it outlives the task.
  - Today: this can happen.
  - What closes it: a sandbox that does not let a task gain privileges (on Linux, `no_new_privs`).
- T7. A task uses up the host: the disk, the memory, the processes, or the CPU.
  - Today: a task has a bound in time. On such a host, a lane of the policy can also have a memory limit: each job's unit gets MemoryMax at its lane's limit, which kovacs's systemd applies to a user unit (kovacs-sysadm's read of 2026-11-29), and a task that the limit ends gets the reason `memory_limit`.
  - What closes it: the unit's limits on Linux (MemoryMax, TasksMax, CPUQuota), resource limits that cywkr sets on both systems, and a disk check at admission, which is not built (today `disk_low` guards only the first chunk of a send).
- T8. A task's output carries instructions to the Core (prompt injection), or control sequences.
  - Today: text from a run is marked `Untrusted`, and its control and invisible characters are removed. A verdict rests on counts and exit codes, not on text.
  - What closes it: the Core treats `Untrusted` text as data. A wait or a result shows counts first, and then the lines of each failure, cut to a budget and marked as untrusted text: the lines that its lens gives, or the last lines of its stderr and stdout when its run has no lens. So a result can carry the end of a raw log, and more of a raw log reaches the model only when the agent asks for it with logs.
- T9. A task forges its own test output, eg TAP lines that say "ok".
  - Today: the verdict rests on what the runner wrote. A seal proves only that the log did not change after the task ended. The seal lens reads devbin's seal lines, and the same holds for it: the line is the project's own report, and a tool that writes to the same stdout can print a line with its prefix (devbin-cc's F4). So the host takes a green line as the project's word only. A line that the host cannot read makes the task Incomplete, and a red line or an exit code that is not 0 fails it.
  - What closes it: nothing in Cybri can close it. Trust in a result is trust in the repository at its rev. A proof states the rev and the work's digest, so that a reader knows what the proof rests on.
- T10. One identity reads or cancels the job of another, eg by a request id that it learns.
  - Today: each job carries the identity that submitted it, and wait, status, result, logs, and cancel give `job_unknown` to another identity, so a request id that another identity learns reaches nothing (7d44). The socket still cannot tell identities apart (T1).
  - What closes it: a request id is unique for each identity, each job carries the identity that asked for it, and status, result, logs, and cancel check that identity.
- T11. A bundle or a binary changes on its way to a host.
  - Today: dc builds the binaries on the host from a bundle that goes over ssh. `tree.put` checks that the SHA-256 of a whole bundle is its name, which the sender gives (025d).
  - What closes it: the bundle's digest is checked against the sender's. Later, Molt installs signed builds.
- T12. The client's lines reach a peer that is not a cybrid. When a key has no forced command on a host, ssh gives a login shell, and the shell reads each protocol line as a command, so a param that an agent chose can run there.
  - Today: the controls below are built (4078's part 3). The proof of step 2 showed on kovacs's sshd that a session that names `false`, on a key with no forced command, runs nothing (AC-025d49b7.5, hv's decision 33).
  - What closes it: the client names the remote command `false`, so a key with no forced command runs nothing, and the bridge takes only a session whose `SSH_ORIGINAL_COMMAND` is exactly `false`. ssh offers the agent's key alone, reads no ssh config of the user's, and checks the host's key strictly against the client's own list of known hosts, so a key that is new or changed fails closed. The hello holds nothing that an agent chose, and the client sends no second line before a whole and valid answer to hello, within a bound.
- T13. A bundle that an agent sends carries objects that harm the mirror or a later workspace, eg a tree entry named `.git`, or a pack that git cannot read. Or the transfers fill the host's disk.
  - Today: the host takes a bundle in only when the SHA-256 of its bytes is its name and the mirror holds each commit that its header needs. git fetches it with a check of each object (`fetch.fsckObjects`), into a quarantine that reads the mirror's objects, and the mirror takes the tips only from the quarantine. So a refused bundle leaves none of its bytes and none of its objects in the mirror. The host takes no ref name from a bundle (025d). A first chunk gets `disk_low` unless the free space holds the bundle, the policy's floor, and the bytes that each open transfer still needs, so transfers that are open at one time cannot each count on the same free space. A caller that holds as many open transfers as its rights allow gets `transfers_busy`, and an idle transfer goes after 10 minutes.
  - What closes it: the checks above.

## The controls in place in the spike

- Verbs only. An agent sends a verb and its arguments, never a command line, and no shell reads the arguments (a test of cymgr shows this). A task runs only the project's surface, eg `bin/devbin`, with a verb that the host's policy lists for that project. Any other verb gets `verb_unknown`, so the host has no way to run a command that is not a verb. Each argument of a task must fit its verb's shape in the policy, or the submit gets `args_refused`, which names the task by its path and echoes no argument back.
- A grant only narrows down the tree. The host refuses a project outside an identity's grant, a lane that the policy does not have, and a secret that the grant does not give, with `not_allowed`, which names what the request widens.
- Each verb of a project has an effect class in the host's policy, and each grant has a ceiling. A work with a publish verb, or with a verb above its caller's ceiling, is parked: it waits with no lane and no task until the approver grants it, as step 5's design below says. config shows the caller each verb's class, and whether a run of it waits.
- Each task runs in a process group of its own, under a bound, with an environment that holds only its project's pairs in the policy, the variables of the secrets that its verb names, and TMPDIR. When the task ends, the rest of its group gets SIGKILL, and its logs are sealed.
- Each event of a job goes to the job's comlog, and it is on disk before the next act.

## Step 5's design (hv's decision 91)

On the spike's hosts a task runs in hv's account, so it can call the local socket (T1), write `authorized_keys` (T2), and read the account's files (T4). So no design of step 5 keeps a key or a secret from a task there. The design sets what an agent can do through Cybri's own API, and cybrid's own account closes the rest in the product.

- The approval (hv's decisions 91, 94, 95, and 96). The policy names one approver identity and its public key. The host serves that identity only hello and the approvals, and over ssh its key's forced command names it. The private key lives only on hv's machine, rhadamanth. It can have a passphrase: only `cybri approvals.list` and `cybri approvals.grant` let ssh ask for it at the terminal, each other connection stays in batch mode, and no connection uses an ssh agent (hv's decision 96). Each grant carries an SSH signature by that key over the host's name, the job, and the digest of the job's work, in the namespace cybri-grant. hv's client signs the host's name that hv gives it, never a name that a host reports. cybrid refuses a grant whose digest is not the job's, or whose signature does not verify with the policy's key over its own name. approvals.list carries each parked job's whole work. hv's client computes the digest of the work that it shows, and refuses a list whose digest, repo, revision, or tasks are not those of the work. The approvals are never MCP tools.
  - Why the signature: on the local socket, cybrid takes the identity that a hello names (T1), so any process in cybrid's account, eg a task, can name the approver. The bridge's key check stops only a client over ssh.
  - What it stops: a grant by a caller that does not hold the private key, eg a task on kovacs and each agent that uses Cybri's API. A signature for one host, job, or work passes for no other. A host cannot have hv sign a work other than the one that hv's client shows.
  - What stays the host's word, which no digest or signature covers: each verb's class, the surface (the program that runs the verbs), the lane, the identity that submitted the job, and when it parked. A host that stands in can show an agent's job as one of the host's own user.
  - What it does not stop: a task on rhadamanth, which runs in the account that holds the private key. With a passphrase, the key file alone signs nothing, but such a task can still change the client or the ssh that hv runs. And a task that changes cybrid's files in its account, eg the policy's key, a binary, or a file that the check reads (T3).
  - What closes the rest: cybrid's own account in the product. The approver's key is ssh-ed25519 alone (hv's decision 103). A FIDO key that needs hv's touch needs a later change: its type in `host::approval::KEY_TYPES`, the one list of the key's types, which the install takes through cybrid's read of the policy, and cybrid's check, which would have to require the touch flag that `ssh-keygen -Y verify` only logs.
- A secret. hv writes each value by hand, in a file of its own in cybrid's state dir (mode 0600), on each host. No value goes in the tree, a policy, or a message. The policy names each secret, the variable that carries it, and the verbs that get it, and each grant names the secrets that it can use. At a task's start, cymgr hands the values to cywkr on a pipe, never in its arguments, which each user of a host can read, and cywkr puts them in the program's environment. The pipe holds at most cywkr's `SECRETS_MAX` (1 MiB) in all: cymgr refuses a longer one before the task starts, and cywkr refuses a longer input whole, so no program runs with only a part of its secrets. The host removes each value, in each encoded form that the scrubber knows, from the task's logs before any read, and it never returns a value: config names the secrets only. A value under 8 bytes or over 32 KiB, or with a NUL, is refused, because the host cannot keep a short value out of a log.
  - What it stops: a secret in a log, in an answer, or in the arguments of a process.
  - What it does not stop: a task that reads each secret's file (T4), and a task that sends a value out on the network or writes it in a form that the scrubber does not know. Two limits of the scrubber, from its build: a value that changes while its task runs is not taken out of that task's live views, and a task killed while it writes a value can leave a part of it, under 32 bytes, in its log.
  - What closes the rest: cybrid's own account, a sandbox, and a network rule in each grant (the product's needs 1, 2, and 4).

## What the product needs, in order

1. An account of its own on each host, made by Molt. cybrid and its state are in that account. The agents' keys are in a file that the tasks cannot write. (T2, T3)
2. Tasks under a second account, or in a sandbox that cywkr sets before it becomes the program: on Linux, Landlock, which needs no root, with `no_new_privs`; on macOS, a Seatbelt profile, an API that Apple marks as deprecated. A task writes only its workspace, its tmp, and declared caches. (T3, T4, T6)
3. Limits for each job: the systemd unit on Linux, and resource limits from cywkr on both systems. (T7)
4. A network rule in each grant: no network, or a list of hosts. (T4)
5. The identity of each request from the ssh key, checked at each verb. (T1, T10)

## Open points for the next draft

- Is a second account for the tasks still needed when a sandbox is in place on both systems?
- Where do the agents' keys live on a macOS host in the product? In the spike, kovacs keeps the key line in the account's own `authorized_keys` (T2), as gyges did.
- Does the product require hv's touch for each grant, and where does the approver's private key live?
