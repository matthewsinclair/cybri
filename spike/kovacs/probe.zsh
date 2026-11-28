#!/usr/bin/env zsh
# probe.zsh: shows each place that install.zsh put on kovacs, and changes
# nothing (ST1d6c2e2/530a, AC-530a368d.2). It reads the install's record,
# the binaries, the policy file, the gates' HOME and their links dir
# (gates.zsh), cybrid's user unit, the mirrors, and authorized_keys, and it
# asks cybrid for its facts. Each check gives one line, ok or NOT, and the
# probe exits 0 only when each check holds. A state that jobs change, the
# refs of a mirror and the units of jobs, is a line of the report and not a
# check. A grep that cannot read its file gives NOT. A key line shows its
# address as <address>. Other lines name places in the account's home, so a
# public record takes only the probe's count of checks.
#
# Usage: probe.zsh
emulate -R zsh
setopt err_exit pipe_fail no_unset

who=probe
here=${0:A:h}
source $here/layout.zsh
source $here/gates.zsh

(( $# == 0 )) || {
  print -r -- "usage: probe.zsh" >&2
  exit 2
}

checks=0 failed=0
# check <what> <command>: ok when the command exits with 0.
check() {
  local what=$1
  shift
  checks=$(( checks + 1 ))
  if "$@" >/dev/null 2>&1; then
    say "ok   $what"
  else
    say "NOT  $what"
    failed=$(( failed + 1 ))
  fi
}

# True if the binary is a file, runs, and is the one in the record.
recorded() {
  local bin=$cybri_bin_dir/$1 line
  [[ -f $bin && -x $bin ]] || return 1
  line=$(cybri_record_line $bin $1)
  cybri_grep -qxF -- "$line" $cybri_binaries_record
}

# True if cybrid's unit file names no KillMode, so that it keeps the
# default.
default_kill_mode() {
  local rc=0
  cybri_grep -q '^KillMode=' -- $cybri_unit_file || rc=$?
  (( rc == 1 ))
}

# True if the KillMode in force for cybrid's unit, with each drop-in, is
# control-group, the default.
kill_mode_in_force() {
  local mode
  mode=$(systemctl --user show --property=KillMode --value $cybri_unit)
  [[ $mode == control-group ]]
}

# The reads of a mirror give git its path with --git-dir, so that git reads
# that directory alone: with -C, a directory that is not a repository, in a
# work tree, gives the work tree's answer.

# True if the mirror is a bare repository.
bare() {
  local answer
  answer=$(git --git-dir=$cybri_repos_dir/$1.git rev-parse --is-bare-repository)
  [[ $answer == true ]]
}

# True if git reads each ref of the mirror, with no words on stderr: git
# skips a broken ref with a warning, and exits 0. A job's send does not
# change this, so it is a check.
refs_read() {
  local words
  words=$(git --git-dir=$cybri_repos_dir/$1.git for-each-ref 2>&1 >/dev/null) || return 1
  [[ -z $words ]]
}

# The count of the mirror's refs, and the id of its branch main or none,
# from one read. A job's send changes them, so they are a line of the report
# and not a check. A git that cannot read the refs gives "cannot read", and
# the check of refs_read gives NOT. As with check, git's own words stay out
# of the report.
mirror_refs() {
  local text line main=none
  local -a refs
  text=$(git --git-dir=$cybri_repos_dir/$1.git for-each-ref --format='%(refname) %(objectname)' 2>/dev/null) || {
    print -r -- "cannot read"
    return 0
  }
  refs=(${(f)text})
  for line in $refs; do
    [[ $line != 'refs/heads/main '* ]] || main=${line#* }
  done
  print -r -- "${#refs}, and main is $main"
}

# True if the record of the key lines holds a line, and no empty line.
key_lines_recorded() {
  local rc=0
  [[ -s $cybri_keys_record ]] || return 1
  cybri_grep -qx '' -- $cybri_keys_record || rc=$?
  (( rc == 1 ))
}

# True if the entry of the gates' links dir is a link with the name of a
# tool of gates_tools, to a file that is there and runs with devbin's PATH
# (gates_runs), by an absolute path outside the install's data dir, where
# each job's workspace is, and if the real file is not one that the gates
# must not run (gates_never).
gates_link() {
  local link=$1
  local -a target
  [[ -L $link && -f $link && -x $link ]] || return 1
  (( ${gates_tools[(Ie)${link:t}]} )) || return 1
  zstat -A target +link -- $link
  [[ $target[1] == /* ]] || return 1
  [[ $target[1] != $cybri_data_dir/* && ${link:A} != ${cybri_data_dir:A}/* ]] || return 1
  gates_runs $link || return 1
  (( ! ${gates_never[(Ie)${link:A:t}]} ))
}

# True if a shell with only the gates' PATH and HOME finds no command of the
# name. A shell that cannot run gives NOT.
not_on_gates_path() {
  local found
  found=$(env -i PATH=$gates_path HOME=$gates_home /bin/sh -c 'command -v "$1" || true' sh $1) || return 1
  [[ -z $found ]]
}

# True if the key line is in authorized_keys, and no other line there holds
# its key.
one_line() {
  local line=$1 key=${${(s: :)1}[-2]} count
  cybri_grep -qxF -- "$line" $cybri_authorized_keys || return 1
  count=$(cybri_grep -cF -- "$key" $cybri_authorized_keys)
  (( count == 1 ))
}

# True if the key line has a from option with one IPv4 address, an ed25519
# key, and an identity's name, and if it is the line that layout.zsh makes
# of them: restrict, from, and the forced command of the bridge for that
# identity, by the bin dir's absolute path.
right_form() {
  local line=$1
  [[ $line =~ '^restrict,from="([0-9]{1,3}(\.[0-9]{1,3}){3})",command="[^"]*" (ssh-ed25519) ([A-Za-z0-9+/]+={0,2}) cybri:([A-Za-z0-9][A-Za-z0-9._-]{0,63})$' ]] || return 1
  [[ $line == "$(cybri_key_line $match[1] $match[5] $match[3] $match[4])" ]]
}

check "the record of the binaries is at $cybri_binaries_record" test -f $cybri_binaries_record
if [[ -f $cybri_binaries_record ]]; then
  say "the record's $(head -n 1 $cybri_binaries_record)"
  for name in $cybri_binaries; do
    check "$cybri_bin_dir/$name runs and is the record's binary" recorded $name
  done
fi

check "the policy file is at $cybri_policy" test -f $cybri_policy
check "the policy runs each job in a unit of the user's systemd" \
  cybri_grep -qF -- '"jobs_run_in": "systemd_user"' $cybri_policy
check "the policy gives devbin the gates' HOME, $gates_home" \
  cybri_grep -qF -- "\"HOME\": \"$gates_home\"" $cybri_policy
check "the policy gives devbin the PATH of the gates' links dir and the system's dirs, $gates_path" \
  cybri_grep -qF -- "\"PATH\": \"$gates_path\"" $cybri_policy

# The gates' HOME and their links dir (hv's decision 42).
check "the gates' HOME is a directory" test -d $gates_home
check "the gates' links dir is a directory" test -d $gates_bin
for link in $gates_bin/*(DN); do
  check "the gates' link ${link:t} is for a tool of gates.zsh, to a file that runs with devbin's PATH, by an absolute path outside the install's data dir, and its real file is not ${(j: or :)gates_never}" \
    gates_link $link
done
for tool in $gates_never; do
  check "the gates do not find $tool on devbin's PATH" not_on_gates_path $tool
done
in_system=() not_found=()
for tool in $gates_tools; do
  if [[ -L $gates_bin/$tool ]]; then
    continue
  elif not_on_gates_path $tool; then
    not_found+=($tool)
  else
    in_system+=($tool)
  fi
done
say "devbin's PATH finds these tools of gates.zsh in the system's dirs, with no link: ${(j:, :)in_system:-no tool}"
say "devbin's PATH finds no file for these tools of gates.zsh: ${(j:, :)not_found:-no tool}"

check "cybrid's unit file is at $cybri_unit_file" test -f $cybri_unit_file
check "cybrid's unit runs cybrid serve with the policy file" \
  cybri_grep -qxF -- "ExecStart=$cybri_bin_dir/cybrid serve $cybri_policy" $cybri_unit_file
check "cybrid's unit file names no KillMode" default_kill_mode
check "cybrid's unit runs with KillMode control-group, the default" kill_mode_in_force
check "cybrid's unit is enabled" systemctl --user is-enabled --quiet $cybri_unit
check "cybrid's unit is active" systemctl --user is-active --quiet $cybri_unit
check "cybrid answers facts on its socket" $cybri_bin_dir/cybri --socket $cybri_socket_dir/cybrid.sock facts
say "cybrid's unit is $(systemctl --user show --property=MainPID --property=ActiveEnterTimestamp --value $cybri_unit | tr '\n' ' ')"

for project in $cybri_projects; do
  check "the mirror of $project is a bare repository" bare $project
  check "git reads each ref of the mirror of $project" refs_read $project
  say "the refs of the mirror of $project: $(mirror_refs $project)"
done

check "the record of the key lines is at $cybri_keys_record" test -f $cybri_keys_record
if [[ -f $cybri_keys_record ]]; then
  check "the record of the key lines holds a line, and no empty line" key_lines_recorded
  for line in "${(@f)$(<$cybri_keys_record)}"; do
    [[ -n $line ]] || continue
    name=${line##* cybri:}
    say "key line of $name: $(cybri_masked $line)"
    check "the key line of $name is in authorized_keys, and no other line holds its key" one_line "$line"
    check "the key line of $name has restrict, from, and the bridge's forced command" right_form "$line"
    check "the policy names the identity $name" \
      cybri_grep -qF -- "\"$name\": {\"projects\": [\"devbin\"]}" $cybri_policy
  done
fi

units=(${(f)"$(systemctl --user list-units --all --plain --no-legend --type=service 'cymgr-*' | awk '{print $1, $3, $4}')"})
say "units of jobs: ${#units}${units:+: ${(j:; :)units}}"

say "$(( checks - failed )) of $checks checks hold"
(( failed == 0 ))
