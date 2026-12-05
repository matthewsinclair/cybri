#!/usr/bin/env bash
#
# step1-runs.bash: the runs of step 1's task list (ST1d6c2e2/5b9ddc6c), and
# the work and the expected answers of each run, read from the list in
# TASKS. step1.bats loads it for its replay through one local cybrid, and
# native/nix/worker/vm-proof.zsh sources it for the one job of the worker's
# VM proof through fatline (ST9bc6d82/2bc7). It needs work_json of
# replay.bash. This file is only loaded: its first line names bash so that
# tools read it as bash. It sets no shell option on purpose: the file that
# loads it owns the options.
#
# Each jq program below holds jq's own variables in single quotes on purpose,
# so that no shell expands them.
# shellcheck disable=SC2016

# The runs of the task list, one name in each line, in the order of the list.
runs() {
  awk -F'\t' 'NR > 1 && !seen[$1]++ { print $1 }' "$TASKS"
}

# each_run: the runs of the task list, in the array RUNS.
each_run() {
  local list
  list="$(runs)"
  [ -n "$list" ] || {
    printf 'the task list %s has no run\n' "$TASKS" >&2
    return 1
  }
  mapfile -t RUNS <<<"$list"
}

# rows_of <run>: the rows of the run, in the order of the list.
rows_of() {
  awk -F'\t' -v run="$1" 'NR > 1 && $1 == run' "$TASKS"
}

# calls_of <run>: the number of the run's rows.
calls_of() {
  awk -F'\t' -v run="$1" 'NR > 1 && $1 == run { n++ } END { print n + 0 }' "$TASKS"
}

# sum_of <run> <column>: the sum of one column over the run's rows.
sum_of() {
  awk -F'\t' -v run="$1" -v col="$2" 'NR > 1 && $1 == run { s += $col } END { print s + 0 }' "$TASKS"
}

# red_rows <run>: the rows of the run with a test not ok, or an exit that is
# not 0.
red_rows() {
  awk -F'\t' -v run="$1" 'NR > 1 && $1 == run && ($9 > 0 || $11 != 0) { n++ } END { print n + 0 }' "$TASKS"
}

# verdict_of <run>: the verdict that the run's rows give.
verdict_of() {
  local red
  red="$(red_rows "$1")"
  if [ "$red" -gt 0 ]; then
    printf 'fail\n'
  else
    printf 'pass\n'
  fi
}

# work_of <run> <rev>: the run's work, as one object of JSON (work_json,
# replay.bash). Each call is a step of the verb test bats, with the row's
# file and option, and the row's bound: twice the time that the call took
# on 2026-11-27, and 30 seconds more for the workspace and devbin's start.
# The job's bound is the sum. Each step runs whatever the steps before it
# give. jq splits each row at each tab, so an empty option stays a field of
# its own: a tab in a shell's IFS would join two tabs into one.
work_of() {
  local rows
  rows="$(rows_of "$1")"
  printf '%s\n' "$rows" | jq -R -s -c '
    split("\n") | map(select(length > 0) | split("\t")) | .[] |
    {
      verb: "test bats",
      args: ([.[3]] + (if .[4] == "" then [] else [.[4], .[5]] end)),
      bound_s: ((.[11] | tonumber) * 2 + 30)
    }' | work_json "$2" step1
}

# exits_of <run>: the exit code of each of the run's rows, one in each line.
exits_of() {
  awk -F'\t' -v run="$1" 'NR > 1 && $1 == run { print $11 }' "$TASKS"
}

# The version of each tool that the calls use, as one object of JSON. sed
# reads all of parallel's text, so parallel never writes to a closed pipe.
tools_json() {
  local bats git parallel prettier
  bats="$(bats --version)"
  git="$(git --version)"
  parallel="$(parallel --version | sed -n 1p)"
  prettier="$(prettier --version)"
  jq -c -n --arg bats "$bats" --arg git "$git" --arg parallel "$parallel" --arg prettier "$prettier" \
    '{bats: $bats, git: $git, parallel: $parallel, prettier: $prettier}'
}
