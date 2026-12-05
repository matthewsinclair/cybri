# The spike on kovacs and gyges

The scripts in this directory put Cybri on kovacs, in hv's own account, for step 2 of the build spike (ST1d6c2e2/530a, hv's decision 16). With the scripts, this file is the tree's record of each file and each line that the spike puts on kovacs, and of how each one goes (AC-530a368d.1).

The same scripts put Cybri on gyges, a Mac, in hv's own account, as the second worker of the test on two workers (ST1d6c2e2/977d). On macOS they take the branch of `layout-macos.zsh`, by uname, and the part "On gyges" below is the tree's record of each write on gyges and of how each one goes (AC-977dbfe3.2). `try-macos.zsh` tests that branch on a Mac (AT-977dbfe3.1).

## The install

`install.zsh` puts the install's files and lines in place, and `remove.zsh` takes each one away, and nothing else. `layout.zsh` names each place, and `gates.zsh` names the gates' tools. `layout-added.zsh` names the places, the lines, and the helpers that came after the first install, because the sha256 of `layout.zsh` is in each install's record and cannot change. `remove.zsh` does not read it, so each place that it names is in the data dir or is a line of the record of the key lines, and its guard stops each script that reads it if a place is not in the data dir. `load.zsh` sources these four files in their order, for the install, the probe, and the tests, and then `helpers.zsh`. `helpers.zsh` holds the helpers and the names of the temp files that the install and the remove share. It holds no place that the remove takes away whole, only the name of the temp files' record in the config dir, so the remove reads it from the checkout. The install records the name of each temp file before it writes the file, so that a newer remove also finds the temp file of an older install. The install records each place that it makes, and the remove reads those records. `probe.zsh` shows each place and changes nothing. The header of each script says more.

A job's files are in the install's data dir: its workspace, its HOME, its cache, and its temp dir. The remove takes them with that dir.

Run the remove only with the install's cybrid, its policy file, and cybrid's service in place: on kovacs, cybrid's user unit; on gyges, the agent in the account's user domain. The remove asks cybrid for the jobs that run, and stops each one before it takes the data dir away. With cybrid or the policy file gone while the service is there, the remove stops before any change. With cybrid and the service both gone, the remove cannot ask cybrid for the jobs. It then reads each job's lock in the state dir as cybrid does, and stops before any change if a process holds one (issue I8311b73). On Linux, the unit file, its link in default.target.wants, and the unit active in the user manager each count as the service.

The secrets' directory, `secrets` in cybrid's state dir, is in the data dir too, at mode 0700 (ST1d6c2e2/81f8, hv's decision 91). The install takes its place from `cybrid places`, and refuses a place outside the data dir. The install makes it empty and writes no value in it. hv writes each secret's value there by hand, in a file of its own at mode 0600. cybrid reads a value only from a regular file of the account's own user, with no group or other bits. The value is the file's bytes less one last newline, from 8 bytes to 32 KiB, with no NUL byte. The remove takes those files with the data dir.

The approver's key line, from `--approver`, is in the record of the key lines with the identities' lines, so the remove takes it out as it takes out theirs. It has the form of an identity's line, with the comment `cybri-approver:<name>`. The policy also names the approver with that public key: cybrid checks the signature of each approval with it (hv's decision 94). The host holds the public key alone. The private key stays with the client: only `cybri approvals.list` and `cybri approvals.grant` use it, and it can have a passphrase, which ssh asks for at the terminal (hv's decision 96).

Before its first change, the install runs the cases of the policy: the binary that will serve the filled policy checks it with `cybrid cases` and the cases of `cases.json.in` (on gyges, `cases-gyges.json.in`), once for each identity's name, and a miss stops the install (hv's decision 89). `tests/cases.bats` checks the output of each policy writer of the tree with the same cases.

## The work directory

The seats put the spike's own work on kovacs by hand, in one directory, `$HOME/work/cybri-dc`. No script makes it. By kovacs-sysadm's listing on 2026-11-28, it holds:

- `cybri/`: the clone of the Cybri tree that each window's install ran from, made from the bundles, with the build of windows 1 and 2 in `native/rust/target/`.
- The bundles of the Cybri tree, `cybri-<revision>.bundle`: five, from window 1's first tries and from windows 1 and 2.
- `window1.zsh`, `window1b.zsh`, `window1b2.zsh`, and `window2.zsh`: the drivers of windows 1 and 2.
- The runs directories of the drivers: `runs-1/` of window 1's first run, `runs/` of `window1.zsh`, `runs-1b/` of `window1b.zsh`, and `runs-<window>-<stamp>/` of `window1b2.zsh`, `window2.zsh`, and window 3's `window3.zsh`.
- `core.pub`, the public key of the identity core, and `approved-line.txt`, the line of `authorized_keys` that kovacs-sysadm approved for that key. Window 1's install read them. Nothing reads them now.
- `w2-cc/`: cc's files for window 2's replay of `tests/step2.bats`.
- `w3-cc/`: the files of window 3 that kovacs-sysadm read, from dc and cc: the bundles `cybri-5b5fca0.bundle` and `devbin-2a8c48c6.bundle`, the drivers, the copies of the spike's files and of `tests/step2.bats`, with the diff of that test since window 2, cc's list of the gates' commands, the notices, and cc's run directory of window 3's record run, `record-<stamp>/`.

The remove of 2026-12-01 took that directory. The seats made it again for acts 2 to 4 of ST9bc6d82. It holds:

- `act2/`: act 2's driver `act2.zsh`, the bundle `cybri-7560d48d.bundle`, the public keys `core.pub` and `approver.pub`, and act 2's runs directory.
- `cybri/`: act 2's clone at 7560d48d, which the install of act 2 ran from, with its release build in `native/rust/target/` and devbin's logs in `tmp/`.
- `act3/`: cc's six copies for act 3's replay of `tests/step2.bats`: `step2-live.zsh`, `live-wrap.zsh`, `step2.env`, `step2.bats`, `replay.bash`, and `proof`.
- `act4/`: act 4's drivers `act4.zsh` and `act4m.zsh`, the bundles `cybri-b96b6f48.bundle` and `cybri-a83b8b71.bundle`, the runs directories `runs-<stamp>/` of its three runs, and two clones: `cybri/` of run 2, and `cybri-<stamp>/` of run 3, each with its build and devbin's logs.
- `remove/`: the driver of the remove of acts 2 to 4 and its runs directories, when that remove runs.

`remove.zsh` does not take this directory, because the remove runs from the clone in it. After the remove, in the same window, dc takes it away with `rm -rf -- "$HOME/work/cybri-dc"`, and kovacs-sysadm checks that it is gone.

## Outside the install and the work directory

Three things that the spike put on kovacs stay after the remove.

- Gems of Homebrew. In window 2, a test of devbin in a job ran `brew style`, and Homebrew's bundler changed 10 gems in Homebrew's vendor directory. hv's decision 42 keeps them, because they equal Homebrew's lock. Since window 3, the gates' PATH has no brew (`gates.zsh`).
- Crates in cargo's cache. The builds of windows 1 and 2 ran cargo with the account's own cargo home, so cargo keeps the crates of Cybri's `native/rust/Cargo.lock` in `$HOME/.cargo/registry`. By kovacs-sysadm's read on 2026-11-28, the first build fetched 12 crates that no other lock on kovacs names: block-buffer, cpufeatures, crypto-common, digest, errno, hashbrown, hybrid-array, itoa, sha2, syn 3.0.10, thiserror, and thiserror-impl. The other crates of the lock were in the cache before, or other locks on kovacs name them too. The remove has no step for them, because the cache is the account's and other builds share it. hv's decision 51 keeps them as part of that shared cache, and kovacs-sysadm agrees. From the host bank's install on, devbin's tasks get `RUSTUP_TOOLCHAIN=stable-aarch64-unknown-linux-gnu`, `RUSTUP_AUTO_INSTALL=0`, and `CARGO_NET_OFFLINE=true` from the policy (`policy.json.in`, hv's decision 51), so that a job installs no toolchain and fetches no crate.
- Lines in the journal. cybrid's unit and each job's unit log to the account's user journal, and sshd logs each ssh login of the spike to the system journal. The remove does not take these lines, because journald cannot drop the lines of one unit alone. journald's own retention takes them away.

## On gyges

### The install on gyges

On gyges, `install.zsh` runs from a clone in the work directory, with GNU coreutils' and gnu-tar's gnubin dirs first on its PATH. It puts these in place, and `remove.zsh` takes each one away:

- The binaries `cybri`, `cybrid`, and `cywkr`, in `$HOME/.local/bin`. They are a copy of one release build on rhadamanth, so the clone holds them in `native/rust/target/release/` with the record `copied-build.sha256`: the id of the `native/rust` tree that the build read, and each binary's sha256. On rhadamanth, the person who copies the build writes the record with `cybri_copied_record` of `layout-added.zsh`, beside the install's reader of it. With no tree given, the writer refuses a `native/rust` that differs from its HEAD and a binary that is not the build of the sources as they are. The install refuses a binary that is not in that record, and a clone whose `native/rust` is another tree. The remove takes away each binary that is the one in the install's record.
- The config dir, `$HOME/.config/cybri`: the policy, from `policy-gyges.json.in`, and the install's records, which name the sha256 of `layout.zsh` and of `layout-macos.zsh`, and the name of each temp file that the install writes before a rename. The remove takes this dir away last.
- The data dir, `$HOME/.local/share/cybri`: cybrid's state, with each job's dir, the bare mirror `repos/devbin.git`, the cache, the task's HOME `task-home`, the agent's plist `cybrid.plist`, and cybrid's two log files `cybrid.out` and `cybrid.err`. A job's workspace, cache, and temp dir are in cybrid's state. An install by scripts that have `layout-added.zsh` also makes the secrets' directory, `state/secrets`, empty and at mode 0700, as on kovacs. The remove takes the data dir away whole.
- The dir of cybrid's socket, `$HOME/.local/state/cybri`, which cybrid makes when it starts. The remove takes it away.
- cybrid's launchd agent, `cybri.cybrid`, in the account's user domain of launchd, from the plist in the data dir. It is launchd's state, and not a file. The plist is not in the LaunchAgents dir of the account's Library, so it does not load at a login at the screen. It sets ProcessType Interactive, because launchd throttles the CPU and the I/O of an agent with no ProcessType. It sets LimitLoadToSessionType Background, because the user domain of an ssh login is a Background session, and launchd loads an agent with no session type only into Aqua, the session of a login at the screen. It does not come back after a restart of gyges. The remove first ends each job that runs through the client, because a job's cymgr runs in a session of its own and goes on when cybrid stops. Then it boots the agent out, and waits until no cybrid of the bin dir serves.
- One line at the end of `$HOME/.ssh/authorized_keys`, for the identity core, in the form of hv's decision 29: restrict, from with rhadamanth's one address as gyges sees it, and the forced command of `cybrid bridge`. An install with `--approver` appends a second line, for the approver, in the same form with the comment `cybri-approver:<name>`. Its policy names the approver with that public key. The remove takes out each line of the install's record, and keeps each other line.

### The work directory on gyges

The seats put the spike's own work on gyges by hand, in one directory, `$HOME/work/cybri-dc`. `$HOME/work` was on gyges before the spike, with other files in it, and the spike makes only `cybri-dc` there. The work directory holds the clone of the Cybri tree that the install runs from, made from a bundle, with the copied build in it; the public key of core and the approved key line; the drivers of the acts; and their runs directories. After the remove, in the same window, dc takes `$HOME/work/cybri-dc` away with `rm -rf`, and gyges's sysadmin checks that it is gone. `$HOME/work` stays.

### Outside the install and the work directory on gyges

- Lines in the unified log. sshd logs each ssh login of the spike, and launchd logs the agent's start and stop. The remove does not take these lines, and the log's own retention takes them away.
- The per-user temp dir. cymgr gives each task a TMPDIR in its job's dir, but a tool that does not read TMPDIR, eg macOS's mktemp with no template, writes in the per-user temp dir. Each run lists that dir before and after, and dc takes away each file that a run left there.
- Spotlight indexes the data volume. Not read: whether it indexes `$HOME/.local/share/cybri`. A file that keeps Spotlight out of that dir is a write too, so it waits for hv's go.
- gyges's own backup tool, which backs up to a disk of its own. Not read: whether it takes the data dir.
- Homebrew. A task's PATH starts with Homebrew's bin dir, which holds brew, because the task's tools are there, and gyges's cargo is Homebrew's. On kovacs, hv's decision 42 took brew off the gates' PATH after a test of devbin ran `brew style`. By dc's read of W1's tests at its 8 revisions, no test that W1 runs calls brew. A workload that calls brew needs its own read first.

### On rhadamanth, for the client

- A known-hosts file with gyges's host key alone, checked against the fingerprint that gyges's sysadmin gave by live message. Its host field is hashed, in the form of `ssh-keygen -H`, so that the file holds no address in clear text. It is in the harness's scratch, and it goes with that scratch.
- The client's destination for gyges. It goes to each run by an env pair from a live message, and never in a file, because the client's ssh reads no config file (`-F /dev/null`).
- The private half of core's key, which kovacs's line uses too. Its place goes by live message only. dc deletes it after the remove has run on both hosts.
