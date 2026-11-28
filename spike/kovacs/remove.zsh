#!/usr/bin/env zsh
# remove.zsh: takes away each file and each line that install.zsh put on
# kovacs, and nothing else (ST1d6c2e2/530a, hv's decision 16). Run it on
# kovacs at the spike's end, from a checkout of the Cybri tree at the
# revision in the binaries' record, whose layout.zsh is the install's.
#
# Usage: remove.zsh [--dry-run]
#
# First it reads each record and makes each check. If a check fails, the
# remove stops and changes nothing:
#   - this checkout's layout.zsh must have the sha256 in the install's
#     record. With no such record, the remove goes on only if the install
#     stopped before it wrote its later records;
#   - the record of the key lines must have no empty line. With no record
#     of the key lines, or an empty one, the remove takes out no line;
#   - authorized_keys must be one plain file of this user's own: not a
#     link, not in a directory that is a link, and with no second hard
#     link. So the remove keeps a link a link;
#   - the new authorized_keys, which the remove writes beside the old one
#     with each line of the record taken out, must hold each other line: the
#     count of its lines must be the old file's count less the count of the
#     record's lines in the old file. The new file gets the old file's mode.
#     It ends its last line as the old file did. If the install ended that
#     line, and the new file is the file of that time with the newline, the
#     remove takes the newline away again.
# Then, in this order, it:
#   1. stops and disables cybrid's user unit, removes its file, and reloads
#      the user manager;
#   2. stops each job's unit cymgr-<job id> that runs this bin dir's cybrid
#      job, so that each process of each job ends, and keeps each other one;
#   3. puts the new authorized_keys in place of the old one, by a rename, if
#      the old file did not change after the check. If the new file is the
#      old one, byte for byte, the old file stays as it is;
#   4. removes each binary that is the one in the record, and each new
#      binary that the install left part way;
#   5. removes the install's directories: the state, the mirrors and the
#      cache, the directory of cybrid's socket, and then the policy and the
#      records. If the remove keeps a binary, or a line of authorized_keys
#      that runs this bin dir's cybrid bridge, it keeps the records;
#   6. removes each directory that the install made, from the inside out,
#      if it is empty.
# Then it says what is left: a place of the install, an empty directory that
# the install made, or a line of authorized_keys that runs this bin dir's
# cybrid bridge. It fails if something is left. --dry-run makes each check,
# prints each step, and changes nothing: its new authorized_keys goes away
# when it ends.
emulate -R zsh
setopt err_exit pipe_fail no_unset
zmodload zsh/system
umask 077

who=remove
here=${0:A:h}
source $here/layout.zsh

usage() {
  print -r -- "usage: remove.zsh [--dry-run]" >&2
  exit 2
}

dry=()
zparseopts -D -F -- -dry-run=dry || usage
(( $# == 0 )) || usage

# The remove's temp files have fixed names beside authorized_keys. So a
# remove that stops leaves no more than these two, and the next remove takes
# them away first. The traps take them away when the remove ends: EXIT at
# the top level, ZERR when a command that fails ends the remove in a
# function (zsh runs no EXIT trap then), and the signals HUP, INT, and TERM.
# The cleanup acts only in the remove's own process, not in a subshell.
keys_new=$cybri_authorized_keys.cybri-new
keys_trim=$cybri_authorized_keys.cybri-trim
remove_pid=$sysparams[pid]
clean_up() {
  (( sysparams[pid] == remove_pid )) || return 0
  rm -f -- $keys_new $keys_trim
}
trap clean_up EXIT ZERR
trap 'clean_up; exit 129' HUP
trap 'clean_up; exit 130' INT
trap 'clean_up; exit 143' TERM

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
if cybri_layout_recorded; then
  say "this checkout's layout.zsh is the install's"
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

# Writes the new authorized_keys at keys_new, with each line of the record
# taken out, and makes the checks of the new file. It sets keys_old, the old
# file's sha256, and planned, for step 3, and it changes nothing.
keys_old= planned=
plan_keys() {
  local keys=$cybri_authorized_keys record=$cybri_keys_record
  local line count rc before matched after digest end last trim
  local -a size mode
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
    digest=
    (( ! size[1] )) || digest=$(head -c $(( size[1] - 1 )) -- $keys_new | sha256sum | cut -d ' ' -f 1)
    if [[ -n $digest && $digest == $newline_digest ]]; then
      trim="the install ended the file's last line"
    else
      say "keep the newline that the install put at the end of the file's last line: the file changed after the install"
    fi
  fi
  end=
  [[ ! -s $keys ]] || end=$(tail -c 1 -- $keys)
  if [[ -z $trim && -n $end ]] && (( size[1] )); then
    last=$(tail -n 1 -- $keys)
    rc=0
    print -r -- "$last" | cybri_grep -qxF -f $record || rc=$?
    (( rc <= 1 )) || die "grep cannot read $record"
    (( rc == 0 )) || trim="the old file's last line has no newline"
  fi
  if [[ -n $trim ]]; then
    say "take the last newline off the new $keys: $trim"
    ( setopt no_clobber; : >$keys_trim )
    head -c $(( size[1] - 1 )) -- $keys_new >$keys_trim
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

# 1. cybrid's unit.
if [[ -e $cybri_unit_file || -L $cybri_unit_file ]]; then
  run systemctl --user disable --now $cybri_unit
  run rm -f -- $cybri_unit_file
  run systemctl --user daemon-reload
fi

# 2. Each job's unit that runs this bin dir's cybrid job. The unit's
# ExecStart shows its command line.
units=(${(f)"$(systemctl --user list-units --all --plain --no-legend --type=service 'cymgr-*' | awk '{print $1}')"})
for unit in $units; do
  command_line=$(systemctl --user show --property=ExecStart --value -- $unit)
  if [[ $command_line == *"$cybri_bin_dir/cybrid job "* || $command_line == *"${cybri_bin_dir:A}/cybrid job "* ]]; then
    run systemctl --user stop -- $unit
  else
    say "keep $unit: it does not run $cybri_bin_dir/cybrid job"
  fi
done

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

# 4. Each binary that is the one in the record, and each new binary that the
# install left part way.
kept=()
for name in $cybri_binaries; do
  bin=$cybri_bin_dir/$name next=$cybri_bin_dir/.$name.cybri-next
  if [[ -f $bin && ! -L $bin && -f $cybri_binaries_record ]] &&
    cybri_holds -xF -- "$(cybri_record_line $bin $name)" $cybri_binaries_record; then
    run rm -f -- $bin
  elif [[ -e $bin || -L $bin ]]; then
    say "keep $bin: it is not the binary in the record"
    kept+=($bin)
  fi
  if [[ -e $next || -L $next ]]; then
    run rm -f -- $next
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
for place in $cybri_dirs $cybri_unit_file; do
  [[ ! -e $place && ! -L $place ]] || left+=($place)
done
for name in $cybri_binaries; do
  for place in $cybri_bin_dir/$name $cybri_bin_dir/.$name.cybri-next; do
    [[ ! -e $place && ! -L $place ]] || left+=($place)
  done
done
for place in $made_dirs; do
  empty=($place(N/^F))
  (( ! ${#empty} )) || left+=($place)
done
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
