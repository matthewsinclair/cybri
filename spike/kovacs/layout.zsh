#!/usr/bin/env zsh
# layout.zsh: the places of the spike's install on kovacs, in hv's own
# account (ST1d6c2e2/530a, hv's decision 16), and the helpers that
# install.zsh, remove.zsh, and probe.zsh share. Each of the three sets who,
# the word that each of its lines starts with, and here, its own directory,
# and then sources this file, so that the three name the same places in the
# same way. This file is only sourced: its first line names zsh so that
# tools read it as zsh. Molt manages none of the places: in the bin dir,
# Molt has only links with its own names, and Molt never writes a user unit
# or authorized_keys.

# HOME goes into the forced command of each key line, into the unit's
# ExecStart, and into the policy's JSON, so it must be a plain absolute path
# of a directory that this user owns.
if [[ ! $HOME =~ '^/[A-Za-z0-9/._-]+$' || ! -d $HOME || ! -O $HOME ]]; then
  print -r -- "$who: HOME is not a plain absolute path of a directory that this user owns: $HOME" >&2
  exit 2
fi

# The three binaries of Cybri, in the account's own bin dir.
cybri_bin_dir=$HOME/.local/bin
cybri_binaries=(cybri cybrid cywkr)

# The policy file, and the install's records: the revision and the sha256 of
# each binary, each key line that the install appended, each directory that
# it made, the sha256 of authorized_keys before the install ended the file's
# last line (only if the line had no newline), and the sha256 of this file.
cybri_config_dir=$HOME/.config/cybri
cybri_policy=$cybri_config_dir/policy.json
cybri_binaries_record=$cybri_config_dir/binaries
cybri_keys_record=$cybri_config_dir/key-lines
cybri_dirs_record=$cybri_config_dir/made-dirs
cybri_newline_record=$cybri_config_dir/added-newline
cybri_layout_record=$cybri_config_dir/layout.sha256

# The install's own data: cybrid's state directory, a bare mirror for each
# project, and the cache of devbin's gates.
cybri_data_dir=$HOME/.local/share/cybri
cybri_state_dir=$cybri_data_dir/state
cybri_repos_dir=$cybri_data_dir/repos
cybri_cache_dir=$cybri_data_dir/cache
cybri_projects=(devbin proof)

# The directory of cybrid's socket. cybrid makes it at its start, with mode
# 0700 (wire::socket), so the install does not make it, and the remove takes
# it away. cybrid puts it under the user manager's XDG_STATE_HOME if the
# manager sets one, so the install refuses a manager that sets another one.
cybri_socket_dir=$HOME/.local/state/cybri

# cybrid's user unit.
cybri_unit=cybrid.service
cybri_unit_file=$HOME/.config/systemd/user/$cybri_unit

# The agents' key lines are appended here. The install never replaces the
# file, and the remove takes out only the lines in the record.
cybri_authorized_keys=$HOME/.ssh/authorized_keys

# Each directory that the remove takes away whole. The config dir is last,
# because it holds the records: if the remove stops before its end, a second
# remove still has them.
cybri_dirs=("$cybri_data_dir" "$cybri_socket_dir" "$cybri_config_dir")

# The parents of the install's places that an account can lack, from the
# outside in. The install records each one that is not there before it
# starts, and the remove takes away only those, from the inside out, if they
# are empty. systemctl --user enable makes the last one.
cybri_parent_dirs=(
  "${cybri_config_dir:h}"
  "${cybri_data_dir:h:h}"
  "$cybri_bin_dir"
  "${cybri_data_dir:h}"
  "${cybri_socket_dir:h}"
  "${cybri_unit_file:h:h}"
  "${cybri_unit_file:h}"
  "${cybri_unit_file:h}/default.target.wants"
)

# The start of the forced command of each key line of this install, and the
# key line of an identity, in the form of hv's decision 29: restrict, from
# with one address, the bridge's forced command by the bin dir's absolute
# path, the public key, and the comment cybri:<name>. cybri_key_line
# <address> <name> <key type> <key>.
cybri_bridge_start="command=\"$cybri_bin_dir/cybrid bridge "
cybri_key_line() {
  print -r -- "restrict,from=\"$1\",${cybri_bridge_start}--identity $2\" $3 $4 cybri:$2"
}

# say <words>: one line of the script's account. die <words>: that line on
# stderr, and the end of the script. run <command>: says the command, then
# runs it, unless the script's dry is set.
say() {
  print -r -- "$who: $*"
}
die() {
  print -r -- "$who: $*" >&2
  exit 1
}
run() {
  say "${(j: :)${(q-)@}}"
  (( ${#dry} )) || "$@"
}

# The sha256 of a file.
cybri_digest() {
  sha256sum -- "$1" | cut -d ' ' -f 1
}

# The line of the binaries' record for the file of a binary: its sha256, two
# spaces, and the binary's name.
cybri_record_line() {
  local digest
  digest=$(cybri_digest "$1")
  print -r -- "$digest  $2"
}

# True if the install's record of the sha256 of this file is there. The
# script stops if the record names another layout.zsh, because with it the
# script could miss a place, or take away a place that is not the install's.
cybri_layout_recorded() {
  local digest
  [[ -f $cybri_layout_record ]] || return 1
  digest=$(cybri_digest $here/layout.zsh)
  [[ "$(<$cybri_layout_record)" == $digest ]] ||
    die "this checkout's layout.zsh is not the install's: use a checkout at the revision in $cybri_binaries_record"
}

# grep in the C locale, with each file read as text, so that no byte of
# authorized_keys or of a record, eg a NUL byte or a byte that is not UTF-8,
# makes grep take the file as binary and drop its lines.
cybri_grep() {
  LC_ALL=C command grep -a "$@"
}

# True if grep finds a line, eg cybri_holds -xF -- <line> <file>. The script
# stops if grep cannot read the file.
cybri_holds() {
  local rc=0
  cybri_grep -q "$@" || rc=$?
  (( rc <= 1 )) || die "grep cannot read ${@[-1]}"
  (( rc == 0 ))
}

# The count of the lines that grep finds, eg cybri_count '' -- <file> for
# each line of the file. grep counts a last line that has no newline, and it
# exits 1 for a count of 0. The script stops if grep cannot read the file.
cybri_count() {
  local rc=0 count
  count=$(cybri_grep -c "$@") || rc=$?
  (( rc <= 1 )) || die "grep cannot read ${@[-1]}"
  print -r -- $count
}

# Stops the script if authorized_keys is not one plain file of this user's
# own that this user can write: a link, a file in a directory that is a
# link, a file with a second hard link, or no file. The install and the
# remove write the file, and neither one makes it or writes through a link.
zmodload -F zsh/stat b:zstat
cybri_check_keys_file() {
  local -a nlink
  [[ ! -L ${cybri_authorized_keys:h} ]] || die "${cybri_authorized_keys:h} is a link"
  [[ -f $cybri_authorized_keys && ! -L $cybri_authorized_keys ]] ||
    die "$cybri_authorized_keys is a link, or it is not a plain file"
  [[ -O $cybri_authorized_keys && -w $cybri_authorized_keys ]] ||
    die "$cybri_authorized_keys is not this user's own file, or this user cannot write it"
  zstat -A nlink +nlink -- $cybri_authorized_keys
  (( nlink[1] == 1 )) || die "$cybri_authorized_keys has more than one hard link"
}

# A key line with its address as <address>, so that the line can go in a
# public record.
cybri_masked() {
  print -r -- "${1/from=\"*\",command=/from=\"<address>\",command=}"
}
