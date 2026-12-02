#!/usr/bin/env zsh
# measure.zsh: runs Cybri's check and test verbs inside the devShell of the
# flake beside this file, and records the peak memory, the CPU time, and the
# elapsed time of each one (ST9bc6d82, WP-8936, AC-8936fb24.1 and .2).
#
# nix develop --ignore-environment gives each verb the devShell's PATH and no
# other, so a verb that is green here needs no program from the host. Only
# HOME and TERM are kept, and cargo finds its registry under HOME. GNU time,
# from the devShell, takes the measure of the verb and of each child that it
# waits for.
#
# The record, <out>/record.tsv, has one line for each verb: the host, the
# revision, the verb, its exit, the peak memory in KiB, the user and system
# CPU time in seconds, and the elapsed time in seconds. Each verb's output is
# in <out>/<verb>.out. The script exits 0 when each verb exits 0, and 1 when
# one does not; the record holds each one either way. It stops with 2 before
# any verb when the tree has changes that are not committed, so that the
# record's revision names what ran.
#
# Usage: zsh native/nix/measure.zsh <out dir>
emulate -R zsh
setopt err_exit pipe_fail no_unset

(( $# == 1 )) || {
  print -r -- "usage: measure.zsh <out dir>" >&2
  exit 2
}
out=${1:a}
root=${0:A:h:h:h}
cd $root

[[ -z $(git status --porcelain --untracked-files=all) ]] || {
  print -r -- "measure: the tree has changes that are not committed" >&2
  exit 2
}
rev=$(git rev-parse HEAD)
host=$(uname -n)
mkdir -p -- $out
record=$out/record.tsv
print -r -- $'host\trevision\tverb\texit\tpeak_kib\tuser_s\tsystem_s\telapsed_s' >$record

# The verbs of AC-8936fb24.1, in order. test all needs the release build,
# which top-live.bats runs.
verbs=(build 'check all' 'test all')
failed=0
for verb in $verbs; do
  name=${verb// /-}
  rc=0
  nix develop $root/native/nix --ignore-environment --keep HOME --keep TERM \
    --command time -f $'%M\t%U\t%S\t%e' -o $out/$name.time bin/devbin ${(z)verb} \
    >$out/$name.out 2>&1 </dev/null || rc=$?
  times=$(<$out/$name.time) || times=$'\t\t\t'
  # GNU time writes a first line of its own when the command fails.
  times=${${(f)times}[-1]}
  print -r -- "$host	$rev	$verb	$rc	$times" >>$record
  print -r -- "measure: $verb: exit $rc"
  (( rc == 0 )) || failed=1
done
print -r -- "measure: the record is $record"
exit $failed
