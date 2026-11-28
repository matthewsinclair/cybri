# The spike on kovacs

The scripts in this directory put Cybri on kovacs, in hv's own account, for step 2 of the build spike (ST1d6c2e2/530a, hv's decision 16). With the scripts, this file is the tree's record of each file and each line that the spike puts on kovacs, and of how each one goes (AC-530a368d.1).

## The install

`install.zsh` puts the install's files and lines in place, and `remove.zsh` takes each one away, and nothing else. `layout.zsh` names each place, and `gates.zsh` names the gates' tools. The install records each place that it makes, and the remove reads those records. `probe.zsh` shows each place and changes nothing. The header of each script says more.

A job's files are in the install's data dir: its workspace, its HOME, its cache, and its temp dir. The remove takes them with that dir.

## The work directory

The seats put the spike's own work on kovacs by hand, in one directory, `$HOME/work/cybri-dc`. No script makes it. By kovacs-sysadm's listing on 2026-11-28, it holds:

- `cybri/`: the clone of the Cybri tree that each window's install ran from, made from the bundles, with the build of windows 1 and 2 in `native/rust/target/`.
- The bundles of the Cybri tree, `cybri-<revision>.bundle`: five, from window 1's first tries and from windows 1 and 2.
- `window1.zsh`, `window1b.zsh`, `window1b2.zsh`, and `window2.zsh`: the drivers of windows 1 and 2.
- The runs directories of the drivers: `runs-1/` of window 1's first run, `runs/` of `window1.zsh`, `runs-1b/` of `window1b.zsh`, and `runs-<window>-<stamp>/` of `window1b2.zsh`, `window2.zsh`, and window 3's `window3.zsh`.
- `core.pub`, the public key of the identity core, and `approved-line.txt`, the line of `authorized_keys` that kovacs-sysadm approved for that key. Window 1's install read them. Nothing reads them now.
- `w2-cc/`: cc's files for window 2's replay of `tests/step2.bats`.
- `w3-cc/`: the files of window 3 that kovacs-sysadm read, from dc and cc: the bundles `cybri-5b5fca0.bundle` and `devbin-2a8c48c6.bundle`, the drivers, the copies of the spike's files and of `tests/step2.bats`, with the diff of that test since window 2, cc's list of the gates' commands, the notices, and cc's run directory of window 3's record run, `record-<stamp>/`.

`remove.zsh` does not take this directory, because the remove runs from the clone in it. After the remove, in the same window, dc takes it away with `rm -rf -- "$HOME/work/cybri-dc"`, and kovacs-sysadm checks that it is gone.

## Outside the install and the work directory

Three things that the spike put on kovacs stay after the remove.

- Gems of Homebrew. In window 2, a test of devbin in a job ran `brew style`, and Homebrew's bundler changed 10 gems in Homebrew's vendor directory. hv's decision 42 keeps them, because they equal Homebrew's lock. Since window 3, the gates' PATH has no brew (`gates.zsh`).
- Crates in cargo's cache. The builds of windows 1 and 2 ran cargo with the account's own cargo home, so cargo keeps the crates of Cybri's `native/rust/Cargo.lock` in `$HOME/.cargo/registry`. By kovacs-sysadm's read on 2026-11-28, the first build fetched 12 crates that no other lock on kovacs names: block-buffer, cpufeatures, crypto-common, digest, errno, hashbrown, hybrid-array, itoa, sha2, syn 3.0.10, thiserror, and thiserror-impl. The other crates of the lock were in the cache before, or other locks on kovacs name them too. The remove has no step for them, because the cache is the account's and other builds share it. hv's decision 51 keeps them as part of that shared cache, and kovacs-sysadm agrees.
- Lines in the journal. cybrid's unit and each job's unit log to the account's user journal, and sshd logs each ssh login of the spike to the system journal. The remove does not take these lines, because journald cannot drop the lines of one unit alone. journald's own retention takes them away.
