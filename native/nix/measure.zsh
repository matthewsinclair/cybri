#!/usr/bin/env zsh
# measure.zsh: runs Cybri's build, check, and test verbs inside the devShell
# of the flake beside this file, and records the peak memory, the CPU time,
# and the elapsed time of each one (ST9bc6d82, WP-8936, AC-8936fb24.1 and .2).
#
# nix develop --ignore-environment gives each verb a PATH of the devShell's
# directories only, with HOME and TERM kept. Two things still come from the
# host: a program that a script names by an absolute path, eg /usr/bin/env in
# a #! line, or /bin/sh; and each file under HOME that a tool reads, eg
# ~/.cargo/config.toml, ~/.gitconfig, and cargo's registry in ~/.cargo.
#
# Each verb runs in a systemd user scope of its own, which holds nix develop,
# the verb, and nothing else. At the verb's end the script reads the scope's
# own cgroup: memory.peak, the most memory that its processes used at one
# time, as cymgr reads a job's peak (crates/cybrisvcs/src/job/peak.rs), and
# the user and system CPU time in cpu.stat. So the figures count each process
# of the verb, and also the start of nix develop before it. The script needs
# Linux with cgroup v2, the user's systemd, and the memory controller in the
# user's scopes. It runs on the host, outside the devShell, and needs nix,
# systemd-run, git, and coreutils there.
#
# The record, <out>/record.tsv, has a line of names and one line for each
# verb, with the columns that `columns` names below: the host, the revision,
# the host's cores, the verb, its exit, the peak in bytes, the user and system
# CPU time in microseconds, and the elapsed time in milliseconds. Each verb's
# output is in <out>/<verb>.out. The rows of check all and test all, each with
# exit 0, are AT-8936fb24.1, for AC-8936fb24.1.
#
# Exits: 0 when each verb exits 0 and the tree is as it was before. 1 when a
# verb fails, or when the verbs change the tree; the record holds each verb
# either way. 2 before any verb, when the run cannot measure the revision: a
# usage error, an out dir that is there or that is in the tree, a tree with
# changes that are not committed, a native/nix/flake.lock that is not
# committed, a native/rust/target that is there (the build would not be cold),
# no nix or no systemd-run, or a devShell that nix develop cannot give. 3 when
# the measure of a verb cannot be read; the run stops there.
#
# Usage: zsh native/nix/measure.zsh <out dir>
#   from a new clone, at a commit that holds native/nix/flake.lock, with an
#   out dir outside the clone. Inside each scope the script calls itself as
#   measure.zsh --verb <out> <name> <unit> <verb>...
emulate -R zsh
setopt err_exit pipe_fail no_unset

self=${0:A}
root=${self:h:h:h}
# Where the host mounts cgroup v2, and the cgroups of this process, as
# peak.rs names them.
cgroup_root=/sys/fs/cgroup
own_cgroups=/proc/self/cgroup
# --no-update-lock-file: nix stops when flake.lock is not there or does not
# agree with flake.nix, so each verb runs with the locked inputs only.
develop=(nix develop "$root/native/nix" --no-update-lock-file --ignore-environment --keep HOME --keep TERM --command)
# The record's columns: what the script knows, then what each scope reads.
measures=(peak_bytes user_us system_us elapsed_ms)
columns=(host revision cores verb exit "${measures[@]}")

stop() {
  local code=$1
  shift
  print -r -- "measure: $*" >&2
  exit $code
}

# measure_verb <out> <name> <unit> <verb>...: inside the scope <unit>, runs
# the verb in the devShell, then writes <out>/<name>.measure, the values of
# `measures` in their order, from the scope's own cgroup. It exits with the
# verb's exit, or with 3 and no measure file when it cannot read the cgroup.
measure_verb() {
  local out=$1 name=$2 unit=$3 rc=0 cgroup dir line m
  local -a t0 t1 lines values
  local -A got
  shift 3
  zmodload zsh/datetime
  cd -- "$root"
  t0=($epochtime)
  "${develop[@]}" bin/devbin "$@" || rc=$?
  t1=($epochtime)
  got[elapsed_ms]=$(( (t1[1] - t0[1]) * 1000 + (t1[2] - t0[2]) / 1000000 ))
  [[ -r $own_cgroups ]] || stop 3 "cannot read $own_cgroups"
  lines=(${(f)"$(<$own_cgroups)"})
  cgroup=${${(M)lines:#0::*}#0::}
  [[ ${cgroup:t} == $unit.scope ]] || stop 3 "this process is not in the scope $unit.scope: ${cgroup:-no cgroup v2}"
  dir=$cgroup_root$cgroup
  [[ -r $dir/memory.peak ]] || stop 3 "no $dir/memory.peak: the memory controller is not in the user's scopes"
  got[peak_bytes]=$(<$dir/memory.peak)
  [[ $got[peak_bytes] == <-> ]] && (( got[peak_bytes] > 0 )) || stop 3 "memory.peak is not a count of bytes: $got[peak_bytes]"
  [[ -r $dir/cpu.stat ]] || stop 3 "cannot read $dir/cpu.stat"
  for line in "${(@f)$(<$dir/cpu.stat)}"; do
    case $line in
      (user_usec\ <->) got[user_us]=${line#user_usec } ;;
      (system_usec\ <->) got[system_us]=${line#system_usec } ;;
    esac
  done
  for m in "${measures[@]}"; do
    [[ -n ${got[$m]-} ]] || stop 3 "no value for $m in the scope's cgroup"
    values+=("$got[$m]")
  done
  print -r -- "${values[*]}" >"$out/$name.measure"
  exit $rc
}

if [[ ${1-} == --verb ]]; then
  shift
  measure_verb "$@"
fi

(( $# == 1 )) && [[ -n $1 ]] || {
  print -r -- "usage: measure.zsh <out dir>" >&2
  exit 2
}
out=${1:a}
[[ $out != "$root" && $out != "$root"/* ]] || stop 2 "$out is in the tree: give an out dir outside it"
[[ ! -e $out ]] || stop 2 "$out is there: give a new out dir"
cd -- "$root"
# An assignment with a stop of its own, so that a failure of git status, eg on
# a broken index, stops the script. A test of $(git status) alone reads that
# failure as a clean tree.
state=$(git status --porcelain --untracked-files=all) || stop 2 "git status failed: the tree cannot be read"
[[ -z $state ]] || stop 2 "the tree has changes that are not committed"
git ls-files --error-unmatch -- native/nix/flake.lock >/dev/null 2>&1 ||
  stop 2 "native/nix/flake.lock is not committed: lock the flake, and commit flake.lock first"
[[ ! -e native/rust/target ]] || stop 2 "native/rust/target is there: measure from a new clone, so that the build is cold"
command -v nix >/dev/null && command -v systemd-run >/dev/null || stop 2 "the host has no nix or no systemd-run on PATH"
rev=$(git rev-parse HEAD)
host=$(uname -n)
cores=$(nproc)
stamp=$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p -- "$out"
record=$out/record.tsv

# The devShell is built and evaluated once before the first verb, so that each
# scope holds only a warm start of nix develop.
"${develop[@]}" true >"$out/devshell.out" 2>&1 </dev/null ||
  stop 2 "nix develop cannot give the devShell (see $out/devshell.out)"

print -r -- "${(pj:\t:)columns}" >"$record"
# The verbs of AC-8936fb24.1, in order. test all needs the release build:
# tests/cases.bats and tests/top-live.bats run its binaries.
verbs=(build 'check all' 'test all')
failed=0
for verb in "${verbs[@]}"; do
  name=${verb// /-}
  unit=cybri-measure-$stamp-$name
  rc=0
  # ${(z)verb} gives the verb's words, eg check and all, on purpose.
  systemd-run --user --scope --quiet --collect -p MemoryAccounting=yes --unit="$unit" -- \
    zsh -f "$self" --verb "$out" "$name" "$unit" ${(z)verb} >"$out/$name.out" 2>&1 </dev/null || rc=$?
  [[ -r $out/$name.measure ]] || stop 3 "no measure of $verb, exit $rc (see $out/$name.out)"
  values=(${(s: :)"$(<$out/$name.measure)"})
  row=("$host" "$rev" "$cores" "$verb" "$rc" "${values[@]}")
  (( $#values == $#measures && $#row == $#columns )) ||
    stop 3 "the row of $verb has ${#row} values, and the record has ${#columns} columns"
  print -r -- "${(pj:\t:)row}" >>"$record"
  print -r -- "measure: $verb: exit $rc"
  (( rc == 0 )) || failed=1
done

state=$(git status --porcelain --untracked-files=all) || stop 1 "git status failed after the verbs; the record is $record"
if [[ -n $state ]]; then
  print -r -- "$state" >"$out/tree-after.txt"
  print -r -- "measure: the verbs changed the tree (see $out/tree-after.txt)" >&2
  failed=1
fi
print -r -- "measure: the record is $record"
exit $failed
