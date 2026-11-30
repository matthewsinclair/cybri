#!/usr/bin/env zsh
# probe.zsh: shows each place that install.zsh put on kovacs, and changes
# nothing (ST1d6c2e2/530a, AC-530a368d.2). It reads the install's record,
# the binaries, the policy file, the gates' HOME and their links dir
# (gates.zsh), the secrets' directory (layout-added.zsh), cybrid's user
# unit, the mirrors, and authorized_keys, with the approver's key line, and
# it asks cybrid for its facts. Each check gives one line, ok or NOT, and the
# probe exits 0 only when each check holds. A state that jobs change, the
# refs of a mirror and the units of jobs, is a line of the report and not a
# check. A grep that cannot read its file gives NOT. A key line shows its
# address as <address>. Other lines name places in the account's home, so a
# public record takes only the probe's count of checks. The policy must name
# the approver of the record with the public key of its line, or no approver
# when the record has none.
#
# On macOS, eg gyges (ST1d6c2e2/977d), the probe reads the task's HOME of
# gyges's policy in the place of the gates' dirs, and cybrid's launchd agent
# in the place of its user unit: the agent's plist, with plutil, and its
# service in the account's user domain, with launchctl print. The jobs that
# run, by their locks, are a line of the report.
#
# Usage: probe.zsh
emulate -R zsh
setopt err_exit pipe_fail no_unset

who=probe
here=${0:A:h}
source $here/layout.zsh
source $here/gates.zsh
source $here/layout-macos.zsh
source $here/layout-added.zsh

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

# True if the record of the key lines holds a line, and no empty line.
key_lines_recorded() {
  [[ -s $cybri_keys_record ]] && lacks -x '' -- $cybri_keys_record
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

# True if the policy names no jobs_run_in, so that each job's cymgr runs in
# a session of its own, the only way on macOS.
no_jobs_run_in() {
  lacks -F -- '"jobs_run_in"' $cybri_policy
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
# key, and a name after the comment's mark $2, each in its form of
# layout-added.zsh, and if it is the line that layout.zsh makes of them:
# restrict, from, and the forced command of the bridge for that name, by the
# bin dir's absolute path. The mark is cybri for an identity's line, and the
# approver's mark for the approver's line, which layout-added.zsh makes.
right_form() {
  local line=$1 mark=$2
  [[ $line =~ "^restrict,from=\"(${cybri_address_form})\",command=\"[^\"]*\" (${cybri_key_type}) (${cybri_key_form}) ${mark}:(${cybri_name_form})\$" ]] || return 1
  if [[ $mark == $cybri_approver_mark ]]; then
    [[ $line == "$(cybri_approver_line $match[1] $match[5] $match[3] $match[4])" ]]
  else
    [[ $line == "$(cybri_key_line $match[1] $match[5] $match[3] $match[4])" ]]
  fi
}

# True if the policy names the approver $1 with the public key of its line $2
# of the record of the key lines (cybri_approver_entry, layout-added.zsh).
# An empty name, or a line with no key, is never true.
policy_names_approver() {
  local key
  [[ -n $1 ]] || return 1
  key=$(cybri_line_key "$2") || return 1
  cybri_grep -qF -- "\"approver\": $(cybri_approver_entry "$1" "$key")" $cybri_policy
}

# True if the secrets' directory is there, as cybrid's read of a value needs
# (layout-added.zsh). A read of its fault that fails gives NOT.
secrets_dir_right() {
  local fault
  [[ -e $cybri_secrets_dir ]] || return 1
  fault=$(cybri_secrets_dir_fault) || return 1
  [[ -z $fault ]]
}

# The pairs of devbin's env in this checkout's policy.json.in that hold no
# place for the install to fill, one on each line, eg "CARGO_NET_OFFLINE":
# "true": each line of that env at an indent of 8 whose value has no @, with
# no indent and no comma. The probe checks that the policy holds each one,
# so it holds no name or value of its own for them. It fails if grep finds
# no such line, or cannot read the file.
template_pairs() {
  local text line
  text=$(cybri_grep -E -- '^        "[A-Z_][A-Z0-9_]*": "[^"@]*",?$' $here/policy.json.in) || return 1
  for line in "${(@f)text}"; do
    line=${line#        }
    print -r -- ${line%,}
  done
}

check "the record of the binaries is at $cybri_binaries_record" test -f $cybri_binaries_record
if [[ -f $cybri_binaries_record ]]; then
  say "the record's $(head -n 1 $cybri_binaries_record)"
  for name in $cybri_binaries; do
    check "$cybri_bin_dir/$name runs and is the record's binary" recorded $name
  done
fi

check "the policy file is at $cybri_policy" test -f $cybri_policy
if [[ -n $cybri_macos ]]; then
  check "the policy names no jobs_run_in, so each job's cymgr runs in a session of its own" no_jobs_run_in
  check "the policy gives devbin the task's HOME, $cybri_task_home" \
    cybri_grep -qF -- "\"HOME\": \"$cybri_task_home\"" $cybri_policy
  check "the policy gives devbin the PATH of Homebrew's bin dir and the system's dirs, $cybri_macos_path" \
    cybri_grep -qF -- "\"PATH\": \"$cybri_macos_path\"" $cybri_policy
  check "the task's HOME is a directory" test -d $cybri_task_home
else
  check "the policy runs each job in a unit of the user's systemd" \
    cybri_grep -qF -- '"jobs_run_in": "systemd_user"' $cybri_policy
  check "the policy gives devbin the gates' HOME, $gates_home" \
    cybri_grep -qF -- "\"HOME\": \"$gates_home\"" $cybri_policy
  check "the policy gives devbin the PATH of the gates' links dir and the system's dirs, $gates_path" \
    cybri_grep -qF -- "\"PATH\": \"$gates_path\"" $cybri_policy
  # The env pairs of a job's task with no place to fill (hv's decision 51,
  # ruling one), from this checkout's policy.json.in. A grep that finds no
  # pair, or cannot read the file, gives no pair, so the check of the count
  # gives NOT.
  pairs=(${(f)"$(template_pairs 2>/dev/null)"}) || pairs=()
  check "policy.json.in gives devbin's tasks a pair with no place to fill" test ${#pairs} -gt 0
  for pair in $pairs; do
    name=${${pair#\"}%%\"*}
    check "the policy gives devbin's tasks $name as policy.json.in has it" cybri_grep -qF -- "$pair" $cybri_policy
  done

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
  check "cybrid answers facts on its socket" $cybri_bin_dir/cybri --socket $cybri_socket_dir/cybrid.sock facts
  say "cybrid's agent: $(agent_line)"
else
  check "cybrid's unit file is at $cybri_unit_file" test -f $cybri_unit_file
  check "cybrid's unit runs cybrid serve with the policy file" \
    cybri_grep -qxF -- "ExecStart=$cybri_bin_dir/cybrid serve $cybri_policy" $cybri_unit_file
  check "cybrid's unit file names no KillMode" default_kill_mode
  check "cybrid's unit runs with KillMode control-group, the default" kill_mode_in_force
  check "cybrid's unit is enabled" systemctl --user is-enabled --quiet $cybri_unit
  check "cybrid's unit is active" systemctl --user is-active --quiet $cybri_unit
  check "cybrid answers facts on its socket" $cybri_bin_dir/cybri --socket $cybri_socket_dir/cybrid.sock facts
  say "cybrid's unit is $(systemctl --user show --property=MainPID --property=ActiveEnterTimestamp --value $cybri_unit | tr '\n' ' ')"
fi

for project in $cybri_projects; do
  check "the mirror of $project is a bare repository" bare $project
  check "git reads each ref of the mirror of $project" refs_read $project
  say "the refs of the mirror of $project: $(mirror_refs $project)"
done

# The secrets' directory (package 16). The count of its files is a line of
# the report and not a check, because hv writes them by hand.
check "the secrets' directory $cybri_secrets_dir is a plain directory of this user's own, with no group or other bits" \
  secrets_dir_right
if [[ -d $cybri_secrets_dir ]]; then
  secret_files=($cybri_secrets_dir/*(DN))
  say "the secrets' directory holds ${#secret_files} files"
fi

check "the record of the key lines is at $cybri_keys_record" test -f $cybri_keys_record
if [[ -f $cybri_keys_record ]]; then
  check "the record of the key lines holds a line, and no empty line" key_lines_recorded
  approvers=0
  for line in "${(@f)$(<$cybri_keys_record)}"; do
    [[ -n $line ]] || continue
    kind=$(cybri_line_kind "$line")
    name=${kind#* }
    if [[ $kind == approver\ * ]]; then
      approvers=$(( approvers + 1 ))
      say "key line of the approver $name: $(cybri_masked $line)"
      check "the key line of the approver $name is in authorized_keys, and no other line holds its key" one_line "$line"
      check "the key line of the approver $name has restrict, from, and the bridge's forced command" \
        right_form "$line" $cybri_approver_mark
      check "the policy names the approver $name, with the public key of its line" \
        policy_names_approver "$name" "$line"
      continue
    fi
    say "key line of $name: $(cybri_masked $line)"
    check "the key line of $name is in authorized_keys, and no other line holds its key" one_line "$line"
    check "the key line of $name has restrict, from, and the bridge's forced command" right_form "$line" cybri
    check "the policy gives the identity $name the install's grant (cybri_identity_grant)" \
      cybri_grep -qF -- "$(cybri_identity_grant "$name")" $cybri_policy
  done
  check "the record holds the key line of one approver at most" test $approvers -le 1
  (( approvers )) || check "the policy names no approver" cybri_grep -qF -- '"approver": null' $cybri_policy
fi

if [[ -n $cybri_macos ]]; then
  jobs=(${(f)"$(cybri_running_jobs)"})
  say "jobs that run: ${#jobs}${jobs:+: ${(j:, :)jobs}}"
else
  units=(${(f)"$(systemctl --user list-units --all --plain --no-legend --type=service 'cymgr-*' | awk '{print $1, $3, $4}')"})
  say "units of jobs: ${#units}${units:+: ${(j:; :)units}}"
fi

say "$(( checks - failed )) of $checks checks hold"
(( failed == 0 ))
