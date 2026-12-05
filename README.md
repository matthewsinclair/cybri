# Cybri

Cybri lets one coding agent direct many runs on remote hosts. A daemon, cybrid, runs on each host. The agent sends it a verb and the verb's arguments, for a project at a revision. The agent never sends a command line. cybrid runs the verb under a time bound, in a workspace made at that revision. It keeps the whole log on the host and uses no inference. Its result fits a small budget. The result says what its verdict rests on and what it left out. A mode of cybrid runs each job, and cywkr runs each task. The client, cybri, is a command line and an MCP server, and it reaches each host over ssh.

## Status

Cybri is not ready for use, and its newest release is v0.1.0. Its build spike (ST1d6c2e2) ended in a go on 2026-12-01 and is complete. Work goes on in ST9bc6d82, the Agentic Build Swarm, under `intent/`.

Do not run cybrid on a host that matters. It runs work for a remote agent as cybrid's own user, and no sandbox, network rule, or account of its own is built. A time bound and a process group hold each task. Memory has a limit on Linux only, when the host's policy sets one.

A host needs a policy file, git, and ssh with one restricted key line for each agent. A systemd unit or a launchd agent keeps cybrid running.

## Build and test

Build and test the tree through `bin/devbin` only. Do not run cargo directly. The tree carries its own copy of devbin in `bin/`. The cargo workspace is in `native/rust/`.

| Command                | What it does                                                    |
| ---------------------- | --------------------------------------------------------------- |
| `bin/devbin build`     | Builds the release binaries.                                    |
| `bin/devbin check all` | Runs every check gate.                                          |
| `bin/devbin test all`  | Runs every test suite.                                          |
| `bin/devbin fmt rust`  | Formats the Rust code in place.                                 |
| `bin/devbin fmt md`    | Formats the Markdown at the root, or the paths given, in place. |
| `bin/devbin doctor`    | Checks devbin's own install and config.                         |
| `bin/devbin --help`    | Lists every verb.                                               |

Each host builds Cybri with the stable Rust toolchain on its PATH. The tree pins no version. The licence gate needs cargo-deny. The shell suite of `bin/devbin test all` runs the release build, so run `bin/devbin build` first.

## Licence

Cybri is released under the MIT licence. See [LICENSE](LICENSE).
