# Swarm view (STaeb93a7): design

Draft 3, by ic, accepted by vc on 2026-12-01, on hv's five points of 2026-12-01 (in the thread's context). It replaces draft 2, which vc accepted on 2026-11-30 with cc's meaning (C1 to C5). Design only: the code starts at package 1's slot in the next code cycle (hv's decision 108). The acceptance criteria are at the end. The use values follow cc's meaning, draft 3, of 2026-12-01, with cc's rulings on vc's two points of its read. hv answered H1 to H3 (H1 in ic's window, H2 and H3 as decisions 114 and 116), vc answered V4, and cc answered K1 and K2.

## What it is for

hv sees the whole swarm with one command, as `top` shows one machine: each host, the cybrid on each host, the cymgr of each job, and the cywkr of each task, with its state and what it uses of the CPU and the memory. The command only reads. It changes no job, and writes nothing on a host.

## The binary: `cybri-top`

The view is its own binary, `cybri-top`, beside `cybri`, `cybrid`, and `cywkr`. This is hv's decision 117 (2026-12-01, in ic's window and in vc's dialog, read by 08:00Z), which took ic's recommendations: split, name it `cybri-top`, and keep it standalone. It changes hv's decision 22 from three shipped binaries to four.

- Why: `ratatui` and `crossterm` serve only this view. `cybri` is the MCP server on each agent's path, so it links neither. The view only reads, so it is apart from the operational verbs of `cybri`.
- The name: commands that a person runs start with `cybri`, and the parts that only cybrid starts (`cymgr`, `cywkr`) start with `cy`. `top` is hv's model for the view.
- Standalone: `cybri` does not start `cybri-top`, and runs no `cybri-*` program from the PATH.
- Thin: the graph, the rates, the renders, the host list's reader, and the fatline client are in `cybrisvcs`. `cybri-top` only parses its flags, calls the library, and prints (Thin Coordinator).
- Versions: `cybri-top` links `cybrisvcs` into itself, so it cannot differ from its own library. A host's cybrid of another build is read by its `hello`, as AC-0.8 says. `cybri-top` and `cybri` never talk to each other, so a difference between them does no harm.
- `libproc` is in cybrid, on the host, and not in `cybri-top`. In the same round, hv kept `libproc` and accepted libclang and its build crates in the macOS build only (decision 117).

## The flags and the outputs

```sh
cybri-top [--hosts <file>] [--ended <count>] [--wide] [--budget <bytes>]
          [--cpu] [--live] [--interval <seconds>] [--json] [--url]
```

One set of data, the swarm, has four outputs (hv's points 1, 3, and 4): the text snapshot, the live view, JSON, and the web view. `--cpu` adds the CPU values to each:

| Flags           | Output                                                                                         |
| --------------- | ---------------------------------------------------------------------------------------------- |
| (none)          | The text view, once: one sample of the swarm, with memory and no CPU. It returns at once.      |
| `--cpu`         | The text view with CPU %: two samples, one interval apart, as `top -l 2` prints one.           |
| `--live`        | The same view, full screen, drawn again each interval until `q` or Ctrl-C, as `top` does.      |
| `--json`        | One JSON document of the swarm, then exit.                                                     |
| `--live --json` | One JSON document each interval, one on each line (JSON Lines), until Ctrl-C or a closed pipe. |
| `--url`         | A web page of the same view on loopback alone, with a token, drawn each interval until Ctrl-C. |

- With no `--hosts`, the swarm is the local cybrid, at the socket that `fatline::client::socket_path_from_env` gives.
- With `--hosts <file>`, the swarm is each host that the file names. It is the same file, in the same form, that `cybri mcp --hosts` reads. The reader of that file moves out of `mcp.rs` to one home in `cybrisvcs` that both binaries call (Highlander).
- The view shows live jobs only. `--ended <count>` also shows each host's most recent ended jobs, at most that many (cc's C2).
- `--wide` gives one line for each task under its job. `--live` takes it too.
- `--cpu` gives the CPU values (hv's decision 114, on H2). With no `--cpu`, no output has a CPU value, and the host reads no CPU counter. The snapshot and `--json` then take one sample and return at once.
- `--interval <seconds>` is the time between two samples: default 2, at least 1, at most 60. It is a refusal with none of `--cpu`, `--live`, and `--url`, so `cybri-top` takes no flag that it does not use.
- `--live` follows the same rule as the other outputs: it shows CPU only with `--cpu`. With `--cpu`, its first frame shows "-" for CPU, and each later frame the percent since the frame before. This is vc's answer to V4.
- `--live` without `--json` needs a terminal on stdout. Without one, `cybri-top` refuses, and the next step names `--json` or the snapshot.
- `--budget` is the budget of each answer from a host, as `cybri`'s verbs take it.
- `--url` serves the same view to a browser on this computer, on loopback alone (hv's point 3, package 4). It takes neither `--json` nor `--live`, which are outputs of their own: see "The web view".

## Discovery: how `cybri-top` finds each part

| Level  | Where it comes from                                                                                                                                                                                                                                                                                                      |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| host   | The host list (`--hosts`), or the local socket. `cybri-top` does not scan a network.                                                                                                                                                                                                                                     |
| cybrid | One connection to each host, by the endpoint that the list names: the socket, or ssh through the forced command `cybrid bridge`. `hello` gives the host's version and the methods that it serves for the caller. `facts` gives the system, its load, and its lanes. The method `jobs` gives the host's and cybrid's use. |
| cymgr  | One for each job. The method `jobs` lists the host's jobs that the caller may see, with each job's state and its cymgr's use (cc's C1, C3, C5).                                                                                                                                                                          |
| cywkr  | One for each task. The new method gives each live job's tasks too, with each task's state, exit, time, and use. So one sample is two calls on each host, `facts` and the new method, and no `status` for each job.                                                                                                       |

Each host is read on a connection of its own, at the same time, with the client's own bound. Each sample opens a new connection to each host, so `--live` tries a host that failed again at the next sample. A host that does not answer, or that refuses, is a row with its reason (No Silent Errors). It never stops the view of the other hosts.

A cybrid that does not serve `jobs` (an older install, whose `hello` does not name it) shows its jobs, its host's use, and its cybrid's use as "not served", never as an empty list or 0: "-" in the text, and "not served" in the JSON. Its host and cybrid rows from `hello` and `facts` are whole.

## Use: the CPU and the memory (hv's point 2; cc's meaning)

cc's meaning is cc's draft 3 of 2026-12-01 ("Swarm view: what each resource value means"). This section gives its shape.

| Row    | What it covers                                                                           | CPU                                                                                             | Memory                                                          |
| ------ | ---------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| host   | the whole host                                                                           | busy and total CPU time, as counters, on Linux; on macOS not served, with the load in its place | total and used, with the source of "used"                       |
| cybrid | cybrid's own process only                                                                | CPU time used                                                                                   | bytes in RAM                                                    |
| cymgr  | two pairs: `job`, the whole job (the unit's cgroup where one is), and `own`, cymgr alone | CPU time used                                                                                   | bytes in RAM, and with a cgroup the bytes charged and the limit |
| cywkr  | one running task: each process in the task's process group                               | CPU time used                                                                                   | bytes in RAM                                                    |

- CPU is a counter on the wire, never a rate: `cpu_ns`, user and system time since the row's process started, and `at_ns`, the host's monotonic time of the sample. The view makes the percent from two samples, (cpu2 - cpu1) / (t2 - t1), where 100% is one core. The host keeps no state between calls, and two clients with two intervals each see the right rate.
- So with `--cpu`, a snapshot takes two samples one interval apart (default 2 s), as `top -l 2` does, and prints the second. With no `--cpu`, it takes one sample and returns at once (hv's decision 114).
- Memory is `memory_bytes`, the bytes in RAM now: Pss on Linux, so a page shared in a group counts once, and the footprint on macOS. A job with a limit (decision 112) gives `limit_bytes` too. A job with no limit gives no `limit_bytes`, never 0.
- A job with a cgroup (`systemd_user`) gives two memory values (cc's meaning, draft 3). `memory_bytes` is anon plus shmem from the unit's `memory.stat`, so it is like Pss and the footprint in the other rows. `charged_bytes` is `memory.current`: it holds page cache and kernel memory too, and it is the value that the kernel checks against `limit_bytes`. A job with no cgroup gives no `charged_bytes`, never 0. The view can show "cache and kernel" as `charged_bytes` less `memory_bytes`. The wire does not send that value. No `cache_bytes` is sent, because cgroup v2's `file` counts shmem a second time and leaves kernel memory out.
- A mark that a job is near its limit compares `memory_bytes` with `limit_bytes`, never `charged_bytes`: the kernel takes back cache at the limit, as the kovacs run of 2026-12-01 showed (7.0 GiB of 8 GiB at its peak, most of it file cache).
- The host's memory is `total_bytes` and `used_bytes`, with `used_source`: `linux_meminfo` (MemTotal less MemAvailable) or `macos_vm` (active, wired, and compressed). The two are not one measure, so the view never compares hosts on "used".
- A row with no sample (eg its process ended between the list and the read) gives no value and its reason, never 0, which reads as idle.
- A job with no cgroup (`session` mode, and each macOS job) gives its total as the sum of its process groups, and the view marks it "groups only": a child that calls setsid leaves its task's group and is not counted.
- The cymgr row has two pairs of values (cc's K2): `job`, the whole job, with `limit_bytes`, and `own`, cymgr's process alone, which is Cybri's overhead for each job. The limit binds `job` only. The JSON always carries both.
- No pid is on the wire or in the view (cc's C4). cymgr writes a `pid` file in the job's directory at its start, as a task does now (cc's gap 2), so the host finds each row's processes by its own records.

Where the host reads them (cc's meaning):

- Linux: `/proc/<pid>/stat` (utime and stime) and `/proc/<pid>/smaps_rollup` (Pss) for a process. The members of a task's group by their pgid. With `jobs_run_in` `systemd_user`, the job's unit's cgroup: `cpu.stat` `usage_usec`, `memory.stat` `anon` and `shmem` for `memory_bytes`, `memory.current` for `charged_bytes`, and `memory.max` for `limit_bytes`. `/proc/stat` and `/proc/meminfo` for the host.
- macOS (hv's decision 116, on H3): each process's CPU time, footprint, and process group come from the crate `libproc` (`proc_pid_rusage` and its pid list filtered by process group), if its API is safe. ic read its calls and its licence on 2026-12-01: both are good, and Cybri declares the crate for macOS only. The CPU times that `proc_pid_rusage` gives are in Mach ticks, not nanoseconds: a probe on an arm64 Mac gave 41.667 ns for each tick, which is 1e9 / `hw.tbfrequency` (24000000 there). So cybrid reads `hw.tbfrequency` with `/usr/sbin/sysctl`, as `facts` reads its values, and one pure function gives `cpu_ns = ticks * 1e9 / hw.tbfrequency`. The product is taken in `u128`, because in `u64` ticks x 1e9 overflows past `u64::MAX` / 1e9 ticks, about 768 s of CPU at 24 MHz, which a gate job passes. The test of that function takes a tick count past that point, derived from `u64::MAX`, for a timebase of 24000000 and of 1000000000. cybrid reads `hw.tbfrequency` once, at its start, because it is fixed for the boot. A value of 0, or one that cannot be read, is a host fault: each macOS process row gives no CPU value and says why, never 0 (cc's meaning, draft 4). An Intel Mac gives 1000000000, so its factor is 1. AC-0.9's spinner bound fails if the conversion is missing. The host's memory comes from `/usr/bin/vm_stat`, run by its absolute path with no environment, as `facts` runs `/usr/sbin/sysctl` now. The host's CPU on macOS is not served: the host row gives the load average in its place, marked "not served". Cybri keeps no unsafe code.

Reach (AC-0.4's scope, cc's meaning):

- Local sees each row.
- An agent identity sees the host row, the cybrid row, and the cymgr and cywkr rows of its own jobs only. Another caller's jobs are in the host's totals, never as rows.
- The approver sees none of it, as now. A change to its reach is hv's.

## The graph

```
swarm  (time of the sample, the interval)
  host  (name, endpoint, reachable or the reason; cores, load, CPU %, memory used / in all)
    cybrid  (version, lanes, jobs live / ended; CPU %, memory)
      cymgr  (job id, state, identity, request, project, accepted, age; CPU %, memory)
        cywkr  (task path, state, exit, time; CPU %, memory, processes)
```

One pure function makes the graph from the answers (`fatline::swarm`, PFIC). A second pure function makes the rates from two graphs. A third renders the graph as text, for the snapshot and for each frame of `--live`. The JSON is the graph's own serde form, so the text and the JSON cannot differ. `cybri-top` only coordinates: it reads the list, calls each host, keeps the last sample, and prints.

## The text view

As `intent estate status` does it, and as `top` does: header lines, then one table.

```
SWARM  3 hosts (2 reachable)  4 jobs live  9 tasks running  2026-12-01T08:05Z  every 2s
HOST        CYBRID   JOB (CYMGR)          STATE     TASKS (CYWKR)        CPU%    MEM     AGE
rhadamanth  0.2                                                          4.1    61M
                     01M8...-1  devbin    running   3/5 running, 2 done  312.0  2.4G    1m12
                     01M8...-2  lint      parked    0/1                  0.0    3M      4m03
kovacs      0.2                                                          0.3    48M
gyges       -        unreachable: ssh exit 255 (Connection refused)
```

- The example is with `--cpu`. With no `--cpu`, the view has no CPU% column, and the header has no interval.
- A count of one has a singular noun: `1 host`, `1 job live`, `1 task running`, `1 core`.
- The host's own line (cores, load, CPU %, memory used / in all) is one header line under SWARM for each host, as `top` gives the machine's lines above its table.
- A job's CPU% and MEM are the whole job (the cymgr row), with its limit where one binds it, eg `2.4G/8G`. A job with no cgroup has the mark "groups only". `--wide` adds cymgr's `own` pair (Cybri's overhead for each job) and each task's row under its job.
- The words for each state come from their home in the model, eg the names of `JobState`, never a second list. Each column name has one home too.

## The live view

`cybri-top --live` draws the text view on the terminal's alternate screen, in raw mode, and draws it again at each sample, as `top` does.

- Keys: `q` and Ctrl-C end it. No other key changes anything in this cut.
- It fits the table to the terminal's size, and draws again when the size changes (SIGWINCH). When the rows do not fit, the last line says "shown X of Y rows".
- On each way out (a key, a signal, an error), it leaves raw mode and the alternate screen, so the terminal is as it was. A start that fails part way restores the terminal too. A failure prints after the terminal is back. When the restore also fails, the error names both failures.
- How it draws: `ratatui`, with its `crossterm` backend (hv's word on H1, 2026-12-01, to ic). Each frame is a `Paragraph` of the text view's lines, cut to the terminal's height, so the snapshot's text and each live frame come from one render of the graph. The terminal is restored by `ratatui`'s own restore on each way out.

## The JSON

- `--json` prints one document: `{"schema": "cybri.swarm/1", "at", "interval_s", "hosts": [...]}`, with each host's graph as above, each value with its unit in its name (`cpu_ns`, `at_ns`, `memory_bytes`, `charged_bytes`, `limit_bytes`), with `--cpu`, the percent from two samples as `cpu_pct`, and each refusal as the wire's error object (kind, message, next step, detail).
- `--live --json` prints one such document on each line, one each interval. It stops at Ctrl-C, or when stdout is closed (eg `| head -1`), with exit 0. A reader can take each line as a whole document.
- Text from a run keeps its mark as untrusted (`{"untrusted": "..."}`), as on the wire.
- `schema` changes only with a change that a reader can see. A field added at the end of an object does not change it.

## What changes in the wire (needs cc and ic)

One new read method, `jobs`, with the MCP tool `cybri_jobs` and cybri's verb `jobs` (hv's decision 123). Its meaning is cc's, and its shape and transport are ic's, so its contract needs both before code. Its types are in `model::jobs`, whose docs are the one home of each field's meaning.

- `facts` does not change. Its shape denies a field that it does not know, so a use field there would make a client of an older build refuse a newer host's facts (cc's ruling of 2026-12-01). The use values come with `jobs`.
- `jobs` gives `at`, `host` (the host's memory, and its CPU counters with `cpu`), `cybrid` (cybrid's own use), and `jobs`, cut to the budget with the total count.
- `jobs` rows: each job's id, state, `identity` (null for the host's own user, as in `ParkedJob`), request id, project, accepted time, `usage` (the whole job), and `own` (cymgr alone), in job id order. For each live job, its tasks: path, verb, state, end, time, and use. A work can have steps of several verbs, so the verb is on each task. Live jobs only, unless the call asks for the most recent ended jobs by a count, newest first, with the budget as the only limit. An ended job has no use values and no tasks.
- A value that the host did not read is absent, never 0, and `unread` says why: `gone`, `not_served`, or `fault` with the host's own words, which hold no path and no text from a job.
- Live is each `model::state::JobState` but ended (parked, queued, preparing, running), by one rule, `JobState::is_live`, in model/state.rs.
- Reach: exactly the jobs that `status` lets the caller see, through one book method that applies host/admission.rs's rule. It adds no right.
- The host's use: its CPU counters (`busy_ns`, `total_ns`) on Linux only, and its memory (`total_bytes`, `used_bytes`, `used_source`). cybrid's use: its `cpu_ns`, `memory_bytes`, and `processes`. Each sample has `at_ns`, the host's monotonic time of the sample.
- `jobs` takes `cpu`, true or false, and `ended`, a count. With `cpu` false, the host reads no CPU counter, and the answer has no CPU field (decision 114).
- It reads the book, each job's record, and the system, and writes nothing.

## The web view (hv's points 3 and 5)

Package 4 builds it, on hv's decision 136 of 2026-12-03. Its criterion is AC-0.5. `cybri-top --url` prints the URL of one page. It then serves the page and its stream on loopback alone until Ctrl-C or SIGTERM, as `intent estate status --url` does. It takes `--hosts`, `--ended`, `--wide`, `--cpu`, `--interval`, and `--budget` as the other outputs do. The code is in `cybri-top/src/web.rs`, and the page in `cybri-top/src/web/page.html`.

- The stream: `GET /swarm` gives one line each interval from the loop of `--live --json` (`live::lines`). Each line is one JSON object with two keys. `swarm` is the `--live --json` document of the sample, byte for byte. `table` is the text view's table of the same sample, the serde form of `swarm::table`. So the page renders nothing of its own, and the one render stays in Rust (Highlander). vc accepted this form on 2026-12-03.
- The page: one static page, built into the binary. Its title and heading are "Cybri/Swarm", and its JSON part is "JSON" (hv's decision 146). It holds the design system's `tokens.css` and `components.css`, and it loads no script from elsewhere. It draws each frame's table, with each note on a row under its row, and shows the sample's JSON in a part that opens. It sets each text with `textContent` alone. It is dark first, and light when the system asks for light. Its one load from elsewhere is the fonts that `tokens.css` names.
- The token: `TOKEN_BYTES` bytes from `/dev/urandom`, as hex, new at each start. It is in the URL's fragment, which a browser never sends. The page keeps it for its tab in `sessionStorage`, takes it out of the address bar, and sends it in an `Authorization: Bearer` field on the stream's request. The listener compares it in constant time. The page holds no data, so it needs no token.
- The listener: written by hand over `std::net`, with no new crate, on 127.0.0.1 at a port that the system picks. It takes an HTTP/1.1 GET with no body at two paths, `/` and `/swarm`, and each answer closes its connection. It refuses each other request with its status:
  - 400: a head that is not well formed, or that has a body.
  - 401: the stream with no token or a wrong one.
  - 404: another path.
  - 405: another method.
  - 408: a head that takes longer than `HEAD_WAIT`.
  - 421: a Host field that is not 127.0.0.1 or localhost at the listener's port, so a site whose name points at loopback gets nothing.
  - 431: a head over `HEAD_MOST` bytes.
  - 503: one connection more than `CONNECTIONS_MOST` at one time.
- The policy: each answer has `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`. The page has a Content-Security-Policy with a nonce that is new at each start. Scripts and styles run only with the nonce, fetches go only to the listener, the fonts come only from the hosts that `tokens.css` names, and no site can put the page in a frame. Its `Referrer-Policy` is `no-referrer`.
- The proof: the tests are in `cybri-top/src/web/tests.rs`, with no new bats file. hv tries the draw from a local build before the bank lands (hv's directive 1).

## Packages (replaces V2 and V3)

Size L for packages 1 to 3, and S for package 4.

1. The method `jobs` with its use values, its verb, and its tool, with cc (cybrid changes). In the next code cycle, beside I8311b73 and Id5e5e97.
2. The binary `cybri-top`, a new crate of the workspace, with the host list's reader moved into `cybrisvcs`: the snapshot and `--json`, with the graph, the rates, and the text. It works on a local cybrid first.
3. `--live`: the full-screen view and the JSON Lines stream.
4. The web view (`--url`), on hv's decision 136.

## Acceptance criteria (AC-0.1 to AC-0.14)

Kept, with their words changed only where the cut changed:

- AC-0.1 `cybri-top` with no host list shows the local cybrid, each live job (by `JobState::is_live`), and each task of each live job, in the text view. Each count in the header equals the count of its rows. With `--ended N`, it also shows at most N of the most recent ended jobs of each host. (No change.)
- AC-0.2 With a host list of N hosts, the view has a row for each host. A host that does not answer has a row with its reason, and the other hosts' rows are whole. With `--live`, a host that stops answering shows its reason at the next sample, and its row comes back when it answers again. (Added: the live case.)
- AC-0.3 `cybri-top` changes nothing on any host: after a snapshot, and after a `--live` run of at least three samples, each host's whole data directory is the same, byte for byte, with its registry, each job directory and comlog, the mirror, and each other file in it. (Added: the live run.)
- AC-0.4 The new method gives exactly the jobs that `status` lets the caller see, each with the state that `status` gives for it: a local caller sees each job, and an agent identity only its own. The use values of a job and its tasks have the same reach as the job. It is cut to its budget, and gives the total count. An agent identity sees the host's and cybrid's values, and the approver none. (Added: the reach of the use values, by cc's meaning.)
- AC-0.5 Package 4: `--url` serves only on loopback, refuses a request without the token or with a wrong one, and draws the same graph as the JSON of the same sample. (Moved after packages 1 to 3, and its source is the JSON.)
- AC-0.6 The words for states, the column names, and the JSON's field names have one home each. The JSON's names include each value's name with its unit (`cpu_ns`, `at_ns`, `memory_bytes`, `charged_bytes`, `limit_bytes`, `busy_ns`, `total_ns`, `total_bytes`, `used_bytes`, `used_source`, `cpu_pct`). A test finds each one in its home. (Added: the JSON's names.)
- AC-0.7 `cybri-top`'s usage and the tools note name the binary and each of its flags, and `cybri-top` takes no flag that it does not use: `--interval` with none of `--cpu`, `--live`, and `--url` is a refusal. The normal dependency tree of `cybri` has neither `ratatui` nor `crossterm` (decision 117). (Added: the flags and the split.)
- AC-0.8 A cybrid whose `hello` does not name the method jobs shows its jobs, its host's use, and its cybrid's use as "not served", and its host and cybrid rows from `hello` and `facts` are whole. `facts` does not change (cc's ruling of 2026-12-01: Facts denies unknown fields, so a client of an older build would refuse a use field there).

New:

- AC-0.9 Use values, by cc's bounds, with no fraction chosen by hand: each bound comes from the test child's design, the window W (at2 - at1), or the clock's tick, which the test reads with sysconf. With `--cpu`, a spinner task gives 0 < delta(cpu_ns) <= W x 1 core + one tick, a sleeper gives delta(cpu_ns) <= one tick, the spinner's delta is more than the sleeper's, and `cpu_ns` never goes down. A child that touches N bytes from /dev/urandom (N a named constant, the only value written by hand) gives, in its cywkr row's `memory_bytes`, first m1 < N, then N <= m2 - m1 <= N + m1. Where the job has a cgroup, the job's `memory_bytes` <= `charged_bytes`, and a job with no cgroup gives no `charged_bytes`. A spinning grandchild in the task's group counts in the cywkr row, with the same CPU bounds. `limit_bytes` equals the lane's limit in the test's policy, read from that policy, and a lane with no limit gives none. The host's `total_bytes` equals the memory in `facts`, `used_bytes` <= `total_bytes`, on Linux, `busy_ns` <= `total_ns`, and delta(`total_ns`) <= W x cores + cores x one tick, with cores from `facts`. On macOS, the host row gives no CPU counter: it says "not served", and gives the load average in its place (decision 116). A row whose process ended between the list and the read gives no value and its reason, never 0.
- AC-0.10 CPU only with `--cpu` (decision 114): with no `--cpu`, the snapshot, `--json`, and `--live` give no CPU value, the host reads no CPU counter, and the snapshot and `--json` take one sample, with no wait of an interval. With `--cpu`, the percent comes from two samples, by one pure function, and a test of that function gives the right percent for given counters, a counter that goes back (a process that restarted) as no value, and a first sample as no value. The conversion of macOS CPU ticks to `cpu_ns` is one pure function, and its test takes a tick count past `u64::MAX` / 1e9, derived from `u64::MAX`, for a timebase of 24000000 and of 1000000000, and gives the exact value with no overflow.

- AC-0.11 `--json` prints one document that a JSON parser reads, with `schema`, and its counts equal the text view's for the same sample (one graph, two renders).
- AC-0.12 `--live --json --interval K` prints one whole document on each line, about K seconds apart, and exits 0 when its reader closes the pipe or at SIGINT, with no part line. With `--cpu`, each document from the second on gives `cpu_pct`.
- AC-0.13 `--live` on a terminal draws on the alternate screen and, after `q`, Ctrl-C, SIGTERM, or a failure, leaves the terminal in the mode that it had before (by a pty test). Without a terminal, `--live` with no `--json` is a refusal with its next step.
- AC-0.14 cybri_jobs is the MCP tool of the method jobs, for an agent (hv's decision 123): its arguments are the method's params less the budget's default, its answer is the host's answer as it came, and its words on its answer come from the docs of the answer's type. cybri's verb jobs gives the same answer.

## hv's answers (through vc)

- H1. Answered: hv's word to ic on 2026-12-01 is `ratatui` ("definitely use ratatui etc. ratatui is great."), with its `crossterm` backend. vc records it.
- H2. Answered: hv's decision 114 (vc's dialog, read by 07:48Z) is hv's own option. There is no CPU unless `--cpu` is given. With `--cpu`, the verb takes two samples one interval apart and gives the CPU percent.
- H3. Answered: hv's decision 116 (vc's dialog, read by 07:50Z). `libproc` for each process's values, if its API is safe, with its calls and licence checked before code. `/usr/bin/vm_stat` by absolute path for the host's memory. The host's CPU on macOS is not served, and the load average stands in its place. Cybri keeps no unsafe code.

## vc's answer

- V4. Answered: vc took (a). `--live` follows decision 114's rule, so it shows CPU only with `--cpu`, and with `--cpu` its first frame shows "-". vc tells hv, who can change it.

## cc's rulings on vc's two points (cc's meaning, draft 3)

- The job's memory where it has a cgroup: `memory_bytes` (anon plus shmem) and `charged_bytes` (`memory.current`), with `limit_bytes`, as "Use" says.
- AC-0.9's memory bound: N <= m2 - m1 <= N + m1, with the guard m1 < N first, so a double count (m2 - m1 >= 2N > N + m1) fails it. Between the samples, the child adds only its one buffer of N touched bytes, an allocator header, and the rounding to a page, which is far less than m1. N is the only value written by hand. The 2N of cc's draft 2 is withdrawn.

## cc's answers to K1 and K2 (cc's meaning, draft 2)

- K1. The bounds of AC-0.9, as written there.
- K2. cymgr's own process shows apart from the job, because hv's point 2 names cymgr's use: the cymgr row has the pairs `own` and `job`. The limit binds `job` only. The default view shows `job`, `--wide` adds `own`, and the JSON always carries both.
