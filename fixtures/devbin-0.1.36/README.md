# Fixtures: the TAP logs of devbin 0.1.36's howto run and its release gates

These are the TAP logs of two real runs of devbin's test suite. The tests of the log filters in cybrisvcs read them, and so does step 1 of the build spike (ST1d6c2e2). devbin's runner sealed the logs on 2026-11-27. dc made these files from a sealed copy of that evidence (WP ST1d6c2e2/5a6f). The log of the release gates on kovacs is in `kovacs-gates/`, and its section is below.

| Directory       | The run                                     | devbin revision                               | Result                                            |
| --------------- | ------------------------------------------- | --------------------------------------------- | ------------------------------------------------- |
| `howto-run1/`   | The howto unit's run                        | `b75db8b480db` (`refs/keep/cybri/howto-run1`) | Red: one test fails, in `whole-vendoredmd.tap`    |
| `howto-run2/`   | Its rerun, after the fix of that red test   | `2e26e1949b97` (`refs/keep/cybri/howto-run2`) | Green                                             |
| `kovacs-gates/` | The release gates on kovacs, before the cut | `2a8c48c6b472`                                | Green for devbin, and 100 tests carry a skip mark |

Each TAP file is one run of `bin/devbin test bats` over one test file of devbin:

- `scan-<file>.tap` holds the tests in `tests/unit/<file>.bats` that carry the tag `treescan`.
- `whole-<file>.tap` holds every test in `tests/unit/<file>.bats`.
- `byname-<name>.tap` holds the tests that a `--filter` chose by name.

Some lines in a file are not TAP. devbin's runner prints its verdict, and the paths of its sealed logs, into the same stream. A TAP reader must skip such lines, so they stay.

## The one change

Each absolute path into devbin's own checkout, on the host that ran the tests, now starts with `/work/devbin/`. This removes a local path, and the user name in it, from each line that held one. It adds no line and removes no line, and no other byte changed.

## The task list

`TASKS.tsv` holds one line for each call of `bin/devbin test bats` in the two runs, so each TAP file here has one line. Step 1 of the build spike replays these calls. dc made the list from the same sealed copy of the evidence, with no run (WP ST1d6c2e2/5b9d).

| Column            | What it holds                                                  |
| ----------------- | -------------------------------------------------------------- |
| `run`             | The run, which is also the directory of its TAP files          |
| `revision`        | The devbin revision of the run                                 |
| `kind`            | `scan`, `whole`, or `byname`, which starts the TAP file's name |
| `bats_file`       | The test file that the call runs                               |
| `option`          | `--filter-tags`, `--filter`, or empty                          |
| `value`           | The value of the option, or empty                              |
| `plan`            | The plan of the call's TAP                                     |
| `ok`              | The number of tests that passed                                |
| `not_ok`          | The number of tests that failed                                |
| `skipped`         | The number of tests that were skipped                          |
| `exit`            | The exit of the call                                           |
| `seconds_at_most` | An upper bound on the time of the call, in seconds             |
| `fixture`         | The path of the call's TAP file, in this directory             |

Each call ran from the root of devbin's checkout, with an empty `TMPDIR` of its own, under `timeout -k 30 1800`, as `bin/devbin test bats <bats_file> <option> <value>`. Each of the three is one argument, with no shell quoting, and an empty option takes no argument. A line splits at each tab, and two tabs in a row hold an empty field: a shell's `read` with a tab in `IFS` joins them. A `--filter` value is the test's title, escaped and anchored. The bound is the time from the line before in the run's summary, so it also holds the time of `bats --count`. A test of the TAP lens in cybrisvcs checks each line against its TAP file: the name of the file, the plan, the counts, and the exit.

## The release gates on kovacs

`kovacs-gates/release-gates.tap` is the log of devbin's kovacs leg on 2026-11-27. The leg ran `bin/devbin release gates` at `2a8c48c6b472` on kovacs, before the cut of 0.1.36, and the gates are `check all`, `test all`, and `doctor`. Step 2 of the build spike runs the same gates through a cybrid on kovacs, and the tests of the TAP lens read this log (WP ST1d6c2e2/3f40). cc made the file from a byte-for-byte copy of the leg's log, with no run.

The log holds two TAP streams, one after the other. The first is the lane of the tests that run in parallel, with a plan of 3303. The second is the lane of the tests that run one at a time, with a plan of 12. 100 tests carry a skip mark, each for what kovacs cannot run, eg a filesystem that is not case-sensitive. The leg's own lines come before the gates and after them, and they are not TAP.

Two changes, each to a local path, and no other byte changed. They add no line and remove no line.

- Each path into the leg's checkout now starts with `/work/devbin`.
- Each other path into the account's home now starts with `/home/user`.

`GATES.tsv` holds one line for the run, with these columns:

| Column     | What it holds                                                    |
| ---------- | ---------------------------------------------------------------- |
| `run`      | The run, which is also the directory of its file                 |
| `revision` | The devbin revision of the run                                   |
| `command`  | The command that ran, from the root of devbin's checkout         |
| `plans`    | The plan of each TAP stream, in order, with a space between them |
| `ok`       | The number of tests that passed, with no skip or todo mark       |
| `not_ok`   | The number of tests that failed, with no skip or todo mark       |
| `skipped`  | The number of tests with a skip mark                             |
| `todo`     | The number of tests with a todo mark                             |
| `exit`     | The exit of the command                                          |
| `seconds`  | The time of the run, in seconds                                  |
| `fixture`  | The path of the run's file, in this directory                    |

The exit is 0, because the gates say that each of them passed, in their line that starts with `release: gates:`. The time is from the start line to the end line of devbin's own record of the run, which is not in the tree: from 13:38:03Z to 13:57:04Z. A test of the TAP lens in cybrisvcs checks the line against its file: the plans, the counts, the exit, and the verdict. The verdict is incomplete, because a skip is never a pass.

## The release gates on kovacs, in a job's environment

`kovacs-gates-job/release-gates.tap` is the stdout of one run of `bin/devbin release gates` at `2a8c48c6b472` on kovacs, on 2026-11-28 (from 2026-11-28T13:54:45Z to 2026-11-28T14:13:16Z by the run's date -u). The run had the environment that a cybri job gives its task: the policy's pairs for devbin alone, a TMPDIR of its own, stdin from `/dev/null`, and a session of its own with no terminal. hv's decision 42 gives the gates no brew in reach, so their counts differ from those of the cut leg's log above. Step 2 of the build spike checks a job's counts against this row (WP ST1d6c2e2/025d). cc ran it outside cybrid, from a bundle of devbin at that revision, and made the file from the run's stdout, with no other run.

The file holds what a job's TAP lens reads, the stdout alone. It holds 2 TAP streams, with the plans 3303 12, and 101 tests carry a skip mark. The gates' own lines come before the TAP and after it, and they are not TAP.

Three changes, each to a local path, and no other byte changed. They add no line and remove no line.

- Each path into the run's checkout now starts with `/work/devbin`.
- Each path into the run's TMPDIR now starts with `/work/devbin.tmp`.
- Each other path into the account's home now starts with `/home/user`.

Its row in `GATES.tsv` has the columns above. The exit is 0, and the gates' line that starts with `release: gates:` says that each of them passed. The time is the run's own: from the start of `bin/devbin release gates` to its end, in whole seconds, as the run read it, with at most 5 s more for its poll.

When the gates ended, 15 processes were left in their session, and the run stopped them, as cymgr stops what is left of a task. The run counted them, and it did not name them. devbin's own note says that a gate's heartbeat, when it stops, leaves its sleep to run out its interval (devbin's lib/runlog:2198-2204 at `2a8c48c6b472`, issue 0346). So some of them can be such sleeps, but no record of the run shows which they were.

## Checks

- `SOURCES.sha256` holds the SHA-256 of each source file as it was sealed, under the name of the fixture that it made.
- `SHA256SUMS` holds the SHA-256 of each fixture, and of each list. To check them, run `shasum -a 256 -c SHA256SUMS` in this directory.
- Before each file entered the tree, a scan looked for person names, client names, email addresses, host names, and local paths in it, and found none.

The raw logs stay out of the tree, because they hold local paths.
