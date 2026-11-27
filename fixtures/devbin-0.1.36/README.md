# Fixtures: the TAP logs of devbin 0.1.36's howto run

These are the TAP logs of two real runs of devbin's test suite. The tests of the log filters in cybrisvcs read them, and so does step 1 of the build spike (ST1d6c2e2). devbin's runner sealed the logs on 2026-11-27. dc made these files from a sealed copy of that evidence (WP ST1d6c2e2/5a6f).

| Directory     | The run                                   | devbin revision                               | Result                                         |
| ------------- | ----------------------------------------- | --------------------------------------------- | ---------------------------------------------- |
| `howto-run1/` | The howto unit's run                      | `b75db8b480db` (`refs/keep/cybri/howto-run1`) | Red: one test fails, in `whole-vendoredmd.tap` |
| `howto-run2/` | Its rerun, after the fix of that red test | `2e26e1949b97` (`refs/keep/cybri/howto-run2`) | Green                                          |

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

## Checks

- `SOURCES.sha256` holds the SHA-256 of each source file as it was sealed, under the name of the fixture that it made.
- `SHA256SUMS` holds the SHA-256 of each fixture, and of the task list. To check them, run `shasum -a 256 -c SHA256SUMS` in this directory.
- Before each file entered the tree, a scan looked for person names, client names, email addresses, host names, and local paths in it, and found none.

The raw logs stay out of the tree, because they hold local paths.
