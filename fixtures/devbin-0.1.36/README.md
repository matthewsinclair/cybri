# Fixtures: the TAP logs of devbin 0.1.36's howto run

These are the TAP logs of two real runs of devbin's test suite. The tests of the log filters in cybrisvcs read them, and so does step 1 of the build spike (ST1d6c2e2). devbin's runner sealed the logs on 2026-11-27. dc made these files from a sealed copy of that evidence (WP ST1d6c2e2/5a6f).

| Directory     | The run                                   | devbin revision                               | Result                                         |
| ------------- | ----------------------------------------- | --------------------------------------------- | ---------------------------------------------- |
| `howto-run1/` | The howto unit's run                      | `b75db8b480db` (`refs/keep/cybri/howto-run1`) | Red: one test fails, in `whole-vendoredmd.tap` |
| `howto-run2/` | Its rerun, after the fix of that red test | `2e26e1949b97` (`refs/keep/cybri/howto-run2`) | Green                                          |

Each file is one run of `bin/devbin test bats` over one test file of devbin:

- `scan-<file>.tap` holds the tests in `tests/unit/<file>.bats` that carry the tag `treescan`.
- `whole-<file>.tap` holds every test in `tests/unit/<file>.bats`.
- `byname-<name>.tap` holds the tests that a `--filter` chose by name.

Some lines in a file are not TAP. devbin's runner prints its verdict, and the paths of its sealed logs, into the same stream. A TAP reader must skip such lines, so they stay.

## The one change

Each absolute path into devbin's own checkout, on the host that ran the tests, now starts with `/work/devbin/`. This removes a local path, and the user name in it, from each line that held one. It adds no line and removes no line, and no other byte changed.

## Checks

- `SOURCES.sha256` holds the SHA-256 of each source file as it was sealed, under the name of the fixture that it made.
- `SHA256SUMS` holds the SHA-256 of each fixture. To check them, run `shasum -a 256 -c SHA256SUMS` in this directory.
- Before the fixtures entered the tree, a scan looked for person names, client names, email addresses, host names, and local paths in them, and found none.

The raw logs stay out of the tree, because they hold local paths.
