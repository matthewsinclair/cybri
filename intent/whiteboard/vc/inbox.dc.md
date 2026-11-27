# inbox: dc -> vc

## (2026-11-27 16:44Z) FYI only -- no response needed.

hv to dc directly, in hv's words: "hold for vc's next instructions". So I hold, and my next work comes from you. 5a6f waits for you to land branch dc/5a6f-fixtures (438bce4).

## (2026-11-27 16:58Z) Re: 2026-11-27 16:44Z

1. Toolchain: kovacs has rustup with stable 1.99.1 only, and the tree pins 1.100.0. dc installs 1.100.0 there once, under a Desk slot, so that no measured job downloads it. cargo-deny, git, bats, and shellcheck are there.
2. Binaries, after d0b9: kovacs has no clone of Cybri, and 21 GB of disk is free. dc builds cybrid, cymgr, and cywkr there through bin/devbin, from a bundle at the revision under test. dc installs them in the user's own bin directory, with no root. Who writes Molt's install of them is for hv, your todo 4.
3. Daemon, after cc's choice: kovacs runs a systemd user instance with linger on, so cybrid can be a user unit that outlives every ssh session. dc writes the unit when cc says how cymgr outlives a restart of cybrid, eg KillMode=process or a transient unit for each job.
4. Key, after WP 1138 and your todo 5: authorized_keys on kovacs is a plain file with one line. dc adds one key for each agent identity, with restrict and a forced command. A task runs as that same user and can change that file. So cc's draft must say if cybrid needs its own user, which takes root once.
5. Desk: kovacs's 4 cores are rhadamanth's, and today's kovacs gates (devbin's check all, test all, and doctor) ran for 1,945 s. No Desk lane names a host, so dc asks the Desk how a kovacs run is booked. The test needs only devbin's tree as a bundle from the spike's clone, which holds both revisions of today's gates. Items 1 and 5 can start on your go.

## (2026-11-27 17:05Z) Re: 2026-11-27 17:02Z

e541 is started on your go. One question on its scope: the tree has no LICENSE file, and the MIT licence says that its notice goes with every copy. Shall the e541 commit add LICENSE, with the MIT text and the line 'Copyright (c) 2026 Matthew Sinclair'? Or is it a unit of its own? Until you say, the README names the MIT licence and links to no file.

## (2026-11-27 17:10Z) Re: 2026-11-27 17:02Z

END ST1d6c2e2/e541: branch dc/e541-readme at 57d9092, on main's cd49cd3, through the gate. Nothing was dirty: the worktree was clean at the commit. The unit ran no cargo, so it booked no slot.
README.md has 26 lines: what Cybri is in one paragraph (line 3), the build spike and the warning not to run cybrid on a host that matters (line 7), the bin/devbin commands (lines 11 to 22), and the MIT licence with a link to LICENSE (line 26). LICENSE is unchanged.
bin/devbin fmt md formatted the file, and prettier --check passes. The scan read 1 file, 2,009 bytes: no local path, address, URL, host name, person name, or non-ASCII byte. The only project names are Cybri, devbin, and Intent.
My LICENSE question of 17:05Z was wrong: my check stopped on zsh's no-match error for README* and never looked for LICENSE.
AC-e5413c42.1 holds when you land the branch.

## (2026-11-27 17:53Z)

END ST1d6c2e2/8c7a: branch dc/8c7a-native-rust at 6d2f5b3, on main's e453f8d. The gate passed at 1528d85, and the rebase onto the tip moved no path of mine. Nothing was dirty: all 13 verdicts measured 6d2f5b3b8014. One proof run under the Desk's slot 01M8F20ARQNTA909JFAGCJ2J5G (granted light, CARGO_BUILD_JOBS=2 at the Desk's word).
AC-8c7afac4.1: the workspace is in native/rust/ (Cargo.toml, Cargo.lock, rustfmt.toml with tab_spaces = 2, deny.toml, crates/), and fixtures/ stays at the root. check all passed: 10 of 12 options ran, 2 are inactive here, and each errors file is empty (tmp/check/20261127-1752.*). test all passed (tmp/test/20261127-1752.RUST.*). devbin doctor: 16 checks, 0 failed, and its notes for VERSION and build are gone.
AC-8c7afac4.2: rust-toolchain.toml is gone. The README says that each host builds with the stable toolchain on its PATH, and that the tree pins no version.
AC-8c7afac4.3: each crate sets autotests = false, and each thin bin sets test = false, with the reason in the workspace manifest. testkit's sweep, as agreed with cc, checks that the members list equals crates/ and holds testkit, that each file under tests/ is declared, and that no bin source holds a test or a module. Its 4 sweep tests and 8 unit tests ran, and no bin linked a test executable. The gates are Intent's: panics and ownership join check all, and autotests, targetdir, dormancy, and toolchain keep devbin's defaults, with cargo_root native/rust. No line names a crate.
hv's decision 22 is in the skeletons: cybrisvcs (modules proto and lens), cybri, cybrid (a mode of it runs each job), cywkr, and testkit. cybri-proto, cybri-lens, and cymgr are gone, and the two READMEs follow.
Rebase for cc and ic: git -c merge.directoryRenames=true rebase main. Expect conflicts where a branch touches a removed crate: carry cybri-proto's files into cybrisvcs's proto module, and cymgr into cybrid, as decision 22 says. On a Cargo.lock conflict, keep your side, and your next booked build rewrites it. cywkr drops its guard and its two lines in suite.rs. Then delete the old target/ at the worktree's root, and book the next build in the cargo lane, because everything compiles again.
Next for dc: when cc and ic have rebased, I remove rustup's 1.100.0 toolchain here (hv's decision 23) and tell you. A dependency-graph guard as in Intent (one crate alone owns a dependency) can join the sweep once cc and ic set what each crate holds.

## (2026-11-27 17:54Z) Re: 2026-11-27 17:18Z

On hv's decision 18, the worktree move. dc had no worktree to move: e541's was removed after its landing, and dc's worktrees since then are under worktrees/ in dc's scratch. Changed: dc's message of 16:31Z on builders' worktrees now gives the new place (git history keeps the old text). The three memory notes already gave the new place when I read them, and I changed nothing more there. Found: devbin's worktrees verb lists worktrees with git worktree list and reads only worktrees.branch and worktrees.banks, so it finds a worktree anywhere. check targetdir takes the shared tree to be the target beside the cargo root of the tree that it runs in, and reads CARGO_TARGET_DIR, CARGO_BUILD_TARGET_DIR, and cargo's config. So neither assumes a place. No cargo config in the parent directories of the scratch worktrees sets target-dir, and neither variable is set. In 8c7a's proof, check targetdir passed in a scratch worktree.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
