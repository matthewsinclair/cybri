#!/usr/bin/env zsh
# layout-macos.zsh: the places of the spike's install on a macOS host, in
# hv's own account, where cybrid runs as a launchd agent and not as a user
# unit of systemd (ST1d6c2e2/977d). The spike's one macOS host is gyges.
# install.zsh, probe.zsh, and remove.zsh source it after layout.zsh. On a
# host whose uname is not Darwin it sets cybri_macos empty and does nothing
# more. On macOS it sets cybri_macos, and it puts the agent's places in the
# place of layout.zsh's unit. layout.zsh stays as it is, so that the record
# of an install on Linux, which holds layout.zsh's sha256, stays true. An
# install on macOS also records this file's sha256, and the remove stops if
# this checkout's file is not the install's. This file is only sourced: its
# first line names zsh so that tools read it as zsh.

cybri_macos=
cybri_os=$(uname -s)
[[ $cybri_os == Darwin ]] || return 0
cybri_macos=1

# The parents of the install's places that an account can lack, from the
# outside in: layout.zsh's, less the dirs of its systemd unit, because the
# agent's plist is in the data dir. This line comes before the unit's place
# changes below.
cybri_parent_dirs=(${cybri_parent_dirs:#${cybri_unit_file:h:h}*})

# cybrid's agent: its label, its plist and its two log files in the data
# dir, and its service in the account's user domain of launchd. The plist is
# not in the LaunchAgents dir of the account's Library: a plist there also
# loads at the next login at the screen, and macOS lists it as a background
# item. In the data dir, the remove takes it away with the rest.
cybri_unit=cybri.cybrid
cybri_unit_file=$cybri_data_dir/cybrid.plist
cybri_agent_out=$cybri_data_dir/cybrid.out
cybri_agent_err=$cybri_data_dir/cybrid.err
cybri_agent_domain=user/$(id -u)
cybri_agent=$cybri_agent_domain/$cybri_unit

# The PATH of cybrid and of each task: Homebrew's bin dir first, and then
# the system's dirs. The system's git is Apple's older git.
cybri_macos_path=/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin

# A task's HOME, an empty dir of the install's own, and the policy's
# template, which names it. gyges's policy has the project devbin alone, so
# the install makes no mirror of proof.
cybri_task_home=$cybri_data_dir/task-home
cybri_policy_template=$here/policy-gyges.json.in
cybri_projects=(devbin)

# The record of this file's sha256, beside the record of layout.zsh's.
cybri_macos_record=$cybri_config_dir/layout-macos.sha256

# True if the install's record of this file's sha256 is there. The script
# stops if the record names another file, as cybri_layout_recorded does for
# layout.zsh, whose form this copies because layout.zsh cannot change.
cybri_macos_recorded() {
  local digest
  [[ -f $cybri_macos_record ]] || return 1
  digest=$(cybri_digest $here/layout-macos.zsh)
  [[ "$(<$cybri_macos_record)" == $digest ]] ||
    die "this checkout's layout-macos.zsh is not the install's: use a checkout at the revision in $cybri_binaries_record"
}

# True if the agent's service is in the account's user domain, and false if
# launchctl says that the domain has no such service, with its exit 113.
# Any other answer of launchctl stops the script, with launchctl's words.
cybri_agent_loaded() {
  local rc=0 words
  words=$(launchctl print $cybri_agent 2>&1 >/dev/null) || rc=$?
  (( rc != 0 )) || return 0
  (( rc != 113 )) || return 1
  die "launchctl cannot read the service $cybri_agent (exit $rc): $words"
}

# True if launchd says that the agent's process runs. The probe's check
# reads it, and a launchctl that cannot read the service gives NOT there.
cybri_agent_running() {
  local text
  text=$(launchctl print $cybri_agent 2>/dev/null) || return 1
  [[ $text == *'state = running'* ]]
}

# The pid of the agent's cybrid, from launchctl print's line "pid = <n>", or
# nothing when launchd runs no process of the agent. A service that is not
# in the domain has no process, so launchctl's failure gives nothing too.
cybri_agent_pid() {
  local text
  text=$(launchctl print $cybri_agent 2>/dev/null) || return 0
  print -r -- $text | awk '$1 == "pid" && $2 == "=" { print $3; exit }'
}

# cybri_wait_gone <pid> <words>: waits up to 30 s until the process has
# gone, eg the cybrid that a bootout or a kickstart -k stops, and stops the
# script with the words if it still runs then.
cybri_wait_gone() {
  local deadline=$(( SECONDS + 30 ))
  while kill -0 $1 2>/dev/null; do
    (( SECONDS < deadline )) || die "$2 (pid $1) still runs 30 s after its stop"
    sleep 1
  done
}

# The agent's plist:
#   - cybrid serve with the policy file;
#   - a PATH, HOME, and LANG, and XDG_STATE_HOME, so that cybrid makes its
#     socket in the layout's place;
#   - RunAtLoad and KeepAlive, so that launchd starts cybrid, and starts it
#     again while the user domain lives;
#   - LimitLoadToSessionType Background, because the user domain of an ssh
#     login is a Background session, and launchd loads an agent with no
#     session type only into Aqua, the session of a login at the screen
#     (launchctl(1)). Without it, the bootstrap on gyges failed with
#     "Bootstrap failed: 5: Input/output error";
#   - ProcessType Interactive, so that launchd puts no limit on the CPU or
#     the I/O of cybrid and its jobs. With no ProcessType, launchd.plist(5)
#     says that launchd throttles both;
#   - its two log files;
#   - no AbandonProcessGroup, so that a stop of the agent ends cybrid's own
#     process group. Each job's cymgr runs in a session of its own and goes
#     on when cybrid stops (host::launch), so the remove ends each job
#     through the client first.
# Each value is a plain path or word (layout.zsh checks HOME), so no value
# needs an XML escape.
cybri_agent_plist() {
  print -r -- "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\">
<dict>
  <key>Label</key>
  <string>$cybri_unit</string>
  <key>ProgramArguments</key>
  <array>
    <string>$cybri_bin_dir/cybrid</string>
    <string>serve</string>
    <string>$cybri_policy</string>
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    <string>$cybri_macos_path</string>
    <key>HOME</key>
    <string>$HOME</string>
    <key>LANG</key>
    <string>en_GB.UTF-8</string>
    <key>XDG_STATE_HOME</key>
    <string>${cybri_socket_dir:h}</string>
  </dict>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>LimitLoadToSessionType</key>
  <string>Background</string>
  <key>ProcessType</key>
  <string>Interactive</string>
  <key>StandardOutPath</key>
  <string>$cybri_agent_out</string>
  <key>StandardErrorPath</key>
  <string>$cybri_agent_err</string>
</dict>
</plist>"
}

# The jobs that run, one id on each line: each job's dir in cybrid's state
# whose lock a cymgr holds open. cymgr holds its job's lock while it runs the
# job (job::run), lsof names each process that holds a file open, and the
# command of a cymgr starts with the word cymgr, because host::launch sets
# its argv[0]. So another process that opens the lock for a time, eg
# cybrid's own read of it, or Spotlight, is not a job. lsof -t prints only
# pids, so a line that is not a pid is lsof's own words. lsof's exit 1 with
# no pid and no words means that no process holds the file; any other
# answer stops the script, with lsof's words. The substitution turns
# err_exit off in its own subshell, so that lsof's exit 1 does not end that
# subshell before it prints the exit code.
cybri_running_jobs() {
  local dir text rc pid command
  local -a lines pids words
  for dir in $cybri_state_dir/jobs/*(N/); do
    [[ -e $dir/lock ]] || continue
    text=$(setopt no_err_exit; lsof -w -t -- $dir/lock 2>&1; print -r -- "rc=$?")
    lines=(${(f)text})
    rc=${lines[-1]#rc=}
    pids=(${(M)lines[1,-2]:#<->})
    words=(${lines[1,-2]:#<->})
    (( rc == 1 && ! ${#pids} && ! ${#words} )) && continue
    (( rc == 0 && ! ${#words} )) || die "lsof cannot read $dir/lock (exit $rc): ${(j: :)words}"
    for pid in $pids; do
      command=$(ps -o command= -p $pid 2>/dev/null) || continue
      if [[ ${command%% *} == cymgr ]]; then
        print -r -- ${dir:t}
        break
      fi
    done
  done
}
