#!/usr/bin/env zsh
# helpers.zsh: the helpers and the names that install.zsh and remove.zsh
# share, which layout.zsh and layout-macos.zsh cannot hold, because each
# install records those two files, so they cannot change while an install
# stands. remove.zsh sources this file from the checkout, after the two
# recorded files, by vc's ruling of 2026-11-29 on the issues Iceea221,
# I204218a, Ic0fe1ff, and I5332267. So this file holds no place that the
# remove takes away whole: only the names of the install's temp files, with
# their record, the name of the link that enables cybrid's unit on Linux
# (cybri_unit_wants), and helpers, eg the query of the jobs that run. load.zsh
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

# cybri_can_serve: true if this bin dir's cybrid and the install's policy
# file are there, so that cybrid can serve the install.
cybri_can_serve() {
  [[ -x $cybri_bin_dir/cybrid && -f $cybri_policy ]]
}

# On Linux, the link to cybrid's unit that systemctl --user enable makes.
cybri_unit_wants=${cybri_unit_file:h}/default.target.wants/$cybri_unit

# cybri_unit_placed: true if cybrid's unit file or its link in
# default.target.wants is there, on Linux. The remove's step 1 and
# cybri_service_there both read it.
cybri_unit_placed() {
  [[ -e $cybri_unit_file || -L $cybri_unit_file || -e $cybri_unit_wants || -L $cybri_unit_wants ]]
}

# cybri_unit_active: true if the user manager says that cybrid's unit is
# active, and false if it says that it is not, on Linux. That is systemctl's
# exit 3, and its exit 4 (no such unit) when LoadState says not-found:
# systemd 259 gives 4 for a unit that is not there (Ibbd3a2e), where 3 is
# the answer of a unit that is there and not active. Any other answer, eg a
# user manager that systemctl cannot reach, or exit 4 for a unit that is
# masked, stops the script with systemctl's words, because the script cannot
# then tell whether cybrid runs.
cybri_unit_active() {
  local rc=0 load words
  words=$(systemctl --user is-active --quiet $cybri_unit 2>&1) || rc=$?
  (( rc != 0 )) || return 0
  (( rc != 3 )) || return 1
  if (( rc == 4 )); then
    load=$(systemctl --user show -P LoadState $cybri_unit 2>&1) || load="no answer: $load"
    [[ $load != not-found ]] || return 1
    words="LoadState $load${words:+; $words}"
  fi
  die "systemctl cannot tell whether $cybri_unit is active (exit $rc): $words"
}

# cybri_service_there: true if cybrid's service is there. On Linux, that is
# cybrid's unit file, which the remove takes away in step 1, before it takes
# cybrid away in step 4, or the unit's link in default.target.wants, or the
# unit active in the user manager (I8311b73): a person can take the unit
# file away by hand and leave the other two. On macOS, that is the agent in
# the account's user domain of launchd (cybri_agent_loaded,
# layout-macos.zsh), which the remove boots out in step 2. The agent's plist
# is no such sign, because it stays until step 5.
cybri_service_there() {
  if [[ -n $cybri_macos ]]; then
    cybri_agent_loaded
  else
    cybri_unit_placed || cybri_unit_active
  fi
}

# cybri_lock_held <lock file>: true if a process holds the lock, by cybrid's
# own rule (host::launch::runs): a shared flock that would block means that a
# cymgr holds the job's lock, so a cymgr runs the job. The look takes the
# shared lock for a moment and lets it go. A lock file that is not there is
# not held. perl gives flock(2) on Linux and macOS, as Rust's File locks do.
# perl's exit: 0 held, 1 not held, 10 the file cannot be opened, 11 a flock
# error that is not EWOULDBLOCK, each of the last two with the error on
# stderr. 10 and 11 are not exits that perl gives for its own faults. The
# script stops on 10, on 11, and on any other exit, eg perl's own failure,
# with perl's words.
cybri_lock_held() {
  local rc=0 words
  words=$(perl -MFcntl=:flock -e '
    open(my $f, "<", $ARGV[0]) or do { exit 1 if $!{ENOENT}; print STDERR "$!\n"; exit 10 };
    flock($f, LOCK_SH | LOCK_NB) and exit 1;
    exit 0 if $!{EWOULDBLOCK};
    print STDERR "$!\n";
    exit 11;
  ' -- $1 2>&1) || rc=$?
  (( rc != 10 )) || die "perl cannot open the lock $1: $words"
  (( rc != 11 )) || die "perl cannot take a shared flock on the lock $1: $words"
  (( rc < 2 )) || die "perl cannot read the lock $1 (exit $rc): $words"
  return $rc
}

# cybri_held_jobs: the id of each job under the layout's state dir whose lock
# a process holds (cybri_lock_held), one line each. It needs no cybrid and no
# policy, so the remove reads the jobs with it when cybrid cannot answer. It
# stops if the data dir, the state dir, or the jobs dir is there but cannot
# be read or searched, or if a job's dir cannot be searched, because a glob
# or a test there would then see no lock and read as no job.
cybri_held_jobs() {
  local jobs=$cybri_state_dir/jobs dir
  for dir in $cybri_data_dir $cybri_state_dir $jobs; do
    [[ -e $dir || -L $dir ]] || return 0
    [[ -r $dir && -x $dir ]] || die "the script cannot read $dir"
  done
  for dir in $jobs/*(DN/); do
    [[ -x $dir ]] || die "the script cannot search the job's dir $dir"
    if cybri_lock_held $dir/lock; then
      print -r -- ${dir:t}
    fi
  done
}

# cybri_running_jobs: the jobs of the install that a cymgr runs now, one line
# each, by cybrid's own rule (cybrid running, host::launch::running): the
# job's id, and with the jobs in units of the user's systemd, as on kovacs, a
# tab and the job's unit, in the form that systemctl --user stop takes.
# cybri_read_jobs reads this form. cybrid reads each job's lock in the state
# dir of the install's policy. The first form writes cybrid, then the
# policy, then cybrid's unit file (on macOS, the agent's plist), and the
# remove takes the unit file away before the policy. Three states stop the
# script, because a job of the install can still run in each, and the
# script cannot ask cybrid for it: a unit file with no policy file, from a
# person who took the policy away after cybrid served the install; a
# service of cybrid with no cybrid or no policy file, eg from a person who
# took cybrid away; and, with no cybrid or no policy file and no service, a
# job's lock that a process holds (cybri_held_jobs, I8311b73), eg from a
# person who took both cybrid and its service away while a job ran. With
# none of the three, no job of the install runs: the list is empty, and a
# line on stderr says why. When cybrid fails, the script stops with
# cybrid's words, eg from a cybrid that does not know the mode, as an older
# install's binary.
cybri_running_jobs() {
  local held
  [[ -f $cybri_policy || ! ( -e $cybri_unit_file || -L $cybri_unit_file ) ]] ||
    die "$cybri_policy is not there, but $cybri_unit_file is: cybrid served the install, and with no policy it cannot list a job of it that still runs"
  if ! cybri_can_serve; then
    ! cybri_service_there ||
      die "$cybri_bin_dir/cybrid or $cybri_policy is not there, but cybrid's service is: a job of the install can still run, and the script cannot ask cybrid for it. Put back the install's cybrid and policy file, or end each job and cybrid's service by hand, then run the script again"
    held=$(cybri_held_jobs) || die "the script cannot read the locks of the jobs in $cybri_state_dir/jobs, so it cannot tell whether a job of the install still runs"
    [[ -z $held ]] ||
      die "$cybri_bin_dir/cybrid or $cybri_policy is not there, and cybrid's service is not there, but a process holds the lock of the jobs ${(j:, :)${(f)held}} in $cybri_state_dir/jobs: a job of the install still runs. End each job's processes by hand, then run the script again"
    say "no job of the install runs: $cybri_bin_dir/cybrid or $cybri_policy is not there, cybrid's service is not there, and no process holds a job's lock in $cybri_state_dir/jobs" >&2
    return 0
  fi
  $cybri_bin_dir/cybrid running $cybri_policy ||
    die "cybrid running cannot list the jobs that run (exit $?): cybrid's words are above"
}

# The jobs that run, by id, each with its unit, or with an empty unit when
# cybrid names none, as on macOS. cybri_read_jobs fills it.
typeset -gA cybri_jobs

# cybri_read_jobs: reads the list of cybri_running_jobs into cybri_jobs. It
# is the one reader of the list's form. It gives 1, with cybri_jobs empty,
# when cybri_running_jobs stops, whose words are then on stderr. It acts by
# its own tests, so that a caller can test it in a condition, where err_exit
# does not act.
cybri_read_jobs() {
  local text line
  cybri_jobs=()
  text=$(cybri_running_jobs) || return 1
  for line in ${(f)text}; do
    if [[ $line == ?*$'\t'?* ]]; then
      cybri_jobs[${line%%$'\t'*}]=${line#*$'\t'}
    else
      cybri_jobs[$line]=
    fi
  done
}

# The install's places by cybrid's own rules, by name: state, jobs, secrets,
# and socket. cybri_read_places fills it.
typeset -gA cybri_places

# cybri_read_places <cybrid> <policy file>: reads the install's places from
# cybrid places, which reads the policy as serve reads it (I3a97144), into
# cybri_places. The policy file can be /dev/stdin. cybrid gives the socket's
# place from this environment's XDG_STATE_HOME and HOME. It gives 1, with
# cybrid's words on stderr, when cybrid gives no list, or a list that lacks a
# place by name or holds a line of another form, and then it leaves
# cybri_places as it was. It acts by its own tests, so that a caller can
# test it in a condition, where err_exit does not act.
cybri_read_places() {
  local text line
  local -A got
  text=$("$1" places "$2") || return 1
  for line in ${(f)text}; do
    [[ $line == ?*$'\t'?* ]] || return 1
    got[${line%%$'\t'*}]=${line#*$'\t'}
  done
  (( ${+got[state]} && ${+got[jobs]} && ${+got[secrets]} && ${+got[socket]} )) || return 1
  cybri_places=("${(@kv)got}")
}

# cybri_names_hold <cybrid> <name>...: true if cybrid names takes each name
# as the name of an identity of the policy, by Rust's rules alone
# (If70c182): the form of model::ids's IdentityName, and not local, which
# stands for the host's own user. So the scripts hold no copy of the rules.
# cybrid's words on stderr name each name that it refuses, and why. The
# install calls it before a name goes into the policy or a key line, and the
# probe on the names of the record of the key lines.
cybri_names_hold() {
  local bin=$1
  shift
  $bin names "$@"
}

# cybri_client <verb> <arg>...: the install's client, cybri, on cybrid's
# socket, with no --socket (I2a15b32). cybri takes the socket's place by
# wire::socket's own rule, from XDG_STATE_HOME, which is the parent of the
# layout's socket dir here. So the shell holds no copy of the socket's name.
# cybrid's socket is in that dir too: the agent's plist sets the same
# XDG_STATE_HOME on macOS, and on Linux the install checks the place that
# cybrid gives in the user manager's environment (check_places).
cybri_client() {
  XDG_STATE_HOME=${cybri_socket_dir:h} $cybri_bin_dir/cybri "$@"
}

# cybri_file_recorded <file> <record>: true if the install's record of the
# file's sha256 is there, and false if it is not (I615d0ec). The script
# stops if the record names another file, because with it the script could
# miss a place, or take away a place that is not the install's: a checkout
# at the revision in the binaries' record is then the one to use. Each
# install records layout.zsh, and on macOS layout-macos.zsh too.
cybri_file_recorded() {
  local digest
  [[ -f $2 ]] || return 1
  digest=$(cybri_digest $1) || die "cannot read the sha256 of $1"
  [[ "$(<$2)" == $digest ]] ||
    die "this checkout's ${1:t} is not the install's: use a checkout at the revision in $cybri_binaries_record"
}
