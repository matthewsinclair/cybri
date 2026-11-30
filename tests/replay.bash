#!/usr/bin/env bash
#
# replay.bash: the helpers that the two replay tests share, step1.bats and
# step2.bats, which each load this file (ST1d6c2e2/81f8, Ib58d7af). The home
# of cybri's exit codes, for a job's verdict and for a wait that ends at its
# bound, is in Rust, as ic's contract gives them. This file is only loaded:
# its first line names bash so that tools read it as bash.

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
