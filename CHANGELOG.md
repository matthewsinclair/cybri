# Changelog

This file lists each release of Cybri, newest first. Its form is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Cybri's versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Fatline is at version `cybri/0.4`, for the new refusal `approver_missing`. While the major is 0, the minors must match. So a host at `cybri/0.4` refuses the hello of a peer at `cybri/0.3`, eg the client of 0.1.0, with `proto_version` and its next step.

### Fixed

- A host whose policy has no approver refuses a submit whose work would wait for a grant, with `approver_missing` (code 1024), and keeps no job. Its detail names the caller's ceiling and each verb that waits. Before, the host parked such a job, and it stayed parked until a cancel, because no grant could come.

## [0.1.0] - 2026-12-05

The first release of Cybri. Cybri lets one coding agent direct many runs on remote hosts. It is not ready for use. Do not run cybrid on a host that matters: it runs work for a remote agent as cybrid's own user, and no sandbox, network rule, or account of its own is built.

Its build, checks, and tests pass on macOS (arm64), and in the Nix devShell on Ubuntu Linux (arm64), at this release's code.

### Added

- `cybrid`, the daemon, one for each host. An agent sends it a verb and the verb's arguments, for a project at a revision, and never a command line. cybrid runs the verb in a workspace made at that revision, under a time bound and in a process group. It keeps the whole log on the host, and its result fits a small budget.
- Jobs on Linux run in a transient systemd user unit each. Memory has a limit there when the host's policy sets one. A systemd unit or a launchd agent keeps cybrid running, and cybrid ends its calls and exits 0 on SIGTERM or SIGINT.
- `cybri`, the client: a command line and an MCP server. It sends a revision of a local repository to a host, submits a job, waits for its end, and reads its status, its result, and its logs.
- The MCP server's nine tools: `cybri_facts`, `cybri_config`, `cybri_submit`, `cybri_wait`, `cybri_status`, `cybri_result`, `cybri_logs`, `cybri_cancel`, and `cybri_jobs`.
- `cywkr`, the task process, one for each task.
- `cybri-top`, the view of the swarm: each host's cybrid, each live job, and each task of a live job, with what each uses. It writes nothing on a host. `--live` prints the view again at each interval, and `--url` serves it to a browser on loopback alone.
- Fatline, the protocol between the client and each host, at version `cybri/0.3`. A client reaches a host on a local socket, or over ssh, with `cybrid bridge` as the key's forced command.
- The lenses that read a task's log for a result, `tap` and `devbin-seal`, with counts and budgets.
- A Nix package that holds `cybri`, `cybri-top`, `cybrid`, and `cywkr`, and a devShell, from the flake in `native/nix`.
- `bin/devbin push-scanned`, which scans main for what must stay out of the public tree before each push, and `bin/devbin readme-release`, which writes a release's tag into README.md.
