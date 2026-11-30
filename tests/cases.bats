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
# step 1, which runs on rhadamanth. It also fills each template with an
# approver and a public key that the test makes (hv's decision 94). In the
# same test, AT-81f8306a.175 (I5179890) checks that the policy's reader
# takes an approver's key of the type that the install takes, and
# AT-81f8306a.178 (If70c182) that the scripts' check of a name, which asks
# cybrid names, agrees with the reader on the edge names. The
# test needs the release build of bin/devbin build, and fails with no build,
# or with one that is older than a source file that it read: it never
# skips.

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

# spike <uname> <policy|approved|cases|fresh|key_type|names> <identity or
# release dir> [<approver key, or cybrid for names>]: install.zsh's fill of
# the policy's template, or of its cases, as on a host whose uname says
# <uname>, for the identity, with no approver (policy) or with the approver
# hv and its key (approved); or, for fresh, its check that the release dir's
# cybrid is the build of the sources as they are; or, for key_type, the type
# of key that the install takes for the approver (cybri_key_type); or, for
# names, the scripts' check of a name (cybri_names_hold, helpers.zsh) with
# the cybrid of the last argument, which exits 0 for a name that it takes.
# zsh reads the spike's layout files as install.zsh does, with a HOME of the
# test's own and a stub of uname first on its PATH, so that the layout takes
# that host's branch. The zsh program is in single quotes on purpose, so
# that bash expands none of it.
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
    source $here/load.zsh
    case $2 in
      policy) cybri_fill_policy "" "" $3 ;;
      approved) cybri_fill_policy hv "$4" $3 ;;
      cases) cybri_fill_cases $cybri_cases_template $3 ;;
      fresh) cybri_check_fresh $3 cybrid ;;
      key_type) print -r -- $cybri_key_type ;;
      names) cybri_names_hold $4 $3 ;;
      *) die "no such step: $2" ;;
    esac
  ' zsh "$ROOT/spike/kovacs" "$2" "$3" "${4-}"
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

# approver_is <policy file> <key>: the policy names the approver hv with that
# public key and nothing else (hv's decision 94).
approver_is() {
  [ "$(jq -c .approver "$1")" = "$(jq -cn --arg key "$2" '{identity: "hv", key: $key}')" ] || {
    printf 'the policy does not name the approver hv with its key: %s\n' "$1" >&2
    return 1
  }
}

# blob_of <type>: the base64 of a key's blob that holds the type and one more
# field, as host::approval's reader parses a key: each field is a 4-byte
# big-endian length and its bytes, the type is the first field, and a key has
# more than one field. It holds no key's bytes, so the reader can only read
# its type from it.
blob_of() {
  local octal
  octal="$(printf '%03o' "${#1}")"
  printf '%b%s%b' "\\0000\\0000\\0000\\0$octal" "$1" '\0000\0000\0000\0001x' | base64 | tr -d '\n'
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
  # The approver's key is made here, because the tree holds no key text. The
  # install writes its type and base64 alone (hv's decision 94).
  ssh-keygen -q -t ed25519 -N '' -C cybri-approver:hv -f "$dir/hv"
  local key
  key="$(cut -d ' ' -f 1,2 "$dir/hv.pub")"
  spike Linux approved core "$key" >"$dir/kovacs-approver.json"
  approver_is "$dir/kovacs-approver.json" "$key"
  holds "kovacs's filled policy with an approver" linux "$dir/kovacs-approver.json" "$dir/kovacs-cases.json"
  spike Darwin approved core "$key" >"$dir/gyges-approver.json"
  approver_is "$dir/gyges-approver.json" "$key"
  holds "gyges's filled policy with an approver" macos "$dir/gyges-approver.json" "$dir/gyges-cases.json"
  # AT-81f8306a.175 (I5179890): the install takes the approver's key of one
  # type alone, cybri_key_type (hv's decision 95), and the home of the types
  # that the policy's reader takes is host::approval's KEY_TYPES. So the
  # reader must take a key of the install's type. ssh-keygen names its types
  # by other words, so the key here is a blob of that type (blob_of).
  local type
  type="$(spike Linux key_type core)"
  key="$type $(blob_of "$type")"
  spike Linux approved core "$key" >"$dir/kovacs-type.json"
  holds "kovacs's filled policy with an approver's key of the install's type" linux "$dir/kovacs-type.json" "$dir/kovacs-cases.json"
  # AT-81f8306a.178 (If70c182): the scripts' check of a name (spike's step
  # names), which asks cybrid names before a name goes into the policy or a
  # key line, agrees with cybrid's reader of the policy on the edge names: 64
  # and 65 bytes, a first ., -, or _, a non-ASCII letter, the reserved name
  # local, and Local. The reader takes a policy with a name that it takes,
  # with exit 0, and refuses one with a name that it does not take, with exit
  # 2. The non-ASCII letter comes from its bytes, so that this file stays
  # ASCII.
  local name taken rc long checked=0
  long="a$(printf 'b%.0s' {1..63})"
  for name in core "$long" "${long}c" .x -x _x "a$(printf '\303\251')" local Local; do
    if spike Linux names "$name" "$RELEASE/cybrid" >/dev/null 2>&1; then taken=yes; else taken=no; fi
    spike Linux policy "$name" >"$dir/name.json"
    spike Linux cases "$name" >"$dir/name-cases.json"
    rc=0
    "$RELEASE/cybrid" cases --os linux "$dir/name.json" "$dir/name-cases.json" >"$dir/name.out" 2>&1 || rc=$?
    case "$taken:$rc" in
      yes:0 | no:2) checked=$((checked + 1)) ;;
      *)
        printf "the scripts' check of a name and cybrid's reader disagree on the name %s: the check takes it: %s; the reader exits %s:\\n%s\\n" \
          "$name" "$taken" "$rc" "$(cat "$dir/name.out")" >&2
        return 1
        ;;
    esac
  done
  [ "$checked" -gt 0 ] || {
    printf 'no name was checked\n' >&2
    return 1
  }
  # The fill refuses an approver with no key, so no policy names one without.
  run -1 spike Linux approved core ""
  [[ "$output" == *"no public key of the approver hv"* ]] || {
    printf 'the fill gave no refusal of an approver with no key:\n%s\n' "$output" >&2
    return 1
  }
  step1_policy "$dir/state" "$RELEASE/cywkr" "$dir/devbin.git" "$PATH" "$HOME" 60 '{}' >"$dir/step1.json"
  holds "step 1's policy" macos "$dir/step1.json" "$BATS_TEST_DIRNAME/step1-cases.json"
}
