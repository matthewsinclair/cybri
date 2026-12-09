# native/nix: Cybri's flake

This flake is the one Nix definition of Cybri (ST9bc6d82). It lives here, beside `native/rust`, by hv's ruling (decision 28, question 1). It has one input, nixpkgs at its newest stable release branch, and the Rust is the one of the locked nixpkgs (vc decision 8). `flake.lock` fixes both. Cybri's tree pins no toolchain for hv's hosts (decisions 20 and 23). The lock is for images and devShells only.

The flake names `aarch64-linux` and `x86_64-linux`. Build each one on a host of its own architecture, with no emulation.

## Build the package

From the root of a clean checkout, at a commit that holds `native/nix/flake.lock` (see "Lock the flake"):

```zsh
nix build ./native/nix#cybri --no-update-lock-file --out-link /tmp/cybri-result
```

The package holds `bin/cybri`, `bin/cybrid`, `bin/cywkr`, and `bin/cybri-top`, built from `native/rust` with its `Cargo.lock` (WP-d9ae) and from `design/system`, which cybri-top includes. The build runs no test. The suites run through `bin/devbin`.

Check that the built cybrid answers facts:

```zsh
nix flake check ./native/nix --no-update-lock-file
```

The check starts the built cybrid with a test policy from `tests/step1-policy.bash`, and asks the built cybri for facts.

## Use the devShell

```zsh
nix develop ./native/nix --no-update-lock-file
```

The devShell holds each program that `bin/devbin`'s verbs and the bats suites call, and a CA bundle, so that cargo and git reach their hosts over TLS.

Nix does not remove what a devShell made in `/tmp`. With Nix 2.34.3 on kovacs, act 4 (2026-12-03) left six directories named `nix-shell.XXXXXX`, each one the `TMPDIR` of one `nix develop`, and two named `nix-develop-<pid>-<number>`. Where `/tmp` is a tmpfs, they take memory until they are removed or the host starts again. Remove them by hand when no `nix develop` runs.

## Measure a build

On a Linux host, from a new clone at a commit that holds `native/nix/flake.lock`:

```zsh
zsh native/nix/measure.zsh <out dir>
```

The out dir must be new, and outside the clone. The script runs `bin/devbin build`, `check all`, and `test all` inside the devShell, each one in a systemd user scope of its own. It records the host, the revision, the host's cores, each verb's exit, its peak memory, its user and system CPU time, and its elapsed time in `<out dir>/record.tsv` (WP-8936). The peak and the CPU time come from the scope's cgroup, as cymgr reads a job's peak, so they count each process of the verb.

It stops before any verb when the tree has changes that are not committed, when `flake.lock` is not committed, or when `native/rust/target` is there, because the build would then not be cold. It needs `nix`, `systemd-run`, `git`, and coreutils on the host, cgroup v2, and the memory controller in the user's scopes. The verbs still read the files under `HOME`, eg `~/.cargo/config.toml`, `~/.gitconfig`, and cargo's registry.

## The worker module

`worker.nix` is the NixOS module of a Cybri worker (WP-2bc7), and the flake gives it as `nixosModules.worker`, with the flake's own package and revision. It follows cc's four rulings for the worker layer (2026-12-04):

- cybrid runs as a system service under one account, `cybri` (uid 950), with no password, no sudo, and no extra group. Its home is `/var/empty`, which is root's, so that no file of a bash login is a task's to write.
- Each job runs in a unit `cymgr-<job id>` of the account's user manager (`jobs_run_in` is `systemd_user`). Linger starts the user manager at boot, with no login.
- `XDG_STATE_HOME` is `/var/lib/cybri` in cybrid's unit and, by sshd's `SetEnv`, in each ssh session of the account, so cybrid and the bridge compute one socket path. The policy's `state_dir` is `/var/lib/cybri/state`.
- sshd reads the agents' keys from one file, `/run/cybri-keys/authorized_keys`, which root owns. At each start, the unit `cybri-keys` writes it whole from the site's facts (`worker/keys.bash`), before sshd starts. At a bad fact it writes no file, and sshd does not start. The image holds no key line, no site fact, and no host key.
- The image writes the policy: `worker/policy.jq` renders the module's options into the store at the image's build, and fixes each field that a worker must not change: no approver, no secret, and the least local rights. The build runs `cybrid cases --os linux` on it with the image's cases, and stops at a miss.
- Each project's repository is a bare repository under `/var/lib/cybri/repos` that the account owns, so an agent's send can reach it. The unit `cybri-repos` (`worker/repos.bash`) makes it from the image's seed (the option `seeds`) when it is not there, and keeps it as it is when it is there. It is a oneshot that runs once at each boot, before cybrid starts. It has no start timeout, so a slow clone cannot fail cybrid's start. While it is active, a restart of cybrid does not run it again: a boot, or a restart of `cybri-repos`, makes a repository that is not there. After it fails, a start of cybrid runs it again, because cybrid requires it.

The site's facts are one JSON file at the place of the option `services.cybri-worker.facts`, by default `/run/cybri-site/site.json`:

```json
{
  "agents": [
    {
      "name": "core",
      "type": "ssh-ed25519",
      "key": "<base64>",
      "from": "<address>"
    }
  ]
}
```

Each name must be an identity of the image's policy. The facts give no path, option, command, or rule.

### The image's scan

`worker/scan.bash` reads each file of the image's closure, and the image's build stops when it finds a private key, a token, a password hash, or a machine identity (AC-2bc7c49e.2). The checks `worker-scan-<kind>` build the proof's image with one plant of each kind, made at the build, and pass only when that build stops with a finding of its kind. `tests/worker.bats` runs the scan, the keys step, and the policy's writer on any host, with no nix.

The worker module keeps two things out of the closure that the scan would find. It turns off the pin of nixpkgs' source in the flake registry and in `NIX_PATH`, because that puts the whole nixpkgs tree, with its test keys, in the closure. It turns off the docs, which bring the NixOS manual and each package's doc output.

`worker/scan-known.tsv`, the module's `scanKnown`, lists the known findings: constants in a package's compiled files, eg a crypto library's self-test key or sshd's dummy hash. Each line has the store name with its version, the path in the package, the kind, and the reason. A finding is known only when all three match exactly. The scan prints a `known:` line for it, and still checks that file for the other kinds. A finding that is not on the list stops the build. So does an entry that no file meets, so a new version of a listed package stops the build until the list names it.

The image's git is `gitMinimal`, in `suiteTools` and in cybrid's path. The full git's own binary holds the path of its doc output, so it brings git's docs into the closure even with the docs off, and the scan finds the example hash in git-cvsserver's doc. `gitMinimal` has no doc output. The devShell takes the same list, so it has `gitMinimal` too.

### The VM proof

`worker/vm.nix` is the proof's VM: the module with the settings of `worker/vm-settings.json` and the cases of `worker/vm-cases.json`, and a test-only layer that no pool's image takes. That layer gives qemu's VM, the host's port 2222 to the guest's sshd, the site's facts by a read-only share of a host dir, and a reporter unit (`worker/vm-report.bash`) that writes what the proof checks to a second share. `worker/vm-boot.json` is the one home of the boot bound, the time from a VM's start to its report. The layer reads it and sets the guest's own device wait and default start timeout to it, so the guest waits for a device or a unit as long as the driver waits for its report (hv's decision 208).

On a Linux host with nix, from the root of a clean clone at a commit that holds `flake.lock`:

```zsh
zsh native/nix/worker/vm-proof.zsh [--one-boot <s>] <out dir>
```

The out dir must be new and outside the clone. The driver builds the VM, which needs the image's scan, and the four planted images, which must fail. It boots the VM with one agent key of the host, and, as that agent through fatline, gets the worker's facts, sends one commit on top of the seed of devbin's repository, and runs one job: devbin's howto run 2 of the spike's step 1 proof, whose counts and verdict must be the task list's (AC-2bc7c49e.1). It then boots the VM twice more, each with one bad fact, and checks that the keys step fails with that fact's own line and that sshd does not start. It stops each VM at the step's end and at each exit: the VM's run script and each process under it, eg qemu and its virtiofsd daemons, and a process that still runs after KILL is a FAIL line in `proof.log`. The driver starts the run script by `setsid`, so the script and each process that it starts are in a process group of their own, and the stop also ends each process of that group, which finds them after the run script has ended. The stop signals a pid only while its start time in `/proc` is the one that the stop read, so it never signals a process that took a reused pid. So the host needs `setsid` (util-linux). For the whole of each boot, the driver also records the host's load (hv's decision 222): `load.tsv` in the boot dir has one row each 10 s, with `/proc/loadavg`, the avg10 of `/proc/pressure/cpu`, the steal of `/proc/stat`, and the user and system time of each of qemu's vCPU threads, and `vmstat.txt` has `vmstat 5`'s record, so the host needs `vmstat` (procps). The VM has 2 vCPUs (`cores` in `worker/vm.nix`), for run 9. It leaves the out dir, with each VM's disk and report, and the store paths that `builds.txt` names.

For each boot, the driver writes one line in `proof.log` that measures it: the qemu program at or under the VM's run script, the accel that it asks for, if it holds `/dev/kvm`, its KVM fds, and its vCPU threads' names, what `systemd-detect-virt` says in the VM, the boot's time by `systemd-analyze`, the guest's uptime at its report, and the state and times of `cybri-repos`. In nixpkgs 26.11 the run script is a python program that starts qemu as its child, so the driver finds qemu in the host's process tree. It finds qemu by the base name of its program: `qemu-system-<arch>`, or the wrapped form `.qemu-system-<arch>-wrapped`, which nixpkgs' compiled wrapper `qemu-system-<arch>` execs, so the kernel gives that name for the running qemu (run 7, hv's decision 213). When it finds no qemu, the line lists each process of the tree, as its program and its pid. The host's part of the line tells KVM from emulation: on aarch64, eg kovacs, `systemd-detect-virt` can say qemu in both cases. qemu's KVM fds decide: KVM made the VM only when qemu holds one `anon_inode:kvm-vm` and at least one `anon_inode:kvm-vcpu:<n>`. qemu can open `/dev/kvm` to probe it and still emulate, and qemu 11 names its vCPU threads `CPU <n>/KVM` or `CPU <n>/TCG`, so when `/dev/kvm` or the thread names point to the other side, the line says `kvm reads disagree`. Each boot also writes an early line with the host's part, at the first poll from 10 s on that finds qemu, or at 60 s with the tree's list, and a speed line at its measure line: the host's seconds from the VM's start to the first `Found device /dev/disk/by-label/nixos`, the first `Reached target Switch Root`, the first `Reached target Basic System` after it, and the first line that starts with `<host> login:`, from the console alone, with `not seen` for each that it did not show. A boot with no report, at its bound or because its VM ended first, writes the host's part alone, with the reason. When the VM's console shows that the guest fell to emergency mode, the boot ends at once, and the reason is the last device timeout line before it (hv's decision 208). The report dir also keeps `blame.txt`, from `systemd-analyze blame`. Under nested virtualisation, eg on kovacs, the VM is slow, so the bounds of each boot and of the job are long ones (hv's decisions 192 and 208): the boot bound is in `worker/vm-boot.json`, and the job takes the whole job bound of the VM's policy, in `worker/vm-settings.json`. The reporter reads the guest's two waits from systemd by `busctl`, and keeps its error text in `busctl.err` in the report dir, and the driver checks that each wait is the boot bound.

With `--one-boot <s>`, the driver measures and does not prove (hv's decision 213): it builds the VM with the image's scan, skips the planted images, boots the VM once with the good facts for `<s>` s or to its report, writes that boot's early, measure, and speed lines, stops the VM at once, and ends with an END line that says `MEASURE ONLY, not a proof of AC-2bc7c49e.1`, never GREEN or RED. It exits 0 when the scan passed and the early line was written, and 2 otherwise. The time has no default: the run's notice names it.

Each boot gives the VM's run script `<boot dir>/tmp` as its `TMPDIR`, with `USE_TMPDIR` set, so that the script makes no `nix-vm.XXXXXXXXXX` dir in it. The script's virtiofsd daemons listen on Unix sockets at `<TMPDIR>/tmp.XXXXXXXXXX/<share tag>`, and Linux allows such a path 107 bytes. Before each boot, `worker/sun-path.bash` checks the longest one, and the proof stops with a clear line when it is too long. Use a shorter out dir then. The run script also makes the VM's 16 GiB raw disk in `TMPDIR` before it converts it, so the out dir must not be on a small tmpfs.

The job's source, devbin's howto run 2, comes from devbin's public repository by its revision and a fixed hash of its tree (hv's decision 173).

## Lock the flake

`nix flake lock ./native/nix` writes `native/nix/flake.lock`, which fixes nixpkgs at one commit. Commit it before a build, a check, or a measure. In a git tree Nix reads only the files that git tracks, and each command here takes `--no-update-lock-file`, so it stops when the lock is not there or does not agree with `flake.nix`.

`nix flake update --flake ./native/nix` moves nixpkgs to the branch's newest commit. Commit `flake.lock` again before the next build or measure.
