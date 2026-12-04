#!/usr/bin/env bats
#
# readme-release.bats -- bin/devbin readme-release, the release words of
# README.md in a cut's commit (ST9bc6d82/98da, hv's decision 158).
#
# AT-98da0a97.2 covers AC-98da0a97.4. A cut runs the handler as a derived:
# command, with its tag in DEVBIN_RELEASE_TARGET_TAG. The handler writes the
# tag into README.md's one release phrase, prints README.md, and changes
# nothing else. It refuses, and changes nothing, unless README.md holds the
# phrase once, and when it has no tag.
#
# Each test runs the handler on a README.md of its own, in its own
# BATS_TEST_TMPDIR, with the environment that devbin gives a handler. Only
# the last test reads the tree's README.md, and it reads a copy. No test
# writes in the checkout, so the suite runs in the parallel lane.

bats_require_minimum_version 1.5.0

setup() {
  ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  HANDLER="$ROOT/bin/.devbin/cmd/readme-release"
  export DEVBIN_NAME=devbin DEVBIN_COMMAND=readme-release DEVBIN_INVOKE=bin/devbin
  WORK="$BATS_TEST_TMPDIR/work"
  mkdir "$WORK"
  export PROJECT_ROOT="$WORK"
}

# readme <line>...: writes the lines to WORK's README.md, and keeps a copy of
# it for unchanged.
readme() {
  printf '%s\n' "$@" >"$WORK/README.md"
  cp -- "$WORK/README.md" "$BATS_TEST_TMPDIR/README.before"
}

# want <line>...: writes the lines that README.md must hold to the file want.
want() {
  printf '%s\n' "$@" >"$BATS_TEST_TMPDIR/want"
}

# release <status> <tag>: runs the handler with the tag, as a cut does, and
# checks its exit status. Its stdout is in output, and its stderr in stderr.
release() {
  run "-$1" --separate-stderr env DEVBIN_RELEASE_TARGET_TAG="$2" "$HANDLER"
}

# unchanged: README.md is as readme wrote it.
unchanged() {
  cmp -- "$BATS_TEST_TMPDIR/README.before" "$WORK/README.md"
}

@test "readme-release writes the cut's tag in place of the words it has no release, and prints README.md" {
  readme '# Cybri' '' 'Cybri is not ready for use, and it has no release. Work goes on.' '' 'Each other line stays.'
  release 0 v0.1.0
  [ "$output" = README.md ]
  want '# Cybri' '' 'Cybri is not ready for use, and its newest release is v0.1.0. Work goes on.' '' 'Each other line stays.'
  cmp -- "$BATS_TEST_TMPDIR/want" "$WORK/README.md"
  [ "$(ls -A "$WORK")" = README.md ]
}

@test "readme-release changes only the tag of a release phrase that names an older release" {
  readme '# Cybri' 'Cybri is not ready for use, and its newest release is v0.1.10.' 'Each other line stays.'
  release 0 v0.2.0
  [ "$output" = README.md ]
  want '# Cybri' 'Cybri is not ready for use, and its newest release is v0.2.0.' 'Each other line stays.'
  cmp -- "$BATS_TEST_TMPDIR/want" "$WORK/README.md"
}

@test "readme-release refuses a README.md that does not hold the release phrase once, and changes nothing" {
  readme 'Cybri is not ready for use.' 'No release words are here.'
  release 1 v0.1.0
  [ "$output" = "" ]
  [[ "$stderr" == *"README.md holds the release phrase"*"and it must hold it once"* ]]
  unchanged
  readme 'Cybri is not ready for use, and it has no release.' 'Again: it has no release.'
  release 1 v0.1.0
  [ "$output" = "" ]
  [[ "$stderr" == *"README.md holds the release phrase"*"and it must hold it once"* ]]
  unchanged
  [ "$(ls -A "$WORK")" = README.md ]
}

@test "readme-release refuses to run with no tag, or a tag that is not v<major>.<minor>.<patch>, and changes nothing" {
  readme 'Cybri is not ready for use, and it has no release.'
  run -2 --separate-stderr env -u DEVBIN_RELEASE_TARGET_TAG "$HANDLER"
  [ "$output" = "" ]
  [[ "$stderr" == *"it has no tag"* ]]
  unchanged
  release 2 0.1.0
  [ "$output" = "" ]
  [[ "$stderr" == *"the tag 0.1.0 is not v<major>.<minor>.<patch>"* ]]
  unchanged
}

@test "a second run of readme-release with the same tag gives the same README.md, and prints README.md" {
  readme 'Cybri is not ready for use, and it has no release.'
  want 'Cybri is not ready for use, and its newest release is v0.1.0.'
  release 0 v0.1.0
  cmp -- "$BATS_TEST_TMPDIR/want" "$WORK/README.md"
  release 0 v0.1.0
  [ "$output" = README.md ]
  cmp -- "$BATS_TEST_TMPDIR/want" "$WORK/README.md"
}

@test "readme-release takes no phrase that a letter or a digit follows" {
  readme 'Cybri is not ready for use, and it has no releases.'
  release 1 v0.1.0
  [ "$output" = "" ]
  unchanged
}

@test "the tree's README.md holds the release phrase once, so a cut can write its tag there" {
  cp -- "$ROOT/README.md" "$WORK/README.md"
  release 0 v9.9.9
  [ "$output" = README.md ]
  grep -q -F 'its newest release is v9.9.9' "$WORK/README.md"
}
