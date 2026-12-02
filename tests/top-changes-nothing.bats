#!/usr/bin/env bats
#
# top-changes-nothing.bats -- cybri-top changes nothing on a host (STaeb93a7,
# AC-0.3, acceptance test AT-0.19). One real cybrid runs one job, so its data
# directory holds a registry, a job directory with its comlog, and the
# mirror. The test takes a sum of each file and link in the whole data
# directory, runs cybri-top, and takes the sums again:
# - after a snapshot, with --ended, --wide, and --cpu, so that cybri-top
#   reads each thing it can read;
# - after a --live --json run of LIVE_SAMPLES samples, which the test stops
#   with SIGTERM.
# Each time, the two lists of sums must be the same.
#
# The job's project is a git repository in the test's temp dir, whose
# bin/devbin exits 1. So the job ends at once, and its verdict does not
# matter here. The policy comes from step1_policy, its one writer.
#
# The rule is that the data directory does not change, with no file left
# out. cc read cybrid on 2026-12-02: it writes nothing under its state dir
# for hello, facts, jobs, status, wait, or result, and nothing while it is
# idle. It writes only at its start, for a submit or a cancel, and for a
# live job. So the first sums are taken after the job's end, no job runs
# while cybri-top runs, and the socket and cybrid's stderr are outside the
# directory that the test sums.
#
# The start and stop of cybrid copy tests/step1.bats (its replay and its
# teardown_file), and the check of each build copies tests/top-live.bats.
#
# The test runs the checkout's release build of cybrid, cybri, cywkr, and
# cybri-top, which bin/devbin build makes. It fails if a build is not there,
# or is older than a source file that it is built from.

bats_require_minimum_version 1.5.0

load step1-policy
load replay

# The binaries that the test runs.
BINS=(cybrid cybri cywkr cybri-top)

# The samples of the --live run, at least three by AC-0.3.
LIVE_SAMPLES=3

# The longest wait, in seconds, for cybrid's first answer, for the job, and
# for the --live samples.
WAIT_S=30

# The bound of the job and of its one step, in seconds.
JOB_BOUND_S=30

setup_file() {
  local root bin src n
  root="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  export REL="$root/native/rust/target/release"
  # cargo's dep-info file names each source file of a build. The check
  # reads that list alone, as top-live.bats does, for the reasons given
  # there.
  for bin in "${BINS[@]}"; do
    [ -x "$REL/$bin" ] && [ -f "$REL/$bin.d" ] || {
      printf 'no release build of %s at %s, or no dep-info file beside it: run bin/devbin build\n' "$bin" "$REL/$bin" >&2
      return 1
    }
    n=0
    for src in $(sed 's/^[^:]*://' "$REL/$bin.d"); do
      n=$((n + 1))
      [ ! "$src" -nt "$REL/$bin" ] || {
        printf '%s is newer than the build of %s: run bin/devbin build\n' "$src" "$bin" >&2
        return 1
      }
    done
    [ "$n" -gt 0 ] || {
      printf 'the dep-info file %s names no source file\n' "$REL/$bin.d" >&2
      return 1
    }
  done
}

setup() {
  T="$BATS_TEST_TMPDIR"
  # A socket's path has a short limit, so cybrid's state and socket are in a
  # short directory of their own, outside BATS_TEST_TMPDIR.
  SHORT="$(mktemp -d /tmp/cybri-top-ro.XXXXXX)"
  STATE="$SHORT/state"
  export XDG_STATE_HOME="$SHORT/xdg"
}

teardown() {
  local pid
  if [ -n "${TOP_PID:-}" ] && kill -0 "$TOP_PID" 2>/dev/null; then
    kill -TERM "$TOP_PID" 2>/dev/null || true # it can have ended since kill -0
    wait "$TOP_PID" || true # the test failed before it stopped cybri-top
  fi
  if [ -f "$T/cybrid.pid" ]; then
    pid="$(cat "$T/cybrid.pid")"
    if kill -0 "$pid" 2>/dev/null; then
      kill -TERM "$pid" 2>/dev/null || true # it can have ended since kill -0
      wait "$pid" || printf 'cybrid exited with %s when it was stopped\n' "$?" >&2
    fi
  fi
  [ -z "${SHORT:-}" ] || rm -rf -- "$SHORT"
}

# sum_of <file>: the SHA-256 of the file, in hex.
sum_of() {
  if command -v sha256sum >/dev/null; then
    sha256sum <"$1" | cut -d ' ' -f 1
  else
    shasum -a 256 <"$1" | cut -d ' ' -f 1
  fi
}

# tree_sums <dir>: one line for each thing under the directory, in the
# order of its path: a directory by its path, a file by its path and its
# sum, a link by its path and its target, and anything else by its path.
tree_sums() {
  local path
  (
    cd "$1" || exit 1
    find . -print | LC_ALL=C sort | while IFS= read -r path; do
      if [ -L "$path" ]; then
        printf 'link %s -> %s\n' "$path" "$(readlink "$path")"
      elif [ -f "$path" ]; then
        printf 'file %s %s\n' "$path" "$(sum_of "$path")"
      elif [ -d "$path" ]; then
        printf 'dir %s\n' "$path"
      else
        printf 'other %s\n' "$path"
      fi
    done
  )
}

# same_tree <before> <after>: the two lists of sums are the same, or the
# test fails and shows their difference.
same_tree() {
  diff -u "$1" "$2" >&2 || {
    printf 'cybri-top changed the data directory of cybrid\n' >&2
    return 1
  }
}

# project: a git repository with one commit, whose bin/devbin exits 1. It
# prints the commit's full id. A fixed identity keeps git from asking the
# host's resolver for a name.
project() {
  local repo="$T/project"
  mkdir -p "$repo/bin"
  printf '#!/bin/sh\nexit 1\n' >"$repo/bin/devbin"
  chmod +x "$repo/bin/devbin"
  git -C "$repo" init -q
  git -C "$repo" add bin/devbin
  GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid \
    GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid \
    git -C "$repo" commit -q -m 'a project whose devbin fails'
  git -C "$repo" rev-parse HEAD
}

# until_true <what> <command>...: runs the command until it passes, for
# WAIT_S at most, or fails with <what>.
until_true() {
  local what="$1" deadline=$((SECONDS + WAIT_S))
  shift
  until "$@"; do
    [ "$SECONDS" -lt "$deadline" ] || {
      printf 'no %s within %s s\n' "$what" "$WAIT_S" >&2
      return 1
    }
    sleep 0.1
  done
}

# facts_answered: cybri facts gets an answer from cybrid.
facts_answered() {
  "$REL/cybri" facts >"$T/facts.json" 2>"$T/facts.err"
}

# settled: two lists of the sums of the data directory, a second apart, are
# the same.
settled() {
  tree_sums "$STATE" >"$T/settled.1"
  sleep 1
  tree_sums "$STATE" >"$T/settled.2"
  cmp -s "$T/settled.1" "$T/settled.2"
}

# samples_at_least <n>: the --live run has written n lines or more.
samples_at_least() {
  [ -f "$T/live.json" ] && [ "$(wc -l <"$T/live.json")" -ge "$1" ]
}

# serve: starts cybrid with step 1's policy for the project at <rev>, runs
# one job, and waits for its end. It sets JOB to the job's id. It runs in
# the test's own shell, so cybrid is a child that teardown can wait for.
serve() {
  local rev="$1" rc
  step1_policy "$STATE" "$REL/cywkr" "$T/project" "$PATH" "$HOME" "$JOB_BOUND_S" '{}' \
    >"$T/policy.json"
  # bats writes its results to fd 3, so cybrid gets no fd 3.
  "$REL/cybrid" serve "$T/policy.json" >"$T/cybrid.out" 2>"$T/cybrid.err" 3>&- &
  printf '%s\n' "$!" >"$T/cybrid.pid"
  until_true "answer to facts from cybrid" facts_answered || {
    printf "cybrid's stderr: %s\n" "$(tail -n 3 "$T/cybrid.err")" >&2
    return 1
  }
  jq -n -c '{verb: "test bats", args: ["a.bats"], bound_s: $bound}' --argjson bound "$JOB_BOUND_S" |
    work_json "$rev" step1 >"$T/work.json"
  "$REL/cybri" submit --request top-ro-1 --work "$T/work.json" >"$T/submit.json"
  JOB="$(jq -r '.job' "$T/submit.json")"
  rc=0
  "$REL/cybri" wait "$JOB" --bound "$WAIT_S" >"$T/wait.json" || rc=$?
  [ "$rc" -eq 0 ] || {
    printf 'cybri wait exited %s for job %s\n' "$rc" "$JOB" >&2
    return 1
  }
}

# AT-0.19 (AC-0.3): a snapshot and a --live run of cybri-top leave each file
# of cybrid's data directory as it was.
@test "cybri-top changes nothing in cybrid's data directory (AT-0.19)" {
  local rev
  rev="$(project)"
  serve "$rev"
  # cybrid can still tidy the job just after its end, so the first sums are
  # taken when two lists a second apart are the same.
  until_true "still data directory after the job" settled
  cp "$T/settled.2" "$T/before"
  # A check over an empty list passes, so the list must hold the job.
  grep -qF -- "$JOB" "$T/before" || {
    printf 'the data directory holds nothing of the job %s:\n' "$JOB" >&2
    cat "$T/before" >&2
    return 1
  }

  "$REL/cybri-top" --ended 10 --wide --cpu --interval 1 >"$T/snapshot.txt"
  grep -qF -- "$JOB" "$T/snapshot.txt"
  tree_sums "$STATE" >"$T/after-snapshot"
  same_tree "$T/before" "$T/after-snapshot"

  "$REL/cybri-top" --live --json --ended 10 --wide --cpu --interval 1 >"$T/live.json" 2>"$T/live.err" 3>&- &
  TOP_PID=$!
  until_true "$LIVE_SAMPLES samples of --live" samples_at_least "$LIVE_SAMPLES"
  kill -TERM "$TOP_PID"
  wait "$TOP_PID" || {
    printf 'cybri-top --live exited %s at SIGTERM: %s\n' "$?" "$(cat "$T/live.err")" >&2
    return 1
  }
  TOP_PID=
  tree_sums "$STATE" >"$T/after-live"
  same_tree "$T/before" "$T/after-live"
}
