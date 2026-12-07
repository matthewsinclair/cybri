#!/usr/bin/env bash
# repos.bash: the worker's step that makes each project's repository
# (ST9bc6d82/2bc7, cc's M2 of 2026-12-05). worker.nix runs it as cybri in the
# oneshot unit cybri-repos, once at each boot, before cybrid starts. While
# cybri-repos is active, a restart of cybrid does not run it again: a boot,
# or a restart of cybri-repos, does. After cybri-repos fails, a start of
# cybrid runs it again, because cybrid requires it. tests/worker.bats runs
# it.
#
# usage: repos.bash [<name> <seed or -> <repository>]...
#
# Each repository is a bare git repository that cybri owns, so cybrid's
# mirror can fetch into it each bundle that an agent sends. When it is there,
# the step leaves it as it is, with each revision that an agent sent. When it
# is not there, the step makes it: a bare clone of the seed, or an empty bare
# repository for "-". A clone goes to a temporary name beside it first, and
# then takes its name, so a stop never leaves a part of one.
#
# It needs git on PATH. worker.nix gives the image's own.
set -euo pipefail

die() {
  printf 'cybri-repos: %s\n' "$*" >&2
  exit 1
}

(($# % 3 == 0)) || die "usage: repos.bash [<name> <seed or -> <repository>]..."
tmp=""
trap '[ -z "$tmp" ] || rm -rf -- "$tmp"' EXIT

while (($# > 0)); do
  name=$1 seed=$2 repo=$3
  shift 3
  if [ -e "$repo" ]; then
    git --git-dir="$repo" rev-parse --is-bare-repository >/dev/null 2>&1 ||
      die "$name: $repo is there, and it is not a git repository"
    printf 'cybri-repos: %s: %s is there\n' "$name" "$repo"
    continue
  fi
  tmp=$(mktemp -d "$(dirname -- "$repo")/.repo.XXXXXX")
  if [ "$seed" = - ]; then
    git init -q --bare "$tmp/repo"
  else
    [ -e "$seed" ] || die "$name: no seed at $seed"
    # The seed is root's, eg in the store, so git's check of a repository's
    # owner needs its name on the command line, the one config that the
    # check reads here.
    git -c safe.directory="$seed" clone -q --bare --no-hardlinks -- "$seed" "$tmp/repo"
  fi
  mv -- "$tmp/repo" "$repo"
  rm -rf -- "$tmp"
  tmp=""
  printf 'cybri-repos: %s: made %s from %s\n' "$name" "$repo" "$seed"
done
