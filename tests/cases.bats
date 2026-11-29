#!/usr/bin/env bats
#
# cases.bats: the cases of the policy hold on each policy writer's output
# (ST1d6c2e2/81f8, package 12, hv's decision 89).
#
# AT-81f8306a.78 covers AC-81f8306a.27. Three writers write a policy outside
# Rust: step1.bats's writer (step1_policy, step1-policy.bash), and
# install.zsh's fill of kovacs's template and of gyges's (cybri_fill_policy,
# spike/kovacs/layout-added.zsh). The test runs each writer, and the release
# build's cybrid checks its output with the cases beside it, for the OS of
# the host that serves it: Linux for kovacs, and macOS for gyges and for
# step 1, which runs on rhadamanth. The test needs the release build of
# bin/devbin build, and fails with no build, or with one that is older than a
# source file that it read: it never skips.

bats_require_minimum_version 1.5.0

load step1-policy

setup() {
  ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  RELEASE="$ROOT/native/rust/target/release"
  [ -x "$RELEASE/cybrid" ] || {
    printf 'no release build of cybrid in %s: run bin/devbin build first\n' "$RELEASE" >&2
    return 1
  }
  # An older build would check its own reader's rules, not this tree's. The
  # check is the one that install.zsh makes of a build.
  spike "$(uname -s)" fresh "$RELEASE"
}

# spike <uname> <policy|cases|fresh> <identity or release dir>: install.zsh's
# fill of the policy's template, or of its cases, as on a host whose uname
# says <uname>, for the identity and no approver; or, for fresh, its check
# that the release dir's cybrid is the build of the sources as they are. zsh
# reads the spike's layout files as install.zsh does, with a HOME of the
# test's own and a stub of uname first on its PATH, so that the layout takes
# that host's branch. The zsh program is in single quotes on purpose, so that
# bash expands none of it.
# shellcheck disable=SC2016
spike() {
  local stubs="$BATS_TEST_TMPDIR/uname-$1" home="$BATS_TEST_TMPDIR/home"
  mkdir -p "$stubs" "$home"
  printf '#!/bin/sh\necho %s\n' "$1" >"$stubs/uname"
  chmod 0755 "$stubs/uname"
  HOME="$home" PATH="$stubs:$PATH" zsh -f -c '
    emulate -R zsh
    setopt err_exit pipe_fail no_unset
    who=cases.bats here=$1
    source $here/layout.zsh
    source $here/gates.zsh
    source $here/layout-macos.zsh
    source $here/layout-added.zsh
    case $2 in
      policy) cybri_fill_policy "" $3 ;;
      cases) cybri_fill_cases $cybri_cases_template $3 ;;
      fresh) cybri_check_fresh $3 cybrid ;;
      *) die "no such step: $2" ;;
    esac
  ' zsh "$ROOT/spike/kovacs" "$2" "$3"
}

# host_is <policy file> <host>: the policy names the host <host>, so that the
# fill took that host's template.
host_is() {
  local host
  host="$(jq -r .host "$1")"
  [ "$host" = "$2" ] || {
    printf 'the fill for %s gave the policy of %s: %s\n' "$2" "$host" "$1" >&2
    return 1
  }
}

# holds <writer> <os> <policy file> <cases file>: cybrid cases exits 0 for
# the policy, for <os>, and its last line says that each case of the file
# holds, by the count of the file's cases.
holds() {
  local out rc=0 count
  out="$("$RELEASE/cybrid" cases --os "$2" "$3" "$4" 2>&1)" || rc=$?
  [ "$rc" -eq 0 ] || {
    printf 'the cases of %s do not hold, exit %s:\n%s\n' "$1" "$rc" "$out" >&2
    return 1
  }
  count="$(jq '.cases | length' "$4")"
  [ "$count" -gt 0 ] || {
    printf 'the cases file of %s has no case: %s\n' "$1" "$4" >&2
    return 1
  }
  [ "$(printf '%s\n' "$out" | tail -n 1)" = "$count of $count cases hold, read for $2" ] || {
    printf 'cybrid cases did not read each of the %s cases of %s:\n%s\n' "$count" "$1" "$out" >&2
    return 1
  }
}

@test "the cases hold on each policy writer's output" {
  # AT-81f8306a.78 (AC-81f8306a.27)
  local dir="$BATS_TEST_TMPDIR"
  spike Linux policy core >"$dir/kovacs.json"
  host_is "$dir/kovacs.json" kovacs
  spike Linux cases core >"$dir/kovacs-cases.json"
  holds "kovacs's filled policy" linux "$dir/kovacs.json" "$dir/kovacs-cases.json"
  spike Darwin policy core >"$dir/gyges.json"
  host_is "$dir/gyges.json" gyges
  spike Darwin cases core >"$dir/gyges-cases.json"
  holds "gyges's filled policy" macos "$dir/gyges.json" "$dir/gyges-cases.json"
  step1_policy "$dir/state" "$RELEASE/cywkr" "$dir/devbin.git" "$PATH" "$HOME" 60 '{}' >"$dir/step1.json"
  holds "step 1's policy" macos "$dir/step1.json" "$BATS_TEST_DIRNAME/step1-cases.json"
}
