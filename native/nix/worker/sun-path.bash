#!/usr/bin/env bash
# sun-path.bash: the check of the VM's socket paths before a boot of the
# worker's VM proof (ST9bc6d82/2bc7, vm-proof.zsh). The VM's run script, from
# NixOS's qemu-vm module, starts one virtiofsd for each shared directory, and
# each one listens on a Unix socket at $NIX_VIRTIOFS_DIR/<tag>, where
# NIX_VIRTIOFS_DIR is a mktemp -d in the run script's TMPDIR. A Unix socket's
# path has room for 107 bytes on Linux (sun_path holds 108, with the NUL), and
# a longer one stops virtiofsd with "path must be shorter than SUN_LEN".
#
# usage: sun-path.bash <tmp dir> <run script>
#
# <tmp dir> is the dir in which the run script makes NIX_VIRTIOFS_DIR: the
# TMPDIR that it is given when USE_TMPDIR is set, as vm-proof.zsh sets it.
# The check reads each tag from the run script's "path=$NIX_VIRTIOFS_DIR/<tag>"
# words, and prints the longest path's length. It exits 0 when each path has
# room, 1 when one is too long, and 2 when it cannot check, eg when the run
# script names no socket. So a check that finds no socket never passes.
set -euo pipefail

# The room in sun_path, with no NUL, on Linux.
sun_path_max=107
# mktemp -d's name with no template, as the run script makes NIX_VIRTIOFS_DIR.
mktemp_name=tmp.XXXXXXXXXX

(($# == 2)) || {
  printf 'usage: sun-path.bash <tmp dir> <run script>\n' >&2
  exit 2
}
tmp_dir=$1
script=$2
[[ -r $script ]] || {
  printf 'sun-path: cannot read %s\n' "$script" >&2
  exit 2
}

longest="" tag=""
while IFS= read -r tag; do
  ((${#tag} > ${#longest})) && longest=$tag
done < <(grep -o 'path=\$NIX_VIRTIOFS_DIR/[A-Za-z0-9._-]*' "$script" | sed 's|^path=\$NIX_VIRTIOFS_DIR/||' | sort -u)
[[ -n $longest ]] || {
  printf 'sun-path: %s names no virtiofs socket\n' "$script" >&2
  exit 2
}

path=$tmp_dir/$mktemp_name/$longest
if ((${#path} > sun_path_max)); then
  printf 'sun-path: the socket %s is %d bytes, over the %d that Linux allows: use a shorter dir\n' "$path" "${#path}" "$sun_path_max"
  exit 1
fi
printf 'sun-path: the longest socket, %s, is %d bytes of %d\n' "$path" "${#path}" "$sun_path_max"
