#!/usr/bin/env bats
#
# push-scanned.bats -- bin/devbin push-scanned, the scan before a push to the
# public remotes (ST1d6c2e2/6ffdb33d).
#
# AT-6ffdb33d.1 covers AC-6ffdb33d.1. The command reads one commit id, and
# never the working tree. It scans the whole tree at that id, and each commit
# that a remote does not hold. It finds each class. A finding pushes nothing,
# and a scan that cannot run pushes nothing. A clean scan pushes the id to each
# remote, and never with force.
#
# Each test makes its own scratch repository, with two bare remotes, in its
# own BATS_TEST_TMPDIR, and runs the handler on it with the environment that
# devbin gives a handler. No test writes in the checkout or reads the files of
# another test, so the suite runs in the parallel lane.
#
# The scan of the real tree reads this file too. So this file holds no home
# path, no key, and no address that is not allowed: each sample is put
# together from its parts when the test runs.

bats_require_minimum_version 1.5.0

setup() {
  ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  HANDLER="$ROOT/bin/.devbin/cmd/push-scanned"
  export DEVBIN_LIB="$ROOT/bin/.devbin/lib"
  export DEVBIN_NAME=devbin DEVBIN_COMMAND=push-scanned DEVBIN_INVOKE=bin/devbin
  export TMPDIR="$BATS_TEST_TMPDIR"
  # git reads no configuration of the person who runs the suite.
  export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL="$BATS_TEST_TMPDIR/gitconfig"
  printf '[init]\n\tdefaultBranch = main\n[commit]\n\tgpgSign = false\n' >"$GIT_CONFIG_GLOBAL"
  export GIT_AUTHOR_NAME='Planted Person' GIT_AUTHOR_EMAIL='planted@example.com'
  export GIT_COMMITTER_NAME='Planted Person' GIT_COMMITTER_EMAIL='planted@example.com'
  # The person that the scan runs as, so that the home class has a home of
  # its own.
  PLANT_USER=planteduser
  PLANT_HOME="/home/$PLANT_USER"
  WORK="$BATS_TEST_TMPDIR/work"
  export PROJECT_ROOT="$WORK"
  git init -q "$WORK"
  local remote
  for remote in one two; do
    git init -q --bare "$BATS_TEST_TMPDIR/$remote.git"
    git -C "$WORK" remote add "$remote" "$BATS_TEST_TMPDIR/$remote.git"
  done
  commit_file README 'a clean line'
  push_to one
  push_to two
  BASE="$(main_id)"
  NAMES="$BATS_TEST_TMPDIR/names"
  printf '%s\n' plantedname 'word PlantWord' >"$NAMES"
}

# scan <status> [<argument>...]: runs the handler on the scratch repository,
# as PLANT_USER, with the names file NAMES, and checks its exit status.
scan() {
  local want="$1"
  shift
  run "-$want" env HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER" --names "$NAMES" "$@"
}

# commit_file <path> <line>: writes the line to the file, and commits it on
# the branch that is checked out.
commit_file() {
  mkdir -p "$(dirname "$WORK/$1")"
  printf '%s\n' "$2" >"$WORK/$1"
  git -C "$WORK" add -- "$1"
  git -C "$WORK" commit -q -m "add $1"
}

# commit_message <message>: commits no change, with the message.
commit_message() {
  git -C "$WORK" commit -q --allow-empty -m "$1"
}

push_to() {
  git -C "$WORK" push -q "$1" main
}

main_id() {
  git -C "$WORK" rev-parse refs/heads/main
}

remote_main() {
  git --git-dir="$BATS_TEST_TMPDIR/$1.git" rev-parse refs/heads/main
}

# The main of each remote, on one line.
remote_mains() {
  printf '%s %s\n' "$(remote_main one)" "$(remote_main two)"
}

# range_line <where>: the line in which the scan gave the range to <where>.
range_line() {
  grep -F -- "devbin push-scanned: $1: " <<<"$output"
}

# The samples, each put together from its parts.
sample_home() {
  printf 'see %s/notes\n' "$PLANT_HOME"
}

sample_address() {
  printf '%s@%s' someone mail.planted.net
}

sample_key() {
  printf '%s%s %s %s%s\n' ----- BEGIN OPENSSH 'PRIVATE KEY' -----
}

sample_token() {
  printf 'token %s_%s\n' ghp 0123456789abcdefghij0123456789abcdef
}

@test "a clean scan pushes main's id to each remote" {
  commit_file notes.txt 'a clean line'
  local id
  id="$(main_id)"
  scan 0
  [[ "$output" == *"main is $id"* ]]
  [[ "$output" == *"pushed $id to one"* ]]
  [[ "$output" == *"pushed $id to two"* ]]
  [ "$(remote_mains)" = "$id $id" ]
}

@test "--check scans the range to each remote and pushes nothing" {
  commit_file notes.txt 'a clean line'
  local n
  n="$(git -C "$WORK" rev-list --count "$BASE..main")"
  scan 0 --check
  [[ "$(range_line one)" == "devbin push-scanned: one: $n commit"*" that it does not hold, against its main ${BASE:0:12}" ]]
  [[ "$(range_line two)" == "devbin push-scanned: two: $n commit"*" that it does not hold, against its main ${BASE:0:12}" ]]
  [[ "$output" == *"--check pushes nothing"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "--help prints the usage and pushes nothing" {
  commit_file notes.txt 'a clean line'
  scan 0 --help
  [[ "$output" == *"usage: bin/devbin push-scanned --names <file>"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a remote named on the command line is the only one that it pushes to" {
  commit_file notes.txt 'a clean line'
  local id
  id="$(main_id)"
  scan 0 two
  [ "$(remote_mains)" = "$BASE $id" ]
}

@test "it never forces a push: a remote whose main is not an ancestor keeps its main, and the command exits 4" {
  git -C "$WORK" checkout -q -b side
  commit_file side.txt 'a clean line'
  git -C "$WORK" push -q two side:main
  git -C "$WORK" checkout -q main
  local side id
  side="$(git -C "$WORK" rev-parse side)"
  commit_file notes.txt 'a clean line'
  id="$(main_id)"
  scan 4
  [[ "$output" == *"pushed $id to one"* ]]
  [[ "$output" == *"the push to two failed"* ]]
  [ "$(remote_mains)" = "$id $side" ]
}

@test "it reads main's id, and never the working tree, the index, or another branch" {
  commit_file main.txt 'one plantedname here'
  local id
  id="$(main_id)"
  # HEAD then moves to another branch, so neither HEAD nor the working tree
  # is main when the scan runs.
  git -C "$WORK" checkout -q -b other
  commit_file other.txt "$(sample_key)"
  sample_key >"$WORK/untracked.txt"
  sample_home >"$WORK/staged.txt"
  git -C "$WORK" add staged.txt
  printf 'one %s here\n' "$(sample_address)" >>"$WORK/README"
  scan 1 --check
  [[ "$output" == *"main is $id"* ]]
  [[ "$output" == *"main.txt:1: names: one plantedname here"* ]]
  [[ "$output" != *"other.txt"* ]]
  [[ "$output" != *"untracked.txt"* ]]
  [[ "$output" != *"staged.txt"* ]]
  [[ "$output" != *"README"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "it scans each file of the tree at the id, though each remote holds it" {
  commit_file held.txt 'one PlantedName here'
  push_to one
  push_to two
  local held
  held="$(main_id)"
  commit_file notes.txt 'a clean line'
  scan 1
  [[ "$output" == *"held.txt:1: names: one PlantedName here"* ]]
  [[ "$output" != *"(blob "* ]]
  [ "$(remote_mains)" = "$held $held" ]
}

@test "it scans the message of each commit that a remote does not hold" {
  commit_message 'a message with PlantWord in it'
  local id
  id="$(main_id)"
  scan 1
  [[ "$output" == *"commit ${id:0:12} message:1: word: a message with PlantWord in it"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "it scans the author of each commit that a remote does not hold" {
  GIT_AUTHOR_NAME='Plantedname Person' git -C "$WORK" commit -q --allow-empty -m 'a clean message'
  local id
  id="$(main_id)"
  scan 1
  [[ "$output" == *"commit ${id:0:12} author: names: Plantedname Person <planted@example.com>"* ]]
  [[ "$output" != *"committer: names"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "it scans the committer of each commit that a remote does not hold" {
  GIT_COMMITTER_EMAIL="$(sample_address)" git -C "$WORK" commit -q --allow-empty -m 'a clean message'
  local id
  id="$(main_id)"
  scan 1
  [[ "$output" == *"commit ${id:0:12} committer: email: Planted Person <$(sample_address)>"* ]]
  [[ "$output" != *"author: email"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "it scans each file that a commit in the range adds, though a later commit takes it out" {
  commit_file gone.txt "$(sample_key)"
  git -C "$WORK" rm -q gone.txt
  git -C "$WORK" commit -q -m 'take out gone.txt'
  scan 1
  [[ "$output" == *"gone.txt (blob "*" that a remote does not hold):1: key: (a key, not shown)"* ]]
  [[ "$output" != *"PRIVATE KEY"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "it scans each path" {
  mkdir -p "$WORK/docs/plantedname"
  printf 'a clean line\n' >"$WORK/docs/plantedname/notes.txt"
  git -C "$WORK" add docs
  git -C "$WORK" commit -q -m 'add the notes'
  scan 1
  [[ "$output" == *"a path: names: docs/plantedname/notes.txt"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a commit that each remote holds is not scanned again" {
  commit_message 'a message with PlantWord in it'
  push_to one
  push_to two
  commit_file notes.txt 'a clean line'
  scan 0 --check
}

@test "a remote-tracking ref that is ahead of its remote hides no commit" {
  commit_message 'a message with PlantWord in it'
  local planted
  planted="$(main_id)"
  push_to one
  push_to two
  # Remote two goes back to the base, and refs/remotes/two/main still names
  # the planted commit.
  git --git-dir="$BATS_TEST_TMPDIR/two.git" update-ref refs/heads/main "$BASE"
  commit_file notes.txt 'a clean line'
  local n
  n="$(git -C "$WORK" rev-list --count "$BASE..main")"
  scan 1
  [[ "$(range_line two)" == "devbin push-scanned: two: $n commit"*" that it does not hold, against its main ${BASE:0:12}" ]]
  [[ "$output" == *"commit ${planted:0:12} message:1: word: a message with PlantWord in it"* ]]
}

@test "for a remote with no main, it scans the whole history" {
  commit_message 'a message with PlantWord in it'
  local planted
  planted="$(main_id)"
  push_to one
  push_to two
  git init -q --bare "$BATS_TEST_TMPDIR/three.git"
  git -C "$WORK" remote add three "$BATS_TEST_TMPDIR/three.git"
  local n
  n="$(git -C "$WORK" rev-list --count main)"
  scan 1 three
  [[ "$(range_line three)" == "devbin push-scanned: three: $n commit"*" that it does not hold, it has no main, so this is the whole history" ]]
  [[ "$output" == *"commit ${planted:0:12} message:1: word: a message with PlantWord in it"* ]]
}

@test "it measures the range against the url that a push goes to" {
  commit_message 'a message with PlantWord in it'
  local planted
  planted="$(main_id)"
  push_to one
  push_to two
  # A push to one now goes to three, which holds nothing, and a fetch from
  # one still reads one.
  git init -q --bare "$BATS_TEST_TMPDIR/three.git"
  git -C "$WORK" remote set-url --push one "$BATS_TEST_TMPDIR/three.git"
  scan 1 one
  [[ "$output" == *"commit ${planted:0:12} message:1: word: a message with PlantWord in it"* ]]
  [ -z "$(git --git-dir="$BATS_TEST_TMPDIR/three.git" for-each-ref)" ]
}

@test "a replacement ref hides nothing from the scan" {
  commit_file key.txt "$(sample_key)"
  local blob clean
  blob="$(git -C "$WORK" rev-parse main:key.txt)"
  clean="$(printf 'a clean line\n' | git -C "$WORK" hash-object -w --stdin)"
  git -C "$WORK" replace "$blob" "$clean"
  scan 1
  [[ "$output" == *"key.txt:1: key: (a key, not shown)"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a binary file that holds a finding is a finding" {
  printf 'one plantedname here\0\n' >"$WORK/data.bin"
  git -C "$WORK" add data.bin
  git -C "$WORK" commit -q -m 'add the data'
  scan 1
  [[ "$output" == *"data.bin: names: (a binary file)"* ]]
  [[ "$output" == *"data.bin (blob "*" that a remote does not hold): names: (a binary file)"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "the home class finds the home of the person who runs it" {
  commit_file a.txt "$(sample_home)"
  commit_file b.txt "see /Users/$PLANT_USER/notes"
  scan 1
  [[ "$output" == *"a.txt:1: home: $(sample_home)"* ]]
  [[ "$output" == *"b.txt:1: home: see /Users/$PLANT_USER/notes"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "the names class finds a plain line of the names file in any case" {
  commit_file a.txt 'one PLANTEDNAME here'
  commit_file b.txt 'onexplantednamex'
  scan 1
  [[ "$output" == *"a.txt:1: names: one PLANTEDNAME here"* ]]
  [[ "$output" == *"b.txt:1: names: onexplantednamex"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "the word class finds a word line of the names file as a whole word in exact case" {
  commit_file a.txt 'one PlantWord here'
  commit_file b.txt 'one plantword here'
  commit_file c.txt 'one xPlantWordx here'
  scan 1
  [[ "$output" == *"a.txt:1: word: one PlantWord here"* ]]
  [[ "$output" != *"b.txt"* ]]
  [[ "$output" != *"c.txt"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "the email class finds an address that is not allowed, and no address that is" {
  commit_file a.txt "mail $(sample_address)"
  commit_file b.txt 'mail hello@matthewsinclair.com and noreply@github.com'
  commit_file c.txt 'mail 123+planted@users.noreply.github.com, planted@example.org, and planted@host.test'
  scan 1
  [[ "$output" == *"a.txt:1: email: mail $(sample_address)"* ]]
  [[ "$output" != *"b.txt"* ]]
  [[ "$output" != *"c.txt"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "the key class finds a private key and a token, and never prints the line" {
  commit_file a.txt "$(sample_key)"
  commit_file b.txt "$(sample_token)"
  scan 1
  [[ "$output" == *"a.txt:1: key: (a key, not shown)"* ]]
  [[ "$output" == *"b.txt:1: key: (a key, not shown)"* ]]
  [[ "$output" != *"PRIVATE KEY"* ]]
  [[ "$output" != *"0123456789abcdef"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "an allow line takes out only the finding that it names" {
  commit_file a.txt 'one plantedname here'
  printf '%s\n' 'a clean line' 'one plantedname here' >"$WORK/b.txt"
  git -C "$WORK" add b.txt
  git -C "$WORK" commit -q -m 'add b.txt'
  printf 'allow a.txt: one plantedname here\n' >>"$NAMES"
  local n
  n="$(grep -n -x -F 'one plantedname here' "$WORK/b.txt" | cut -d: -f1)"
  scan 1
  [[ "$output" != *"a.txt"* ]]
  [[ "$output" == *"b.txt:$n: names: one plantedname here"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "an allow line for a commit takes out a finding in its message" {
  commit_message 'a message with PlantWord in it'
  local id
  id="$(main_id)"
  printf 'allow %s: a message with PlantWord in it\n' "$id" >>"$NAMES"
  scan 0
  [ "$(remote_mains)" = "$id $id" ]
}

@test "no allow line takes out a key" {
  commit_file a.txt "$(sample_key)"
  printf 'allow a.txt: %s\n' "$(sample_key)" >>"$NAMES"
  scan 1
  [[ "$output" == *"a.txt:1: key: (a key, not shown)"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a scan that cannot read its names file pushes nothing" {
  commit_file notes.txt 'a clean line'
  rm -- "$NAMES"
  scan 2
  [[ "$output" == *"cannot read the names file"* ]]
  printf '%s\n' plantedname '' >"$NAMES"
  local n
  n="$(grep -n -x '' "$NAMES" | cut -d: -f1)"
  scan 2
  [[ "$output" == *"line $n of the names file is blank"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a run outside devbin exits 2 and pushes nothing" {
  commit_file notes.txt 'a clean line'
  run -2 env -u DEVBIN_LIB HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER" --names "$NAMES"
  [[ "$output" == *"run me through the devbin dispatcher"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a stop before a verdict exits 2, not 1, and pushes nothing" {
  commit_file notes.txt 'a clean line'
  mkdir "$BATS_TEST_TMPDIR/no-lib"
  run -2 env DEVBIN_LIB="$BATS_TEST_TMPDIR/no-lib" HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER" --names "$NAMES"
  [[ "$output" == *"before a verdict, so the scan cannot run, and nothing is pushed"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a scan that names a remote that does not exist pushes nothing" {
  commit_file notes.txt 'a clean line'
  scan 2 one three
  [[ "$output" == *"no remote named three"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a scan that cannot know what a remote holds pushes nothing" {
  local tree other
  tree="$(git --git-dir="$BATS_TEST_TMPDIR/two.git" mktree </dev/null)"
  other="$(git --git-dir="$BATS_TEST_TMPDIR/two.git" commit-tree "$tree" -m 'not in the scratch repository')"
  git --git-dir="$BATS_TEST_TMPDIR/two.git" update-ref refs/heads/main "$other"
  commit_file notes.txt 'a clean line'
  scan 2
  [[ "$output" == *"fetch from two first"* ]]
  [ "$(remote_mains)" = "$BASE $other" ]
}

@test "a scan whose home gives no pattern pushes nothing" {
  commit_file notes.txt 'a clean line'
  run -2 env HOME=relative USER="$PLANT_USER" "$HANDLER" --names "$NAMES"
  [[ "$output" == *"HOME is not a directory below /"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

# AT-98da0a97.1 covers AC-98da0a97.2. Without --names, the names file is the
# one that CYBRI_PUSH_NAMES names, so a release gate, which has no shell, can
# name it. --names wins over the variable, and an empty variable counts as
# unset. Each test sets or unsets the variable itself, so a run whose
# environment exports it, eg a cut's gates, gives the same answers.

@test "without --names, it reads the names file that CYBRI_PUSH_NAMES names" {
  commit_file a.txt 'one PLANTEDNAME here'
  run -1 env CYBRI_PUSH_NAMES="$NAMES" HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER"
  [[ "$output" == *"a.txt:1: names: one PLANTEDNAME here"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "--names wins over CYBRI_PUSH_NAMES" {
  local other="$BATS_TEST_TMPDIR/other-names"
  printf '%s\n' othername >"$other"
  commit_file a.txt 'one PLANTEDNAME here'
  commit_file b.txt 'one OTHERNAME here'
  run -1 env CYBRI_PUSH_NAMES="$other" HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER" --names "$NAMES"
  [[ "$output" == *"a.txt:1: names: one PLANTEDNAME here"* ]]
  [[ "$output" != *"b.txt"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "a CYBRI_PUSH_NAMES that names no readable file pushes nothing" {
  commit_file notes.txt 'a clean line'
  local missing="$BATS_TEST_TMPDIR/no-such-names"
  run -2 env CYBRI_PUSH_NAMES="$missing" HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER"
  [[ "$output" == *"cannot read the names file $missing"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}

@test "with no --names, and CYBRI_PUSH_NAMES unset or empty, it exits 2 and pushes nothing" {
  commit_file notes.txt 'a clean line'
  run -2 env -u CYBRI_PUSH_NAMES HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER"
  [[ "$output" == *"--names <file> or CYBRI_PUSH_NAMES is needed"* ]]
  run -2 env CYBRI_PUSH_NAMES= HOME="$PLANT_HOME" USER="$PLANT_USER" "$HANDLER"
  [[ "$output" == *"--names <file> or CYBRI_PUSH_NAMES is needed"* ]]
  [ "$(remote_mains)" = "$BASE $BASE" ]
}
