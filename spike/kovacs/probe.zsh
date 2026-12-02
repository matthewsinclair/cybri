#!/usr/bin/env zsh
# probe.zsh: shows each place that install.zsh put on kovacs, and changes
# nothing (ST1d6c2e2/530a, AC-530a368d.2). It reads the install's record,
# the binaries, the policy file, the gates' HOME and their links dir
# (gates.zsh), the secrets' directory (cybrid places), cybrid's user
# unit, the mirrors, and authorized_keys, with the approver's key line, and
# it asks cybrid for its facts and for the jobs that run. Each check gives
# one line, ok or NOT, and the probe exits 0 only when each check holds. A
# state that jobs change, the refs of a mirror and the list of the jobs that
# run, is a line of the report and not a check: cybrid's answer to the query
# of the jobs is a check. A grep that cannot read its file gives NOT. A key
# line shows its address as <address>. Other lines name places in the
# account's home, so a public record takes only the probe's count of checks.
# The record of the key lines must be one that the install reads by its
# rules of a valid record (cybri_read_key_record, layout-added.zsh), so the
# probe and the install's second form take the same records, and cybrid
# names must take each of its names, as in the install. The policy
# must be the install's fill of this checkout's template for the record's
# identities and approver (cybri_fill_policy, layout-added.zsh), byte for
# byte, and the report shows each line that differs.
#
# On macOS, eg gyges (ST1d6c2e2/977d), the probe reads the task's HOME of
# gyges's policy in the place of the gates' dirs, and cybrid's launchd agent
# in the place of its user unit: the agent's plist, with plutil, and its
# service in the account's user domain, with launchctl print.
#
# Usage: probe.zsh
emulate -R zsh
setopt err_exit pipe_fail no_unset

who=probe
here=${0:A:h}
source $here/load.zsh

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

# lacks <grep args>...: true if grep finds no line, eg lacks -F -- <text>
# <file>. A grep that cannot read the file gives false, so that its check
# gives NOT. It is the probe's form of layout.zsh's cybri_holds, which stops
# the script where this one gives NOT.
lacks() {
  local rc=0
  cybri_grep -q "$@" || rc=$?
  (( rc == 1 ))
}

# unit_active: true if cybrid's unit is active, by cybri_unit_active
# (helpers.zsh), the one test of it. It runs in a subshell, so that a user
# manager that systemctl cannot reach gives NOT, and does not stop the probe
# before its other checks.
unit_active() {
  ( cybri_unit_active )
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
  lacks '^KillMode=' -- $cybri_unit_file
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

# The value of a key of the agent's plist, eg plist_value ProcessType, or of
# one element, eg plist_value ProgramArguments.0. For an array, plutil gives
# the count of its elements. plutil fails for a key that the plist does not
# have.
plist_value() {
  plutil -extract $1 raw -o - $cybri_unit_file
}

# True if the key of the plist has the value.
plist_is() {
  local value
  value=$(plist_value $1) || return 1
  [[ $value == "$2" ]]
}

# True if the plist is there and plutil reads it, and it has no such key.
plist_lacks() {
  plutil -lint -s $cybri_unit_file >/dev/null 2>&1 || return 1
  ! plist_value $1 >/dev/null 2>&1
}

# The state, the pid, and the last exit code of the agent, from launchctl
# print, or "cannot read" if launchctl gives none of them. As with check,
# launchctl's own words stay out of the report.
agent_line() {
  local text
  local -a lines
  text=$(launchctl print $cybri_agent 2>/dev/null) || true
  lines=(${(f)"$(print -r -- $text | awk '/^[[:space:]]*(state|pid|last exit code) = / { sub(/^[[:space:]]+/, ""); print }')"})
  print -r -- ${${(j:, :)lines}:-cannot read}
}

# True if the plist is the one that layout-macos.zsh makes.
plist_layout() {
  [[ "$(<$cybri_unit_file)" == "$(cybri_agent_plist)" ]]
}

# True if the plist runs cybrid serve with the policy file, and nothing more.
plist_args() {
  plist_is ProgramArguments 3 &&
    plist_is ProgramArguments.0 $cybri_bin_dir/cybrid &&
    plist_is ProgramArguments.1 serve &&
    plist_is ProgramArguments.2 $cybri_policy
}

# True if the key line is in authorized_keys, and no other line there holds
# its key.
one_line() {
  local line=$1 key=${${(s: :)1}[-2]} count
  cybri_grep -qxF -- "$line" $cybri_authorized_keys || return 1
  count=$(cybri_grep -cF -- "$key" $cybri_authorized_keys)
  (( count == 1 ))
}

# True if the install reads the record of the key lines by its rules of a
# valid record (cybri_read_key_record, layout-added.zsh): a line or more,
# no empty line, each line of the install's form with one address, one
# approver at most, each identity once and one at least, and no approver
# that is an identity too. The read runs in the subshell of $(...), so that
# its stop ends only the subshell, and it keeps the fault in record_fault,
# which the report shows after the check.
record_fault=
record_reads() {
  record_fault=$(cybri_read_key_record 2>&1) && return 0
  return 1
}

# True if cybrid names takes each name of the record of the key lines, the
# identities' and the approver's (cybri_names_hold, helpers.zsh), because the
# reader of the record takes a name by a loose form. The read runs in the
# subshell of $(...), as record_reads's does.
record_names_hold() {
  local text
  text=$(cybri_read_key_record && print -rl -- $cybri_record_names $cybri_record_approver) || return 1
  cybri_names_hold $cybri_bin_dir/cybrid ${(f)text}
}

# policy_fill: the policy that the install writes for the record of the key
# lines: the fill of this checkout's template (cybri_fill_policy,
# layout-added.zsh) for the record's identities and approver, which the
# reader of the record gives. It stops for a record that the install does
# not read, so a caller runs it in a subshell.
policy_fill() {
  cybri_read_key_record
  cybri_fill_policy "$cybri_record_approver" "$cybri_record_approver_key" $cybri_record_names
}

# True if the policy file is the install's fill for the record, byte for
# byte, as plist_layout checks the agent's plist, so the probe holds no copy
# of the template's text. The lines that differ, or why there is no fill, go
# into policy_diff, which the report shows after the check.
policy_diff=
policy_is_fill() {
  local fill
  policy_diff=
  if ! fill=$(policy_fill 2>&1); then
    policy_diff="there is no fill: ${fill#$who: }"
    return 1
  fi
  [[ -f $cybri_policy ]] || return 1
  [[ "$(<$cybri_policy)" == "$fill" ]] && return 0
  policy_diff=$(diff -- <(print -r -- $fill) $cybri_policy | head -n 20) || true
  return 1
}

# The secrets' directory, where cybrid places it (cybrid places), or nothing
# if cybrid gives no places. secrets_in_data_dir: true if it is in the data
# dir, which the remove takes away whole. secrets_dir_right: true if it is
# there, as cybrid's read of a value needs (layout-added.zsh). A read of its
# fault that fails gives NOT.
secrets_dir=
secrets_in_data_dir() {
  [[ -n $secrets_dir ]] && cybri_in_data_dir $secrets_dir
}
secrets_dir_right() {
  local fault
  [[ -n $secrets_dir && -e $secrets_dir ]] || return 1
  fault=$(cybri_secrets_dir_fault $secrets_dir) || return 1
  [[ -z $fault ]]
}

check "the record of the binaries is at $cybri_binaries_record" test -f $cybri_binaries_record
if [[ -f $cybri_binaries_record ]]; then
  say "the record's $(head -n 1 $cybri_binaries_record)"
  for name in $cybri_binaries; do
    check "$cybri_bin_dir/$name runs and is the record's binary" recorded $name
  done
fi

check "the policy file is at $cybri_policy" test -f $cybri_policy
# The policy, whole: it must be the install's fill of this checkout's
# template, gyges's on macOS and kovacs's on Linux, for the record's
# identities and approver, byte for byte. The probe does not judge the
# template itself: tests/cases.bats has cybrid's reader read each fill, and
# try-macos.zsh's case install checks gyges's fill by its values.
check "the policy is the install's fill of this checkout's template, for the record's identities and approver" policy_is_fill
for line in ${(f)policy_diff}; do say "the policy differs from the fill: $line"; done
# The install's places, by cybrid's own rules (cybrid places on the policy,
# helpers.zsh). If cybrid gives none, the checks of the places give NOT.
check "cybrid gives the install's places for its policy" cybri_read_places $cybri_bin_dir/cybrid $cybri_policy
secrets_dir=${cybri_places[secrets]-}
if [[ -n $cybri_macos ]]; then
  check "the task's HOME is a directory" test -d $cybri_task_home
else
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
fi

if [[ -n $cybri_macos ]]; then
  check "cybrid's agent's plist is at $cybri_unit_file" test -f $cybri_unit_file
  check "plutil reads the agent's plist" plutil -lint -s $cybri_unit_file
  check "the agent's plist is the one that layout-macos.zsh makes" plist_layout
  check "the agent's label is $cybri_unit" plist_is Label $cybri_unit
  check "the agent runs cybrid serve with the policy file" plist_args
  check "the agent's ProcessType is Interactive" plist_is ProcessType Interactive
  check "the agent's session type is Background" plist_is LimitLoadToSessionType Background
  check "the agent's plist sets no AbandonProcessGroup" plist_lacks AbandonProcessGroup
  check "the agent's PATH is $cybri_macos_path" plist_is EnvironmentVariables.PATH $cybri_macos_path
  check "the agent's XDG_STATE_HOME is ${cybri_socket_dir:h}" plist_is EnvironmentVariables.XDG_STATE_HOME ${cybri_socket_dir:h}
  check "the agent's service is in the account's user domain of launchd" cybri_agent_loaded
  check "launchd says that the agent's process runs" cybri_agent_running
  check "cybrid answers facts on its socket" cybri_client facts
  say "cybrid's agent: $(agent_line)"
else
  check "cybrid's unit file is at $cybri_unit_file" test -f $cybri_unit_file
  check "cybrid's unit runs cybrid serve with the policy file" \
    cybri_grep -qxF -- "ExecStart=$cybri_bin_dir/cybrid serve $cybri_policy" $cybri_unit_file
  check "cybrid's unit file names no KillMode" default_kill_mode
  check "cybrid's unit runs with KillMode control-group, the default" kill_mode_in_force
  check "cybrid's unit is enabled" systemctl --user is-enabled --quiet $cybri_unit
  check "cybrid's unit is active" unit_active
  check "cybrid answers facts on its socket" cybri_client facts
  say "cybrid's unit is $(systemctl --user show --property=MainPID --property=ActiveEnterTimestamp --value $cybri_unit | tr '\n' ' ')"
fi

for project in $cybri_projects; do
  check "the mirror of $project is a bare repository" bare $project
  check "git reads each ref of the mirror of $project" refs_read $project
  say "the refs of the mirror of $project: $(mirror_refs $project)"
done

# The secrets' directory (package 16). The count of its files is a line of
# the report and not a check, because hv writes them by hand.
check "the secrets' directory $secrets_dir is in the data dir, which the remove takes away" secrets_in_data_dir
check "the secrets' directory $secrets_dir is a plain directory of this user's own, with no group or other bits" \
  secrets_dir_right
if [[ -n $secrets_dir && -d $secrets_dir ]]; then
  secret_files=($secrets_dir/*(DN))
  say "the secrets' directory holds ${#secret_files} files"
fi

check "the record of the key lines is at $cybri_keys_record" test -f $cybri_keys_record
if [[ -f $cybri_keys_record ]]; then
  check "the install reads the record of the key lines, by its rules of a valid record" record_reads
  [[ -z $record_fault ]] || say "the record's fault: ${record_fault#$who: }"
  check "cybrid takes each name of the record as an identity's name" record_names_hold
  # Each line, in authorized_keys. The policy's check above covers each
  # identity's grant and the approver's entry.
  for line in "${(@f)$(<$cybri_keys_record)}"; do
    [[ -n $line ]] || continue
    if ! parts=$(cybri_line_parts "$line"); then
      say "a line of the record that is not a key line of the install's form: $(cybri_masked $line)"
      continue
    fi
    part=(${(s: :)parts})
    name=$part[3]
    [[ $part[1] == identity ]] || name="the approver $name"
    say "key line of $name: $(cybri_masked $line)"
    check "the key line of $name is in authorized_keys, and no other line holds its key" one_line "$line"
  done
fi

# The jobs that run, by cybrid's own rule (cybri_read_jobs, helpers.zsh):
# each one's id, and on Linux its unit. With no cybrid or no policy file,
# cybrid cannot answer: that gives NOT, as a cybrid that cannot answer does,
# and an empty list.
list_jobs() {
  cybri_can_serve || return 1
  cybri_read_jobs
}
check "cybrid lists the jobs that run" list_jobs
shown=()
for job in ${(ok)cybri_jobs}; do
  shown+=("$job${cybri_jobs[$job]:+ ${cybri_jobs[$job]}}")
done
say "jobs that run: ${#shown}${shown:+: ${(j:, :)shown}}"

say "$(( checks - failed )) of $checks checks hold"
(( failed == 0 ))
