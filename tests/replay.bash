#!/usr/bin/env bash
#
# replay.bash: the helpers that the two replay tests share, step1.bats and
# step2.bats, which each load this file (ST1d6c2e2/81f8, Ib58d7af and
# Ie2a5ac0). Each one's home is in Rust: cybri's exit codes, for a job's
# verdict and for a wait that ends at its bound, as ic's contract gives them,
# and the type of a job's work. It also holds step 2's two guards (I893cef9),
# which replay-guard.bats tests. This file is only loaded: its first line
# names bash so that tools read it as bash. It sets no shell option on
# purpose: the file that loads it, and bats, own the options.

# exit_of <verdict>: the exit code of cybri result for a verdict, as ic's
# contract gives it: pass 0, fail 6, incomplete 7, and error 8.
exit_of() {
  case "$1" in
    pass) printf '0\n' ;;
    fail) printf '6\n' ;;
    incomplete) printf '7\n' ;;
    error) printf '8\n' ;;
    *)
      printf 'no exit code for the verdict %s\n' "$1" >&2
      return 1
      ;;
  esac
}

# The exit code of cybri wait when its bound ends before the job does, so
# that the caller waits again.
# shellcheck disable=SC2034
WAIT_BOUND_EXIT=5

# holds <file> <jq test> [<jq argument>...]: the test holds for the JSON in
# the file, or the test fails and shows the start of the file.
holds() {
  local file="$1" test="$2"
  shift 2
  jq -e "$@" "$test" "$file" >/dev/null || {
    printf 'not true of %s: %s\n' "$file" "$test" >&2
    jq -c . "$file" | cut -c 1-2000 >&2
    return 1
  }
}

# work_json <rev> <lane>: a job's work, as one object of JSON in the form of
# Rust's type of a work (Ie2a5ac0), from its steps on stdin, one JSON object
# {verb, args, bound_s} for each step: the workspace of devbin at <rev>, the
# lane, the job's bound, which is the sum of its steps' bounds, and the
# steps, each of which runs with the TAP lens and goes on when it fails.
work_json() {
  jq -s -c --arg rev "$1" --arg lane "$2" '{
    workspace: {repo: "devbin", rev: $rev},
    lane: $lane,
    bound_s: (map(.bound_s) | add),
    steps: map({does: {run: {verb: .verb, args: .args, bound_s: .bound_s, lens: "tap"}}, on_fail: "go"})
  }'
}

# unset_head_names <bats file> <prefix>: each variable that the file's head
# lists with no value, one in each line. The head lists a variable on a line
# of the form "#   <prefix><NAME>  <words>". The names come from the head,
# so a name that the file adds is checked too (I893cef9). It fails if it
# cannot read the file, or if the head lists no name, so that a check over
# the names never passes on an empty list.
unset_head_names() {
  local names name
  names="$(sed -n "s/^#   \\($2[A-Z0-9_]*\\) .*/\\1/p" "$1")" || {
    printf 'cannot read the head of %s\n' "$1" >&2
    return 1
  }
  [ -n "$names" ] || {
    printf 'the head of %s lists no variable %s*\n' "$1" "$2" >&2
    return 1
  }
  for name in $names; do
    [ -n "${!name:-}" ] || printf '%s\n' "$name"
  done
}

# cancel_unfinished <started> <finished>: if the replay started (the file
# <started> is there) and did not finish (no file <finished>), and its kept
# submit in ANSWERS exited 0, cancels the submit's job through the caller's
# client, with the list of known hosts known-good in ANSWERS. It keeps the
# cancel's answer as cancel.out, cancel.err, and cancel.exit. So a replay
# that fails after its submit leaves no job running on the host (I893cef9).
# It fails if the cancel fails, or if a submit that exited 0 names no job.
# A submit that the host took but whose client exited with another code,
# eg after a dropped connection, is not seen: its request id is in ANSWERS's
# file request, for a cancel by hand. The caller defines client <known
# hosts> <verb> <arg>...
cancel_unfinished() {
  local job rc=0
  [ -f "$1" ] && [ ! -f "$2" ] || return 0
  # No submit.exit means that the replay failed before its submit.
  [ -f "$ANSWERS/submit.exit" ] && [ "$(cat "$ANSWERS/submit.exit")" = 0 ] || return 0
  job="$(jq -r '.job // empty' "$ANSWERS/submit.out")" && [ -n "$job" ] || {
    printf 'the replay failed after its submit, but the submit names no job, so nothing is cancelled: %s\n' "$(head -c 600 "$ANSWERS/submit.out")" >&2
    return 1
  }
  printf 'the replay failed after its submit, so it cancels the job %s\n' "$job" >&2
  client "$ANSWERS/known-good" cancel "$job" >"$ANSWERS/cancel.out" 2>"$ANSWERS/cancel.err" || rc=$?
  printf '%s\n' "$rc" >"$ANSWERS/cancel.exit"
  [ "$rc" -eq 0 ] || {
    printf 'cybri cancel exited %s for the job %s: %s\n' "$rc" "$job" "$(cat "$ANSWERS/cancel.err")" >&2
    return 1
  }
}
