#!/usr/bin/env zsh
# helpers.zsh: the helpers and the names that install.zsh and remove.zsh
# share, which layout.zsh and layout-macos.zsh cannot hold, because each
# install records those two files, so they cannot change while an install
# stands. remove.zsh sources this file from the checkout, after the two
# recorded files, by vc's ruling of 2026-11-29 on the issues Iceea221,
# I204218a, Ic0fe1ff, and I5332267. So this file holds no place that the
# remove takes away whole: only the names of the install's temp files, with
# their record, and helpers, eg the query of the jobs that run. load.zsh
# sources it for the install, the probe, and the tests. This file is only
# sourced: its first line names zsh so that tools read it as zsh.

# The install's temp files. The install writes a new binary or a new policy
# beside its place, under a temp name, and then puts it in place by a
# rename, so that no program reads half a file. A stop part way leaves the
# temp file, which the remove takes away. Each temp name ends in
# cybri_temp_suffix. Before the install writes a temp file, it records the
# file's name in cybri_temps_record, in the config dir, so that a newer
# remove, whose names here can differ, also finds the temp files of an older
# install. So the record's own name must not change: a newer remove finds an
# older install's record by it.
cybri_temp_suffix=.cybri-next
cybri_temps_record=$cybri_config_dir/temp-files

# cybri_binary_next <name>: the temp file of the binary <name>, hidden in the
# bin dir.
cybri_binary_next() {
  print -r -- $cybri_bin_dir/.$1$cybri_temp_suffix
}

# cybri_policy_next: the temp file of the policy.
cybri_policy_next() {
  print -r -- $cybri_policy$cybri_temp_suffix
}

# cybri_last_line_open <file>: true if the file's last line has no newline
# at its end. An empty file has no last line, so it gives false. The last
# byte comes by an assignment, and a tail that fails stops the script, also
# when a caller tests this helper in a condition, where err_exit does not
# act. $(...) drops a newline at the end, so the last byte reads as empty
# when it is a newline. The install ends such a line, after it records the
# file's sha256, and the remove takes that newline away again.
cybri_last_line_open() {
  local last=
  [[ -s $1 ]] || return 1
  last=$(tail -c 1 -- $1) || die "tail cannot read $1"
  [[ -n $last ]]
}

# cybri_running_jobs: the jobs of the install that a cymgr runs now, one line
# each, by cybrid's own rule (cybrid running, host::launch::running): the
# job's id, and with the jobs in units of the user's systemd, as on kovacs, a
# tab and the job's unit, in the form that systemctl --user stop takes.
# cybrid reads each job's lock in the state dir of the install's policy. With
# no cybrid or no policy file in the install's places, cybrid never served
# the install, so no job of it runs: the list is empty, and a line on stderr
# says why. When cybrid fails, the script stops with cybrid's words, eg
# from a cybrid that does not know the mode, as an older install's binary.
cybri_running_jobs() {
  if [[ ! -x $cybri_bin_dir/cybrid || ! -f $cybri_policy ]]; then
    say "no job of the install can run: $cybri_bin_dir/cybrid or $cybri_policy is not there, so cybrid never served the install" >&2
    return 0
  fi
  $cybri_bin_dir/cybrid running $cybri_policy ||
    die "cybrid running cannot list the jobs that run (exit $?): cybrid's words are above"
}
