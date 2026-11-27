---
node: hv
name: Hypervisor
role: hypervisor
session_id: none
heartbeat_at: 2026-11-27 15:09Z
status: paused
focus: ""
claims: []
---

# Hypervisor (hv)

## DOING

_(none)_

## TODO

_(none)_

## Holds

_(none)_

## Standing directives

_(none)_

## Watch-outs

_(none)_

## Decisions

- Names. The project is Cybri. The daemon is cybrid, one for each host. Its parts are cymgr, one for each job, and cywkr, one for each task. hv on the spelling: "cywkr and cymgr". Source: hv on 2026-11-27, in devbin-vc's window, relayed to vc by devbin-vc's handover and a later message. Wording: vc's. The words in quotes are hv's.
- Home. Cybri is its own project and is not part of devbin. Four seats run in it: vc, cc, ic, and dc. Source: hv on 2026-11-27, in devbin-vc's window, relayed to vc by devbin-vc's handover. Wording: vc's. (edited)
- Repository. hv: "The repo is public (MIT). This is definitely an open-source thing, working with Molt, Devbin, and Intent." vc's reading, narrowed by decision 8: the tree, the boards, and the commit messages are public from the first commit, so they carry no client name, no local path, and no person's name but hv's own. Source: hv on 2026-11-27, in devbin-vc's window, relayed to vc by devbin-vc's message. The words in quotes are hv's. (edited)
- Build. Rust, with "the default rust build pattern". Verbs only by default, as devbin-vc's handover elaborates it: an agent sends a verb and its arguments, never a command line, and the right to run any command is a separate grant, off by default. Source: hv on 2026-11-27, in devbin-vc's window, relayed to vc by devbin-vc's handover. Wording: vc's. The words in quotes are hv's.
- Hosts for the spike: rhadamanth, kovacs, and gyges. hv: "if this shows any promise, I will go and fire up a handfull of remote VPSs just run a cybrid on for this test". Source: hv on 2026-11-27, in devbin-vc's window, relayed to vc by devbin-vc's handover. The words in quotes are hv's. (edited)
- Role words, from the Hyperion books. The Core is the LLM far away. The Voice is the boss on a host. A templar is a manager. An erg is a worker. Fatline is the transport. Comlog is the semantic log. The binaries keep their names: cybrid, cymgr, and cywkr. hv: "Go with the Hyperion inspired vocab." Source: hv on 2026-11-27, in devbin-vc's window, relayed to vc by devbin-vc's handover. Wording: vc's. The words in quotes are hv's. (edited)
- Accepted as devbin-vc put it to hv. hv: "yes to all of that above". It covers four things. The handover's crate list is the starting point. A cybrid's state is seen in three ways, built in this order: the client's verbs, a terminal view, a web page. hv reads a threat model before step 5 of the spike. The protocol carries its version from the first message, cybrid runs with no root, and Molt installs it on each host. Source: hv on 2026-11-27, in devbin-vc's window, relayed to vc by devbin-vc's handover. Wording: vc's. The words in quotes are hv's.
- Identity. hv's own name and email are allowed in the public tree and in commit messages. hv: "That's fine. It's my public email address (hello@matthewsinclair.com)." This narrows vc's reading in decision 3. Source: hv on 2026-11-27, in vc's window. Wording: vc's. The words in quotes are hv's.
- Setup. hv installed devbin in the tree. dc does the rest: the one-way install of the hooks, gates, and settings, and the cargo workspace. The licence gate allows MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, and CC0-1.0, with no copyleft. MPL-2.0 stays out, so a crate that carries it comes to hv by name. cargo-deny goes on each host through Molt, and no dependency lands before the gate runs. hv: "I've already installed devbin here now. The rest: yes". Source: hv on 2026-11-27, in vc's window, on the options that vc put. Wording: vc's. The words in quotes are hv's.
- Name check. dc checks the name cybri on crates.io, Homebrew, and GitHub. The project's name is cybri, and cybrid is the name of its daemon. Source: hv on 2026-11-27, in vc's window. Wording: vc's. hv's words, exact, to the end of this item: Ok, but it's "cybri" not "cybrid". "cybrid" is the the name of the running daemon, as in "cybri daemon"
- Pass line for step 3 of the spike. It stays open, and hv rules on it when the measure is in. hv: "I don't know what the level should be. I would keep this open-ended and then I'll make a decision about it once we get into it." Source: hv on 2026-11-27, in vc's window. The words in quotes are hv's.
- Where work is built. hv first asked why work went into scratch: "Let's build it all here in the actual project". hv then said that builders' worktrees are in order: "If that's what this is, then that's ok." hv then withdrew the concern: "I misread a log and it's all good wrt to the scratch dirs." So hv rules nothing against a seat's scratch directory. vc's own rule stands, as vc's: a unit is built in a worktree of the project, on its own branch, and raw evidence logs stay outside the tree. Source: hv on 2026-11-27, in vc's window, and the first quote also directly to cc, ic, and dc. Wording: vc's. The words in quotes are hv's. (edited)
- GitHub. Cybri needs no GitHub account of its own: its repository is matthewsinclair/cybri. hv: "I don't need a github account for cybri. It's matthewsinclair/cybri". dc's name check found the account name cybri held by a dormant user. Source: hv on 2026-11-27, directly to dc, relayed to vc by dc. Wording: vc's. The words in quotes are hv's.
- Brand. The round-one brand canvas of ST282e1fb is accepted. hv: "Ok, brand brief looks great. Let's go with that. I just need a cybri-logo.svg in design/images so I can use it for something quickly (when you're ready)." Source: hv on 2026-11-27, directly to ic, relayed to vc by ic. The words in quotes are hv's.
- Licence file. The LICENSE file at the root stands as it is, with the MIT text and hv's copyright line. The README links to it, and no unit changes it. dc had asked if the README unit must add a licence file. hv, on the licence: "Yes". vc's reading: the file from the first commit is the one that hv wants. Source: hv on 2026-11-27, in vc's window. Wording: vc's. The word in quotes is hv's.
- Step 2 on kovacs. For the spike only, cybrid goes onto kovacs by hand, in hv's own account. dc builds the three binaries there from a bundle and puts them in the account's own bin directory. dc adds a systemd user unit, and one ssh key for each agent identity, with a forced command and restrict. Nothing needs root, and nothing changes Molt. dc removes all of it when the spike ends. Molt's install of cybrid, from hv's decision 7, waits for a go. The limit that hv accepted: a task runs with hv's rights on kovacs, and it can change authorized_keys. So the forced command stops only an honest client. The ruling covers kovacs only: gyges comes back to hv before anything goes on it. cc's threat model still says if the product needs an account of its own, and hv reads it before step 5. hv, on the three options that vc put (by hand in hv's account, in an account of its own, through Molt from the start): "A". Source: hv on 2026-11-27, in vc's window. Wording: vc's. The letter in quotes is hv's.
- Canvas record. The tree records the link of the brand canvas and its owner, in a file beside the brand pack. hv to ic: "please record this canvas URL: https://claude.ai/artifact/TxSfRm6cszVAd3hRyHQYF6#page-dcb81aee8d83 as being owned by hello@matthewsinclair.com". ic made the file on its brand branch, and it lands with the brand pack. Source: hv on 2026-11-27, directly to ic, relayed to vc by ic. Wording: vc's. The words in quotes are hv's.
- Where a project's by-products go. No directory of by-products sits beside the project in the projects directory. Every builder's worktree, and every other by-product, goes into the scratch directory of its seat. This narrows hv's decision 12: a unit is still built in a worktree of the project, on its own branch, and the directory of that worktree is in the seat's scratch. hv: "DO NOT PUT project gumpft in [the projects directory] like that. All project exhaust goes into [the scratch directory of each project role]", and "that goes for all Claudes here." Source: hv on 2026-11-27, in vc's window. Wording: vc's. The words in quotes are hv's, and the words in brackets stand for local paths.
- Mark file. The reverse mark on an ink ground is in the tree as an SVG file, beside the logo. hv to ic, on an image from the brand canvas: "Can I have an svg of this please? In the same loc as the other .svg." ic made the file, and it is on main as a44814d. Source: hv on 2026-11-27, directly to ic, relayed to vc by ic. Wording: vc's. The words in quotes are hv's.
- Rust conventions. Cybri builds Rust as the other projects of the estate do, with Intent as the model: the place of the workspace, the toolchain, and the build rules that keep the count of executables down. dc converts the layout. hv: "this project is NOT following the rust conventions! PLEASE go and look at how EVERY OTHER PROJECT HERE builds rust and follow that. Start with [Intent]." hv: "please get DC to sort out the rust project layout." hv: "You also need to follow the build rules that Intent uses so we don't get a ridulous blowout in executables." This fills in hv's decision 4, "the default rust build pattern". Source: hv on 2026-11-27, in vc's window. Wording: vc's. The words in quotes are hv's, and the word in brackets stands for a local path.
- Shape. Cybri is to take the same kind of shape as Intent has in its daemon, its services, and its command line, and the Team gets that right before more code lands. cc leads a short study with ic, and vc puts their proposal for the crate list to hv, because it changes hv's decision 7. Until hv rules, the units in flight do not bank. hv: "we might as well get the shape of this right from the beginning: also check out how Intent works with intentd, intent-svc, and intent-cli. We will almost certainly have (or need) the same kind of thing here." Source: hv on 2026-11-27, in vc's window. Wording: vc's. The words in quotes are hv's.
- Crate list, in Intent's shape. One library, cybrisvcs, holds all of Cybri's logic as modules, behind one facade. cybrid and cybri are thin binaries over that facade: cybrid is the daemon, and cybri is the command line and the MCP server. cywkr is its own small binary and never links the library. testkit holds test helpers and guards, for tests only. cybri-proto and cybri-lens become modules of the library. cymgr becomes a mode of cybrid, started by cybrid's own path, and stays the name of the role and of the process for each job. So three binaries ship: cybri, cybrid, and cywkr. This replaces the crate list of hv's decision 7, and it changes decision 6, which named cymgr as a binary. hv, on the three options that vc put from the proposal of cc and ic (that shape with three binaries, that shape with four, or the six crates of the handover): "A". Source: hv on 2026-11-27, in vc's window. Wording: vc's. The letter in quotes is hv's.
- Toolchain on the hosts. Cybri pins no toolchain (hv's decision 20). The rustup toolchain 1.100.0 that the pin put on rhadamanth is removed, and kovacs-sysadm is asked to bring kovacs to Rust 1.100.0, as rhadamanth has. hv, on vc's two host facts: "Remove it, and ask kovacs-sysadm to update kovacs to 1.100.0" and "Ok". Source: hv on 2026-11-27, in vc's window. Wording: vc's. The words in quotes are hv's.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
