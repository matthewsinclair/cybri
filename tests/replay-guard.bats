#!/usr/bin/env bats
#
# replay-guard.bats -- the guards of step 2's replay (I893cef9). It needs no
# host. setup writes stubs, first on the PATH of each run of step2.bats:
# - ssh writes each call to the log, and answers each remote command of the
#   replay as kovacs would, from a policy and a host key of the test's own;
# - cybri, the client by CYBRI_STEP2_BIN, writes each call to the log,
#   answers facts, send, and submit, fails the wait, and takes the cancel;
# - git answers rev-parse of the gates' revision with the one commit of a
#   repository of the test's own, which stands for devbin, and gives each
#   other call to the real git.
#
# AT-0d4c4793.102, AT-0d4c4793.103, and AT-0d4c4793.104 cover
# AC-0d4c4793.4:
# - step2.bats's setup_file stops before any call to kovacs when a variable
#   of its head has no value, and names it. The test runs step2.bats once
#   for each variable of the head but CYBRI_STEP2_DEST, whose absence is the
#   designed skip, with that one unset and each other one set, so a variable
#   that the head adds is checked too. The guard (unset_head_names,
#   replay.bash) also fails, and says so, when it cannot read the file.
# - cancel_unfinished (replay.bash) cancels the job of a replay that failed
#   after its submit, and only then.
# - step2.bats's teardown_file runs it: a replay that fails at its wait,
#   after its submit, ends with the job cancelled through the client.

bats_require_minimum_version 1.5.0

load replay

setup() {
  local step2="$BATS_TEST_DIRNAME/step2.bats" gates run rev seconds times
  STUBS="$BATS_TEST_TMPDIR/stubs"
  LOG="$BATS_TEST_TMPDIR/log"
  POLICY="$BATS_TEST_TMPDIR/policy.json"
  DEVBIN="$BATS_TEST_TMPDIR/devbin"
  mkdir -p "$STUBS"
  : >"$LOG"

  # The policy: a job bound of BOUND_TIMES times the gates' seconds in the
  # list, the least that the replay takes, as step2.bats reads them.
  gates="$BATS_TEST_DIRNAME/../fixtures/devbin-0.1.36/GATES.tsv"
  run="$(sed -n 's/^RUN=//p' "$step2")"
  times="$(sed -n 's/^BOUND_TIMES=//p' "$step2")"
  rev="$(awk -F'\t' -v run="$run" '$1 == run { print $2 }' "$gates")"
  seconds="$(awk -F'\t' -v run="$run" 'NR == 1 { for (i = 1; i <= NF; i++) col[$i] = i; next } $1 == run { print $col["seconds"] }' "$gates")"
  [ -n "$rev" ] && [ -n "$seconds" ] && [ -n "$times" ] || {
    printf 'no revision, seconds, or BOUND_TIMES for the run %s\n' "$run" >&2
    return 1
  }
  jq -n --argjson bound "$((times * seconds))" \
    '{rules: {job_bound_s: $bound}, projects: {devbin: {env: {PATH: "/usr/bin"}, repository: "/stub/devbin.git"}}}' >"$POLICY"
  ssh-keygen -q -t ed25519 -N '' -C kovacs -f "$BATS_TEST_TMPDIR/hostkey"

  # The repository that stands for devbin, with one commit.
  git init -q "$DEVBIN"
  git -C "$DEVBIN" -c user.name=stub -c user.email=stub commit -q --allow-empty -m stub

  cat >"$STUBS/ssh" <<STUB
#!/bin/sh
printf 'ssh %s\n' "\$*" >>"$LOG"
while [ \$# -gt 0 ] && [ "\$1" != -- ]; do shift; done
[ \$# -gt 0 ] && shift
[ \$# -gt 0 ] && shift
case "\$*" in
  "cat -- "*) cat "$POLICY" ;;
  "cat /etc/ssh/ssh_host_ed25519_key.pub") cat "$BATS_TEST_TMPDIR/hostkey.pub" ;;
  "env -i "*" cargo --version") echo "cargo 1.0.0" ;;
  "env -i "*" intent --version") echo "intent 1.0.0" ;;
  "mktemp -d "*) echo /tmp/cybri-step2.stub ;;
  "test -e "* | false | "git --git-dir "*) exit 1 ;;
  *" running "*) printf 'j-7\tcymgr-j-7.service\n' ;;
  "systemctl --user is-active "*) echo active ;;
  "systemctl --user show "*) echo 4242 ;;
esac
exit 0
STUB
  cat >"$STUBS/cybri" <<STUB
#!/bin/sh
printf 'cybri %s\n' "\$*" >>"$LOG"
case " \$* " in
  *" cancel "*) exit 0 ;;
  *" submit "*) echo '{"job":"j-7"}' ;;
  *" wait "*)
    echo "cybri: the stub fails the wait" >&2
    exit 1
    ;;
  *" facts "*) echo '{"host":"kovacs"}' ;;
  *" send "*) echo '{}' ;;
esac
exit 0
STUB
  cat >"$STUBS/git" <<STUB
#!/bin/sh
if [ "\$1" = -C ] && [ "\$3" = rev-parse ] && [ "\$4" = --verify ] && [ "\$5" = "$rev^{commit}" ]; then
  exec "$(command -v git)" -C "$DEVBIN" rev-parse --verify HEAD
fi
exec "$(command -v git)" "\$@"
STUB
  chmod 0755 "$STUBS/ssh" "$STUBS/cybri" "$STUBS/git"
}

# step2 <name>=<value>...: one run of step2.bats, with the stubs first on the
# PATH, and with the environment that the pairs give and no other. It names
# bats by BATS_ROOT, because this run's PATH starts with bats's own libexec
# dir, whose bats is not the command.
step2() {
  run env -i HOME="$HOME" PATH="$STUBS:$PATH" LANG=en_GB.UTF-8 "$@" "$BATS_ROOT/bin/bats" "$BATS_TEST_DIRNAME/step2.bats"
}

# head_names: the variables that step2.bats's head lists, one in each line.
# It reads the head with its own pattern, apart from unset_head_names
# (replay.bash), on purpose: the test does not take the names from the code
# under test.
head_names() {
  sed -n 's/^#   \(CYBRI_STEP2_[A-Z0-9_]*\) .*/\1/p' "$BATS_TEST_DIRNAME/step2.bats"
}

# pairs_but <name>: a value for each variable of the head but <name>: the
# stubs' places where the replay reads one, and x for the rest.
pairs_but() {
  local other
  for other in $(head_names); do
    case "$other" in
      "$1") ;;
      CYBRI_STEP2_BIN) printf '%s\n' "$other=$STUBS" ;;
      CYBRI_STEP2_DEVBIN) printf '%s\n' "$other=$DEVBIN" ;;
      CYBRI_STEP2_DEST) printf '%s\n' "$other=agent@kovacs.stub" ;;
      *) printf '%s\n' "$other=x" ;;
    esac
  done
}

@test "step 2 stops before any call to kovacs when a variable of its head has no value, and names it (AT-0d4c4793.102)" {
  local names name list
  local -a pairs
  names="$(head_names)"
  [ -n "$names" ]
  # CYBRI_STEP2_DEST unset is the skip of each test, by design, so each run
  # sets it.
  for name in $names; do
    [ "$name" != CYBRI_STEP2_DEST ] || continue
    # Each run gets a value for each variable of the head but one.
    list="$(pairs_but "$name")"
    [ -n "$list" ]
    mapfile -t pairs <<<"$list"
    [ "${#pairs[@]}" -eq $(($(wc -l <<<"$names") - 1)) ]
    : >"$LOG"
    step2 "${pairs[@]}"
    [ "$status" -ne 0 ] || {
      printf 'step2.bats passed with %s unset\n' "$name" >&2
      return 1
    }
    # Only one variable is unset in each run, so the list is that one name,
    # at the end of its line.
    grep -qE "have no value: ${name}\$" <<<"$output" || {
      printf 'step2.bats did not name %s:\n%s\n' "$name" "$output" >&2
      return 1
    }
    [ ! -s "$LOG" ] || {
      printf 'step2.bats called the host with %s unset:\n' "$name" >&2
      cat "$LOG" >&2
      return 1
    }
  done
}

@test "the guard of step 2's head says that it cannot read a file, and lists no name (AT-0d4c4793.102)" {
  run --separate-stderr unset_head_names "$BATS_TEST_TMPDIR/no-such.bats" CYBRI_STEP2_
  [ "$status" -eq 1 ]
  [ -z "$output" ]
  [[ "$stderr" == *"cannot read the head of $BATS_TEST_TMPDIR/no-such.bats"* ]]
}

@test "a replay that failed after its submit cancels its job, and no other replay does (AT-0d4c4793.103)" {
  ANSWERS="$BATS_TEST_TMPDIR/answers"
  mkdir -p "$ANSWERS"
  local started="$BATS_TEST_TMPDIR/started" finished="$BATS_TEST_TMPDIR/finished"
  client() {
    printf 'client %s\n' "$*" >>"$LOG"
  }
  printf '0\n' >"$ANSWERS/submit.exit"
  printf '{"job":"j-1"}\n' >"$ANSWERS/submit.out"

  # A replay that kept answers and started none cancels nothing.
  run cancel_unfinished "$started" "$finished"
  [ "$status" -eq 0 ]
  [ ! -s "$LOG" ]

  # A replay that finished cancels nothing.
  : >"$started"
  : >"$finished"
  run cancel_unfinished "$started" "$finished"
  [ "$status" -eq 0 ]
  [ ! -s "$LOG" ]

  # A replay that failed before its submit answered cancels nothing.
  rm -- "$finished"
  printf '4\n' >"$ANSWERS/submit.exit"
  run cancel_unfinished "$started" "$finished"
  [ "$status" -eq 0 ]
  [ ! -s "$LOG" ]

  # A submit that exited 0 but names no job fails the guard, with no cancel.
  printf '0\n' >"$ANSWERS/submit.exit"
  printf '{}\n' >"$ANSWERS/submit.out"
  run cancel_unfinished "$started" "$finished"
  [ "$status" -eq 1 ]
  [[ "$output" == *"the submit names no job"* ]]
  [ ! -s "$LOG" ]
  printf '{"job":"j-1"}\n' >"$ANSWERS/submit.out"

  # A replay that failed after its submit cancels the job, through the
  # client with the list known-good, and keeps the cancel's exit.
  run cancel_unfinished "$started" "$finished"
  [ "$status" -eq 0 ]
  [ "$(cat "$LOG")" = "client $ANSWERS/known-good cancel j-1" ]
  [ "$(cat "$ANSWERS/cancel.exit")" = 0 ]

  # A cancel that fails fails the guard, with the job named.
  client() {
    printf 'no such job\n' >&2
    return 4
  }
  run cancel_unfinished "$started" "$finished"
  [ "$status" -eq 1 ]
  [[ "$output" == *"cybri cancel exited 4 for the job j-1: no such job"* ]]
  [ "$(cat "$ANSWERS/cancel.exit")" = 4 ]
}

@test "a replay that fails at its wait, after its submit, ends with its job cancelled (AT-0d4c4793.104)" {
  local names list
  local -a pairs
  names="$(head_names)"
  [ -n "$names" ]
  # The run gets a value for each variable of the head.
  list="$(pairs_but none)"
  [ -n "$list" ]
  mapfile -t pairs <<<"$list"
  [ "${#pairs[@]}" -eq "$(wc -l <<<"$names")" ]
  step2 "${pairs[@]}"
  [ "$status" -ne 0 ]
  # The replay reached the submit, and failed at the wait.
  grep -q '^cybri .* submit --request ' "$LOG"
  grep -q '^cybri .* wait j-7 ' "$LOG"
  [[ "$output" == *"cybri wait exited 1 for job j-7"* ]]
  # teardown_file cancelled the job through the client.
  grep -q '^cybri .* cancel j-7$' "$LOG" || {
    printf 'no cancel of j-7 in the log:\n' >&2
    cat "$LOG" >&2
    return 1
  }
}
