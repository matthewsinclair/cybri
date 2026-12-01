#!/usr/bin/env zsh
# remove.zsh: takes away each file and each line that install.zsh put on
# kovacs, and nothing else (ST1d6c2e2/530a, hv's decision 16). README.md,
# beside it, records what else the spike puts on kovacs, and how each part
# goes. Run it on kovacs at the spike's end, from a checkout of the Cybri
# tree whose layout.zsh is the install's, by the sha256 in the install's
# record, or the remove stops: the revision in the binaries' record, as the
# remove's stop message says. For the install of the host bank on kovacs,
# that is the commit before I615d0ec's, which has each fix of the remove
# but the one helper of the check of a recorded file, with layout.zsh as
# the install recorded it (hv's decision 104).
#
# Usage: remove.zsh [--dry-run]
#
# First, also in a dry run, it takes away the temp files of a remove that
# stopped: they hold a copy of authorized_keys, and the remove needs their
# fixed names for its own temp files. Then it reads each record and makes
# each check. If a check fails, the remove stops and changes nothing more:
#   - this checkout's layout.zsh must have the sha256 in the install's
#     record. With no such record, the remove goes on only if the install
#     stopped before it wrote its later records;
#   - the record of the key lines must have no empty line. With no record
#     of the key lines, or an empty one, the remove takes out no line;
#   - each name in the install's record of its temp files must be in the
#     bin dir or in the config dir, and end in the temp suffix
#     (helpers.zsh);
#   - authorized_keys must be one plain file of this user's own: not a
#     link, not in a directory that is a link, and with no second hard
#     link. So the remove keeps a link a link;
#   - the new authorized_keys, which the remove writes beside the old one
#     with each line of the record taken out, must hold each other line: the
#     count of its lines must be the old file's count less the count of the
#     record's lines in the old file. The new file gets the old file's mode.
#     It ends its last line as the old file did. If the install ended that
#     line, and the new file is the file of that time with the newline, the
#     remove takes the newline away again;
#   - cybrid must answer the query of the jobs that run (cybrid running on
#     the install's policy, helpers.zsh), and on Linux name the unit of
#     each job. A cybrid that cannot answer, eg an older install's binary
#     that does not know the mode, stops the remove. Three states stop the
#     remove, because a job of the install can still run in each, and the
#     remove cannot ask cybrid for it: cybrid's unit file, on macOS the
#     agent's plist, with no policy file, from a person who took the policy
#     away after cybrid served the install; cybrid's service, on Linux its
#     unit file, its link in default.target.wants, or the unit active in the
#     user manager, and on macOS the agent in the user domain, with no
#     cybrid or no policy file, eg from a person who took cybrid away; and,
#     with no cybrid or no policy file and no service, a job's lock in the
#     state dir that a process holds, as cybrid reads it (I8311b73). With
#     none of the three, no job of the install runs, and the remove goes on.
# Then, in this order, it:
#   1. stops and disables cybrid's user unit, removes its file and the link
#      to it in default.target.wants that enable made, and reloads the user
#      manager. It does this step if the file or the link is there: a person
#      can take the file away and leave the link. If the file is not there,
#      it stops the unit only if the unit is active;
#   2. stops the unit of each job that cybrid running lists, so that each
#      process of each job ends. cybrid stopped in step 1, so no job starts
#      after the list. A stop that fails, eg of a unit whose job ended after
#      the list, does not stop the remove, but a job that still runs after
#      the stops does;
#   3. puts the new authorized_keys in place of the old one, by a rename, if
#      the old file did not change after the check. If the new file is the
#      old one, byte for byte, the old file stays as it is;
#   4. removes each binary that is the one in the record, and each temp file
#      of a new binary or a new policy that the install left part way: each
#      one that this checkout's helpers.zsh names, and each one in the
#      install's record of its temp files, whose names can be an older
#      install's;
#   5. removes the install's directories: first the data dir, which holds
#      the state, the mirrors, the cache, the gates' HOME, the gates' links
#      dir, and a work tree of the proof that a stopped install left; then
#      the directory of cybrid's socket; and last the config dir, which holds
#      the policy and the records. If the remove keeps a binary, or a line of
#      authorized_keys that runs this bin dir's cybrid bridge, it keeps the
#      config dir with the records;
#   6. removes each directory that the install made, from the inside out,
#      if it is empty.
# Then it says what is left: a place of the install, an empty directory that
# the install made, or a line of authorized_keys that runs this bin dir's
# cybrid bridge. It fails if something is left. --dry-run makes each check
# and prints each step. It takes away only the temp files of a remove that
# stopped, and its own new authorized_keys goes away when it ends.
#
# On macOS, eg gyges (ST1d6c2e2/977d), layout-macos.zsh names the places,
# and the remove also checks that this checkout's layout-macos.zsh is the
# install's. Steps 1 and 2 change so:
#   1. the remove ends each job that cybrid running lists through the
#      client, while cybrid still answers, and waits up to 60 s until
#      cybrid running lists no job, because a job's cymgr runs in a session
#      of its own and goes on when cybrid stops. A job that still runs then
#      stops the remove, and the agent stays;
#   2. it boots cybrid's agent out of the account's user domain of launchd,
#      and waits up to 30 s until the cybrid that launchd ran has gone. Then
#      a job that still runs stops the remove. The agent's plist and its
#      logs go with the data dir in step 5.
emulate -R zsh
setopt err_exit pipe_fail no_unset
zmodload zsh/system
umask 077

who=remove
here=${0:A:h}
source $here/layout.zsh
source $here/layout-macos.zsh
# The shared helpers and the names of the install's temp files. They are this
# checkout's, and no install records them, so they hold no place that this
# remove takes away whole.
source $here/helpers.zsh

usage() {
  print -r -- "usage: remove.zsh [--dry-run]" >&2
  exit 2
}

dry=()
zparseopts -D -F -- -dry-run=dry || usage
(( $# == 0 )) || usage

# The remove's temp files have fixed names beside authorized_keys. So a
# remove that stops leaves no more than these two, and the next remove takes
# them away first. The traps of traps.zsh take them away when the remove
# ends, also on a signal, in the remove's own process alone.
keys_new=$cybri_authorized_keys.cybri-new
keys_trim=$cybri_authorized_keys.cybri-trim
clean_up() {
  rm -f -- $keys_new $keys_trim
}
cybri_cleanup=clean_up
source $here/traps.zsh

# Each place must be under the account's home, so that no remove reaches out
# of it.
for place in $cybri_dirs $cybri_unit_file $cybri_bin_dir $cybri_authorized_keys $cybri_parent_dirs; do
  [[ $place == $HOME/?* ]] || die "$place is not under $HOME"
done

# A temp file of a remove that stopped holds a copy of authorized_keys.
for place in $keys_new $keys_trim; do
  if [[ -e $place || -L $place ]]; then
    say "take away $place, a temp file of a remove that stopped"
    rm -f -- $place
  fi
done

# The install's layout. The install writes the record of its layout before
# each record but the one of the directories that it made.
if cybri_file_recorded $here/layout.zsh $cybri_layout_record; then
  say "this checkout's layout.zsh is the install's"
  if [[ -n $cybri_macos ]]; then
    cybri_file_recorded $here/layout-macos.zsh $cybri_macos_record ||
      die "there is no record of the install's layout-macos.zsh at $cybri_macos_record, but the record of its layout is there"
    say "this checkout's layout-macos.zsh is the install's"
  fi
elif [[ -e $cybri_binaries_record || -e $cybri_policy || -e $cybri_keys_record || -e $cybri_newline_record ]]; then
  die "there is no record of the install's layout at $cybri_layout_record, but the install's later records are there"
elif [[ -e $cybri_config_dir ]]; then
  say "the install stopped before it recorded its layout, so the remove uses this checkout's layout.zsh"
fi

# The directories that the install made, from the record, which step 5
# takes away. Each one must be a parent of a place of the layout.
made_dirs=()
if [[ -f $cybri_dirs_record ]]; then
  made_dirs=(${(f)"$(<$cybri_dirs_record)"})
  for place in $made_dirs; do
    (( ${cybri_parent_dirs[(Ie)$place]} )) ||
      die "$cybri_dirs_record names $place, which is not a parent of a place of the layout"
  done
elif [[ -e $cybri_layout_record ]]; then
  die "there is no record of the directories that the install made at $cybri_dirs_record, but the record of its layout is there"
fi

# The sha256 of authorized_keys before the install ended its last line, if
# the install did so.
newline_digest=
if [[ -f $cybri_newline_record ]]; then
  newline_digest=$(<$cybri_newline_record)
  [[ $newline_digest =~ '^[0-9a-f]{64}$' ]] || die "$cybri_newline_record holds no sha256"
fi

# The install's temp files (helpers.zsh), which step 4 takes away if a stop
# part way left them: each one that this checkout names, and each one that
# the install's record of its temp files names, because the names of an
# older install can differ from this checkout's. A name in the record must be
# in the bin dir or in the config dir, and end in the temp suffix, so that no
# record makes the remove take away another file.
temps=()
for name in $cybri_binaries; do
  temps+=("$(cybri_binary_next $name)")
done
temps+=("$(cybri_policy_next)")
if [[ -f $cybri_temps_record ]]; then
  # An assignment, so that a record that the remove cannot read stops it:
  # err_exit does not act on the word list of a for.
  recorded=(${(f)"$(<$cybri_temps_record)"})
  for place in $recorded; do
    [[ (${place:h} == $cybri_bin_dir || ${place:h} == $cybri_config_dir) && $place == *$cybri_temp_suffix ]] ||
      die "$cybri_temps_record names $place, which is not a temp file in the bin dir or in the config dir"
    (( ${temps[(Ie)$place]} )) || temps+=($place)
  done
fi

# Writes the new authorized_keys at keys_new, with each line of the record
# taken out, and makes the checks of the new file. It sets keys_old, the old
# file's sha256, and planned, for step 3, and it changes nothing.
keys_old= planned=
plan_keys() {
  local keys=$cybri_authorized_keys record=$cybri_keys_record
  local line count rc before matched after digest last trim
  local -a size mode trimmed
  if [[ ! -e $keys && ! -L $keys ]]; then
    say "there is no $keys, so there is no line to take out"
    return 0
  fi
  cybri_check_keys_file
  if [[ -s $record ]]; then
    ! cybri_holds -x '' -- $record || die "the record $record has an empty line"
    for line in "${(@f)$(<$record)}"; do
      count=$(cybri_count -xF -- "$line" $keys)
      if (( count == 0 )); then
        say "not in $keys, so there is nothing to take out: $(cybri_masked $line)"
      elif (( count == 1 )); then
        say "take out of $keys: $(cybri_masked $line)"
      else
        say "take out of $keys each of the $count copies of: $(cybri_masked $line)"
      fi
    done
  else
    say "the record of the key lines is empty or not there, so the remove takes out no line"
    record=/dev/null
  fi
  keys_old=$(cybri_digest $keys)
  before=$(cybri_count '' -- $keys)
  matched=$(cybri_count -xF -f $record -- $keys)
  ( setopt no_clobber; : >$keys_new )
  rc=0
  cybri_grep -vxF -f $record -- $keys >$keys_new || rc=$?
  (( rc <= 1 )) || die "grep cannot read $keys"

  # grep ends each line that it writes, also a last line that had no
  # newline. So the remove takes the last newline off the new file when the
  # install ended the old file's last line and the new file is that file
  # with the newline, or when the old file's last line has no newline and
  # is not a line of the record.
  zstat -A size +size -- $keys_new
  trim=
  if [[ -n $newline_digest ]]; then
    # The install wrote the record with cybri_digest, so the digest here
    # comes from it too: GNU sha256sum reads stdin for the file -, also
    # after --.
    digest=
    (( ! size[1] )) || digest=$(head -c $(( size[1] - 1 )) -- $keys_new | cybri_digest -)
    if [[ -n $digest && $digest == $newline_digest ]]; then
      trim="the install ended the file's last line"
    else
      say "keep the newline that the install put at the end of the file's last line: the file changed after the install"
    fi
  fi
  if [[ -z $trim ]] && cybri_last_line_open $keys && (( size[1] )); then
    last=$(tail -n 1 -- $keys)
    rc=0
    print -r -- "$last" | cybri_grep -qxF -f $record || rc=$?
    (( rc <= 1 )) || die "grep cannot read $record"
    (( rc == 0 )) || trim="the old file's last line has no newline"
  fi
  # The count check below counts lines, so it cannot see a trim that cuts a
  # byte too many. So the trimmed file's size is checked too.
  if [[ -n $trim ]]; then
    say "take the last newline off the new $keys: $trim"
    ( setopt no_clobber; : >$keys_trim )
    head -c $(( size[1] - 1 )) -- $keys_new >$keys_trim
    zstat -A trimmed +size -- $keys_trim
    (( trimmed[1] == size[1] - 1 )) ||
      die "the trimmed $keys would have $trimmed[1] bytes, not the $(( size[1] - 1 )) of the new file less its last newline: nothing changed"
    mv -f -- $keys_trim $keys_new
  fi

  after=$(cybri_count '' -- $keys_new)
  (( after == before - matched )) ||
    die "the new $keys would have $after lines, not the $before lines of the old one less the $matched of the record: nothing changed"
  zstat -A mode +mode -- $keys
  chmod $(( [##8] mode[1] & 8#7777 )) $keys_new
  say "the new $keys has $after lines: each line of the old one but the $matched of the record"
  planned=1
}
plan_keys

# On Linux, step 2 stops the unit of each job that runs, so each job that
# cybrid lists must have a unit.
check_job_units() {
  local job
  for job in ${(k)cybri_jobs}; do
    [[ -n ${cybri_jobs[$job]} ]] ||
      die "cybrid running gives the job $job no unit, so the remove cannot stop it"
  done
}

# The last check: cybrid answers the query of the jobs that run
# (cybri_read_jobs, helpers.zsh), and on Linux it names each job's unit. A
# cybrid that cannot answer, or a job with no unit, stops the remove here,
# while nothing has changed, and not after step 1 has stopped cybrid. Each
# step below reads the list again when it needs it.
cybri_read_jobs || die "the remove cannot list the jobs that run, so it changes nothing"
[[ -n $cybri_macos ]] || check_job_units

# On macOS, step 1: each job that runs ends through the client, while cybrid
# still answers. A cancel that the client cannot give is no stop here: the
# wait after it stops the remove if the job still runs.
end_jobs() {
  local job
  cybri_read_jobs
  if (( ! ${#cybri_jobs} )); then
    say "no job runs"
    return 0
  fi
  for job in ${(ok)cybri_jobs}; do
    run cybri_client cancel $job ||
      say "the client cannot cancel the job $job: the remove waits for it to end"
  done
  (( ${#dry} )) || wait_jobs
}

# Waits up to 60 s until no job runs, and stops the remove if one still
# runs then.
wait_jobs() {
  local deadline=$(( SECONDS + 60 ))
  cybri_read_jobs
  while (( ${#cybri_jobs} )); do
    (( SECONDS < deadline )) ||
      die "these jobs still run 60 s after their cancel, so cybrid's agent stays: ${(j:, :)${(ok)cybri_jobs}}"
    sleep 1
    cybri_read_jobs
  done
  say "no job runs now"
}

# On macOS, step 2: the agent goes out of the user domain, and launchd stops
# cybrid. The remove reads cybrid's pid before the bootout, and waits until
# that process has gone, so that no binary goes while it runs. Then cybrid
# can start no job, so the remove reads the jobs again: a job that started
# after the first read and still runs stops the remove.
boot_out() {
  local pid=
  if cybri_agent_loaded; then
    pid=$(cybri_agent_pid)
    run launchctl bootout $cybri_agent
  fi
  (( ! ${#dry} )) || return 0
  [[ -z $pid ]] || cybri_wait_gone $pid "cybrid"
  cybri_read_jobs
  (( ! ${#cybri_jobs} )) || die "these jobs run after the bootout, so the remove stops: ${(j:, :)${(ok)cybri_jobs}}"
}

# On Linux, step 2: the unit of each job that runs stops, with the job's
# cymgr in it. cybrid stopped in step 1, so no job starts after the list. A
# stop that fails, eg of a unit whose job ended after the list, so that
# systemd has no such unit, does not stop the remove: the list after the
# stops decides, and a job that still runs then stops the remove.
stop_job_units() {
  local job unit
  cybri_read_jobs
  if (( ! ${#cybri_jobs} )); then
    say "no job runs"
    return 0
  fi
  check_job_units
  for job in ${(ok)cybri_jobs}; do
    unit=${cybri_jobs[$job]}
    run systemctl --user stop -- $unit ||
      say "systemctl cannot stop the unit $unit of the job $job: the list after the stops decides"
  done
  (( ! ${#dry} )) || return 0
  cybri_read_jobs
  (( ! ${#cybri_jobs} )) || die "these jobs still run after their units stopped: ${(j:, :)${(ok)cybri_jobs}}"
  say "no job runs now"
}

wants=
if [[ -n $cybri_macos ]]; then
  end_jobs
  boot_out
else
  # 1. cybrid's unit, and the link to it in default.target.wants, which
  # systemctl --user enable made. With no unit file, the step does not use
  # systemctl's disable: it takes the link away itself, and it stops the
  # unit if the unit is active.
  wants=$cybri_unit_wants
  if cybri_unit_placed; then
    if [[ -e $cybri_unit_file ]]; then
      run systemctl --user disable --now $cybri_unit
    elif cybri_unit_active; then
      run systemctl --user stop $cybri_unit
    fi
    run rm -f -- $wants $cybri_unit_file
    run systemctl --user daemon-reload
  fi

  # 2. The unit of each job that runs.
  stop_job_units
fi

# 3. The new authorized_keys, if the old file did not change after the
# check, and if it is not the old file byte for byte.
if [[ -n $planned ]]; then
  cybri_check_keys_file
  digest=$(cybri_digest $cybri_authorized_keys)
  [[ $digest == $keys_old ]] ||
    die "$cybri_authorized_keys changed after the check: run the remove again"
  if cmp -s -- $keys_new $cybri_authorized_keys; then
    say "$cybri_authorized_keys stays as it is: the new file is the old one, byte for byte"
  else
    run mv -f -- $keys_new $cybri_authorized_keys
  fi
fi

# The lines that run this bin dir's cybrid bridge after step 3: in a dry
# run, those of the new file.
keys_after=$cybri_authorized_keys
(( ! ${#dry} )) || [[ -z $planned ]] || keys_after=$keys_new
bridge_count=0
[[ ! -f $keys_after ]] || bridge_count=$(cybri_count -F -- "$cybri_bridge_start" $keys_after)

# 4. Each binary that is the one in the record, and each temp file of the
# install that a stop part way left. Step 5 takes a temp file in the config
# dir away with that dir, but not when the remove keeps that dir, so each
# temp file goes here.
kept=()
for name in $cybri_binaries; do
  bin=$cybri_bin_dir/$name
  if [[ -f $bin && ! -L $bin && -f $cybri_binaries_record ]] &&
    cybri_holds -xF -- "$(cybri_record_line $bin $name)" $cybri_binaries_record; then
    run rm -f -- $bin
  elif [[ -e $bin || -L $bin ]]; then
    say "keep $bin: it is not the binary in the record"
    kept+=($bin)
  fi
done
for place in $temps; do
  if [[ -e $place || -L $place ]]; then
    run rm -f -- $place
  fi
done

# 5. The install's directories, and the directory of cybrid's socket, with
# the config dir last (layout.zsh). The records stay if the remove keeps a
# place of the install, so that a remove after a fix by hand can use them.
for place in $cybri_dirs; do
  if [[ $place == $cybri_config_dir ]] && (( ${#kept} || bridge_count )); then
    say "keep $place, with the install's records: the remove keeps a place of the install"
  elif [[ -e $place || -L $place ]]; then
    run rm -rf -- "${place:?}"
  fi
done

# 6. Each directory that the install made, from the inside out, if it is
# empty.
for place in ${(Oa)made_dirs}; do
  if (( ${#dry} )); then
    say "rmdir -- $place, if it is empty then"
    continue
  fi
  empty=($place(N/^F))
  if (( ${#empty} )); then
    run rmdir -- $place
  elif [[ -e $place ]]; then
    say "keep $place: the install made it, but it is not empty"
  fi
done

if (( ${#dry} )); then
  (( ! bridge_count )) ||
    say "dry run: after step 3, $bridge_count lines of $cybri_authorized_keys would run $cybri_bin_dir/cybrid bridge"
  say "dry run: nothing changed"
  exit 0
fi

# What is left.
left=()
for place in $cybri_dirs $cybri_unit_file $wants $temps; do
  [[ ! -e $place && ! -L $place ]] || left+=($place)
done
for name in $cybri_binaries; do
  place=$cybri_bin_dir/$name
  [[ ! -e $place && ! -L $place ]] || left+=($place)
done
for place in $made_dirs; do
  empty=($place(N/^F))
  (( ! ${#empty} )) || left+=($place)
done
if [[ -n $cybri_macos ]] && cybri_agent_loaded; then
  left+=("the service $cybri_unit in the account's user domain of launchd")
fi
for place in $left; do
  say "left: $place"
done
if (( bridge_count )); then
  for line in ${(f)"$(cybri_grep -F -- "$cybri_bridge_start" $keys_after)"}; do
    say "left in $cybri_authorized_keys: $(cybri_masked $line)"
  done
fi
(( ! ${#left} && ! bridge_count )) || die "$(( ${#left} + bridge_count )) places of the install are left"
say "done: no place of the install is left"
