#!/usr/bin/env bash
# keys.bash: the worker's start step that writes sshd's one keys file
# (ST9bc6d82/2bc7, cc's ruling 3). worker.nix runs it as root, before sshd,
# at each start of the worker. tests/worker.bats runs it with planted faults.
#
# usage: keys.bash <facts> <policy> <cybrid> <keys file>
#
# <facts> is the site's facts, one object of JSON:
#   {"agents": [{"name": <name>, "type": <key type>, "key": <base64>,
#                "from": <address>}, ...]}
# The facts give a name, a key, and an address for each agent, and never a
# path, an option, or a command. So each line has the forced command of the
# image's own cybrid (decision 29):
#   restrict,from="<address>",command="<cybrid> bridge --identity <name>" <type> <key> cybri:<name>
#
# It checks each agent before it writes: the fields, a name that no other
# agent has, the name's form by `cybrid names`, the name as an identity of the
# image's policy, the address's form, and the key by ssh-keygen. At the first
# fault it removes the keys file, writes none, and exits 1, so sshd, which
# needs this step, does not start with a part of the keys. Else it writes a
# temporary file beside the keys file and renames it, mode 0644.
#
# The jq read of `.identities` is a reader of the policy's shape, beside its
# writers (policy.jq). No build check reads it: the VM test's first plant,
# a name that the policy does not have, is its check.
#
# It needs jq and ssh-keygen on PATH. worker.nix gives the image's own.
set -euo pipefail

die() {
  printf 'cybri-keys: %s\n' "$*" >&2
  exit 1
}

[ "$#" -eq 4 ] || die "usage: keys.bash <facts> <policy> <cybrid> <keys file>"
facts=$1 policy=$2 cybrid=$3 out=$4
dir=$(dirname -- "$out")
tmp=""

# On each exit but a good one, no keys file and no temporary file stay.
fail_closed() {
  local rc=$?
  [ -z "$tmp" ] || rm -f -- "$tmp"
  [ "$rc" -eq 0 ] || rm -f -- "$out"
}
trap fail_closed EXIT

[ -f "$facts" ] || die "no facts at $facts"
[ -f "$policy" ] || die "no policy at $policy"
[ -x "$cybrid" ] || die "no cybrid at $cybrid"
[ -d "$dir" ] || die "no directory $dir for the keys file"

jq -e 'type == "object" and keys == ["agents"] and (.agents | type == "array" and length > 0)' \
  "$facts" >/dev/null || die "the facts are not one object with a list of agents, and nothing else"
jq -e '.agents | all(type == "object" and (keys == ["from", "key", "name", "type"]) and all(.[]; type == "string"))' \
  "$facts" >/dev/null || die "each agent needs name, type, key, and from, each a string, and nothing else"
dup=$(jq -r '[.agents[].name] | group_by(.) | map(select(length > 1) | .[0]) | .[]' "$facts")
[ -z "$dup" ] || die "an agent's name comes twice: $dup"

count=$(jq '.agents | length' "$facts")
lines=""
for ((i = 0; i < count; i++)); do
  name=$(jq -r --argjson i "$i" '.agents[$i].name' "$facts")
  type=$(jq -r --argjson i "$i" '.agents[$i].type' "$facts")
  key=$(jq -r --argjson i "$i" '.agents[$i].key' "$facts")
  from=$(jq -r --argjson i "$i" '.agents[$i].from' "$facts")
  "$cybrid" names "$name" >/dev/null || die "agent $i: cybrid refuses the name $name"
  jq -e --arg n "$name" '.identities | has($n)' "$policy" >/dev/null ||
    die "agent $name: the image's policy has no identity $name"
  # An address or a block of them, and no pattern, list, quote, or space,
  # because the value goes inside from="...".
  [[ $from =~ ^[0-9A-Fa-f.:]+(/[0-9]{1,3})?$ ]] || die "agent $name: $from is not one address"
  [[ $type =~ ^[A-Za-z0-9@.-]+$ ]] || die "agent $name: $type is not a key type"
  [[ $key =~ ^[A-Za-z0-9+/]+=*$ ]] || die "agent $name: the key is not base64"
  one=$(mktemp "$dir/.keys-check.XXXXXX")
  tmp=$one
  printf '%s %s\n' "$type" "$key" >"$one"
  ssh-keygen -l -f "$one" >/dev/null 2>&1 || die "agent $name: ssh-keygen refuses the $type key"
  rm -f -- "$one"
  tmp=""
  lines+="restrict,from=\"$from\",command=\"$cybrid bridge --identity $name\" $type $key cybri:$name"$'\n'
done

tmp=$(mktemp "$dir/.keys.XXXXXX")
printf '%s' "$lines" >"$tmp"
chmod 0644 "$tmp"
mv -f -- "$tmp" "$out"
tmp=""
printf 'cybri-keys: %s agent key(s) in %s\n' "$count" "$out"
