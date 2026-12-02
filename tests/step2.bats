#!/usr/bin/env bats
#
# step2.bats -- step 2 of the build spike (ST1d6c2e2/025d49b7): through the
# real sshd of kovacs, the client sends a revision that only it holds, a job
# runs devbin's release gates at that revision in a workspace from kovacs's
# mirror, and the job survives a closed connection and a restart of cybrid.
# The job's counts are those of the run RUN in
# fixtures/devbin-0.1.36/GATES.tsv.
#
# AT-025d49b7.1 covers AC-025d49b7.1, AT-025d49b7.4 covers AC-025d49b7.4,
# AT-025d49b7.5 covers AC-025d49b7.5, and AT-025d49b7.6 covers
# AC-025d49b7.6.
#
# The replay needs these from outside the tree, named by variables:
#   CYBRI_STEP2_DEST         the agent's ssh destination on kovacs, user@host
#   CYBRI_STEP2_AGENT_KEY    the agent's private key
#   CYBRI_STEP2_HV           hv's own ssh name for kovacs, for the reads of
#                            kovacs, the probes, and the restart
#   CYBRI_STEP2_FINGERPRINT  the SHA256 fingerprint of kovacs's host key, as
#                            kovacs-sysadm gave it
#   CYBRI_STEP2_POLICY       the path of cybrid's policy file on kovacs
#   CYBRI_STEP2_UNIT         the name of cybrid's user unit on kovacs
#   CYBRI_STEP2_CYBRID       the path of cybrid on kovacs, whose running mode
#                            names the unit of each job that runs
#   CYBRI_STEP2_BIN          the directory of the built cybri on this host
#   CYBRI_STEP2_DEVBIN       a devbin repository that holds the run's
#                            revision
# With CYBRI_STEP2_DEST unset, each test skips with the reason. A skip is
# never a pass: the proof's log shows that these tests ran, with 0 skipped.
# With CYBRI_STEP2_DEST set, setup_file stops before any call to kovacs if
# a variable of the list above has no value, and names each one
# (unset_head_names, replay.bash). A replay that fails after its submit
# cancels the job through the client in teardown_file (cancel_unfinished,
# replay.bash), so that no job runs on with no test that waits for it
# (I893cef9). After the gates' job, a second job, of the verb grow of the
# project proof, runs through a second restart of cybrid, and systemd ends
# it at its lane's limit of memory (Ic9bb1eb). It needs no cancel: its
# bound ends it GROW_SPARE_S after its hold.
#
# setup_file replays once, and keeps each answer in ANSWERS. CYBRI_STEP2_KEEP
# names a directory that the answers are copied to. CYBRI_STEP2_ANSWERS
# names the answers that a replay kept: then setup_file replays nothing, and
# the tests check those answers. A red run plants its defects that way, with
# no second replay.
#
# The replay stops at once if the job's bound in the host's rules is under
# BOUND_TIMES times the gates' seconds in the list.
#
# The file is serial: it holds kovacs's one lane of the gates for the length
# of a job.
#
# bats file_tags=serial

# Each jq program below holds jq's own variables, eg $rev, in single quotes
# on purpose, so that no shell expands them.
# shellcheck disable=SC2016

bats_require_minimum_version 1.5.0

# The helpers that the two replay tests share: cybri's exit codes, holds, and
# the writer of a job's work.
load replay

# The budget of each result and status, in bytes: room for each reason of the
# job's one task, so that no list leaves an item out.
BUDGET=262144

# The one remote command that the client names, which the bridge takes.
REMOTE_COMMAND=false

# The run of the list that the job's counts are those of: one run of the
# gates on kovacs, outside cybrid, in a job's own environment.
RUN=kovacs-gates-job

# The job's bound must be at least this many times the gates' seconds in the
# list: the job's workspace is a fresh tree with a target of its own, so the
# job compiles each crate from cold. cargo takes its crates from kovacs's own
# cache, so it downloads nothing.
BOUND_TIMES=2

# The longest wait, in seconds, from the submit until kovacs's cybrid lists
# the job as running: the host makes the job's workspace from its mirror
# first.
UNIT_WAIT_S=300

# The seconds of the grow job's bound over its hold: the time that systemd
# takes to end the task at the limit, with room to spare. A grow job that
# systemd does not end stops at this bound.
GROW_SPARE_S=120

setup_file() {
  local missing
  set -o pipefail
  ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  export GATES="$ROOT/fixtures/devbin-0.1.36/GATES.tsv"
  [ -f "$GATES" ] || {
    printf 'no list of the gates at %s\n' "$GATES" >&2
    return 1
  }
  [ "$(rows)" = 1 ] || {
    printf 'the list at %s has %s rows for the run %s, not one\n' "$GATES" "$(rows)" "$RUN" >&2
    return 1
  }
  command -v jq >/dev/null || {
    printf 'step 2 needs jq\n' >&2
    return 1
  }
  export ANSWERS
  if [ -n "${CYBRI_STEP2_ANSWERS:-}" ]; then
    ANSWERS="$CYBRI_STEP2_ANSWERS"
    [ -d "$ANSWERS" ] || {
      printf 'CYBRI_STEP2_ANSWERS names no directory: %s\n' "$ANSWERS" >&2
      return 1
    }
    return 0
  fi
  if [ -z "${CYBRI_STEP2_DEST:-}" ]; then
    export STEP2_SKIP="step 2 replays nothing: set CYBRI_STEP2_DEST and the other variables of the file's head"
    return 0
  fi
  missing="$(unset_head_names "$BATS_TEST_FILENAME" CYBRI_STEP2_)" || return 1
  [ -z "$missing" ] || {
    printf 'step 2 replays nothing: these variables of the file'\''s head have no value: %s\n' "$(printf '%s\n' "$missing" | paste -s -d , - | sed 's/,/, /g')" >&2
    return 1
  }
  ANSWERS="$BATS_FILE_TMPDIR/answers"
  mkdir -p "$ANSWERS"
  : >"$BATS_FILE_TMPDIR/replay-started"
  replay
  : >"$BATS_FILE_TMPDIR/replay-finished"
  if [ -n "${CYBRI_STEP2_KEEP:-}" ]; then
    mkdir -p "$CYBRI_STEP2_KEEP"
    cp -R "$ANSWERS/." "$CYBRI_STEP2_KEEP/"
  fi
}

teardown_file() {
  local probe rc=0
  cancel_unfinished "$BATS_FILE_TMPDIR/replay-started" "$BATS_FILE_TMPDIR/replay-finished" || rc=$?
  if [ -f "$BATS_FILE_TMPDIR/probe" ]; then
    probe="$(cat "$BATS_FILE_TMPDIR/probe")"
    # Only the probe's own files, by name, and then its empty directory. The
    # tidy is the best it can do: a test can fail before it makes a file or
    # the directory, and a tidy that fails must not hide the replay's result.
    hv rm -f -- "$probe/a1" "$probe/a2" "$probe/a3" "$probe/b1" "$probe/b2" || true
    hv rmdir -- "$probe" || true
  fi
  return "$rc"
}

setup() {
  [ -z "${STEP2_SKIP:-}" ] || skip "$STEP2_SKIP"
}

# The number of the list's rows for the run RUN.
rows() {
  awk -F'\t' -v run="$RUN" '
    NR == 1 { for (i = 1; i <= NF; i++) col[$i] = i; next }
    $col["run"] == run { n++ }
    END { print n + 0 }' "$GATES"
}

# A field of the list's row for the run RUN, by column name.
field() {
  awk -F'\t' -v name="$1" -v run="$RUN" '
    NR == 1 { for (i = 1; i <= NF; i++) col[$i] = i; next }
    $col["run"] == run { print $col[name] }' "$GATES"
}

# hv <command>...: a command on kovacs through hv's own ssh.
hv() {
  ssh -o BatchMode=yes -- "$CYBRI_STEP2_HV" "$@"
}

# unit_of <job>: the unit of the job on kovacs, as kovacs's cybrid running
# names it on the job's line, after the tab. So the replay holds no rule of
# its own for the name of a job's unit (hv's decision 103). It fails while
# cybrid lists no unit for the job.
unit_of() {
  hv "$CYBRI_STEP2_CYBRID" running "$CYBRI_STEP2_POLICY" |
    awk -F'\t' -v job="$1" '$1 == job && $2 != "" { print $2; found = 1 } END { exit !found }'
}

# client <known hosts> <verb> [<arg>...]: cybri through its ssh endpoint,
# with the agent's key and the list of known hosts named.
client() {
  local list="$1"
  shift
  "$CYBRI_STEP2_BIN/cybri" --ssh "$CYBRI_STEP2_DEST" --key "$CYBRI_STEP2_AGENT_KEY" --known-hosts "$list" "$@"
}

# plain <known hosts> [<command>]: a plain ssh with the agent's key alone,
# no agent and no config, as the client's endpoint runs it, with the
# command named or none.
plain() {
  local list="$1"
  shift
  ssh -F /dev/null -T -o BatchMode=yes -o IdentitiesOnly=yes -o IdentityAgent=none \
    -i "$CYBRI_STEP2_AGENT_KEY" -o UserKnownHostsFile="$list" -o GlobalKnownHostsFile=/dev/null \
    -o StrictHostKeyChecking=yes -- "$CYBRI_STEP2_DEST" "$@"
}

# keep <name> <command>...: runs the command, and keeps its output, its
# errors, and its exit code as <name>.out, <name>.err, and <name>.exit.
keep() {
  local name="$1" rc=0
  shift
  "$@" >"$ANSWERS/$name.out" 2>"$ANSWERS/$name.err" || rc=$?
  printf '%s\n' "$rc" >"$ANSWERS/$name.exit"
}

# found <name> <file>...: keeps the names of the probe files that exist on
# kovacs, one in each line, as <name>.found.
found() {
  local name="$1" file
  shift
  : >"$ANSWERS/$name.found"
  for file in "$@"; do
    if hv test -e "$file"; then
      printf '%s\n' "${file##*/}" >>"$ANSWERS/$name.found"
    fi
  done
}

# replay: the client, the bridge, and one job of the gates on kovacs, with
# the answers kept in ANSWERS.
replay() {
  local tool key host probe policy pairs repository bound seconds rev1 rev2 clone request job unit pid
  for tool in ssh ssh-keygen git jq; do
    command -v "$tool" >/dev/null || {
      printf 'step 2 needs %s\n' "$tool" >&2
      return 1
    }
  done
  [ -x "$CYBRI_STEP2_BIN/cybri" ] || {
    printf 'no cybri in %s\n' "$CYBRI_STEP2_BIN" >&2
    return 1
  }

  # The policy that cybrid serves, and the pairs of the gates' project.
  hv cat -- "$CYBRI_STEP2_POLICY" >"$ANSWERS/policy.json"
  policy="$ANSWERS/policy.json"
  pairs="$(jq -r '.projects.devbin.env | to_entries | map("\(.key)=\(.value)") | join(" ")' "$policy")"

  # First: the job's bound in the host's rules is a whole number of seconds,
  # and at least BOUND_TIMES times the gates' seconds in the list. A shorter
  # bound can end the job with no verdict, after it held the window on kovacs.
  bound="$(jq -r '.rules.job_bound_s | numbers' "$policy")"
  [[ "$bound" =~ ^[1-9][0-9]*$ ]] || {
    printf 'the rules of the policy give no job_bound_s in whole seconds: %s\n' "$(jq -c '.rules.job_bound_s' "$policy")" >&2
    return 1
  }
  seconds="$(field seconds)"
  [ "$bound" -ge $((BOUND_TIMES * seconds)) ] || {
    printf 'the job_bound_s of the policy, %s s, is under %s times the %s s of the gates in the list, so the replay stops\n' "$bound" "$BOUND_TIMES" "$seconds" >&2
    return 1
  }

  # Then, in seconds: the gates' tools answer with the policy's pairs alone,
  # as a task gets them.
  # shellcheck disable=SC2086
  keep preflight-cargo hv env -i $pairs cargo --version
  # shellcheck disable=SC2086
  keep preflight-intent hv env -i $pairs intent --version
  for tool in cargo intent; do
    [ "$(cat "$ANSWERS/preflight-$tool.exit")" = 0 ] || {
      printf '%s does not answer on kovacs with the policy'\''s pairs: %s\n' "$tool" "$(cat "$ANSWERS/preflight-$tool.err")" >&2
      return 1
    }
  done

  # The lists of known hosts: kovacs's key, checked against kovacs-sysadm's
  # fingerprint, an empty list, and a list that holds another key.
  host="${CYBRI_STEP2_DEST#*@}"
  hv cat /etc/ssh/ssh_host_ed25519_key.pub >"$ANSWERS/hostkey.pub"
  ssh-keygen -l -f "$ANSWERS/hostkey.pub" | awk '{ print $2 }' >"$ANSWERS/hostkey.fingerprint"
  printf '%s\n' "$CYBRI_STEP2_FINGERPRINT" >"$ANSWERS/hostkey.given"
  key="$(awk '{ print $1 " " $2 }' "$ANSWERS/hostkey.pub")"
  printf '%s %s\n' "$host" "$key" >"$ANSWERS/known-good"
  : >"$ANSWERS/known-empty"
  ssh-keygen -q -t ed25519 -N '' -C other -f "$BATS_FILE_TMPDIR/other"
  printf '%s %s\n' "$host" "$(awk '{ print $1 " " $2 }' "$BATS_FILE_TMPDIR/other.pub")" >"$ANSWERS/known-changed"

  # AC-025d49b7.6: a new or a changed host key ends the client before any
  # line comes from the host, and kovacs's own key lets the same call
  # through. The trace copies each line that the client writes to ssh, so
  # it can hold the hello, which ssh never sends on: what it must not hold
  # is a line that the client read.
  keep hostkey-new client "$ANSWERS/known-empty" --trace "$ANSWERS/hostkey-new.trace" facts
  keep hostkey-changed client "$ANSWERS/known-changed" --trace "$ANSWERS/hostkey-changed.trace" facts
  keep facts client "$ANSWERS/known-good" facts

  # AC-025d49b7.4: a call that only the host's own user may make, for a
  # project outside the agent's grant, shows that the call carries the
  # agent's identity. And a plain ssh with the agent's key, which names
  # another command or none, gets the bridge's refusal, with each probe's
  # command on its input too. The bridge answers on its stdout, so the
  # refusal is a JSON-RPC error there.
  probe="$(hv mktemp -d /tmp/cybri-step2.XXXXXX)"
  printf '%s\n' "$probe" >"$BATS_FILE_TMPDIR/probe"
  printf '%s\n' "$probe" >"$ANSWERS/probe"
  rev1="$(git -C "$CYBRI_STEP2_DEVBIN" rev-parse --verify "$(field revision)^{commit}")"
  keep not-granted client "$ANSWERS/known-good" send proof "$rev1" --clone "$CYBRI_STEP2_DEVBIN"
  printf 'touch %s\n' "$probe/a2" | keep bridge-other plain "$ANSWERS/known-good" "touch $probe/a1"
  printf 'touch %s\n' "$probe/a3" | keep bridge-none plain "$ANSWERS/known-good"
  found bridge "$probe/a1" "$probe/a2" "$probe/a3"

  # AC-025d49b7.5: with hv's own key, which has no forced command, a session
  # that names the remote command false runs nothing that reads its input.
  # The control is a session that names no command, whose shell does read
  # it, so the probe can see a line that runs.
  printf 'touch %s\n' "$probe/b1" | keep shell-false hv "$REMOTE_COMMAND"
  printf 'touch %s\n' "$probe/b2" | keep shell-none ssh -T -o BatchMode=yes -- "$CYBRI_STEP2_HV"
  found shell "$probe/b1" "$probe/b2"

  # AC-025d49b7.1: a revision that only the client holds. The first send
  # carries the whole history of the list's revision, if the mirror does not
  # hold it: the install makes the mirror empty, and an earlier replay fills
  # it. So the replay first reads the mirror, through hv's own ssh. Then one
  # new commit goes on top of the list's revision, with it as its base.
  repository="$(jq -r '.projects.devbin.repository' "$policy")"
  keep mirror-held hv git --git-dir "$repository" cat-file -e "$rev1"
  clone="$BATS_FILE_TMPDIR/devbin"
  git clone -q --no-checkout -- "$CYBRI_STEP2_DEVBIN" "$clone"
  git -C "$clone" checkout -q --detach "$rev1"
  git -C "$clone" -c user.name=cybri -c user.email=cybri commit -q --allow-empty \
    -m "step 2: a commit that only the client holds"
  rev2="$(git -C "$clone" rev-parse HEAD)"
  printf '%s\n%s\n' "$rev1" "$rev2" >"$ANSWERS/revs"
  keep send-whole client "$ANSWERS/known-good" send devbin "$rev1" --clone "$clone"
  keep send-new client "$ANSWERS/known-good" send devbin "$rev2" --clone "$clone"

  # The job: the list's one command, with the TAP lens, under the bound of
  # the host's rules (work_json, replay.bash).
  jq -n -c --arg verb "$(field command | sed 's#^bin/devbin ##')" --argjson bound "$bound" \
    '{verb: $verb, args: [], bound_s: $bound}' | work_json "$rev2" gates >"$ANSWERS/work.json"
  # A request id that a replay uses once: a second replay makes a new
  # commit, so its work differs, and the host refuses an id that it holds
  # with another work.
  request="step2-gates-$(date -u +%Y%m%dT%H%M%SZ)"
  printf '%s\n' "$request" >"$ANSWERS/request"
  keep submit client "$ANSWERS/known-good" submit --request "$request" --work "$ANSWERS/work.json"
  [ "$(cat "$ANSWERS/submit.exit")" = 0 ] || {
    printf 'cybri submit exited %s: %s\n' "$(cat "$ANSWERS/submit.exit")" "$(cat "$ANSWERS/submit.err")" >&2
    return 1
  }
  job="$(jq -r '.job' "$ANSWERS/submit.out")"

  # The submit's connection has closed. Now a restart of cybrid's unit, which
  # also sends SIGTERM to each systemd-run in it, while the job runs.
  unit="$(listed "$job")" || return 1
  printf '%s\n' "$unit" >"$ANSWERS/unit"
  restart_during "" "$unit" || return 1

  # On new connections: the wait, the result, and the status.
  wait_end wait $(($(date +%s) + bound + 120)) "$job" client "$ANSWERS/known-good" || return 1
  keep result client "$ANSWERS/known-good" result "$job" --budget "$BUDGET"
  keep status client "$ANSWERS/known-good" status "$job" --budget "$BUDGET"
  # The host now holds the new commit, so a send carries nothing.
  keep send-held client "$ANSWERS/known-good" send devbin "$rev2" --clone "$clone"
  pid="$(cat "$ANSWERS/pid-after.out")"
  printf '%s\n' "$pid" >"$ANSWERS/cybrid.pid"

  grow "$policy" || return 1
}

# grow <policy>: Ic9bb1eb's live case (AC-0d4c4793.3). A job of the verb
# grow of the project proof, which holds its task for grow_hold seconds and
# then touches grow_bytes, more than the proof lane's limit of memory. A
# restart of cybrid comes inside the hold, so systemd ends the task at the
# limit after the restart, and the restarted host reads the unit's end. The
# agent's grant lacks proof, so the host's own user submits the job, through
# hv's own ssh and the cybri beside cybrid on kovacs. The job's bound is
# GROW_SPARE_S over the hold, so a job that systemd does not end stops at
# its bound, and needs no cancel. The answers' names start with grow-.
grow() {
  local policy="$1" proof hold bytes limit cybri rev request job unit
  proof="$ROOT/spike/kovacs/proof/bin/proof"
  hold="$(sed -n 's/^grow_hold=\([1-9][0-9]*\)$/\1/p' "$proof")"
  bytes="$(sed -n 's/^grow_bytes=\([1-9][0-9]*\)$/\1/p' "$proof")"
  [ -n "$hold" ] && [ -n "$bytes" ] || {
    printf 'no grow_hold or grow_bytes in %s\n' "$proof" >&2
    return 1
  }
  limit="$(jq -r '.lanes[.projects.proof.lane].memory_max_bytes | numbers' "$policy")"
  [ -n "$limit" ] && [ "$limit" -lt "$bytes" ] || {
    printf 'the proof lane'\''s limit of memory in the policy, %s, is not under grow_bytes, %s\n' "${limit:-none}" "$bytes" >&2
    return 1
  }
  jq -e '.projects.proof.verbs | has("grow")' "$policy" >/dev/null || {
    printf 'the policy on kovacs has no verb grow for the project proof\n' >&2
    return 1
  }
  cybri="${CYBRI_STEP2_CYBRID%/*}/cybri"
  keep grow-rev hv git --git-dir "$(jq -r '.projects.proof.repository' "$policy")" rev-parse --verify 'main^{commit}'
  exited grow-rev 0 || return 1
  rev="$(cat "$ANSWERS/grow-rev.out")"
  jq -n -c --arg rev "$rev" --argjson bound $((hold + GROW_SPARE_S)) '{
    workspace: {repo: "proof", rev: $rev},
    bound_s: $bound,
    steps: [{does: {run: {verb: "grow", args: [], bound_s: $bound}}}]
  }' >"$ANSWERS/grow-work.json"
  request="step2-grow-$(date -u +%Y%m%dT%H%M%SZ)"
  printf '%s\n' "$request" >"$ANSWERS/grow-request"
  keep grow-submit hv "$cybri" submit --request "$request" --work - <"$ANSWERS/grow-work.json"
  exited grow-submit 0 || return 1
  job="$(jq -r '.job' "$ANSWERS/grow-submit.out")"

  unit="$(listed "$job")" || return 1
  printf '%s\n' "$unit" >"$ANSWERS/grow-unit"
  restart_during grow- "$unit" || return 1

  wait_end grow-wait $(($(date +%s) + hold + GROW_SPARE_S + 120)) "$job" hv "$cybri" || return 1
  keep grow-result hv "$cybri" result "$job" --budget "$BUDGET"
  # A failed unit that the host reset is unloaded: systemd no longer knows
  # it. A failed unit that nobody reset stays loaded.
  keep grow-load hv systemctl --user show -p LoadState --value "$unit"
}

# listed <job>: the job's unit, once kovacs's cybrid lists the job as
# running with its unit, within UNIT_WAIT_S. The submit answers when the
# host accepts the job, and the job's unit starts after the host makes the
# job's workspace, so a restart that must come while the job runs waits for
# this first.
listed() {
  local job="$1" unit deadline
  deadline=$(($(date +%s) + UNIT_WAIT_S))
  until unit="$(unit_of "$job")"; do
    [ "$(date +%s)" -lt "$deadline" ] || {
      printf 'cybrid running listed no unit for the job %s within %s s of the submit\n' "$job" "$UNIT_WAIT_S" >&2
      return 1
    }
    sleep 2
  done
  printf '%s\n' "$unit"
}

# restart_during <prefix> <unit>: a restart of cybrid's unit while the job's
# unit runs, and a wait of at most 60 s until cybrid answers facts again. It
# keeps whether the job's unit is active, and cybrid's main pid, before and
# after the restart, and the restart, as <prefix>unit-before,
# <prefix>pid-before, <prefix>restart, <prefix>unit-after, and
# <prefix>pid-after. The last error of the wait for facts is in
# <prefix>restart-facts.err.
restart_during() {
  local prefix="$1" unit="$2" deadline
  keep "${prefix}unit-before" hv systemctl --user is-active "$unit"
  keep "${prefix}pid-before" hv systemctl --user show -p MainPID --value "$CYBRI_STEP2_UNIT"
  keep "${prefix}restart" hv systemctl --user restart "$CYBRI_STEP2_UNIT"
  deadline=$(($(date +%s) + 60))
  until client "$ANSWERS/known-good" facts >/dev/null 2>"$ANSWERS/${prefix}restart-facts.err"; do
    [ "$(date +%s)" -lt "$deadline" ] || {
      printf "cybrid did not answer facts within 60 s of its restart; cybri's last error: %s\n" \
        "$(cat "$ANSWERS/${prefix}restart-facts.err")" >&2
      return 1
    }
    sleep 1
  done
  keep "${prefix}unit-after" hv systemctl --user is-active "$unit"
  keep "${prefix}pid-after" hv systemctl --user show -p MainPID --value "$CYBRI_STEP2_UNIT"
}

# wait_end <name> <deadline> <job> <cybri>...: waits for the job's end, on a
# new connection each time, through the cybri that the rest of the arguments
# name, 60 s at a time, until the epoch second <deadline>. It keeps the last
# wait's answer as <name>.json and its errors as <name>.err.
wait_end() {
  local name="$1" deadline="$2" job="$3" rc
  shift 3
  while :; do
    rc=0
    "$@" wait "$job" --bound 60 >"$ANSWERS/$name.json" 2>"$ANSWERS/$name.err" || rc=$?
    [ "$rc" -ne 0 ] || return 0
    [ "$rc" -eq "$WAIT_BOUND_EXIT" ] && [ "$(date +%s)" -lt "$deadline" ] || {
      printf 'cybri wait exited %s for job %s\n' "$rc" "$job" >&2
      return 1
    }
  done
}

# exited <name> <code>: the kept command <name> exited with <code>.
exited() {
  [ "$(cat "$ANSWERS/$1.exit")" = "$2" ] || {
    printf '%s exited %s, not %s: %s\n' "$1" "$(cat "$ANSWERS/$1.exit")" "$2" "$(head -c 600 "$ANSWERS/$1.err")" >&2
    return 1
  }
}

@test "the gates' tools answer on kovacs with the policy's pairs alone" {
  exited preflight-cargo 0
  exited preflight-intent 0
  grep -q '^cargo ' "$ANSWERS/preflight-cargo.out"
  grep -q '^intent ' "$ANSWERS/preflight-intent.out"
}

@test "a new or a changed host key ends the client before any line comes from the host, and kovacs's key passes (AT-025d49b7.6)" {
  local name
  # The key that the client trusts is the one whose fingerprint kovacs-sysadm gave.
  [ "$(cat "$ANSWERS/hostkey.fingerprint")" = "$(cat "$ANSWERS/hostkey.given")" ]
  for name in hostkey-new hostkey-changed; do
    exited "$name" 4
    grep -q '255' "$ANSWERS/$name.err"
    # The trace exists, and it holds no line that the client read.
    [ "$(grep -c '^< ' "$ANSWERS/$name.trace")" = 0 ]
  done
  exited facts 0
  holds "$ANSWERS/facts.out" '.host | type == "string"'
}

@test "the agent's key runs the bridge, whatever command it names, and its calls carry its identity (AT-025d49b7.4)" {
  exited facts 0
  # The host's own user may use each project. The agent's grant lacks proof.
  exited not-granted 1
  grep -q 'not_allowed' "$ANSWERS/not-granted.err"
  exited bridge-other 1
  holds "$ANSWERS/bridge-other.out" '.error.data.kind == "invalid_request" and (.error.message | contains("the session names a remote command that is not " + $command))' \
    --arg command "$REMOTE_COMMAND"
  exited bridge-none 1
  holds "$ANSWERS/bridge-none.out" '.error.data.kind == "invalid_request" and (.error.message | contains("the session names no remote command"))'
  [ ! -s "$ANSWERS/bridge.found" ]
}

@test "a session that names false, on a key with no forced command, runs nothing (AT-025d49b7.5)" {
  exited shell-false 1
  exited shell-none 0
  # The line on false's input ran nowhere. The control's line ran.
  [ "$(cat "$ANSWERS/shell.found")" = b2 ]
}

@test "the job ran at a revision that only the client held, in a workspace from the mirror, and outlived its connection (AT-025d49b7.1)" {
  local rev1 rev2
  rev1="$(sed -n 1p "$ANSWERS/revs")"
  rev2="$(sed -n 2p "$ANSWERS/revs")"
  # The whole history went first, or nothing if the mirror held it before
  # the send. Then the new commit went on its base, and at the end the host
  # held it.
  case "$(cat "$ANSWERS/mirror-held.exit")" in
    0) holds "$ANSWERS/send-whole.out" '.bundle == null' ;;
    1) holds "$ANSWERS/send-whole.out" '.bundle != null and .bundle.base == null' ;;
    *)
      printf "the read of the mirror before the first send exited %s: %s\n" \
        "$(cat "$ANSWERS/mirror-held.exit")" "$(cat "$ANSWERS/mirror-held.err")" >&2
      return 1
      ;;
  esac
  holds "$ANSWERS/send-new.out" '.bundle != null and .bundle.base == $rev1' --arg rev1 "$rev1"
  holds "$ANSWERS/send-held.out" '.bundle == null'
  # The submit's command had exited, and its connection had closed, before
  # the job ended, which a wait on a new connection found.
  exited submit 0
  holds "$ANSWERS/result.out" '.state == "ended" and .inputs.repo == "devbin" and .inputs.rev == $rev2' --arg rev2 "$rev2"
}

@test "a restart of cybrid's unit does not reach the job, which ends with its verdict" {
  exited restart 0
  [ "$(cat "$ANSWERS/unit-before.out")" = active ]
  [ "$(cat "$ANSWERS/unit-after.out")" = active ]
  [ "$(cat "$ANSWERS/pid-before.out")" != "$(cat "$ANSWERS/pid-after.out")" ]
  holds "$ANSWERS/result.out" '.verdict != null'
}

@test "the job's counts are the gates' list's, and its skips are its verdict's one reason" {
  local plan
  plan="$(field plans | tr ' ' '\n' | awk '{ s += $1 } END { print s }')"
  holds "$ANSWERS/result.out" \
    '.tests.planned == $plan and .tests.ok == $ok and .tests.not_ok == $not_ok and .tests.skipped == $skipped and .tests.todo == $todo and .tests.bailed == false and .tests.missing == 0 and .tests.repeated == 0' \
    --argjson plan "$plan" --argjson ok "$(field ok)" --argjson not_ok "$(field not_ok)" \
    --argjson skipped "$(field skipped)" --argjson todo "$(field todo)"
  holds "$ANSWERS/result.out" '.verdict == "incomplete"'
  exited result "$(exit_of incomplete)"
  holds "$ANSWERS/result.out" '.reasons.total == 1 and .reasons.items[0].why == {skipped: {count: $skipped}}' \
    --argjson skipped "$(field skipped)"
}

@test "the grow job's unit ran through a restart of cybrid, so systemd ended it after the restart (Ic9bb1eb, AT-0d4c4793.59)" {
  exited grow-restart 0
  [ "$(cat "$ANSWERS/grow-unit-before.out")" = active ]
  [ "$(cat "$ANSWERS/grow-unit-after.out")" = active ]
  [ "$(cat "$ANSWERS/grow-pid-before.out")" != "$(cat "$ANSWERS/grow-pid-after.out")" ]
}

@test "a job that systemd ends at its lane's limit of memory after a restart ends at the memory limit, not lost (Ic9bb1eb, AC-0d4c4793.3, AT-0d4c4793.60)" {
  exited grow-result "$(exit_of incomplete)"
  holds "$ANSWERS/grow-result.out" '.state == "ended" and .verdict == "incomplete"'
  holds "$ANSWERS/grow-result.out" '.reasons.total == 1 and .reasons.items[0].why == "memory_limit"'
}

@test "the restarted host resets the grow job's failed unit, so systemd unloads it (Ic9bb1eb, AC-0d4c4793.3, AT-0d4c4793.61)" {
  exited grow-load 0
  [ "$(cat "$ANSWERS/grow-load.out")" = not-found ]
}
