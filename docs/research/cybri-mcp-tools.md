# The MCP tools of `cybri mcp`: a proposal for hv's review

Date: 28 November 2026. Changed on 29 November 2026 for unit 9a3c, after the Socratic pass on the architecture (hv's decisions 60 and 61): `cybri_wait` gives the end of each job that has ended, and `cybri_submit` refuses a run that leaves its lens out and counts the tasks that end on their exit code alone. Changed again on 29 November 2026 for unit 6afe (hv's choice A, vc decision 388): `cybri_submit` takes `revisions`, so one work runs at several commits on one host, one job for each. Changed again on 29 November 2026 for unit d81b (hv's choice A, Cybri decision 74): `cybri_logs` gives a window of the log, its last lines by default, and takes `from`, `lines`, and a budget of at most 40960 bytes. Changed on 29 November 2026 for the host bank (ST1d6c2e2/81f8, hv's decisions 89 to 91): `cybri_submit` gives the host's answer as it came, with no count of the client's own, and `cybri_config` is new. The same change moves the cut of `cybri_logs`'s window from the client to the host.

ic wrote this proposal for unit a5eb of the build spike (ST1d6c2e2), and no code is written yet. hv reviews how a Claude instructs a cybrid (question 1 of [the note on the agent's contract](agent-contract-logs-and-views.md)), and a5eb's code waits for hv's word. cc says what each tool means, and ic says its shape.

## The rules of the list

- `cybri mcp` is a stdio MCP server in the cybri binary (hv's decision 22). One server serves every host that the client's list names, so a second host adds no tool to a Claude's context.
- Each tool but `cybri_wait` and `cybri_logs` is one method of the facade. The method's params are its arguments, and the method's result is its answer, in the protocol's shape. `cybri_wait` takes the params of `wait` and a `budget`. Its answer is the end of each job that has ended, which the client makes with `fatline::end` from a wait, a status, and a result on one connection, and the command line's `wait` gives the same end. `cybri_logs` takes the params of `logs`, with `from` in the place of the wire's `window`, and a `budget`. Its answer is the host's window of the log, which `fatline::window` asks for in one call of `logs`, and the command line's `logs` gives the same window. So the command line and the MCP server still take the same thing, and one test can drive both.
- A method that an agent can call is a tool. The human's approvals are never tools (design section 20). `hello` is the server's own work, and so are the tree methods: see "The tree" below.
- Each answer is the method's result as one JSON object, in the tool result's text and in its structured content. A refusal is a tool error, with the error object: its kind, its message, its next step, and its detail. So the Claude reads what to do next.
- Text from a run keeps its mark as untrusted (`{"untrusted": "..."}`), as on the wire, so a Claude can tell the run's words from the host's. The lines of a failure in a wait's end keep the mark too.
- A tool that takes a budget has the protocol's default, 2048 bytes, which is also the smallest budget. A Claude asks for more only when it needs more. `cybri_wait`'s default is 2048 bytes for each job that it names, at most the largest budget, so the part of each job's end that is never cut has room. `cybri_logs`'s default is 16384 bytes, and its largest is 40960, so that one answer stays under Claude Code's cap on an MCP answer: in the measure batch's run 3, claude refused answers of 64,959 and 85,900 characters (from d81b).
- The tool calls of one API call share the cap of `cybri_wait`'s bound, 240 s. A call that starts at most 0.5 s after the server's last answer is a part of that answer's batch, and a wait in a batch waits at most the cap less the time since the batch's first call started (from 9a3c, hv's decision 62).
- Each tool's description is one or two sentences, because each Claude session carries every description in its context, and step 3 of the spike counts those tokens too.

## The tools

| Tool           | Arguments                                                                                     | Answer                                                                                                                                                                                                                                                    | Budget                          |
| -------------- | --------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------- |
| `cybri_facts`  | `host`                                                                                        | The host: its name, the system, cores, memory, load, disks, lanes, and tool versions                                                                                                                                                                      | none: facts are small           |
| `cybri_config` | `host` | The host's policy in effect for the agent, with names only: its ceiling, its secrets' names, the lanes, and each project of its grant with each verb's class, wait, lens, secrets, and arguments, and whether devbin-seal can apply to the project | none |
| `cybri_submit` | `host`, `request` (an id that the Claude chooses, so that a retry gives the same job), `work`, and `revisions` (1 to 32 commits for the one work, one job for each, with the work's `workspace.rev` left out; the request id then has at most 47 bytes) | The host's answer as it came: `job`, `lenses` (each step's lens as the host filled it), `exit_only_tasks` (the count of the job's tasks that end on their exit code alone), and `parked`; with the digest and the size of a bundle that the tool sent for the work; with `revisions`, `jobs`, one row for each revision in order (its host's answer, its refusal, `failed`, or `not_sent`) | none |
| `cybri_wait`   | `host`, `jobs`, `until` (`any` or `all`), `bound_s`, `budget`                                 | Each job and its state, whether the bound passed first, and the end of each job that has ended: its verdict, tally, and test counts, then its reasons and its failures with their lines, then a row for each task, cut to the budget, with "shown X of Y" | default 2048 bytes for each job |
| `cybri_status` | `host`, `job`, `budget`                                                                       | Each task of the job and where it stands, with the seal of a devbin-seal task, cut to the budget, with "shown X of Y"                                                                                                                                                                          | default 2048 bytes              |
| `cybri_result` | `host`, `job`, `budget`                                                                       | The verdict and what it rests on: counts, the first failures that fit, and what was left out                                                                                                                                                              | default 2048 bytes              |
| `cybri_logs`   | `host`, `job`, `task`, `stream` (`stdout` or `stderr`), `lens`, `from` (`end` or `start`), `lines` (a count from 1), `budget` (at most 40960) | The last lines of one stream through a lens that fit the budget, or the first with `from` `start`, as the host cuts them, with "shown X of Y", `first_line` (the number of the first line shown), and, with no lens, `bytes_before` (the bytes of the log before it) | default 16384 bytes |
| `cybri_cancel` | `host`, `job`                                                                                 | The job's state after the cancel is on disk                                                                                                                                                                                                               | none                            |

## The host

AC-a5eb5e67.1 covers steps 1 and 2, so one Claude reaches two hosts, and hv's target is a pool of N workers. A server for each host would put each tool in the Claude's context once for each host. So the proposal is one server, and a `host` argument on each tool.

- The client keeps its own list of hosts, in a file that the human writes: each host's name, its endpoint, and which of the agent's keys the client offers there. An endpoint is the local socket, or an ssh destination with the agent's key and the known hosts file, as fatline's client takes them.
- The list gives no right. It says which hosts a Claude can reach, and how. The host's policy alone decides what an identity may do, because cybrid is the one arbiter on its host, and a grant on the client's side would be a second home for the same rule. A host's refusal is final, and the list never widens it (cc's meaning).
- No tool changes the list, so a Claude cannot add a host.
- `cybri mcp` reads the list when it starts, and each tool's schema gives `host` as one of the list's names. So a Claude sees the names in the schema, and no call is needed to learn them.
- A Claude can only name a host of the list. It cannot give an endpoint, a path, or a key, so the list is the whole of what it can reach.
- With one host in the list, `host` is that host by default.
- Cost: XS for ic: the list's shape and the argument.

## The tree

A Claude cannot send a bundle's chunks: that is binary data, and many calls. The protocol's next step for `rev_missing` is to send the revision with `tree.put` and then to submit again. So the proposal is that `cybri_submit` does that step itself.

- When the host refuses a submit with `rev_missing`, the server asks the host with `tree.have` which revisions it holds, makes a git bundle of the missing commits from the client's own clone of the project, sends it with `tree.put` in chunks, and submits again, once.
- The client's list names the local clone of each project, so the Claude names no path.
- The work names its revision, so the commits that the revision needs are a part of that submit, and not a second act (cc's meaning). Five limits hold:
  - the bundle holds only commits reachable from the work's revision, from the project's clone that the list names;
  - it goes only to a host whose answer was `rev_missing` for that project, so a `repo_unknown` sends nothing;
  - the tool sends it once for each submit;
  - a revision that the clone does not hold as a commit is refused, and the tool makes no commit;
  - the tool's answer says that it sent a bundle, with its digest and its size, so no transfer is silent.
- The Claude sees only the submit's answer, or a refusal: the host's, or the transfer's, with its next step.
- Cost: S for ic: the bundle, the chunks, and one retry, over fatline's client, which part 2 of 4078 has.
- The other choice is one tool, `cybri_push`, which the Claude calls after a `rev_missing`. It costs one more tool in each context and two more calls for each push, so ic does not propose it.

## Points for hv

1. `cybri_wait`'s bound and the MCP client's own time limit. A tool call that waits longer than the Claude's client allows fails on the client's side. So the server caps `bound_s` below that limit, and a Claude waits again for a longer job. ic proposes a cap of 50 s in the spike, and the measure says if it is right.
2. The `work` argument of `cybri_submit` is the protocol's whole work: a workspace (a project at a commit), a lane, a bound, and the steps. For step 3, a Claude writes it from a project's verbs. A smaller tool, eg `cybri_run` with one verb and its arguments, is a later choice, if the measure shows that a whole work costs too many tokens.
3. Where the server is registered for the Claude of the measure is a question that vc holds for hv.

## What a5eb's criteria then claim

AC-a5eb5e67.1 stays as it is: one Claude runs steps 1 and 2 through the tools, with no script. A test of the server drives each tool through the fake of the facade, as the command line's tests do, and checks the arguments, the answer, and a refusal as a tool error.
