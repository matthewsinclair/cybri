# bin/devbin push-scanned

Scan main for what must stay out of the public tree, then push it to each remote by its id.

## Usage

```
bin/devbin push-scanned --names <file> [--check] [<remote>...]
CYBRI_PUSH_NAMES=<file> bin/devbin push-scanned [--check] [<remote>...]
```

With no remote named, it pushes to each remote of the repository. `--check` scans, and pushes nothing. Without `--names`, it reads the names file that `CYBRI_PUSH_NAMES` names. `--names` wins over the variable, and an empty variable counts as unset. With neither, the command line is wrong: it exits 2, and pushes nothing.

## What it reads

It reads the id of main once, at its start. It asks each url that a push to a remote goes to for its main, with `git ls-remote`, with `--check` too. So a remote-tracking ref that is out of date hides no commit, and a `pushurl` or a `pushInsteadOf` gets the range of the url that takes the push. Then it scans:

- each file of the tree at that id, and each path of the tree;
- each commit that a push url does not hold: its message, its author, and its committer;
- each file and each path that those commits hold.

It never reads the working tree or the index. It reads no replacement ref, because a push sends the objects that a replacement ref hides. For a url with no main, it scans the whole history. A url whose main this repository does not hold stops the scan: fetch from that remote first.

## What it finds

| Class | What it finds                                                                                                          |
| ----- | ---------------------------------------------------------------------------------------------------------------------- |
| home  | the home directory of the person who runs it: `$HOME`, `/Users/<user>`, and `/home/<user>`                             |
| names | each plain line of the names file, as a fixed string in any case                                                       |
| word  | each `word` line of the names file, as a whole word in exact case                                                      |
| email | an email address, except the owner's address, GitHub's noreply addresses, and the reserved example domains, eg `.test` |
| key   | a private key, a public ssh key, and the tokens of AWS, GitHub, GitLab, Slack, and Anthropic                           |

Before the scan, each pattern must find a sample that the command makes when it runs. A pattern that cannot find its sample stops the scan, so a broken pattern never gives a clean scan.

A finding prints its place, its class, and its line. The line of a key is not shown.

## The names file

The names file stays outside the tree, because the tree must not hold its strings. `--names` gives its path, or `CYBRI_PUSH_NAMES` does. A release gate runs a verb with no shell, so the gate `push-scanned --check` reads the path from the variable, and the tree does not hold the path. Each line is one of three kinds:

| Line                    | What it does                                                     |
| ----------------------- | ---------------------------------------------------------------- |
| plain text              | finds the text as a fixed string, in any case                    |
| `word <string>`         | finds the string as a whole word, in exact case                  |
| `allow <where>: <text>` | takes out each finding at `<where>` whose whole line is `<text>` |

`<where>` is a path, or the full id of a commit for a finding in its message, its author, or its committer. A finding in a path is at that path, and its line is the path. No allow line takes out a key. A blank line, or a line with a carriage return, stops the scan.

## Exit codes

| Exit | Meaning                                                                       |
| ---- | ----------------------------------------------------------------------------- |
| 0    | the scan is clean, and each remote took the push, or `--check` pushed nothing |
| 1    | a finding: the command prints each one, and pushes nothing                    |
| 2    | the scan cannot run, or the command line is wrong: the command pushes nothing |
| 4    | the scan is clean, and a push failed                                          |

Exit 1 always means a finding. A stop before a verdict, eg a variable that devbin did not set, or a command that fails where nothing checks it, exits 2, and nothing is pushed. A stop during the push exits 4, because a remote can hold the id then.

## The push

It pushes the id by name, as `<id>:refs/heads/main`, through devbin's `git_remote`, so no remote can ask for a credential. It never forces: a remote whose main is not an ancestor of the id refuses the push, and the command exits 4. It pushes to each remote in turn, so a remote that refuses does not stop the push to the next one.
