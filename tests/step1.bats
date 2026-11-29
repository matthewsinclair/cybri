#!/usr/bin/env bats
#
# step1.bats -- step 1 of the build spike (ST1d6c2e2/5b9ddc6c): through one
# cybrid on this host, the howto run of devbin 0.1.36 and its rerun give the
# test counts and the verdicts that they gave on 2026-11-27.
#
# AT-5b9ddc6c.1 covers AC-5b9ddc6c.1. Each expected value comes from
# fixtures/devbin-0.1.36/TASKS.tsv, which has one row for each call of
# bin/devbin test bats. A run is red when one of its calls has a test that is
# not ok, or exits with a code that is not 0, and green when none does.
# AT-6fe57efa.1 covers AC-6fe57efa.1: the replay's policy has each field that
# the policy's reader needs, so the replay runs on main's tip.
#
# The replay needs two things from outside the tree, named by two variables:
#   CYBRI_STEP1_DEVBIN  a devbin repository that holds the revision of each
#                       run, eg with refs/keep/cybri/howto-run1 and howto-run2
#   CYBRI_STEP1_BIN     the directory of the built cybrid, cybri, and cywkr
# With CYBRI_STEP1_DEVBIN unset, each test skips with the reason. A skip is
# never a pass: the proof's log shows that these tests ran, with 0 skipped.
#
# setup_file replays once. It writes a policy for one cybrid, starts cybrid
# serve with a state directory of its own, submits one job for each run, waits
# for each job to end, and keeps each job's work, result, and status, with
# each exit code of cybri. Then it stops that cybrid. The tests read those
# answers. CYBRI_STEP1_KEEP names a directory that the answers are copied to.
# CYBRI_STEP1_ANSWERS names the answers that a replay kept. Then setup_file
# replays nothing, and the tests check those answers. A red run plants its
# defects that way, with no second replay.
#
# The file is serial: it starts a daemon, and the calls are devbin's own
# suites, whose times the host must not share with another test.
#
# bats file_tags=serial

# Each jq program below holds jq's own variables, eg $calls, in single quotes
# on purpose, so that no shell expands them.
# shellcheck disable=SC2016

bats_require_minimum_version 1.5.0

# The budget of each result and status, in bytes: room for every task of a
# run, so that no list leaves an item out.
BUDGET=262144

setup_file() {
  set -o pipefail
  ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  export TASKS="$ROOT/fixtures/devbin-0.1.36/TASKS.tsv"
  [ -f "$TASKS" ] || {
    printf 'no task list at %s\n' "$TASKS" >&2
    return 1
  }
  export ANSWERS
  if [ -n "${CYBRI_STEP1_ANSWERS:-}" ]; then
    ANSWERS="$CYBRI_STEP1_ANSWERS"
    [ -d "$ANSWERS" ] || {
      printf 'CYBRI_STEP1_ANSWERS names no directory: %s\n' "$ANSWERS" >&2
      return 1
    }
    command -v jq >/dev/null || {
      printf 'step 1 needs jq\n' >&2
      return 1
    }
    return 0
  fi
  if [ -z "${CYBRI_STEP1_DEVBIN:-}" ]; then
    export STEP1_SKIP="step 1 replays nothing: set CYBRI_STEP1_DEVBIN to a devbin repository that holds each run's revision, and CYBRI_STEP1_BIN to the built binaries"
    return 0
  fi
  ANSWERS="$BATS_FILE_TMPDIR/answers"
  mkdir -p "$ANSWERS"
  replay
  if [ -n "${CYBRI_STEP1_KEEP:-}" ]; then
    mkdir -p "$CYBRI_STEP1_KEEP"
    cp -R "$ANSWERS/." "$CYBRI_STEP1_KEEP/"
  fi
}

teardown_file() {
  local pid
  if [ -f "$BATS_FILE_TMPDIR/cybrid.pid" ]; then
    pid="$(cat "$BATS_FILE_TMPDIR/cybrid.pid")"
    if kill -0 "$pid" 2>/dev/null; then
      kill -TERM "$pid"
      wait "$pid" || printf 'cybrid exited with %s when it was stopped\n' "$?" >&2
    fi
  fi
  if [ -f "$BATS_FILE_TMPDIR/short" ]; then
    rm -rf -- "$(cat "$BATS_FILE_TMPDIR/short")"
  fi
}

setup() {
  [ -z "${STEP1_SKIP:-}" ] || skip "$STEP1_SKIP"
}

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

# The exit code of cybri result for a verdict, as ic's contract gives it.
exit_of() {
  case "$1" in
    pass) printf '0\n' ;;
    fail) printf '6\n' ;;
    *)
      printf 'no exit code for the verdict %s\n' "$1" >&2
      return 1
      ;;
  esac
}

# work_of <run> <rev>: the run's work, as one object of JSON. Each call is a
# step of the verb test bats, with the row's file and option, the TAP lens,
# and the row's bound: twice the time that the call took on 2026-11-27, and
# 30 seconds more for the workspace and devbin's start. The job's bound is
# the sum. Each step runs whatever the steps before it give. jq splits each
# row at each tab, so an empty option stays a field of its own: a tab in a
# shell's IFS would join two tabs into one.
work_of() {
  local rows
  rows="$(rows_of "$1")"
  printf '%s\n' "$rows" | jq -R -s -c --arg rev "$2" '
    split("\n") | map(select(length > 0) | split("\t")) |
    map({file: .[3], option: .[4], value: .[5], bound: ((.[11] | tonumber) * 2 + 30)}) |
    {
      workspace: {repo: "devbin", rev: $rev},
      lane: "step1",
      bound_s: (map(.bound) | add),
      steps: map({
        does: {run: {
          verb: "test bats",
          args: ([.file] + (if .option == "" then [] else [.option, .value] end)),
          bound_s: .bound,
          lens: "tap"
        }},
        on_fail: "go"
      })
    }'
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

# The PATH of each task: this suite's PATH, with bats's own directories left
# out, so that each call finds the bats that it found on 2026-11-27.
task_path() {
  printf '%s' "$PATH" | tr ':' '\n' | grep -v -E 'bats-core|/libexec/bats' | paste -s -d ':' -
}

# replay: one cybrid, one job for each run, and the answers kept in ANSWERS.
replay() {
  local bin="${CYBRI_STEP1_BIN:-}" repo tool run short rev full job rc deadline one path
  local job_bound=0 i=0
  local -a job_ids=()
  [ -n "$bin" ] || {
    printf 'CYBRI_STEP1_BIN names no directory of the built binaries\n' >&2
    return 1
  }
  for tool in cybrid cybri cywkr; do
    [ -x "$bin/$tool" ] || {
      printf 'no %s in %s\n' "$tool" "$bin" >&2
      return 1
    }
  done
  for tool in jq git bats parallel prettier; do
    command -v "$tool" >/dev/null || {
      printf 'step 1 needs %s\n' "$tool" >&2
      return 1
    }
  done
  repo="$(cd "$CYBRI_STEP1_DEVBIN" && pwd -P)"
  each_run
  for run in "${RUNS[@]}"; do
    rev="$(rows_of "$run" | sed -n 1p | cut -f 2)"
    full="$(git -C "$repo" rev-parse --verify --quiet "$rev^{commit}")" || {
      printf 'the devbin repository %s does not hold %s, the revision of %s\n' "$repo" "$rev" "$run" >&2
      return 1
    }
    work_of "$run" "$full" >"$ANSWERS/$run.work.json"
    one="$(jq '.bound_s' "$ANSWERS/$run.work.json")"
    [ "$one" -le "$job_bound" ] || job_bound="$one"
  done
  # A socket's path has a short limit, so cybrid's state is in a short
  # directory of its own.
  short="$(mktemp -d /tmp/cybri-step1.XXXXXX)"
  printf '%s\n' "$short" >"$BATS_FILE_TMPDIR/short"
  SOCK="$short/xdg/cybri/cybrid.sock"
  path="$(task_path)"
  # The policy has no identities field: step 1 runs as the host's own user,
  # which needs no entry and gets the policy's local rights. Its ceiling is
  # build, so test bats runs with no approval, and the policy has no
  # approver, no secret, and no devbin manifest. The verb's arguments are
  # those of each row: one file, then --filter-tags or --filter with its
  # value. Its min_free_bytes, which the reader needs, keeps 1 GiB free on
  # the disk of the state directory, as kovacs's policy does. The floor stops
  # only a send to the mirror, and step 1 sends nothing.
  jq -n --arg state "$short/state" --arg cywkr "$bin/cywkr" --arg repo "$repo" \
    --arg path "$path" --arg home "$HOME" --argjson bound "$job_bound" \
    --argjson tools "$(tools_json)" '{
      host: "step1",
      state_dir: $state,
      max_connections: 4,
      local: {ceiling: "build", secrets: [], transfers_at_once: 4},
      approver: null,
      secrets: {},
      devbin: {manifests: []},
      min_free_bytes: 1073741824,
      lanes: {step1: {jobs_at_once: 1, memory_max_bytes: null}},
      launcher: {path: $cywkr, args: []},
      rules: {job_bound_s: $bound, tasks_at_once: 1, grace_ms: 5000},
      tools: $tools,
      projects: {devbin: {
        repository: $repo,
        surface: {path: "bin/devbin", args: []},
        verbs: {"test bats": {
          class: "build",
          lens: "tap",
          secrets: [],
          args: {
            options: {"--filter": {value: {text: 512}}, "--filter-tags": {value: {text: 64}}},
            values: {"type": {file: null}, min: 1, max: 1}
          }
        }},
        lane: "step1",
        env: ({PATH: $path, HOME: $home} + (if env.LANG then {LANG: env.LANG} else {} end))
      }}
    }' >"$ANSWERS/policy.json"
  XDG_STATE_HOME="$short/xdg" "$bin/cybrid" serve "$ANSWERS/policy.json" \
    >"$ANSWERS/cybrid.out" 2>"$ANSWERS/cybrid.err" 3>&- &
  printf '%s\n' "$!" >"$BATS_FILE_TMPDIR/cybrid.pid"
  deadline=$(($(date +%s) + 30))
  until "$bin/cybri" --socket "$SOCK" facts >"$ANSWERS/facts.json" 2>"$ANSWERS/facts.err"; do
    [ "$(date +%s)" -lt "$deadline" ] || {
      printf 'cybrid did not answer facts within 30 s: %s\n' "$(tail -n 3 "$ANSWERS/cybrid.err")" >&2
      return 1
    }
    sleep 1
  done
  for run in "${RUNS[@]}"; do
    rc=0
    "$bin/cybri" --socket "$SOCK" submit --request "step1-$run" --work "$ANSWERS/$run.work.json" \
      >"$ANSWERS/$run.submit.json" || rc=$?
    [ "$rc" -eq 0 ] || {
      printf 'cybri submit exited %s for %s\n' "$rc" "$run" >&2
      return 1
    }
    job="$(jq -r '.job' "$ANSWERS/$run.submit.json")"
    job_ids+=("$job")
  done
  # The jobs share one lane of one job at a time, so the last one can wait
  # for each one before it.
  deadline=$(($(date +%s) + job_bound * ${#job_ids[@]} + 60))
  for job in "${job_ids[@]}"; do
    while :; do
      rc=0
      "$bin/cybri" --socket "$SOCK" wait "$job" --bound 60 >"$ANSWERS/wait.json" || rc=$?
      [ "$rc" -ne 0 ] || break
      [ "$rc" -eq 5 ] && [ "$(date +%s)" -lt "$deadline" ] || {
        printf 'cybri wait exited %s for job %s\n' "$rc" "$job" >&2
        return 1
      }
    done
  done
  for run in "${RUNS[@]}"; do
    job="${job_ids[$i]}"
    i=$((i + 1))
    rc=0
    "$bin/cybri" --socket "$SOCK" result "$job" --budget "$BUDGET" >"$ANSWERS/$run.result.json" || rc=$?
    printf '%s\n' "$rc" >"$ANSWERS/$run.result.exit"
    rc=0
    "$bin/cybri" --socket "$SOCK" status "$job" --budget "$BUDGET" >"$ANSWERS/$run.status.json" || rc=$?
    [ "$rc" -eq 0 ] || {
      printf 'cybri status exited %s for job %s\n' "$rc" "$job" >&2
      return 1
    }
  done
  kill -TERM "$(cat "$BATS_FILE_TMPDIR/cybrid.pid")"
  rc=0
  wait "$(cat "$BATS_FILE_TMPDIR/cybrid.pid")" || rc=$?
  printf '%s\n' "$rc" >"$ANSWERS/cybrid.exit"
  rm -f -- "$BATS_FILE_TMPDIR/cybrid.pid"
}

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

@test "each run's job ends with the verdict that its calls give: fail when one call fails, else pass" {
  local run verdict code
  each_run
  for run in "${RUNS[@]}"; do
    verdict="$(verdict_of "$run")"
    code="$(exit_of "$verdict")"
    printf '%s: %s, so cybri result exits %s\n' "$run" "$verdict" "$code"
    [ "$(cat "$ANSWERS/$run.result.exit")" = "$code" ]
    holds "$ANSWERS/$run.result.json" '.state == "ended" and .verdict == $v' --arg v "$verdict"
  done
}

@test "each run's test counts are the sums of its calls' counts in the task list" {
  local run
  each_run
  for run in "${RUNS[@]}"; do
    holds "$ANSWERS/$run.result.json" \
      '.tests.planned == $plan and .tests.ok == $ok and .tests.not_ok == $not_ok and .tests.skipped == $skipped and .tests.todo == 0 and .tests.bailed == false and .tests.missing == 0' \
      --argjson plan "$(sum_of "$run" 7)" --argjson ok "$(sum_of "$run" 8)" \
      --argjson not_ok "$(sum_of "$run" 9)" --argjson skipped "$(sum_of "$run" 10)"
  done
}

@test "each run's tasks are its calls, each one tallied by its own verdict" {
  local run calls red
  each_run
  for run in "${RUNS[@]}"; do
    calls="$(calls_of "$run")"
    red="$(red_rows "$run")"
    holds "$ANSWERS/$run.result.json" \
      '.tally.planned == $calls and .tally.fail == $red and .tally.pass == ($calls - $red) and .tally.incomplete == 0 and .tally.error == 0' \
      --argjson calls "$calls" --argjson red "$red"
  done
}

@test "each call ends with the exit code of its row" {
  local run codes i code
  each_run
  for run in "${RUNS[@]}"; do
    holds "$ANSWERS/$run.status.json" '.tasks.total == (.tasks.items | length) and .tasks.total == $calls' \
      --argjson calls "$(calls_of "$run")"
    codes="$(exits_of "$run")"
    i=0
    while IFS= read -r code; do
      holds "$ANSWERS/$run.status.json" '.tasks.items[$i].end == {exited: {code: $code}}' \
        --argjson i "$i" --argjson code "$code"
      i=$((i + 1))
    done <<<"$codes"
  done
}

@test "each job ran at its run's full revision of devbin, with the tools that this host has" {
  local run rev full
  each_run
  for run in "${RUNS[@]}"; do
    rev="$(rows_of "$run" | sed -n 1p | cut -f 2)"
    full="$(jq -r '.workspace.rev' "$ANSWERS/$run.work.json")"
    holds "$ANSWERS/$run.result.json" \
      '.inputs.repo == "devbin" and .inputs.rev == $full and (.inputs.rev | startswith($short)) and (.inputs.rev | length) == 40' \
      --arg full "$full" --arg short "$rev"
    holds "$ANSWERS/$run.result.json" '.inputs.tools | has("bats") and has("git")'
    printf '%s at %s: %s\n' "$run" "$full" "$(jq -c '.inputs.tools' "$ANSWERS/$run.result.json")"
  done
}
