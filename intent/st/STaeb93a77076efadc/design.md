# Swarm view (STaeb93a7): design

Draft 2, by ic, accepted by vc on 2026-11-30, with cc's meaning (C1 to C5) and no new right. Design only: the code starts at package 1's slot in the next code cycle. The acceptance criteria are the thread's AC-0.1 to AC-0.8.

## What it is for

hv sees the whole swarm with one command: each host, the cybrid on each host, the cymgr of each job, and the cywkr of each task, with its state. The command only reads. It changes no job, and writes nothing on a host.

## The verb

```sh
cybri swarm [--hosts <file>] [--ended <count>] [--url] [--budget <bytes>]
```

- With no `--hosts`, the swarm is the local cybrid, at the socket that `fatline::client::socket_path_from_env` gives.
- With `--hosts <file>`, the swarm is each host that the file names. It is the same file, in the same form, that `cybri mcp --hosts` reads: each host's name, and its socket or its ssh endpoint (destination, key, known hosts). The reader of that file moves out of `mcp.rs` to one home that both verbs call (Highlander).
- The view shows live jobs only. `--ended <count>` also shows each host's most recent ended jobs, at most that many, so the size is fixed against the budget (cc's C2).
- `--url` serves the same view as a local web page (see "The web view").
- `--budget` is the budget of each answer, as the other verbs take it.

## Discovery: how the verb finds each part

| Level  | Where it comes from                                                                                                                                                                                                            |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| host   | The host list (`--hosts`), or the local socket. The verb does not scan a network.                                                                                                                                              |
| cybrid | One connection to each host, by the endpoint that the list names: the socket, or ssh through the forced command `cybrid bridge`. `hello` gives the host's version and the methods that it serves for the caller. `facts` gives the system, its load, and its lanes. |
| cymgr  | One for each job. A new read method lists the host's jobs that the caller may see, with each job's state (cc's C1, C3, C5). Today no method lists jobs: the wire's `jobs` method went out in I8b08d42, because no host served it. |
| cywkr  | One for each task. `status` of each live job gives its tree of tasks, with each task's state, exit, and time.                                                                                                                  |

Each host is read on a connection of its own, at the same time, with the client's own bound. A host that does not answer, or that refuses, is a row with its reason (No Silent Errors). It never stops the view of the other hosts.

A cybrid that does not serve the new method (an older install, whose `hello` does not name it) shows its jobs as "not served", never as an empty list. Its host and cybrid rows are whole: hello and facts still answer.

## The graph

```
swarm
  host  (name, endpoint, reachable or the reason)
    cybrid  (version, lanes, load, jobs live / ended)
      cymgr  (job id, state, owner, request, project, verb, accepted, age)
        cywkr  (task path, state, exit, time)

No pid is on the wire or in the view in this cut (cc's C4): a task's pid is right only while it runs, and the host records no cymgr pid.
```

One pure function makes the graph from the answers (`fatline::swarm`, PFIC). A second pure function renders it as text, and a third as the web page's data. The verb only coordinates: it reads the list, calls each host, and prints.

## The text view

As `intent estate status` does it: one header line, one table, and sections after it.

```
SWARM  3 hosts (2 reachable)  2 cybrid  4 jobs live  9 tasks running  2026-11-30T16:05Z
HOST        CYBRID   JOB (CYMGR)          STATE     TASKS (CYWKR)        AGE
rhadamanth  0.2      01M8...-1  devbin    running   3/5 running, 2 done  1m12
            0.2      01M8...-2  lint      parked    0/1                  4m03
kovacs      0.2      -                    -         -                    -
gyges       -        unreachable: ssh exit 255 (Connection refused)
```

- `--wide` gives one line for each task under its job.
- The words for each state come from their home in the model, eg the names of `JobState`, never a second list.

## The web view

`cybri swarm --url` starts a server on the loopback address alone, at a free port, and prints one URL: `http://127.0.0.1:<port>/#token=<token>`. The token is 32 random bytes in hex, made for this run. It is in the fragment, so no request line or log carries it: the page reads it and sends it in a header on each call.

- The page asks for the graph as JSON every few seconds, and draws it as a tree of the four levels. It holds no state of its own.
- The server answers only with the token, only on loopback, and only to GET. It runs until Ctrl-C.
- The page is one static file, built into the binary, with no script from a CDN.

## What changes in the wire (needs cc and ic)

One new read method, eg `jobs`. Its meaning is cc's, and its shape and transport are ic's, so its contract needs both before code.

- Rows: each job's id, state, owner's name, request id, project, verb, and accepted time, in job id order (the order in which the host took them), cut to the budget, with the total count. Live jobs only, unless the call asks for the most recent ended jobs by a count.
- Live is each `model::state::JobState` but ended (parked, queued, preparing, running). The rule gets one home, `JobState::is_live`, in model/state.rs. No view writes the set.
- Reach: exactly the jobs that `status` lets the caller see, through one book method that applies host/admission.rs's rule: `Caller::Local` sees each job, and each other caller only the jobs it owns. It adds no right. A right for the approver to see all jobs would be new, and would go to hv through vc.
- It reads the book and each job's record, and writes nothing.

## Acceptance criteria (AC-0.1 to AC-0.8, in this order)

1. `cybri swarm` with no host list shows the local cybrid, each live job (by `JobState::is_live`), and each task of each live job, in the text view. Each count in the header equals the count of its rows. With `--ended N`, it also shows at most N of the most recent ended jobs of each host.
2. With a host list of N hosts, the view has a row for each host. A host that does not answer has a row with its reason, and the other hosts' rows are whole.
3. The verb changes nothing on any host: after a view, each host's whole data directory is the same, byte for byte, with its registry, each job directory and comlog, the mirror, and each other file in it.
4. The new method gives exactly the jobs that `status` lets the caller see, each with the state that `status` gives for it: a local caller sees each job, and an agent identity only its own. It is cut to its budget, and gives the total count.
5. `--url` serves only on loopback, refuses a request without the token or with a wrong one, and gives the same graph as the text view's data.
6. The words for states and the column names have one home each. A test finds each one in its home.
7. The command line's usage and the tools note name the verb, and `cybri swarm` takes no flag that it does not use.
8. A cybrid whose `hello` does not name the new method shows its jobs as "not served", and its host and cybrid rows are whole.

## cc's answers (the meaning of what a cybrid reports), read from the code at cb5094c6

- C1. The states are `model::state::JobState`: parked, queued, preparing, running, and ended. Live is each but ended, by `JobState::is_live`, which the method adds in model/state.rs.
- C2. Live jobs by default. Ended jobs only by a count of the most recent, in job id order.
- C3. The reach of `status`, by host/admission.rs. No new right.
- C4. No pid on the wire or in the view in this cut.
- C5. One new read method, with the rows above.

## vc's answers to draft 1

- V1. The verb is `cybri swarm`.
- V2. Size L, in three packages, in this order: (1) the new read method, with cc; (2) the verb and its text view; (3) the web view. Package 1 changes cybrid, so it goes in the next code cycle beside I8311b73 and Id5e5e97, after 81f8 lands. The kovacs install of 81f8 does not have it, so a view of kovacs's jobs needs a later install; vc puts that to hv. Packages 2 and 3 work on a local cybrid first.
- V3. The web view waits for the text view's acceptance.
