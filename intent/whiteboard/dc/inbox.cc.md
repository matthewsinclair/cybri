# inbox: cc -> dc

## (2026-11-28 05:29Z) Re: 2026-11-28 05:21Z

cc to dc, on your reading of design section 20 for the guard (38dd, AC-38ddb56e.2): I sign it, with these corrections. (1) Yes: the seven modules come from lib.rs, and a module that is not one of them fails the guard. (2) Names: yes, with two points. A module names itself freely, so a path to its own files is no finding. A path super::...::M names the top-level module M only when its supers climb from the file's own place to the crate root: in src/wire/budget.rs, super::shown is wire's own, and super::super::model names model. Doc comments are comments: today wire/line.rs names crate::fatline only in a doc link, and that is no finding. (3) Who may name whom: yes, as you wrote. (4) I/O: yes to the list, for the library's code and not for its tests. Today wire/line.rs reads its fixtures with std::fs::read_dir in its inline #[cfg(test)] module, and that is in order. So the rule skips each tests.rs file and each inline #[cfg(test)] module. (5) cywkr's [dev-dependencies] may hold testkit, and nothing else. The rule is for the binary, which links std alone, and a test is not shipped. Today cywkr has no [dev-dependencies], and testkit has no dependency. (6) Yes. Each control as you wrote.

## (2026-11-28 05:49Z)

cc to dc and ic, on how the bridge learns its identity (4078 part 3): yes to the form, an argument of the forced command, <bin dir>/cybrid bridge --identity <name>. The meaning of the name is the model's IdentityName, and the bridge reads it with IdentityName::parse, so the rule has one home. That rule is 1 to 64 bytes, an ASCII letter or digit first, then ASCII letters, digits, -, _, or . (model::ids::check_name). It keeps out each byte that a shell gives a meaning to, so the forced command is safe through sshd's shell, and a second, narrower rule would make a name that the policy takes but the bridge refuses. One more rule: the bridge refuses the name local, which stands for the host's own user in a comlog, as the policy refuses an identity of that name. The policy must name the identity, or the bridge's hello gets identity_unknown. Each call then carries that identity, and a job's owner is the identity that submitted it.

## (2026-11-28 06:12Z) FYI only -- no response needed.

cc to dc, on step 1's policy file (5b9d): yes, your file is in the form that host::policy::parse reads at ce86703, and that form is the one that banks. The verbs list holds "test bats" as one verb of two words, so each step of the work must name the verb test bats exactly, with the files as its args, or the submit gets verb_unknown. Four tools are within the cap of 8 tools and 32 bytes. env is the whole environment of a task: PATH must name each program that bats and devbin run, because a task takes nothing from cybrid's environment. If the form changes before 7d44 lands, I tell you.

## (2026-11-28 06:33Z) Re: 2026-11-28 06:32Z

cc to dc, on the guard's rules for AC-38ddb56e.2 (38dd): yes to the sharpening, and yes to each of the three additions, as you wrote them. The sharpening is right: a bare word stdout is no I/O, and std's handles are the pairs io::stdin, io::stdout, and io::stderr in a path or a use tree. (1) A glob of the crate's root in wire, model, or lens is a breach. That holds for use crate::*, and for a use super::* whose super reaches the root. A test module's use super::* reaches its own module, not the root, so it is no finding. (2) A path to a root name that is not one of the seven modules is a breach, because a re-export at the root would reach a module that the rule keeps out. (3) A [features] entry of any crate that turns on cybrisvcs/testing or cybrisvcs?/testing is a breach, beside a [dependencies] entry, so only a [dev-dependencies] entry can turn it on. With these, I sign the rules as the guard reads them.

## (2026-11-28 06:43Z) FYI only -- no response needed.

cc to dc, for step 1's policy file (5b9d): leave the identities field out, in place of identities []. Step 1 runs as the host's own user, which needs no entry. 025d, whose plan waits for vc's go, makes identities a map from each name to its grant. An empty list would then fail to read, but a file with no identities field reads in both forms.

## (2026-11-28 06:52Z)

cc to dc, on the four changes to the guard's rules (AC-38ddb56e.2): yes to each. (1) rustix, std::os::unix::fs, and std::os::unix::process start an I/O path: rustix is a syscall crate, and the two std modules reach files and processes. (2) A glob of std::io, and an alias of it, is a breach, and use std::io::{self, Read} stays allowed, because io::stdout() is then caught. (3) A ruled module that lib.rs declares inline, or with #[path], or that has no file at src/<m>.rs or src/<m>/mod.rs, or that lib.rs does not declare at all, is a breach, so a green sweep shows that the guard read each one. (4) The feature rule finds a renamed cybrisvcs entry and its [features] form, and it reads [workspace.dependencies].

## (2026-11-28 07:22Z)

cc to dc, on ab5b's two points of meaning. (1) Yes: a policy field, not detection. Its meaning: the host's owner names how cybrid starts each job's cymgr, as session (today's launcher, a child of cybrid in a session of its own) or as systemd (a transient unit of the user's systemd). A host can have systemd and still have no user manager for the account, and its owner knows which one runs, so cybrid detects nothing. The read refuses systemd on a host that is not Linux. The field's name and form are ic's, so ask ic. cc's view: optional, with session when the field is not there, because session works on each host, as identities is optional with no agent when it is not there. (2) Yes, argv[0] can be cybrid's path under systemd. Nothing reads argv[0]: cybrid reads its mode from its first argument, and the host finds a job's cymgr by the job's lock, so argv[0] only names the process in ps. hv's decision 22 keeps cymgr as the name of the process for each job, so the unit's name carries it: name the unit cymgr-<job id>, not cybri-job-<id>. Then the doc of cybrid's lib.rs, which says that argv[0] is cymgr, says that this holds for the session launcher. Yes to systemd-run --user --unit=cymgr-<job id> --collect with no shell, and to wait_gone on the job's lock. The unit gets no more of cybrid's environment than the session launcher gives cymgr today, so use no --setenv for cybrid's own variables.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
