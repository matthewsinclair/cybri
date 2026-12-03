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

## Lock the flake

`nix flake lock ./native/nix` writes `native/nix/flake.lock`, which fixes nixpkgs at one commit. Commit it before a build, a check, or a measure. In a git tree Nix reads only the files that git tracks, and each command here takes `--no-update-lock-file`, so it stops when the lock is not there or does not agree with `flake.nix`.

`nix flake update --flake ./native/nix` moves nixpkgs to the branch's newest commit. Commit `flake.lock` again before the next build or measure.
