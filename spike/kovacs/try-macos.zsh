#!/usr/bin/env zsh
# try-macos.zsh: the test of the macOS branch of the bring-up scripts, for a
# run on a Mac, eg rhadamanth (ST1d6c2e2/977d, AT-977dbfe3.1, which covers
# AC-977dbfe3.1). Some of its cases also back rows of the host bank
# (ST1d6c2e2/81f8) that cover AC-81f8306a.30, and each such case names its
# row, AT-81f8306a.<n>, in a comment.
#
# Each case runs this checkout's scripts in a fake checkout of its own, as
# an account with a home of its own, under a temp root in this checkout's
# tmp/, which git ignores. Run it from a worktree in a seat's scratch. The
# scripts run with zsh -f, and get stubs of uname, which says Darwin, of
# launchctl, and of systemctl and journalctl, which log each call and fail.
# The fake checkout has a copied build of three stubs, with its
# copied-build.sha256: the stub cybri answers facts while the stub launchctl
# holds the agent, and its cancel ends a job 2 s later, and the stub cybrid
# answers the install's cases and the query of the jobs that run. A fake
# cybrid is a process whose pid the stub launchctl gives, and which a
# bootout or a kickstart ends 4 s later, as launchd does. A job that runs is
# a process named cymgr that holds a flock on the job's lock, and the stub dir
# holds its pid, by which the stub cybrid lists it. The GNU tools of the scripts
# come first on their PATH, from Homebrew's gnubin dirs, as on gyges.
# plutil, perl, ps, git, ssh-keygen, and id are the Mac's own. Two cases also
# run this checkout's own release build, which bin/devbin build makes:
# real_policy runs cybrid and cybri on gyges's filled policy, and real_cases
# runs the first form's dry run with the three binaries. Each fails if a
# binary that it runs is not there, or is older than a source file that its
# build read.
#
# Usage: zsh spike/kovacs/try-macos.zsh [--reds]
#   Each case must pass on this checkout's scripts. With --reds, the cases
#   run first. Then each plant goes into a copy of the scripts, and each case
#   that the plant names must fail on that copy, with the plant's own text
#   in the case's log.
emulate -R zsh
setopt err_exit pipe_fail no_unset
zmodload -F zsh/stat b:zstat
zmodload zsh/system

here=${0:A:h}
checkout=${here:h:h}
gnubin=(/opt/homebrew/opt/coreutils/libexec/gnubin /opt/homebrew/opt/gnu-tar/libexec/gnubin)
script_path=${(j.:.)gnubin}:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin
real=$checkout/native/rust/target/release
uid=$(id -u)

usage() {
  print -r -- "usage: zsh spike/kovacs/try-macos.zsh [--reds]" >&2
  exit 2
}
reds=()
zparseopts -D -F -- -reds=reds || usage
(( $# == 0 )) || usage
[[ $(uname -s) == Darwin ]] || {
  print -r -- "try-macos: this test runs on macOS" >&2
  exit 2
}
for dir in $gnubin; do
  [[ -d $dir ]] || {
    print -r -- "try-macos: no $dir: Homebrew's coreutils and gnu-tar give it" >&2
    exit 2
  }
done

# The temp root is in this checkout's tmp/, and not in TMPDIR, which other
# sessions of the account can share. The traps of traps.zsh take the root
# away when the test ends, also on a signal, and stop each process that the
# test started and that still runs, by the pid files in pids/. The cleanup
# acts only in the test's own process, and not in a subshell, where each
# case runs. macOS's chmod reads a -- after its mode as a file, so this
# chmod has no --.
mkdir -p $checkout/tmp
root=$(mktemp -d "$checkout/tmp/try-macos.XXXXXXXX")
pids=$root/pids
mkdir -p $pids
# A second root with a short path, for the home of the case that runs the
# real cybrid's places through the install: the real cybrid refuses a socket
# path of more than 103 bytes, macOS's limit, and a home in this checkout's
# tmp/ gives a longer one. mktemp makes it new, and at mode 0700.
short=$(mktemp -d /tmp/cybri-try.XXXXXX)
clean_root() {
  local file
  for file in $pids/*(N); do
    kill ${file:t} 2>/dev/null || true # it can have ended already
  done
  chmod -R u+rwX "${root:?}" "${short:?}" 2>/dev/null || true # a dir with no write, read, or search bit
  rm -rf -- "${root:?}" "${short:?}"
}
cybri_cleanup=clean_root
source $here/traps.zsh
print -r -- "try-macos: the temp root is $root"

# The keys of the test, made here in the temp root, so that no key's text is
# in any file of the tree: core's, for the install's key line, hv's and
# hv2's, for the approver's line, the owner's, for the line that each fake
# home's authorized_keys holds first, and an ecdsa key, of a type that the
# install refuses for an identity and cybrid's reader for the approver.
ssh-keygen -q -t ed25519 -N '' -C cybri:core -f $root/core
ssh-keygen -q -t ed25519 -N '' -C cybri-approver:hv -f $root/hv
ssh-keygen -q -t ed25519 -N '' -C cybri-approver:hv2 -f $root/hv2
ssh-keygen -q -t ed25519 -N '' -C owner@host -f $root/owner
ssh-keygen -q -t ecdsa -N '' -C cybri:ecdsa -f $root/ecdsa
owner_line=$(<$root/owner.pub)

# The stubs on the scripts' PATH.
stubs=$root/stubs
mkdir -p $stubs $root/build
print -r -- '#!/bin/sh
case "${1:-}" in
  -s | "") echo Darwin ;;
  *) exec /usr/bin/uname "$@" ;;
esac' >$stubs/uname
for tool in systemctl journalctl; do
  print -r -- "#!/bin/sh
printf '%s\n' \"$tool \$*\" >>\"\$STUB_DIR/log\"
exit 1" >$stubs/$tool
done
# The Linux case's stubs (case linux_service_signs), first on its PATH:
# uname says Linux, as the stub above says Darwin, and
# systemctl writes each call to the log. While the stub dir holds
# unit-error it fails with exit 1 and words on stderr, as systemctl does when
# it cannot reach the user manager. Else, for is-active, it gives exit 0 while
# the stub dir holds unit-active, exit 3 while it holds unit-inactive, as for
# a unit that is not active, and else exit 4, as systemd 259 does for a unit
# that is not there (Ibbd3a2e). LoadState is loaded while one of those two
# files is there, and else the word of the file load-state, or not-found.
stubs_linux=$root/stubs-linux
mkdir -p $stubs_linux
print -r -- '#!/bin/sh
printf "%s\n" "systemctl $*" >>"$STUB_DIR/log"
if [ -e "$STUB_DIR/unit-error" ]; then
  echo "Failed to connect to bus: No medium found" >&2
  exit 1
fi
case "$*" in
  "--user is-active --quiet cybrid.service")
    [ -e "$STUB_DIR/unit-active" ] && exit 0
    [ -e "$STUB_DIR/unit-inactive" ] && exit 3
    exit 4 ;;
  "--user show -P LoadState cybrid.service")
    if [ -e "$STUB_DIR/unit-active" ] || [ -e "$STUB_DIR/unit-inactive" ]; then
      echo loaded
    else
      cat "$STUB_DIR/load-state" 2>/dev/null || echo not-found
    fi
    exit 0 ;;
esac
exit 3' >$stubs_linux/systemctl
print -r -- '#!/bin/sh
case "${1:-}" in
  -s | "") echo Linux ;;
  *) exec /usr/bin/uname "$@" ;;
esac' >$stubs_linux/uname
chmod 0755 $stubs_linux/uname
chmod 0755 $stubs_linux/systemctl
# lock-taken <lock file>: exit 0 if a process holds an exclusive flock on
# the file, so that a shared flock would block, and exit 1 if not, or if
# perl cannot open the file. It looks by flock(2), as cymgr takes the lock
# (job::run). It is the one copy of the look: the stub launchctl calls it by
# TRY_LOCK_TAKEN, and the cases call it by lock_taken.
lock_probe=$root/lock-taken
print -r -- '#!/bin/sh
exec perl -MFcntl=:flock -e "open(my \$f, q(<), \$ARGV[0]) or exit 1; exit(flock(\$f, LOCK_SH | LOCK_NB) ? 1 : 0)" -- "$1"' >$lock_probe
chmod 0755 $lock_probe
# launchctl writes each call to the log. Its state is the file launchd in
# the stub dir, which holds the plist's path while the agent is in the user
# domain, and the file serve-pid, which holds the pid of the fake cybrid.
# bootstrap refuses an agent that is there and a plist that plutil does not
# read. bootout writes a line to the log for each job whose lock a process
# holds at that time, and ends the fake cybrid 4 s later, unless the stub
# dir holds serve-stays. print gives the agent's state and the fake
# cybrid's pid while the agent is there, and exit 113 for a service that is
# not there. kickstart -k ends the fake cybrid 4 s later, and starts a new
# one.
print -r -- '#!/bin/sh
printf "%s\n" "launchctl $*" >>"$STUB_DIR/log"
state=$STUB_DIR/launchd
serve=$STUB_DIR/serve-pid
# end_later <pid>: launchd ends the old cybrid after launchctl returns, so
# the stub ends it 4 s later, in the background, and a script must wait for
# it. The kill can find it ended already.
end_later() {
  (sleep 4; kill "$1" 2>/dev/null) >/dev/null 2>&1 </dev/null &
}
case "$1" in
  bootstrap)
    [ ! -e "$state" ] || exit 37
    plutil -lint -s "$3" || exit 5
    # The user domain of an ssh login is a Background session, and launchd
    # refuses an agent of another session type there, as it did on gyges.
    if [ "$(plutil -extract LimitLoadToSessionType raw -o - "$3" 2>/dev/null)" != Background ]; then
      echo "Bootstrap failed: 5: Input/output error" >&2
      exit 5
    fi
    printf "%s\n" "$3" >"$state"
    ;;
  bootout)
    [ -e "$state" ] || exit 113
    for lock in "$HOME"/.local/share/cybri/state/jobs/*/lock; do
      [ -e "$lock" ] || continue
      if "${TRY_LOCK_TAKEN:?the stub launchctl needs TRY_LOCK_TAKEN}" "$lock"; then
        printf "%s\n" "bootout while a job runs: $lock" >>"$STUB_DIR/log"
      fi
    done
    if [ -e "$serve" ]; then
      [ -e "$STUB_DIR/serve-stays" ] || end_later "$(cat "$serve")"
      rm -f "$serve"
    fi
    rm -f "$state"
    ;;
  print)
    case "$2" in
      */cybri.cybrid)
        [ -e "$state" ] || exit 113
        printf "%s\n" "$2 = {" "	state = running"
        [ ! -e "$serve" ] || printf "%s\n" "	pid = $(cat "$serve")"
        printf "%s\n" "	last exit code = (never exited)" "}"
        ;;
      user/*) ;;
      *) exit 113 ;;
    esac
    ;;
  kickstart)
    [ -e "$state" ] || exit 113
    if [ -e "$serve" ]; then
      end_later "$(cat "$serve")"
      zsh -fc "exec -a cybrid sleep 90" </dev/null >/dev/null 2>&1 &
      printf "%s\n" "$!" >"$serve"
      : >"$TRY_PIDS/$!"
    fi
    ;;
esac
exit 0' >$stubs/launchctl
chmod 0755 $stubs/*

# The build of three stubs. cybri writes each call to the log, with the
# XDG_STATE_HOME that it gets, from which the real cybri takes the socket's
# place when no --socket comes. It answers facts, unless the stub dir holds
# facts-fails, and takes a cancel, while the stub launchctl holds the
# agent. Its cancel of a job ends the process that holds the job's lock 2 s
# later, unless the stub dir holds cancel-keeps.
print -r -- '#!/bin/sh
printf "%s\n" "cybri XDG_STATE_HOME=${XDG_STATE_HOME:-} $*" >>"$STUB_DIR/log"
[ -e "$STUB_DIR/launchd" ] || exit 4
case "$1" in
  facts)
    [ ! -e "$STUB_DIR/facts-fails" ] || exit 4
    ;;
  cancel)
    if [ -e "$STUB_DIR/holder.$2" ] && [ ! -e "$STUB_DIR/cancel-keeps" ]; then
      holder=$(cat "$STUB_DIR/holder.$2")
      # cymgr ends after the cancel returns, so the stub ends the holder 2 s
      # later, in the background, and a script must wait for it. The kill
      # can find it ended already.
      (sleep 2; kill "$holder" 2>/dev/null) >/dev/null 2>&1 </dev/null &
    fi
    ;;
esac
exit 0' >$root/build/cybri
# cybrid answers cases: it keeps the policy that it reads on its stdin in
# cases-policy of the stub dir, writes the call to the log with its own path,
# and says that each case holds, with the line of cases_line, unless the stub
# dir holds cases-miss, when it gives a miss and exit 1, or cases-unread,
# when it gives exit 2, as cybrid does for a file that it cannot read. It
# answers running with each job whose holder in the stub dir is alive, as
# cybrid lists each job whose lock a cymgr holds, and writes the call to the
# log. With no policy file it gives exit 1, as cybrid's reader does, and
# with running-unknown in the stub dir exit 2, as a cybrid that does not
# know the mode, eg an older install's binary. It answers places as cybrid
# does: the policy's state dir, its jobs, its secrets, and the socket by
# wire::socket's rule from XDG_STATE_HOME and HOME, and writes the call to
# the log with its XDG_STATE_HOME. The files places-secrets and
# places-socket in the stub dir give another place for the secrets or the
# socket, and places-fails gives exit 1. It answers names as cybrid names
# does: it refuses each name that the stub dir's names-refused holds on a
# line, with one line on stderr for each and exit 1, and writes the call to
# the log. With names-unknown in the stub dir it gives exit 2, as a cybrid
# that does not know the mode.
cases_line="1 of 1 cases hold, read for macos"
print -r -- '#!/bin/sh
case "${1:-}" in
  cases)
    cat >"$STUB_DIR/cases-policy"
    printf "%s\n" "cybrid cases $0" >>"$STUB_DIR/log"
    if [ -e "$STUB_DIR/cases-unread" ]; then
      echo "cybrid cases: the stub cannot read its cases" >&2
      exit 2
    fi
    if [ -e "$STUB_DIR/cases-miss" ]; then
      echo "miss: the identity runs test bats on one file: want placed, got refused"
      echo "0 of 1 cases hold, read for macos"
      exit 1
    fi
    echo "ok: the identity runs test bats on one file"
    echo "'$cases_line'"
    ;;
  running)
    printf "%s\n" "cybrid running $2" >>"$STUB_DIR/log"
    if [ -e "$STUB_DIR/running-unknown" ]; then
      echo "cybrid: the stub, as an older cybrid, has no mode running" >&2
      exit 2
    fi
    if [ ! -f "$2" ]; then
      echo "cybrid running: the stub cannot read the policy file $2" >&2
      exit 1
    fi
    for holder in "$STUB_DIR"/holder.*; do
      [ -e "$holder" ] || continue
      if kill -0 "$(cat "$holder")" 2>/dev/null; then
        echo "${holder##*/holder.}"
      fi
    done
    ;;
  places)
    printf "%s\n" "cybrid places XDG_STATE_HOME=${XDG_STATE_HOME:-} $2" >>"$STUB_DIR/log"
    if [ -e "$STUB_DIR/places-fails" ]; then
      echo "cybrid places: the stub cannot read the policy file $2" >&2
      exit 1
    fi
    state=$(sed -n "s/^ *\"state_dir\": *\"\([^\"]*\)\".*/\1/p" "$2")
    if [ -z "$state" ]; then
      echo "cybrid places: the stub finds no state_dir in $2" >&2
      exit 1
    fi
    secrets=$state/secrets
    [ ! -f "$STUB_DIR/places-secrets" ] || secrets=$(cat "$STUB_DIR/places-secrets")
    case "${XDG_STATE_HOME:-}" in
      /*) socket=$XDG_STATE_HOME/cybri/cybrid.sock ;;
      *) socket=$HOME/.local/state/cybri/cybrid.sock ;;
    esac
    [ ! -f "$STUB_DIR/places-socket" ] || socket=$(cat "$STUB_DIR/places-socket")
    printf "state\t%s\njobs\t%s\nsecrets\t%s\nsocket\t%s\n" "$state" "$state/jobs" "$secrets" "$socket"
    ;;
  names)
    shift
    printf "%s\n" "cybrid names $*" >>"$STUB_DIR/log"
    if [ -e "$STUB_DIR/names-unknown" ]; then
      echo "cybrid: the stub, as an older cybrid, has no mode names" >&2
      exit 2
    fi
    refused=0
    for name in "$@"; do
      if [ -f "$STUB_DIR/names-refused" ] && grep -qxF -- "$name" "$STUB_DIR/names-refused"; then
        echo "cybrid names: \"$name\": the stub refuses it" >&2
        refused=1
      fi
    done
    exit $refused
    ;;
esac
exit 0' >$root/build/cybrid
print -r -- "#!/bin/sh
exit 0" >$root/build/cywkr
chmod 0755 $root/build/*

# plant <file> <old text> <new text>: changes the one line of the file that
# holds the old text.
plant() {
  local file=$1 old=$2 new=$3 count
  count=$(grep -cF -- "$old" $file || true) # grep -c exits 1 for a count of 0
  (( count == 1 )) || {
    print -r -- "try-macos: the plant's text is on $count lines of $file, not on one: $old" >&2
    exit 1
  }
  cp $file $file.before
  OLD=$old NEW=$new perl -pi -e 's/\Q$ENV{OLD}\E/$ENV{NEW}/' $file
  ! cmp -s $file $file.before || {
    print -r -- "try-macos: the plant changed nothing in $file" >&2
    exit 1
  }
  rm $file.before
}

# scripts_call <scripts dir> <function> <argument>...: runs one function of
# the layout files of the scripts dir (load.zsh), as a script of the dir runs
# it: under zsh -f, with the scripts' options, and with who and here set.
scripts_call() {
  zsh -f -c '
    emulate -R zsh
    setopt err_exit pipe_fail no_unset
    who=try-macos here=$1
    source $here/load.zsh
    shift
    "$@"
  ' zsh "$@"
}

# copied_record <checkout> [<tree>]: writes the copied build's record of
# the fake checkout by the writer of the scripts under test
# (cybri_copied_record, layout-added.zsh), for the id of its native/rust
# tree, or the tree given, with each stub binary's sha256. The stubs have no
# dep-info files, so the writer gets the tree. So a plant that makes the
# writer and the reader disagree fails the install.
copied_record() {
  local tree=${2-}
  [[ -n $tree ]] || tree=$(git -C $1 rev-parse HEAD:native/rust)
  scripts_call $scripts cybri_copied_record $1/native/rust/target/release $tree
}

# make_checkout <scripts dir> <dir>: a clean checkout of the scripts and of
# stub files of the Rust tree, with the copied build of three stubs and its
# record.
make_checkout() {
  local from=$1 dir=$2 name
  mkdir -p $dir/spike $dir/native/rust/target/release
  cp -R $from $dir/spike/kovacs
  print -r -- "native/rust/target/" >$dir/.gitignore
  print -r -- "[workspace]" >$dir/native/rust/Cargo.toml
  for name in cybri cybrid cywkr cybrisvcs; do
    mkdir -p $dir/native/rust/crates/$name/src
    print -r -- "// $name" >$dir/native/rust/crates/$name/src/lib.rs
  done
  (
    export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
    git -C $dir init --quiet --initial-branch=main
    git -C $dir add --all
    git -C $dir -c user.name=try -c user.email=try@cybri.invalid commit --quiet --message checkout
  )
  cp $root/build/cybri $root/build/cybrid $root/build/cywkr $dir/native/rust/target/release/
  copied_record $dir
}

# new_home <case>: a new dir for this run of the case, with a home of its
# own that holds one key line of the owner in authorized_keys and the dirs
# of a desktop account, its Library's empty LaunchAgents dir too, and a
# fake checkout of the scripts under test. Each run gets a dir of its own,
# so that a run on a plant never reads what an earlier run of the case left.
new_home() {
  dir=$(mktemp -d "$root/$1.XXXXXX")
  home=$dir/home stub=$dir/stub steps=0 out=
  fake=$dir/checkout
  mkdir -p $home/.ssh $home/.config $home/.local/{bin,share,state} $home/Library/LaunchAgents $stub
  chmod 0700 $home/.ssh
  print -r -- $owner_line >$home/.ssh/authorized_keys
  chmod 0600 $home/.ssh/authorized_keys
  make_checkout $scripts $fake
}

# script <name> <arg>...: runs the fake checkout's <name>.zsh as the case's
# account, with zsh -f, and with its output in the case's dir.
script() {
  local name=$1
  shift
  steps=$(( steps + 1 ))
  out=$dir/$steps.$name.out
  HOME=$home STUB_DIR=$stub TRY_PIDS=$pids TRY_LOCK_TAKEN=$lock_probe PATH=$stubs:$script_path LC_ALL=en_GB.UTF-8 \
    zsh -f $fake/spike/kovacs/$name.zsh "$@" >$out 2>&1 </dev/null
}
install_core() {
  script install --from 10.0.0.1 --key core=$root/core.pub
}
install_hv() {
  script install --from 10.0.0.1 --key core=$root/core.pub --approver hv=$root/hv.pub
}

# linux_call <function> <arg>...: runs one function of the fake checkout's
# layout files as on Linux, as the case's account, as scripts_call does: the
# Linux stubs come first on the PATH, and their uname says Linux, so
# load.zsh sources each file in its order and layout-macos.zsh takes no
# macOS branch. Its output goes to the case's dir, as script's does.
linux_call() {
  steps=$(( steps + 1 ))
  out=$dir/$steps.linux.out
  HOME=$home STUB_DIR=$stub PATH=$stubs_linux:$script_path LC_ALL=en_GB.UTF-8 zsh -f -c '
    emulate -R zsh
    setopt err_exit pipe_fail no_unset
    who=try-macos here=$1
    source $here/load.zsh
    [[ -z $cybri_macos ]] || { print -r -- "linux_call: the layout took the macOS branch" >&2; exit 2 }
    shift
    "$@"
  ' zsh $fake/spike/kovacs "$@" >$out 2>&1 </dev/null
}

# pub_of <public key file>: the type and the base64 of the key, which the
# install writes into the policy for an approver (hv's decision 94).
pub_of() {
  cut -d ' ' -f 1,2 "$1"
}

# key_line <name> <public key file> <mark>: the exact key line that the
# case's install gives the name, with the address of install_core, the
# case's home, and the comment <mark>:<name>, which is cybri for an identity
# and cybri-approver for the approver.
key_line() {
  print -r -- "restrict,from=\"10.0.0.1\",command=\"$home/.local/bin/cybrid bridge --identity $1\" $(pub_of $2) $3:$1"
}

# must <what> <command>...: the command must pass. refused <what>
# <command>...: the command must fail. Else the case stops, with the last
# script's output and the end of the stub's log.
show_out() {
  [[ -z $out || ! -f $out ]] || sed 's/^/       | /' $out
  [[ ! -f $stub/log ]] || tail -n 8 $stub/log | sed 's/^/       log | /'
}
must() {
  local what=$1
  shift
  if "$@"; then
    print -r -- "  ok   $what"
  else
    print -r -- "  NOT  $what"
    show_out
    exit 1
  fi
}
refused() {
  local what=$1
  shift
  if "$@"; then
    print -r -- "  NOT  $what"
    show_out
    exit 1
  fi
  print -r -- "  ok   $what"
}

# Reads of the home, the plist, the policy, the log, and the output.
listing() {
  (cd $home && find . -mindepth 1 | LC_ALL=C sort)
}
snapshot() {
  listing >$dir/$1.list
  cp $home/.ssh/authorized_keys $dir/$1.keys
}
same_listing() {
  diff -- $dir/$1.list <(listing)
}
same_keys() {
  cmp -- $dir/$1.keys $home/.ssh/authorized_keys
}
# snapshot_all <name>: a snapshot, and a copy of the policy. unchanged
# <name>: the home's places, authorized_keys, and the policy are as they
# were at that snapshot.
snapshot_all() {
  snapshot $1
  cp $home/.config/cybri/policy.json $dir/$1.policy
}
unchanged() {
  same_listing $1 && same_keys $1 && cmp -s -- $dir/$1.policy $home/.config/cybri/policy.json
}
has_entries() {
  local -a entries
  entries=($1/*(DN))
  (( ${#entries} ))
}
plist=
plist_is() {
  [[ "$(plutil -extract $1 raw -o - $plist)" == "$2" ]]
}
plist_lacks() {
  plutil -lint -s $plist >/dev/null || return 1
  ! plutil -extract $1 raw -o - $plist >/dev/null 2>&1
}
policy_is() {
  [[ "$(jq -r $1 $home/.config/cybri/policy.json)" == "$2" ]]
}
# empty_dir <dir>: true if <dir> is a plain directory that holds no file.
empty_dir() {
  local -a files
  [[ -d $1 && ! -L $1 ]] || return 1
  files=($1/*(DN))
  (( ${#files} == 0 ))
}
# mode_is <mode> <path>: the permission bits of <path>, which is no link,
# are <mode>, in octal.
mode_is() {
  local -a mode
  zstat -A mode -L -o +mode -- $2 || return 1
  [[ ${mode[1]: -${#1}} == $1 ]]
}
# secrets_made: the secrets' directory is a plain directory, empty, at mode
# 0700.
secrets_made() {
  local secrets=$home/.local/share/cybri/state/secrets
  empty_dir $secrets && mode_is 700 $secrets
}
log_has() {
  [[ -f $stub/log ]] && grep -qF -- "$1" $stub/log
}
# last_cases_is <binary>: the log's last call of cybrid cases is the one of
# <binary>.
last_cases_is() {
  [[ -f $stub/log ]] && [[ "$(grep -F -- 'cybrid cases ' $stub/log | tail -n 1)" == "cybrid cases $1" ]]
}
# log_before <a> <b>: the log's first line with a comes before its first
# line with b.
log_before() {
  local a b
  a=$(grep -n -m 1 -F -- "$1" $stub/log | cut -d : -f 1)
  b=$(grep -n -m 1 -F -- "$2" $stub/log | cut -d : -f 1)
  [[ -n $a && -n $b ]] && (( a < b ))
}
out_has() {
  grep -qF -- "$1" $out
}
agent_held() {
  [[ -e $stub/launchd ]]
}
digest_is() {
  [[ "$(<$1)" == "$(sha256sum -- $2 | cut -d ' ' -f 1)" ]]
}
# gone <pid>: the process has ended. Its pid file goes, so that the cleanup
# never signals a pid that macOS has given to another process since.
gone() {
  if kill -0 $1 2>/dev/null; then
    return 1
  fi
  rm -f -- $pids/$1
}

# lock_taken <lock file>: true if a process holds an exclusive flock on the
# file, so that a shared flock would block. It is the case's own look, by
# lock-taken (above), apart from the scripts' helper.
lock_taken() {
  $lock_probe $1
}

# start_job <id>: a job that runs, as cybrid's state shows it: a process
# named cymgr that holds an exclusive flock on the job's lock, as cymgr does
# (job::run). perl takes the flock on a file that it keeps open through the
# exec, and the exec names the process cymgr. The stub cybri's cancel ends
# it.
start_job() {
  local jobdir=$home/.local/share/cybri/state/jobs/$1 pid deadline
  mkdir -p $jobdir
  : >$jobdir/lock
  perl -MFcntl=:flock -e '
    $^F = 255;
    open(my $f, ">>", $ARGV[0]) or die "open: $!";
    flock($f, LOCK_EX) or die "flock: $!";
    exec { "sleep" } "cymgr", "90";
  ' -- $jobdir/lock </dev/null >/dev/null 2>&1 &
  pid=$!
  : >$pids/$pid
  print -r -- $pid >$stub/holder.$1
  deadline=$(( SECONDS + 5 ))
  until lock_taken $jobdir/lock; do
    (( SECONDS < deadline )) || return 1
    sleep 0.1
  done
}
holder_gone() {
  gone "$(<$stub/holder.$1)"
}
# end_job <id>: ends the job's process by hand, and waits until it is gone.
end_job() {
  local deadline=$(( SECONDS + 5 ))
  kill "$(<$stub/holder.$1)" 2>/dev/null || true # it can have ended already
  until holder_gone $1; do
    (( SECONDS < deadline )) || return 1
    sleep 0.1
  done
}

# start_serve: a fake cybrid of the agent, whose pid the stub launchctl
# gives. It prints the pid.
start_serve() {
  local pid
  zsh -fc 'exec -a cybrid sleep 90' </dev/null >/dev/null 2>&1 &
  pid=$!
  : >$pids/$pid
  print -r -- $pid >$stub/serve-pid
  print -r -- $pid
}

# The cases. Each one runs in a subshell of its own.

# AT-977dbfe3.1, and AT-81f8306a.75 for its checks of the host bank's parts
# (AC-81f8306a.30).
case_install() {
  new_home install
  must "the install passes on macOS" install_core
  plist=$home/.local/share/cybri/cybrid.plist
  must "the agent's plist is in the install's data dir" test -f $plist
  refused "the account's LaunchAgents dir holds a file" has_entries $home/Library/LaunchAgents
  must "plutil reads the plist" plutil -lint -s $plist
  must "the plist's label is cybri.cybrid" plist_is Label cybri.cybrid
  must "the plist runs three words" plist_is ProgramArguments 3
  must "the plist runs the bin dir's cybrid" plist_is ProgramArguments.0 $home/.local/bin/cybrid
  must "the plist runs it as serve" plist_is ProgramArguments.1 serve
  must "the plist runs it with the policy file" plist_is ProgramArguments.2 $home/.config/cybri/policy.json
  must "the plist's ProcessType is Interactive" plist_is ProcessType Interactive
  must "the plist sets no AbandonProcessGroup" plist_lacks AbandonProcessGroup
  must "the plist's RunAtLoad is true" plist_is RunAtLoad true
  must "the plist's KeepAlive is true" plist_is KeepAlive true
  must "the plist's session type is Background" plist_is LimitLoadToSessionType Background
  must "the plist's PATH puts Homebrew's bin dir first" plist_is EnvironmentVariables.PATH /opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin
  must "the plist's HOME is the account's" plist_is EnvironmentVariables.HOME $home
  must "the plist's XDG_STATE_HOME puts the socket in the layout's place" plist_is EnvironmentVariables.XDG_STATE_HOME $home/.local/state
  must "the plist's logs are in the data dir" plist_is StandardErrorPath $home/.local/share/cybri/cybrid.err
  must "launchctl bootstraps the plist into the account's user domain" \
    log_has "launchctl bootstrap user/$uid $plist"
  refused "the install calls systemctl" log_has "systemctl"
  refused "the install calls journalctl" log_has "journalctl"
  must "the policy is gyges's" policy_is .host gyges
  must "the policy names no jobs_run_in" policy_is '.jobs_run_in // "none"' none
  must "the policy gives a task the task's HOME" policy_is .projects.devbin.env.HOME $home/.local/share/cybri/task-home
  must "the policy gives a task Homebrew's bin dir first" policy_is .projects.devbin.env.PATH /opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin
  must "the policy's verb is test bats" policy_is '.projects.devbin.verbs | keys | join(",")' "test bats"
  must "the policy's lane bats takes 4 jobs at once" policy_is .lanes.bats.jobs_at_once 4
  must "the policy's lane bats has no memory limit, because macOS has no cgroups" policy_is .lanes.bats.memory_max_bytes null
  must "the policy puts devbin's jobs in the lane bats" policy_is .projects.devbin.lane bats
  must "the policy gives each job 4 tasks at once" policy_is .rules.tasks_at_once 4
  must "the policy names no approver, with no --approver" policy_is .approver null
  must "the policy gives core the ceiling build" policy_is .identities.core.ceiling build
  must "the task's HOME is a dir" test -d $home/.local/share/cybri/task-home
  must "the install makes the secrets' directory, empty, at mode 0700" secrets_made
  must "devbin's mirror is a bare repository" test -f $home/.local/share/cybri/repos/devbin.git/HEAD
  refused "the install makes a mirror of proof" test -e $home/.local/share/cybri/repos/proof.git
  must "authorized_keys holds the key line of core" \
    grep -qxF -- "$(key_line core $root/core.pub cybri)" $home/.ssh/authorized_keys
  must "the record of layout-macos.zsh holds its sha256" digest_is $home/.config/cybri/layout-macos.sha256 $fake/spike/kovacs/layout-macos.zsh
  must "the record of layout.zsh holds its sha256" digest_is $home/.config/cybri/layout.sha256 $fake/spike/kovacs/layout.zsh
}

# AT-977dbfe3.1, and AT-81f8306a.76 for its checks of the host bank's parts
# (AC-81f8306a.30). AT-81f8306a.180 for the jobs that run, which the probe
# takes from cybrid running.
case_probe() {
  new_home probe
  must "the install passes on macOS" install_core
  must "the probe passes" script probe
  must "the probe checks the agent's ProcessType" out_has "ok   the agent's ProcessType is Interactive"
  must "the probe checks the agent's session type" out_has "ok   the agent's session type is Background"
  must "the probe checks that the plist sets no AbandonProcessGroup" out_has "ok   the agent's plist sets no AbandonProcessGroup"
  must "the probe checks the agent's service" out_has "ok   launchd says that the agent's process runs"
  must "the probe names the jobs that run" out_has "jobs that run: 0"
  must "a job runs" start_job j-5
  must "the probe passes while the job runs" script probe
  must "the probe names the job that runs, from cybrid running" out_has "jobs that run: 1: j-5"
  : >$stub/running-unknown
  refused "the probe passes when cybrid cannot list the jobs that run" script probe
  must "it says NOT for cybrid's list of the jobs" out_has "NOT  cybrid lists the jobs that run"
  rm -- $stub/running-unknown
  refused "the probe calls systemctl" log_has "systemctl"
  must "the probe checks the secrets' directory" out_has "ok   the secrets' directory"
  must "the probe checks the whole policy, with core's grant and no approver" \
    out_has "ok   the policy is the install's fill of this checkout's template"
  OLD='"core": {"projects": ["devbin"], "ceiling": "build"' NEW='"core": {"projects": ["devbin"], "ceiling": "change"' \
    perl -pi -e 's/\Q$ENV{OLD}\E/$ENV{NEW}/' $home/.config/cybri/policy.json
  must "a hand edit gives core the ceiling change" policy_is .identities.core.ceiling change
  refused "the probe passes when core's grant is not the install's" script probe
  must "it says NOT for the policy" out_has "NOT  the policy is the install's fill of this checkout's template"
  must "it shows the line of the policy that differs" out_has "the policy differs from the fill: >"
  # With the job ended and the agent out of the user domain too, so that no
  # stop of cybri_running_jobs (a held lock, or the service) hides a probe
  # that asks a missing cybrid (plant 94).
  must "the job ends" end_job j-5
  rm -- $home/.local/bin/cybrid $stub/launchd
  refused "the probe passes with no cybrid in the bin dir" script probe
  must "it says NOT for the list of the jobs, which it cannot ask for" out_has "NOT  cybrid lists the jobs that run"
}

# AT-81f8306a.180 for the jobs that run, which the remove takes from cybrid
# running.
case_remove() {
  local serve
  new_home remove
  snapshot before
  must "the install passes on macOS" install_core
  must "a job runs" start_job j-1
  serve=$(start_serve)
  must "the remove passes" script remove
  must "the remove asks cybrid for the jobs that run, on the install's policy" \
    log_has "cybrid running $home/.config/cybri/policy.json"
  must "the remove cancels the job through the client, with the layout's XDG_STATE_HOME and no --socket" \
    log_has "cybri XDG_STATE_HOME=$home/.local/state cancel j-1"
  must "the cancel comes before the bootout" log_before "cancel j-1" "launchctl bootout"
  refused "a process holds a job's lock at the bootout" log_has "bootout while a job runs"
  must "the process of the job is gone" holder_gone j-1
  must "the fake cybrid has gone when the remove ends" gone $serve
  refused "the agent is in the user domain" agent_held
  refused "the remove calls systemctl" log_has "systemctl"
  must "authorized_keys is as it was, byte for byte" same_keys before
  must "no place of the install is left" same_listing before
}

case_remove_job_stays() {
  new_home stays
  must "the install passes on macOS" install_core
  must "a job runs" start_job j-2
  : >$stub/cancel-keeps
  refused "the remove passes while the job still runs" script remove
  must "the remove says that the job still runs" out_has "these jobs still run 60 s after their cancel"
  refused "the remove boots the agent out" log_has "launchctl bootout"
  must "the agent stays in the user domain" agent_held
  must "cybrid stays in the bin dir" test -x $home/.local/bin/cybrid
  must "the key line stays" grep -qF -- "cybri:core" $home/.ssh/authorized_keys
}

case_serve_stays() {
  new_home serve
  must "the install passes on macOS" install_core
  start_serve >/dev/null
  : >$stub/serve-stays
  refused "the remove passes while cybrid still runs" script remove
  must "the remove says that cybrid still runs" out_has "still runs 30 s after its stop"
  must "cybrid stays in the bin dir" test -x $home/.local/bin/cybrid
}

case_macos_record_refused() {
  new_home record
  must "the install passes on macOS" install_core
  print -r -- "# a line that is not the install's" >>$fake/spike/kovacs/layout-macos.zsh
  refused "the remove passes with a layout-macos.zsh that is not the install's" script remove
  must "the remove says that layout-macos.zsh is not the install's" out_has "layout-macos.zsh is not the install's"
  must "cybrid stays in the bin dir" test -x $home/.local/bin/cybrid
}

case_second_form() {
  new_home second
  must "the install passes on macOS" install_core
  print -r -- "# a new build" >>$fake/native/rust/target/release/cybrid
  copied_record $fake
  must "the second form puts the new binaries in place" script install --binaries
  must "the second form restarts the agent with kickstart" \
    log_has "launchctl kickstart -k user/$uid/cybri.cybrid"
  refused "the second form calls systemctl" log_has "systemctl"
  must "the bin dir's cybrid is the new build" cmp -s $fake/native/rust/target/release/cybrid $home/.local/bin/cybrid
}

case_second_form_waits() {
  local old
  new_home waits
  must "the install passes on macOS" install_core
  old=$(start_serve)
  print -r -- "# a new build" >>$fake/native/rust/target/release/cybrid
  copied_record $fake
  must "the second form passes" script install --binaries
  must "the old cybrid has gone when the second form ends" gone $old
}

case_second_form_not_loaded() {
  new_home unloaded
  must "the install passes on macOS" install_core
  cp $home/.local/bin/cybrid $dir/cybrid.before
  rm -f -- $stub/launchd
  print -r -- "# a new build" >>$fake/native/rust/target/release/cybrid
  copied_record $fake
  refused "the second form passes with no agent in the user domain" script install --binaries
  must "the second form says that the agent is not in the user domain" out_has "is not in the account's user domain"
  must "the bin dir's cybrid is the old build" cmp -s $dir/cybrid.before $home/.local/bin/cybrid
}

case_copied_refused() {
  new_home copied
  snapshot before
  print -r -- "# not the build of the record" >>$fake/native/rust/target/release/cybrid
  refused "the install passes with a binary that is not the copied build's" install_core
  must "the install says which binary is not the record's" out_has "cybrid is not the binary in"
  refused "the install bootstraps an agent" log_has "launchctl bootstrap"
  must "no place of the install is made" same_listing before
}

case_copied_tree_refused() {
  new_home tree
  snapshot before
  copied_record $fake 0000000000000000000000000000000000000000
  refused "the install passes with a record of another tree" install_core
  must "the install says that the tree is not the record's" out_has "not the tree 0000000000000000000000000000000000000000"
  must "no place of the install is made" same_listing before
}

case_loaded_refused() {
  new_home loaded
  snapshot before
  print -r -- "/elsewhere/cybrid.plist" >$stub/launchd
  refused "the install passes while the user domain holds the agent" install_core
  must "the install says that the user domain holds the agent" out_has "holds the service cybri.cybrid already"
  must "no place of the install is made" same_listing before
}

case_agent_silent() {
  new_home silent
  : >$stub/facts-fails
  refused "the install passes while cybrid answers no facts" install_core
  must "the install says that cybrid does not answer facts" out_has "does not answer facts"
  must "the install shows launchctl's print of the agent" out_has "state = running"
  must "the install says that the agent stays until the remove" out_has "The agent stays in the user domain"
}

# real_fresh <name>...: each named binary of this checkout's release build is
# the build of the sources as they are (cybri_check_fresh, layout-added.zsh),
# so that no real case passes against an older build.
real_fresh() {
  local name
  for name in "$@"; do
    scripts_call $here cybri_check_fresh $real $name || return 1
  done
}

# The real build's cybrid reads gyges's filled policy, and its facts give
# the host gyges and the lane bats with a capacity of 4. The real cybrid
# places gives the socket's place for an XDG_STATE_HOME, and the real cybri
# finds the socket by the same XDG_STATE_HOME, with no --socket.
case_real_policy() {
  local state places sock pid deadline facts=
  new_home real
  must "this checkout has a release build of cybrid and cybri (bin/devbin build)" test -x $real/cybrid -a -x $real/cybri
  must "that build is the build of the sources as they are" real_fresh cybrid cybri
  must "the install passes on macOS" install_core
  state=$(mktemp -d "$root/s.XXXX")
  must "the real cybrid gives the install's places for gyges's policy" \
    eval 'places=$(HOME=$home XDG_STATE_HOME=$state $real/cybrid places $home/.config/cybri/policy.json)'
  sock=${${(M)${(f)places}:#socket$'\t'*}#socket$'\t'}
  must "the real cybrid places the socket in the XDG_STATE_HOME that it gets" eval '[[ $sock == $state/?* ]]'
  must "the socket's path is under macOS's limit of 104 bytes" test ${#sock} -lt 104
  HOME=$home XDG_STATE_HOME=$state PATH=$script_path \
    $real/cybrid serve $home/.config/cybri/policy.json >$dir/cybrid.log 2>&1 </dev/null &
  pid=$!
  : >$pids/$pid
  deadline=$(( SECONDS + 15 ))
  until facts=$(HOME=$home XDG_STATE_HOME=$state $real/cybri facts 2>/dev/null); do
    if (( SECONDS >= deadline )) || ! kill -0 $pid 2>/dev/null; then
      out=$dir/cybrid.log
      must "the real cybrid answers facts on gyges's policy" false
    fi
    sleep 0.2
  done
  kill $pid
  wait $pid || true # cybrid ends with the status of the signal
  rm -f -- $pids/$pid
  print -r -- $facts >$dir/facts.json
  out=$dir/facts.json
  must "the facts name the host gyges" test "$(jq -r .host $dir/facts.json)" = gyges
  must "the facts give the lane bats a capacity of 4" \
    test "$(jq -r '.lanes[] | select(.lane == "bats") | .capacity' $dir/facts.json)" = 4
}

# The approver (ST1d6c2e2/81f8, package 17), from the first form.
# AT-81f8306a.70 (AC-81f8306a.30).
case_approver_first() {
  new_home approver_first
  snapshot before
  refused "the first form passes with an approver of an identity's name" \
    script install --from 10.0.0.1 --key hv=$root/hv.pub --approver hv=$root/hv2.pub
  must "it says why" out_has "the approver hv is an identity's name too"
  refused "the first form passes with an approver of an identity's key" \
    script install --from 10.0.0.1 --key core=$root/core.pub --approver hv=$root/core.pub
  must "it says why" out_has "is an identity's key too"
  must "each refusal changes nothing" same_listing before
  must "the install passes on macOS with --approver" install_hv
  must "authorized_keys holds the approver's exact line" \
    grep -qxF -- "$(key_line hv $root/hv.pub cybri-approver)" $home/.ssh/authorized_keys
  must "the record of the key lines holds the approver's line" \
    grep -qxF -- "$(key_line hv $root/hv.pub cybri-approver)" $home/.config/cybri/key-lines
  must "the policy names the approver hv" policy_is .approver.identity hv
  must "the policy names the identity core alone" policy_is '.identities | keys | join(",")' core
  must "the probe passes" script probe
  must "the probe reads the record, with the approver's line" \
    out_has "ok   the install reads the record of the key lines, by its rules of a valid record"
  must "the probe checks the whole policy, with the approver" \
    out_has "ok   the policy is the install's fill of this checkout's template"
  must "the remove passes" script remove
  must "authorized_keys is as it was, byte for byte" same_keys before
  must "no place of the install is left" same_listing before
}

# The approver from the second form, which takes the address of the
# record's lines, keeps the approver at each later --policy, and refuses a
# second one. The second form also makes the secrets' directory when it is
# not there, as after an install that came before the host bank.
# AT-81f8306a.71 (AC-81f8306a.30).
case_approver_second() {
  new_home approver_second
  snapshot before
  must "the install passes on macOS" install_core
  must "the case takes the secrets' directory away, as before the host bank" \
    rmdir $home/.local/share/cybri/state/secrets
  must "the second form's --policy --approver passes" script install --policy --approver hv=$root/hv.pub
  must "the second form makes the secrets' directory, empty, at mode 0700" secrets_made
  must "it appends the approver's line, with the address of the record's lines" \
    grep -qxF -- "$(key_line hv $root/hv.pub cybri-approver)" $home/.ssh/authorized_keys
  must "the record of the key lines holds the approver's line" \
    grep -qxF -- "$(key_line hv $root/hv.pub cybri-approver)" $home/.config/cybri/key-lines
  must "the policy names the approver hv" policy_is .approver.identity hv
  must "the second form restarts the agent with kickstart" \
    log_has "launchctl kickstart -k user/$uid/cybri.cybrid"
  must "the probe passes" script probe
  must "--policy alone passes" script install --policy
  must "the policy still names the approver hv, after --policy alone" policy_is .approver.identity hv
  snapshot_all with_approver
  refused "the second form passes with a second approver" \
    script install --policy --approver hv2=$root/hv2.pub
  must "it says why" out_has "holds the approver hv already"
  must "it changes nothing" unchanged with_approver
  must "the remove passes" script remove
  must "authorized_keys is as it was, byte for byte" same_keys before
  must "no place of the install is left" same_listing before
}

# The policy holds the approver's public key, from --approver's file (hv's
# decision 94): in the first form, from the second form, and kept from the
# approver's line of the record at a later --policy. The probe checks the
# key against that line. The install refuses a key file that holds a cut
# key or two keys, and an identity's key that is not ed25519 (hv's decision
# 29), and the second form an approver's line with no key.
# AT-81f8306a.81 (AC-81f8306a.30).
case_approver_key() {
  new_home approver_key
  snapshot before
  refused "the first form passes with an identity's key that is not ed25519" \
    script install --from 10.0.0.1 --key core=$root/ecdsa.pub
  must "it says that the key is not ed25519" out_has "holds no ed25519 public key"
  print -r -- "$(cut -d ' ' -f 1 $root/hv.pub) $(cut -d ' ' -f 2 $root/hv.pub | cut -c 1-40)" >$dir/cut.pub
  refused "the first form passes with a cut public key" \
    script install --from 10.0.0.1 --key core=$root/core.pub --approver hv=$dir/cut.pub
  must "it says that ssh-keygen cannot read the key" out_has "ssh-keygen cannot read the key"
  cat $root/hv.pub $root/hv2.pub >$dir/two.pub
  refused "the first form passes with a public key file of two keys" \
    script install --from 10.0.0.1 --key core=$root/core.pub --approver hv=$dir/two.pub
  must "it says that the file holds more than one line" out_has "holds more than one line"
  must "each refusal changes nothing" same_listing before
  must "the install passes on macOS with --approver" install_hv
  must "the policy holds the approver's public key" policy_is .approver.key "$(pub_of $root/hv.pub)"
  must "the probe passes" script probe
  cp $home/.config/cybri/policy.json $dir/policy.ok
  OLD="$(pub_of $root/hv.pub)" NEW="$(pub_of $root/hv2.pub)" \
    perl -pi -e 's/\Q$ENV{OLD}\E/$ENV{NEW}/' $home/.config/cybri/policy.json
  must "the case gives the policy another key for the approver" policy_is .approver.key "$(pub_of $root/hv2.pub)"
  refused "the probe passes when the policy's approver key is not the one of its line" script probe
  must "it says NOT for the policy" out_has "NOT  the policy is the install's fill of this checkout's template"
  cp $dir/policy.ok $home/.config/cybri/policy.json
  must "--policy alone passes" script install --policy
  must "the policy still holds the approver's public key, after --policy alone" \
    policy_is .approver.key "$(pub_of $root/hv.pub)"
  cp $home/.config/cybri/key-lines $dir/key-lines.ok
  perl -pi -e 's/ ssh-ed25519 \S+ (cybri-approver:hv)$/ $1/' $home/.config/cybri/key-lines
  snapshot_all no_key
  refused "the second form passes with an approver's line that holds no key" script install --policy
  must "it says that the line is not of the install's form" out_has "is not a key line of the install's form"
  must "it changes nothing then" unchanged no_key
  cp $dir/key-lines.ok $home/.config/cybri/key-lines
  must "the remove passes" script remove
  must "no place of the install is left" same_listing before
  new_home approver_key_second
  snapshot before
  must "the install passes on macOS" install_core
  must "the second form's --policy --approver passes" script install --policy --approver hv=$root/hv.pub
  must "the policy holds the approver's public key, from the second form" \
    policy_is .approver.key "$(pub_of $root/hv.pub)"
  must "the probe passes" script probe
  must "the remove passes" script remove
  must "authorized_keys is as it was, byte for byte" same_keys before
  must "no place of the install is left" same_listing before
}

# The name local stands for the host's own user, and the host's policy
# refuses it for an identity and for the approver. The install asks cybrid
# names for each name (check_name, If70c182), here the stub, which refuses
# the names of its names-refused, so each form refuses local before any
# change: from --key, from --approver, and from a line of the record of the
# key lines. The probe says NOT for a record that names it.
# AT-81f8306a.72 (AC-81f8306a.30).
case_reserved_refused() {
  local record
  new_home reserved
  print -r -- local >$stub/names-refused
  snapshot before
  refused "the first form passes with the identity local" \
    script install --from 10.0.0.1 --key local=$root/core.pub
  must "it says why" out_has "the identity has the name local, which the policy does not take"
  must "it asks cybrid names" log_has "cybrid names local"
  refused "the first form passes with the approver local" \
    script install --from 10.0.0.1 --key core=$root/core.pub --approver local=$root/hv.pub
  must "it says why" out_has "the approver has the name local, which the policy does not take"
  must "each refusal changes nothing" same_listing before
  must "the install passes on macOS" install_core
  snapshot_all installed
  refused "the second form passes with the approver local" \
    script install --policy --approver local=$root/hv.pub
  must "it says why" out_has "the approver has the name local, which the policy does not take"
  must "it changes nothing" unchanged installed
  record=$home/.config/cybri/key-lines
  cp $record $dir/key-lines.before
  print -r -- "$(key_line local $root/hv.pub cybri)" >>$record
  refused "the second form passes with a record that names the identity local" script install --policy
  must "it says why" out_has "an identity in $record has the name local"
  must "it changes nothing" unchanged installed
  refused "the probe passes with a record that names the identity local" script probe
  must "it says NOT for the record's names" out_has "NOT  cybrid takes each name of the record as an identity's name"
  cp $dir/key-lines.before $record
  print -r -- "$(key_line local $root/hv.pub cybri-approver)" >>$record
  refused "the second form passes with a record that names the approver local" script install --policy
  must "it says why" out_has "the approver in $record has the name local"
  must "it changes nothing" unchanged installed
  cp $dir/key-lines.before $record
  : >$stub/names-unknown
  refused "the second form passes with a cybrid that cannot check a name" script install --policy
  must "it says that cybrid cannot check the name" \
    out_has "$home/.local/bin/cybrid names cannot check the name core (exit 2)"
  must "it shows cybrid's words" out_has "has no mode names"
  must "it changes nothing" unchanged installed
}

# The second form refuses to append the approver's line when the first form
# ended the last line of authorized_keys and that line has no newline again,
# because its record of the newline would take the place of the first.
# AT-81f8306a.73 (AC-81f8306a.30).
case_newline_refused() {
  new_home newline
  print -rn -- $owner_line >$home/.ssh/authorized_keys
  must "the install passes on macOS with a last line that has no newline" install_core
  must "the install records the newline that it adds" test -s $home/.config/cybri/added-newline
  perl -pi -e 's/\n\z// if eof' $home/.ssh/authorized_keys
  snapshot_all edited
  cp $home/.config/cybri/added-newline $dir/added-newline.before
  refused "the second form passes with a last line that has no newline" \
    script install --policy --approver hv=$root/hv.pub
  must "it says why" out_has "has no newline, and"
  must "it changes nothing" unchanged edited
  must "it keeps the record of the newline" cmp -s $dir/added-newline.before $home/.config/cybri/added-newline
}

# zparseopts keeps the value of --key=<name>=<file> as =<name>=<file>, so
# the install stops with the usage, and changes nothing. An empty --key
# value gets the usage too. AT-81f8306a.74 (AC-81f8306a.30).
case_option_equals() {
  local rc
  new_home equals
  snapshot before
  rc=0
  script install --from 10.0.0.1 --key=core=$root/core.pub || rc=$?
  must "--key=<name>=<file> gets the usage" test $rc -eq 2
  rc=0
  script install --from 10.0.0.1 --key core=$root/core.pub --approver=hv=$root/hv.pub || rc=$?
  must "--approver=<name>=<file> gets the usage" test $rc -eq 2
  rc=0
  script install --from 10.0.0.1 --key '' || rc=$?
  must "an empty --key gets the usage" test $rc -eq 2
  must "each changes nothing" same_listing before
}

# The second form refuses, before any change, a record of the key lines or a
# host state that the host's policy cannot take: an approver of an
# identity's name, a record line that is not a key line of the install's
# form, record lines of two addresses, a record of two approvers' lines, a
# record that names an identity twice, a record of the approver's line
# alone, a record whose approver is an identity too, and a secrets'
# directory with group or other bits. Each refusal changes nothing. The
# install and the probe read the record by the same rules (I8bbf8ba), so the
# probe says NOT for each such record too, with the fault: before, it passed
# core's line twice, the approver's line alone, and lines of two addresses.
# AT-81f8306a.77 (AC-81f8306a.30), and AT-81f8306a.177 for the probe's read
# of the record by the install's rules.
case_record_refused() {
  local record secrets line
  new_home record_refused
  must "the install passes on macOS" install_core
  record=$home/.config/cybri/key-lines
  secrets=$home/.local/share/cybri/state/secrets
  cp $record $dir/key-lines.before
  snapshot_all installed
  refused "the second form passes with an approver of an identity's name" \
    script install --policy --approver core=$root/hv.pub
  must "it says why" out_has "the approver core is an identity's name too"
  must "it changes nothing" unchanged installed
  print -r -- "restrict,command=\"$home/.local/bin/cybrid bridge --identity other\" $(pub_of $root/hv2.pub) cybri:other" >>$record
  refused "the second form passes with a record line that has no from option" \
    script install --policy --approver hv=$root/hv.pub
  must "it says why" out_has "is not a key line of the install's form"
  must "it changes nothing" unchanged installed
  refused "the probe passes with a record line that has no from option" script probe
  must "it says NOT for the record, with the fault" \
    out_has "the record's fault: a line of $record is not a key line of the install's form"
  cp $dir/key-lines.before $record
  print -r -- "${$(key_line other $root/hv2.pub cybri)/10.0.0.1/10.0.0.2}" >>$record
  refused "the second form passes with record lines of two addresses" script install --policy
  must "it says why" out_has "name more than one address"
  must "it changes nothing" unchanged installed
  refused "the probe passes with record lines of two addresses" script probe
  must "it says NOT for the record, with the fault" out_has "the record's fault: the lines of $record name more than one address"
  cp $dir/key-lines.before $record
  print -rl -- "$(key_line hv $root/hv.pub cybri-approver)" "$(key_line hv2 $root/hv2.pub cybri-approver)" >>$record
  refused "the second form passes with a record of two approvers' lines" script install --policy
  must "it says why" out_has "holds the line of a second approver, hv2"
  must "it changes nothing" unchanged installed
  refused "the probe passes with a record of two approvers' lines" script probe
  must "it says NOT for the record" \
    out_has "NOT  the install reads the record of the key lines, by its rules of a valid record"
  cp $dir/key-lines.before $record
  print -r -- "$(key_line core $root/core.pub cybri)" >>$record
  refused "the second form passes with a record that names core twice" script install --policy
  must "it says why" out_has "the identity core comes twice in $record"
  must "it changes nothing" unchanged installed
  refused "the probe passes with a record that names core twice" script probe
  must "it says NOT for the record, with the fault" out_has "the record's fault: the identity core comes twice in $record"
  print -r -- "$(key_line hv $root/hv.pub cybri-approver)" >$record
  refused "the second form passes with a record of the approver's line alone" script install --policy
  must "it says why" out_has "no identity's name in $record"
  must "it changes nothing" unchanged installed
  refused "the probe passes with a record of the approver's line alone" script probe
  must "it says NOT for the record, with the fault" out_has "the record's fault: no identity's name in $record"
  cp $dir/key-lines.before $record
  print -r -- "$(key_line core $root/hv.pub cybri-approver)" >>$record
  refused "the second form passes with a record whose approver is an identity too" script install --policy
  must "it says why" out_has "the approver core in $record is an identity's name too"
  must "it changes nothing" unchanged installed
  # The approver's type goes into the policy's JSON as it is, so a quote or a
  # backslash in it would change the JSON's text.
  cp $dir/key-lines.before $record
  line=$(key_line hv $root/hv.pub cybri-approver)
  print -r -- "${line/ ssh-ed25519 / ssh-ed25519\"\\x }" >>$record
  refused "the second form passes with an approver's type that holds a quote and a backslash" \
    script install --policy
  must "it says why" out_has "is not a key line of the install's form"
  must "it changes nothing" unchanged installed
  # A record whose fill differs from the installed policy, so that a write of
  # the policy before the check of the secrets' directory shows (plant 54).
  cp $dir/key-lines.before $record
  print -r -- "$(key_line other $root/hv2.pub cybri)" >>$record
  must "the case gives the secrets' directory group bits" chmod 0750 $secrets
  refused "the second form passes with a secrets' directory at 0750" script install --policy
  must "it says why" out_has "has group or other bits"
  must "it changes nothing" unchanged installed
  must "the case takes the group bits away again" chmod 0700 $secrets
  cp $dir/key-lines.before $record
  must "the second form passes with the install's record and directory" script install --policy
}

# fake_git <argument>...: git in the fake checkout as make_checkout runs it,
# with no config of the system or the account, and with the test's identity.
fake_git() {
  (
    export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
    git -C $fake -c user.name=try -c user.email=try@cybri.invalid "$@"
  )
}

# The install checks the cases of the policy with the binary that will serve
# it, before the first change, and stops on each exit of cybrid cases that is
# not 0, and on a cases template that its fill refuses (package 12): the
# first form with the build's cybrid, --policy alone with the bin dir's
# cybrid, and --binaries --policy with the new build's. The installed policy
# gets a blank line first, so that a write before the check shows.
# AT-81f8306a.79 (AC-81f8306a.27).
case_cases_refused() {
  new_home cases_refused
  snapshot before
  : >$stub/cases-miss
  refused "the first form passes when a case misses" install_core
  must "it shows cybrid's miss" out_has "miss: the identity runs test bats on one file"
  must "it changes nothing" same_listing before
  refused "it bootstraps the agent" log_has "launchctl bootstrap"
  rm -f -- $stub/cases-miss
  : >$stub/log
  must "the install passes on macOS" install_core
  must "the first form checks the cases with the build's cybrid" last_cases_is $fake/native/rust/target/release/cybrid
  must "it checks them before the agent's bootstrap" log_before "cybrid cases" "launchctl bootstrap"
  must "it says that they hold" \
    out_has "the cases of cases-gyges.json.in for core, with $fake/native/rust/target/release/cybrid: $cases_line"
  print -r -- "" >>$home/.config/cybri/policy.json
  snapshot_all installed
  : >$stub/cases-miss
  refused "the second form's --policy passes when a case misses" script install --policy
  must "it shows cybrid's miss" out_has "miss: the identity runs test bats on one file"
  must "it changes nothing" unchanged installed
  rm -f -- $stub/cases-miss
  : >$stub/cases-unread
  refused "the second form's --policy passes when cybrid cannot read the cases" script install --policy
  must "it shows cybrid's reason" out_has "cybrid cases: the stub cannot read its cases"
  must "it changes nothing" unchanged installed
  rm -f -- $stub/cases-unread
  print -r -- "@NONE@" >>$fake/spike/kovacs/cases-gyges.json.in
  fake_git commit --quiet --all --message "a place that no fill fills"
  refused "the install passes when the cases template has a place that its fill does not fill" script install --policy
  must "it says why" out_has "cases-gyges.json.in has a place that the install does not fill"
  must "it changes nothing" unchanged installed
  fake_git reset --quiet --hard HEAD~1
  print -r -- "# a new build" >>$fake/native/rust/target/release/cybrid
  copied_record $fake
  cp $home/.local/bin/cybrid $dir/installed.cybrid
  cp $home/.config/cybri/binaries $dir/installed.binaries
  : >$stub/cases-miss
  refused "--binaries --policy passes when a case misses" script install --binaries --policy
  must "it leaves the bin dir's cybrid" cmp -s -- $dir/installed.cybrid $home/.local/bin/cybrid
  must "it leaves the record of the binaries" cmp -s -- $dir/installed.binaries $home/.config/cybri/binaries
  must "it leaves the policy and the rest" unchanged installed
  rm -f -- $stub/cases-miss
  : >$stub/log
  must "--policy alone passes" script install --policy
  must "--policy alone runs the cases with the bin dir's cybrid" last_cases_is $home/.local/bin/cybrid
  must "it checks the policy that it writes" cmp -s -- $stub/cases-policy $home/.config/cybri/policy.json
  : >$stub/log
  must "--binaries --policy passes" script install --binaries --policy
  must "--binaries --policy runs the cases with the new build's cybrid" \
    last_cases_is $fake/native/rust/target/release/cybrid
}

# The install's check of the cases, with this checkout's real release build
# in the place of the stubs: the first form's dry run makes each check and
# changes nothing, so the real cybrid reads gyges's filled policy on its
# stdin and the filled cases, for this host, and each case holds.
# AT-81f8306a.80 (AC-81f8306a.27).
case_real_cases() {
  local count
  new_home real_cases
  # The install asks the real cybrid places for the socket in the home's
  # XDG_STATE_HOME, so the home must be short (the second root).
  mv -- $home $short/home
  home=$short/home
  must "this checkout has a release build of cybri, cybrid, and cywkr (bin/devbin build)" \
    test -x $real/cybri -a -x $real/cybrid -a -x $real/cywkr
  must "that build is the build of the sources as they are" real_fresh cybri cybrid cywkr
  cp $real/cybri $real/cybrid $real/cywkr $fake/native/rust/target/release/
  copied_record $fake
  snapshot before
  must "the first form's dry run passes with the real build" \
    script install --dry-run --from 10.0.0.1 --key core=$root/core.pub
  count=$(grep -c '"name": ' $fake/spike/kovacs/cases-gyges.json.in)
  must "the real cybrid holds each of the $count cases of cases-gyges.json.in" \
    out_has "the cases of cases-gyges.json.in for core, with $fake/native/rust/target/release/cybrid: $count of $count cases hold, read for macos"
  must "the dry run changes nothing" same_listing before
  # The approver's key of a type that cybrid's reader refuses (I5179890): the
  # install has no check of the approver's type of its own, so the refusal
  # is the reader's, in the check of the cases, before any change.
  # AT-81f8306a.175.
  refused "the first form's dry run passes with an approver's ecdsa key" \
    script install --dry-run --from 10.0.0.1 --key core=$root/core.pub --approver hv=$root/ecdsa.pub
  must "cybrid's reader refuses the type of the key" \
    out_has "approver's key is of a type that host does not take"
  must "that dry run changes nothing too" same_listing before
}

# temps_are <file>...: the install's record of its temp files names these
# files, in this order, and nothing else.
temps_are() {
  [[ "$(<$home/.config/cybri/temp-files)" == ${(F)@} ]]
}

# The install's record of its temp files (Iceea221): before the install
# writes the temp file of a binary or of the policy, it names the file in
# the record. The remove takes away each temp file that the record names,
# also one of a name that this checkout does not give, as an older install's
# can be. A record that the remove cannot read, and a name in the record
# that is not in the bin dir or in the config dir, each stop the remove
# before any change. AT-81f8306a.176.
case_temps_record() {
  local record old keep
  local -a lines
  new_home temps_record
  snapshot before
  must "the install passes on macOS" install_core
  record=$home/.config/cybri/temp-files
  must "the record names the temp file of each binary and of the policy, in the install's order" temps_are \
    $home/.local/bin/.cybri.cybri-next $home/.local/bin/.cybrid.cybri-next \
    $home/.local/bin/.cywkr.cybri-next $home/.config/cybri/policy.json.cybri-next
  chmod 0000 $record
  refused "the remove passes with a record that it cannot read" script remove
  must "it says that it cannot read the record" out_has "permission denied"
  must "it keeps the binaries" test -x $home/.local/bin/cybrid
  chmod 0600 $record
  old=$home/.local/bin/.cybrid.v0.cybri-next keep=$home/.ssh/keep.cybri-next
  : >$old
  : >$keep
  print -rl -- $old $keep >>$record
  refused "the remove passes with a record that names a file in another dir" script remove
  must "it says that the name is not a temp file of the install" \
    out_has "names $keep, which is not a temp file in the bin dir or in the config dir"
  must "it keeps that file" test -e $keep
  must "it keeps the binaries" test -x $home/.local/bin/cybrid
  lines=(${(f)"$(<$record)"})
  print -rl -- ${lines:#$keep} >$record
  rm -- $keep
  must "the remove passes" script remove
  must "it takes away the temp file of a name that this checkout does not give" test ! -e $old
  must "no place of the install is left" same_listing before
}

# writer_on <release dir>: the copied build's record writer of the scripts
# under test, with no tree given, with its output in writer.out.
writer_on() {
  scripts_call $scripts cybri_copied_record $1 >$dir/writer.out 2>&1
}

# The writer of the copied build's record (cybri_copied_record), with no
# tree given, records its checkout's tree only for a build of that tree: it
# refuses a binary with no dep-info file to check it by, and a checkout
# whose native/rust differs from its HEAD. AT-81f8306a.179.
case_copied_writer() {
  local release
  new_home copied_writer
  release=$fake/native/rust/target/release
  refused "the writer passes for a build with no dep-info files" writer_on $release
  must "it says that the build has no dep-info file" \
    grep -qF -- "no $release/cybri.d beside the build of cybri" $dir/writer.out
  print -r -- "// changed" >>$fake/native/rust/crates/cybri/src/lib.rs
  refused "the writer passes for a checkout whose native/rust differs from HEAD" writer_on $release
  must "it says that native/rust differs from HEAD" grep -qF -- "differs from its HEAD" $dir/writer.out
}

# A cybrid that cannot answer the query of the jobs that run (cybrid
# running), eg an older install's binary that does not know the mode, stops
# the remove before any change, with cybrid's words. AT-81f8306a.181.
case_remove_old_cybrid() {
  new_home old_cybrid
  must "the install passes on macOS" install_core
  must "a job runs" start_job j-6
  snapshot_all installed
  : >$stub/running-unknown
  refused "the remove passes with a cybrid that cannot list the jobs that run" script remove
  must "it says that cybrid cannot list the jobs that run" \
    out_has "cybrid running cannot list the jobs that run (exit 2)"
  must "it shows cybrid's words" out_has "has no mode running"
  refused "the remove cancels the job" log_has "cancel j-6"
  must "the agent stays in the user domain" agent_held
  must "it changes nothing" unchanged installed
}

# With no policy file and no plist, eg after an install that stopped before
# it wrote the policy, cybrid never served the install, so no job of it can
# run: the remove says so, asks cybrid nothing, and takes away each place.
# The agent's plist with no policy file is a state that a person made after
# cybrid served the install, and a job of it can still run: the remove stops
# before any change. The case boots the agent out by hand first, so that the
# plist alone stops the remove, and not the agent (case remove_no_cybrid).
# AT-81f8306a.182.
case_remove_no_policy() {
  new_home no_policy
  snapshot before
  must "the install passes on macOS" install_core
  rm -- $home/.config/cybri/policy.json $stub/launchd
  snapshot no_policy
  refused "the remove passes with no policy file and the agent's plist" script remove
  must "it says that cybrid served the install" \
    out_has "is not there, but $home/.local/share/cybri/cybrid.plist is: cybrid served the install"
  must "it changes nothing" eval 'same_listing no_policy && same_keys no_policy'
  rm -- $home/.local/share/cybri/cybrid.plist
  must "the remove passes with no policy file and no plist" script remove
  must "it says that no job of the install runs" out_has "no job of the install runs"
  refused "it asks cybrid for the jobs that run" log_has "cybrid running"
  must "no place of the install is left" same_listing before
}

# With no cybrid, eg after a person took it away, while the agent is in the
# account's user domain, a job of the install can still run, and the remove
# cannot ask cybrid for it: the remove stops before any change, and does not
# take the data dir away under the job. The case first holds no job's lock,
# so that the stop is the service's alone and not the lock's (I8311b73), and
# then starts a job. AT-81f8306a.182.
case_remove_no_cybrid() {
  new_home no_cybrid
  must "the install passes on macOS" install_core
  rm -- $home/.local/bin/cybrid
  snapshot_all no_cybrid
  refused "the remove passes with no cybrid while the agent is in the user domain" script remove
  must "it says that cybrid's service is there" \
    out_has "$home/.local/bin/cybrid or $home/.config/cybri/policy.json is not there, but cybrid's service is"
  must "the agent stays in the user domain" agent_held
  must "it changes nothing" unchanged no_cybrid
  must "a job runs" start_job j-8
  snapshot_all no_cybrid_job
  refused "the remove passes with a job running, no cybrid, and the agent loaded" script remove
  refused "the remove cancels the job" log_has "cancel j-8"
  must "the agent stays in the user domain then too" agent_held
  must "the job still runs" eval "! holder_gone j-8"
  must "it changes nothing then" unchanged no_cybrid_job
}

# With no cybrid and no agent, eg after a person took both away while a job
# ran, the remove cannot ask cybrid for the jobs that run. It reads each
# job's lock as cybrid does (I8311b73), and stops before any change while a
# process holds one, or while it cannot read one or the jobs dir. When the job's process
# has ended, the remove goes on. AT-0d4c4793.100.
case_remove_held_lock() {
  new_home held_lock
  snapshot before
  must "the install passes on macOS" install_core
  must "a job runs" start_job j-9
  rm -- $home/.local/bin/cybrid $stub/launchd
  snapshot_all held_lock
  refused "the remove passes with no cybrid and no agent while a job's lock is held" script remove
  must "it names the job whose lock is held" \
    out_has "a process holds the lock of the jobs j-9 in $home/.local/share/cybri/state/jobs"
  must "the job still runs" eval "! holder_gone j-9"
  must "it changes nothing" unchanged held_lock
  must "the job's process ends" end_job j-9
  mkdir -p $home/.local/share/cybri/state/jobs/j-10
  : >$home/.local/share/cybri/state/jobs/j-10/lock
  chmod 000 $home/.local/share/cybri/state/jobs/j-10/lock
  snapshot_all unreadable_lock
  refused "the remove passes with a job's lock that it cannot read" script remove
  must "it says that it cannot read the lock" \
    out_has "perl cannot open the lock $home/.local/share/cybri/state/jobs/j-10/lock"
  must "it changes nothing then" unchanged unreadable_lock
  chmod 0600 $home/.local/share/cybri/state/jobs/j-10/lock
  chmod u-rx $home/.local/share/cybri/state/jobs
  refused "the remove passes with a jobs dir that it cannot read" script remove
  must "it says that it cannot read the jobs dir" \
    out_has "the script cannot read $home/.local/share/cybri/state/jobs"
  chmod u+rx $home/.local/share/cybri/state/jobs
  must "it changes nothing then either" unchanged unreadable_lock
  must "the remove passes when no process holds a job's lock" script remove
  must "it says that no process holds a job's lock" out_has "no process holds a job's lock"
  must "no place of the install is left" same_listing before
}

# On Linux, cybrid's unit file, its link in default.target.wants, and the
# unit active in the user manager each count as cybrid's service (I8311b73).
# A unit that is there and not active is no sign, and neither is one that is
# not there, which systemd 259 gives as exit 4 and the load state not-found
# (Ibbd3a2e). A systemctl that cannot tell whether the unit is active, eg
# for exit 4 and another load state, stops the check.
# With none of the signs and no cybrid, a job's lock that a process holds
# stops the query of the jobs, through its reader cybri_read_jobs, as the
# remove reads it. The case runs the layout files as on Linux (linux_call),
# with the Linux stubs. AT-0d4c4793.101.
case_linux_service_signs() {
  new_home linux_signs
  local units=$home/.config/systemd/user
  refused "with no sign, there is a service" linux_call cybri_service_there
  must "it asks the user manager" log_has "systemctl --user is-active --quiet cybrid.service"
  must "it says nothing" eval '[[ ! -s $out ]]'
  must "it asks for the load state" log_has "systemctl --user show -P LoadState cybrid.service"
  : >$stub/unit-inactive
  refused "the unit that is there and not active is a sign of the service" linux_call cybri_service_there
  must "it has no words for that unit" eval '[[ ! -s $out ]]'
  rm -- $stub/unit-inactive
  print -r -- masked >$stub/load-state
  refused "a masked unit, for which systemctl gives exit 4, is a sign of the service" linux_call cybri_service_there
  must "it says that systemctl cannot tell, with the load state" \
    out_has "systemctl cannot tell whether cybrid.service is active (exit 4): LoadState masked"
  rm -- $stub/load-state
  mkdir -p $units/default.target.wants
  ln -s $units/cybrid.service $units/default.target.wants/cybrid.service
  must "the link in default.target.wants is a sign of the service" linux_call cybri_service_there
  rm -- $units/default.target.wants/cybrid.service
  : >$stub/unit-active
  must "the unit active in the user manager is a sign of the service" linux_call cybri_service_there
  rm -- $stub/unit-active
  : >$stub/unit-error
  refused "the check passes when systemctl cannot reach the user manager" linux_call cybri_service_there
  must "it says that systemctl cannot tell, with systemctl's words" \
    out_has "systemctl cannot tell whether cybrid.service is active (exit 1): Failed to connect to bus"
  rm -- $stub/unit-error
  must "a job runs" start_job j-11
  refused "the query of the jobs passes with no cybrid and no service while a job's lock is held" \
    linux_call cybri_read_jobs
  must "it names the job whose lock is held" out_has "a process holds the lock of the jobs j-11"
  must "the job's process ends" end_job j-11
  must "the query of the jobs passes when no process holds a job's lock" linux_call cybri_read_jobs
  must "it says that no process holds a job's lock" out_has "no process holds a job's lock"
}

# The install takes the secrets' directory from cybrid places (I3a97144), on
# the filled policy, before any change. The remove takes the data dir away
# whole, so the install refuses a secrets' directory that cybrid places
# outside it, also one that names the data dir with a .. part, and a cybrid
# that gives no places. The probe says NOT for each of the same faults.
# AT-81f8306a.183.
case_secrets_outside() {
  new_home secrets_outside
  snapshot before
  print -r -- $home/.cybri-secrets >$stub/places-secrets
  refused "the install passes with a secrets' directory outside the data dir" install_core
  must "it says why" out_has "which is not in the data dir"
  must "it changes nothing" same_listing before
  print -r -- $home/.local/share/cybri/../secrets >$stub/places-secrets
  refused "the install passes with a secrets' directory that names the data dir with a .. part" install_core
  must "it says why, for that one too" out_has "which is not in the data dir"
  must "it changes nothing then" same_listing before
  rm -- $stub/places-secrets
  : >$stub/places-fails
  refused "the install passes when cybrid gives no places" install_core
  must "it says that cybrid gives no list of the install's places" out_has "places gives no list of the install's places"
  must "it changes nothing then too" same_listing before
  rm -- $stub/places-fails
  must "the install passes with cybrid's own places" install_core
  must "it asks cybrid for the install's places, on the filled policy" log_has "cybrid places XDG_STATE_HOME=$home/.local/state /dev/stdin"
  must "it makes the secrets' directory where cybrid places it" secrets_made
  print -r -- $home/.cybri-secrets >$stub/places-secrets
  refused "the probe passes when cybrid places the secrets' directory outside the data dir" script probe
  must "it says NOT for the place" out_has "NOT  the secrets' directory $home/.cybri-secrets is in the data dir"
  rm -- $stub/places-secrets
  : >$stub/places-fails
  refused "the probe passes when cybrid gives no places" script probe
  must "it says NOT for cybrid's places" out_has "NOT  cybrid gives the install's places for its policy"
}

# The install takes the socket's place from cybrid places (I2a15b32), in
# the environment of cybrid's service: on macOS the XDG_STATE_HOME that the
# agent's plist sets, the layout's. The remove takes the socket dir away
# whole, so the install refuses a socket that cybrid would put outside it,
# before any change. The scripts' client, cybri, gets the same
# XDG_STATE_HOME, and no --socket, so the shell holds no copy of the
# socket's name. AT-81f8306a.184.
case_socket_outside() {
  local facts_line asked
  new_home socket_outside
  snapshot before
  print -r -- $home/elsewhere/cybri/cybrid.sock >$stub/places-socket
  refused "the install passes when cybrid would put its socket outside the socket dir" install_core
  must "it says why" \
    out_has "would put its socket at $home/elsewhere/cybri/cybrid.sock, which is not in $home/.local/state/cybri"
  must "it changes nothing" same_listing before
  rm -- $stub/places-socket
  must "the install passes with cybrid's own socket" install_core
  must "it asks cybrid for the places in the agent's XDG_STATE_HOME" \
    log_has "cybrid places XDG_STATE_HOME=$home/.local/state /dev/stdin"
  facts_line="cybri XDG_STATE_HOME=$home/.local/state facts"
  must "its client asks for facts with that XDG_STATE_HOME, and no --socket" log_has $facts_line
  asked=$(grep -c -F -- $facts_line $stub/log)
  must "the probe passes" script probe
  must "the probe's client asks for facts the same way" eval \
    '(( $(grep -c -F -- $facts_line $stub/log) > asked ))'
}

all_cases=(
  install probe remove remove_job_stays serve_stays macos_record_refused
  second_form second_form_waits second_form_not_loaded copied_refused
  copied_tree_refused loaded_refused agent_silent real_policy
  approver_first approver_second approver_key reserved_refused newline_refused
  option_equals record_refused cases_refused real_cases temps_record
  copied_writer remove_old_cybrid remove_no_policy remove_no_cybrid
  secrets_outside socket_outside remove_held_lock linux_service_signs
)

# The case functions are the one home of the cases, and all_cases keeps
# their order. So each case_<name> function must be in all_cases, and each
# name in all_cases must be a case function: a case that is not in the list
# never runs, and the run would still say that each case passed.
zmodload zsh/parameter
case_functions=(${${(Mk)functions:#case_*}#case_})
for name in $case_functions; do
  (( ${all_cases[(Ie)$name]} )) || {
    print -r -- "try-macos: the function case_$name is not in all_cases, so the case would not run" >&2
    exit 1
  }
done
for name in $all_cases; do
  (( ${case_functions[(Ie)$name]} )) || {
    print -r -- "try-macos: all_cases names $name, but there is no function case_$name" >&2
    exit 1
  }
done

# run_case <scripts dir> <case>: runs the case on the scripts, in a
# subshell, and gives its exit code.
run_case() {
  local rc=0
  (
    scripts=$1
    case_$2
  ) >$root/case.$2.log 2>&1 || rc=$?
  return $rc
}

failed=()
for name in $all_cases; do
  if run_case $here $name; then
    print -r -- "try-macos: case $name: ok"
  else
    print -r -- "try-macos: case $name: NOT"
    sed 's/^/  | /' $root/case.$name.log
    failed+=($name)
  fi
done
if (( ${#failed} )); then
  print -r -- "try-macos: ${#failed} of ${#all_cases} cases failed: ${(j:, :)failed}"
  exit 1
fi
print -r -- "try-macos: each of the ${#all_cases} cases passed"
(( ${#reds} )) || exit 0

# The plants: the file, the old text, and the new text, with an index.
# Then each case that a plant names, with the text that the case's log must
# hold when the case fails on the plant, so that a case that fails for
# another reason is no catch.
plant_files=() plant_olds=() plant_news=()
add_plant() {
  plant_files+=("$1") plant_olds+=("$2") plant_news+=("$3")
}
reds_plant=() reds_case=() reds_text=()
add_red() {
  reds_plant+=("$1") reds_case+=("$2") reds_text+=("$3")
}
add_plant layout-macos.zsh '  <string>Interactive</string>' '  <string>Standard</string>'
add_red 1 install "NOT  the plist's ProcessType is Interactive"
add_red 1 probe "NOT  the agent's ProcessType is Interactive"
add_plant layout-macos.zsh '  <key>RunAtLoad</key>' "  <key>AbandonProcessGroup</key>"$'\n'"  <true/>"$'\n'"  <key>RunAtLoad</key>"
add_red 2 install "NOT  the plist sets no AbandonProcessGroup"
add_red 2 probe "NOT  the agent's plist sets no AbandonProcessGroup"
add_plant layout-macos.zsh '[[ $cybri_os == Darwin ]] || return 0' '[[ $cybri_os == Linux ]] || return 0'
add_red 3 install "systemctl --user show-environment"
add_plant layout-macos.zsh 'cybri_unit_file=$cybri_data_dir/cybrid.plist' 'cybri_unit_file=$HOME/Library/LaunchAgents/cybrid.plist'
add_red 4 install "NOT  the agent's plist is in the install's data dir"
add_plant install.zsh '    cybri_check_copied $build $checkout' '    : cybri_check_copied $build $checkout'
add_red 5 copied_refused "NOT  the install passes with a binary that is not the copied build's"
add_plant install.zsh '    run launchctl kickstart -k $cybri_agent' '    run systemctl --user restart $cybri_unit'
add_red 6 second_form "systemctl --user restart"
add_plant probe.zsh 'plist_is ProcessType Interactive' 'plist_is ProcessType Standard'
add_red 7 probe "NOT  the agent's ProcessType is Interactive"
add_plant remove.zsh '  end_jobs' '  : end_jobs'
add_red 8 remove "these jobs run after the bootout"
add_plant remove.zsh '  (( ${#dry} )) || wait_jobs' '  (( ${#dry} )) || : wait_jobs'
add_red 9 remove "NOT  a process holds a job's lock at the bootout"
add_red 9 remove_job_stays "NOT  the remove says that the job still runs"
add_plant remove.zsh '    run launchctl bootout $cybri_agent' '    :'
add_red 10 remove "still runs 30 s after its stop"
add_plant remove.zsh '  [[ -z $pid ]] || cybri_wait_gone $pid "cybrid"' '  :'
add_red 11 remove "NOT  the fake cybrid has gone when the remove ends"
add_red 11 serve_stays "NOT  the remove passes while cybrid still runs"
add_plant install.zsh '  if [[ -n $cybri_macos ]] && cybri_agent_loaded; then' '  if false; then'
add_red 12 loaded_refused "NOT  the install says that the user domain holds the agent"
add_plant policy-gyges.json.in '  "lanes": {"bats": {"jobs_at_once": 4, "memory_max_bytes": null}},' '  "lanes": {"bats": {"jobs_at_once": 3, "memory_max_bytes": null}},'
add_red 13 real_policy "NOT  the facts give the lane bats a capacity of 4"
add_red 13 install "NOT  the policy's lane bats takes 4 jobs at once"
add_plant layout-added.zsh '  [[ $tree == $trees[1] ]] ||' '  true ||'
add_red 14 copied_tree_refused "NOT  the install passes with a record of another tree"
add_plant remove.zsh '    cybri_file_recorded $here/layout-macos.zsh $cybri_macos_record ||' '    true ||'
add_red 15 macos_record_refused "NOT  the remove passes with a layout-macos.zsh that is not the install's"
add_plant install.zsh '      service_lines >&2' '      : service_lines >&2'
add_red 16 agent_silent "NOT  the install shows launchctl's print of the agent"
add_plant install.zsh '  [[ -z $cybri_macos ]] || cybri_agent_loaded ||' '  true ||'
add_red 17 second_form_not_loaded "NOT  the second form says that the agent is not in the user domain"
add_plant install.zsh '    (( ${#dry} )) || [[ -z $old_pid ]] || cybri_wait_gone $old_pid "the old cybrid"' '    :'
add_red 18 second_form_waits "NOT  the old cybrid has gone when the second form ends"
add_plant layout-macos.zsh '  <string>Background</string>' '  <string>Aqua</string>'
add_red 19 install "Bootstrap failed: 5: Input/output error"
add_plant probe.zsh 'plist_is LimitLoadToSessionType Background' 'plist_is LimitLoadToSessionType Aqua'
add_red 20 probe "NOT  the agent's session type is Background"
# The host bank's policy shape (ST1d6c2e2/81f8) on the macOS branch.
add_plant policy-gyges.json.in '  "lanes": {"bats": {"jobs_at_once": 4, "memory_max_bytes": null}},' '  "lanes": {"bats": {"jobs_at_once": 4, "memory_max_bytes": 1073741824}},'
add_red 21 install "NOT  the policy's lane bats has no memory limit, because macOS has no cgroups"
add_plant policy-gyges.json.in '  "approver": @APPROVER@,' '  "approver": "hv",'
add_red 22 install "NOT  the policy names no approver, with no --approver"
add_plant layout-added.zsh '\"ceiling\": \"build\"' '\"ceiling\": \"change\"'
add_red 23 install "NOT  the policy gives core the ceiling build"
add_plant install.zsh '  run mkdir -m 0700 -- $dir' '  true'
add_red 24 install "NOT  the install makes the secrets' directory, empty, at mode 0700"
# The fixes of the critic-shell review of the host bank's first commit.
add_plant install.zsh '  run mkdir -m 0700 -- $dir' '  run mkdir -m 0750 -- $dir'
add_red 25 install "NOT  the install makes the secrets' directory, empty, at mode 0700"
add_red 25 probe "probe: NOT  the secrets' directory"
add_plant layout-added.zsh '  [[ ${1:a} == ${cybri_data_dir:a}/?* ]]' '  true'
add_red 26 secrets_outside "NOT  the install passes with a secrets' directory outside the data dir"
add_plant probe.zsh '  [[ "$(<$cybri_policy)" == "$fill" ]] && return 0' '  return 0'
add_red 27 probe "NOT  the probe passes when core's grant is not the install's"
add_plant install.zsh '    check_name "the identity" "$name"' '    true'
add_red 28 reserved_refused "NOT  the first form passes with the identity local"
add_plant install.zsh '  check_name "the approver" "$approver_name"' '  true'
add_red 29 reserved_refused "NOT  the first form passes with the approver local"
add_plant install.zsh '  [[ -z $cybri_record_approver ]] || check_name "the approver in $cybri_keys_record" "$cybri_record_approver"' '  true'
add_red 30 reserved_refused "NOT  the second form passes with a record that names the approver local"
add_plant install.zsh '    check_name "an identity in $cybri_keys_record" "$name"' '    true'
add_red 31 reserved_refused "NOT  the second form passes with a record that names the identity local"
add_plant install.zsh '  ! cybri_last_line_open $cybri_authorized_keys ||' '  true ||'
add_red 32 newline_refused "NOT  the second form passes with a last line that has no newline"
add_plant install.zsh "  [[ \$1 =~ '^[^=]+=.' ]]" "  [[ \$1 =~ '^[^=]*=.' ]]"
add_red 33 option_equals "NOT  --key=<name>=<file> gets the usage"
add_plant layout-added.zsh 'cybri_approver_mark=cybri-approver' 'cybri_approver_mark=cybri'
add_red 34 approver_first "NOT  authorized_keys holds the approver's exact line"
add_plant layout-added.zsh '    text=${text//@APPROVER@/$(cybri_approver_entry $approver $key)}' '    text=${text//@APPROVER@/null}'
add_red 35 approver_first "NOT  the policy names the approver hv"
add_red 35 approver_second "NOT  the policy names the approver hv"
add_plant layout-added.zsh '    line=$(cybri_approver_line $address $name $type $key)' '    line=$(cybri_key_line $address $name $type $key)'
add_red 36 approver_first "probe: NOT  the install reads the record of the key lines, by its rules of a valid record"
add_plant probe.zsh '  cybri_fill_policy "$cybri_record_approver" "$cybri_record_approver_key" $cybri_record_names' '  cybri_fill_policy "" "" $cybri_record_names'
add_red 37 approver_first "probe: NOT  the policy is the install's fill of this checkout's template"
add_plant install.zsh '    address=$cybri_record_address' '    address=10.0.0.2'
add_red 38 approver_second "NOT  it appends the approver's line, with the address of the record's lines"
add_plant install.zsh '    [[ -z $approver_name ]] || die "$cybri_keys_record holds the approver $approver_name already"' '    true'
add_red 39 approver_second "NOT  the second form passes with a second approver"
add_plant install.zsh 'approver_name=$cybri_record_approver ' 'approver_name= '
add_red 40 approver_second "NOT  the policy still names the approver hv, after --policy alone"
add_plant install.zsh '  (( ${#lines} )) || return 0' '  return 0'
add_red 41 approver_second "NOT  it appends the approver's line, with the address of the record's lines"
add_plant install.zsh '      print -r -- $line >>$cybri_keys_record' '      :'
add_red 42 approver_first "NOT  the record of the key lines holds the approver's line"
add_plant install.zsh '  put_secrets_dir' '  true'
add_red 43 approver_second "NOT  the second form makes the secrets' directory, empty, at mode 0700"
# The fixes of the second critic-shell review.
add_plant install.zsh '  (( ! ${names[(Ie)$approver_name]} )) || die "the approver $approver_name is an identity'"'"'s name too"' '  true'
add_red 44 approver_first "NOT  the first form passes with an approver of an identity's name"
add_red 44 record_refused "NOT  the second form passes with an approver of an identity's name"
add_plant install.zsh '  (( ! ${seen[(Ie)$key]} )) || die "the key of $file is an identity'"'"'s key too"' '  true'
add_red 45 approver_first "NOT  the first form passes with an approver of an identity's key"
add_plant layout-added.zsh '    parts=$(cybri_line_parts "$line") || die "a line of $record is not a key line of the install'\''s form: $(cybri_masked $line)"' '    parts=$(cybri_line_parts "$line") || continue'
add_red 46 record_refused "NOT  the second form passes with a record line that has no from option"
add_red 46 approver_key "NOT  the second form passes with an approver's line that holds no key"
add_plant layout-added.zsh '    [[ -z $cybri_record_address || $cybri_record_address == $part[2] ]] || die "the lines of $record name more than one address"' '    true'
add_red 47 record_refused "NOT  the second form passes with record lines of two addresses"
add_plant layout-added.zsh '      [[ -z $cybri_record_approver ]] || die "$record holds the line of a second approver, $part[3]"' '      true'
add_red 48 record_refused "NOT  the second form passes with a record of two approvers' lines"
add_plant probe.zsh 'record_fault=$(cybri_read_key_record 2>&1) && return 0' 'return 0'
add_red 49 record_refused "NOT  it says NOT for the record, with the fault"
add_plant layout-added.zsh '  [[ -z $cybri_record_approver ]] || (( ! ${cybri_record_names[(Ie)$cybri_record_approver]} )) ||' '  true ||'
add_red 50 record_refused "NOT  the second form passes with a record whose approver is an identity too"
add_plant install.zsh '  [[ -z $fault ]] || die $fault' '  true'
add_red 51 record_refused "NOT  the second form passes with a secrets' directory at 0750"
add_plant layout-added.zsh '  [[ ${1:a} == ${cybri_data_dir:a}/?* ]]' '  [[ $1 == $cybri_data_dir/?* ]]'
add_red 52 secrets_outside "NOT  the install passes with a secrets' directory that names the data dir with a .. part"
add_plant install.zsh '    name_and_file "$spec" || usage' '    name_and_file $spec || usage'
add_red 53 option_equals "NOT  an empty --key gets the usage"
# The fix of the third critic-shell read: a refusal that comes after a
# write of the policy.
add_plant install.zsh '  check_secrets_dir' '  [[ -z $policy_text || ! -d $cybri_config_dir ]] || write_policy $policy_text; check_secrets_dir'
add_red 54 record_refused "NOT  it changes nothing"
# The cases of the policy (package 12).
add_plant install.zsh 'check_cases $build/cybrid' 'true'
add_red 55 cases_refused "NOT  the first form passes when a case misses"
add_plant install.zsh '  check_cases $serving' '  true'
add_red 56 cases_refused "NOT  the second form's --policy passes when a case misses"
add_plant install.zsh '  (( ! ${#binaries} )) || serving=$build/cybrid' '  true'
add_red 57 cases_refused "NOT  --binaries --policy runs the cases with the new build's cybrid"
add_plant install.zsh '  serving=$cybri_bin_dir/cybrid' '  serving=$build/cybrid'
add_red 58 cases_refused "NOT  --policy alone runs the cases with the bin dir's cybrid"
add_plant install.zsh '    if (( rc != 0 )); then' '    if false; then'
add_red 59 cases_refused "NOT  the first form passes when a case misses"
add_plant cases-gyges.json.in '      "expect": {"refused": "verb_unknown"}' '      "expect": {"refused": "repo_unknown"}'
add_red 60 real_cases "miss: the identity runs release gates, which devbin does not have on gyges"
# The fixes of the fourth critic-shell read (package 12).
add_plant install.zsh '    if (( rc != 0 )); then' '    if (( rc == 1 )); then'
add_red 61 cases_refused "NOT  the second form's --policy passes when cybrid cannot read the cases"
add_plant install.zsh '  check_cases $serving' '  write_policy $policy_text; check_cases $serving'
add_red 62 cases_refused "NOT  it changes nothing"
add_plant install.zsh '  check_cases $serving' '  (( ! ${#binaries} )) || change_binaries; check_cases $serving'
add_red 63 cases_refused "NOT  it leaves the bin dir's cybrid"
add_plant install.zsh '    filled=$(cybri_fill_cases $cybri_cases_template $name) || exit 1' '    filled=$(cybri_fill_cases $cybri_cases_template $name) || true'
add_red 64 cases_refused "NOT  the install passes when the cases template has a place that its fill does not fill"
add_plant install.zsh '    out=$(print -r -- $policy_text | $bin cases /dev/stdin <(print -r -- $filled) 2>&1) || rc=$?' '    out=$({ cat $cybri_policy 2>/dev/null || print -r -- $policy_text; } | $bin cases /dev/stdin <(print -r -- $filled) 2>&1) || rc=$?'
add_red 65 cases_refused "NOT  it checks the policy that it writes"
# The approver's public key in the policy (hv's decision 94).
add_plant install.zsh '  approver_key=$pair' '  approver_key="$cybri_key_type ${seen[1]}"'
add_red 66 approver_key "NOT  the policy holds the approver's public key"
add_plant layout-added.zsh '      cybri_record_approver_key="$part[4] $part[5]"' '      cybri_record_approver_key=$part[4]'
add_red 67 approver_key "probe: NOT  the policy is the install's fill of this checkout's template, for the record's identities and approver"
add_plant probe.zsh 'for line in ${(f)policy_diff}; do say "the policy differs from the fill: $line"; done' ':'
add_red 68 probe "NOT  it shows the line of the policy that differs"
add_plant install.zsh '    read_approver $address' '    read_approver $address; approver_key=${approver_key%% *}'
add_red 69 approver_key "NOT  the policy holds the approver's public key, from the second form"
add_plant layout-added.zsh '  (( ${#cybri_record_names} )) || die "no identity'\''s name in $record"' '  true'
add_red 70 record_refused "NOT  the second form passes with a record of the approver's line alone"
add_plant install.zsh '  print -r -- "$type $key" | ssh-keygen -l -f - >/dev/null 2>&1 || die "ssh-keygen cannot read the key in $file"' '  true'
add_red 71 approver_key "NOT  the first form passes with a cut public key"
add_plant install.zsh '  (( ${#file_lines} <= 1 )) || die "$file holds more than one line: give the file of one public key"' '  true'
add_red 72 approver_key "NOT  the first form passes with a public key file of two keys"
# The loader of the layout files (I1856652).
add_plant load.zsh 'source $here/layout-macos.zsh' 'true'
add_red 73 install "cybri_macos: parameter not set"
# The record of the install's temp files (Iceea221).
add_plant install.zsh '  print -r -- $1 >>$cybri_temps_record' '  :'
add_red 74 temps_record "NOT  the record names the temp file of each binary and of the policy, in the install's order"
add_plant remove.zsh 'if [[ -f $cybri_temps_record ]]; then' 'if false; then'
add_red 75 temps_record "NOT  the remove passes with a record that it cannot read"
add_plant remove.zsh '    [[ (${place:h} == $cybri_bin_dir || ${place:h} == $cybri_config_dir) && $place == *$cybri_temp_suffix ]] ||' '    true ||'
add_red 76 temps_record "NOT  the remove passes with a record that names a file in another dir"
# The test that the last line of a file has no newline (Ic0fe1ff).
add_plant helpers.zsh '  [[ -n $last ]]' '  false'
add_red 77 newline_refused "NOT  the install records the newline that it adds"
# The one parser of a key line, and the identity's mark (Ie3ad352).
add_plant layout-added.zsh 'cybri_identity_mark=cybri' 'cybri_identity_mark=cybri-agent'
add_red 78 probe "probe: NOT  the install reads the record of the key lines, by its rules of a valid record"
# The writer of the copied build's record, beside its reader (I63cfff2).
add_plant layout-added.zsh '  text="tree $tree"' '  text="tree  $tree"'
add_red 79 install "names no tree, or more than one"
add_plant layout-added.zsh '    [[ -z $state ]] ||' '    true ||'
add_red 80 copied_writer "NOT  it says that native/rust differs from HEAD"
add_plant layout-added.zsh '      cybri_check_fresh $release $name' '      :'
add_red 81 copied_writer "NOT  the writer passes for a build with no dep-info files"
# The remove's read of the record of the temp files (Iceea221, the critic's
# read of the Highlander fixes).
add_plant remove.zsh '  recorded=(${(f)"$(<$cybri_temps_record)"})' '  recorded=(${(f)"$(cat -- $cybri_temps_record 2>/dev/null || true)"})'
add_red 82 temps_record "NOT  the remove passes with a record that it cannot read"

# The jobs that run come from cybrid running (I204218a, helpers.zsh).
add_plant helpers.zsh '  $cybri_bin_dir/cybrid running $cybri_policy ||' '  true ||'
add_red 83 remove "NOT  the remove asks cybrid for the jobs that run, on the install's policy"
add_plant helpers.zsh '    die "cybrid running cannot list' '    true || die "cybrid running cannot list'
add_red 84 remove_old_cybrid "NOT  the remove passes with a cybrid that cannot list the jobs that run"
add_red 84 probe "NOT  the probe passes when cybrid cannot list the jobs that run"
add_plant probe.zsh '  cybri_read_jobs' '  cybri_jobs=()'
add_red 85 probe "NOT  the probe names the job that runs, from cybrid running"
add_plant helpers.zsh '  [[ -x $cybri_bin_dir/cybrid && -f $cybri_policy ]]' '  [[ -x $cybri_bin_dir/cybrid ]]'
add_red 86 remove_no_policy "NOT  the remove passes with no policy file and no plist"

# The secrets' directory comes from cybrid places (I3a97144, helpers.zsh).
add_plant probe.zsh 'is in the data dir, which the remove takes away" secrets_in_data_dir' 'is in the data dir, which the remove takes away" true'
add_red 87 secrets_outside "NOT  it says NOT for the place"
add_plant install.zsh '  fi || die "$serving places gives no list' '  fi || : "$serving places gives no list'
add_red 88 secrets_outside "NOT  it says that cybrid gives no list of the install's places"
add_plant probe.zsh 'for its policy" cybri_read_places' 'for its policy" true; cybri_read_places'
add_red 89 secrets_outside "NOT  it says NOT for cybrid's places"

# The socket's place comes from cybrid places, and the client finds it by
# XDG_STATE_HOME, with no --socket (I2a15b32).
add_plant install.zsh '  [[ ${${socket:h}:a} == ${cybri_socket_dir:a} ]] ||' '  true ||'
add_red 90 socket_outside "NOT  the install passes when cybrid would put its socket outside the socket dir"
add_plant helpers.zsh '  XDG_STATE_HOME=${cybri_socket_dir:h} $cybri_bin_dir/cybri "$@"' '  $cybri_bin_dir/cybri "$@"'
add_red 91 socket_outside "NOT  its client asks for facts with that XDG_STATE_HOME, and no --socket"
add_plant install.zsh 'state_home=${cybri_socket_dir:h} env socket' 'state_home= env socket'
add_red 92 socket_outside "NOT  it asks cybrid for the places in the agent's XDG_STATE_HOME"

# The fixes of the second critic-shell read of the jobs that run (I204218a):
# the agent's plist with no policy file stops the remove, and the probe says
# NOT for a list that it cannot ask for.
add_plant helpers.zsh '  [[ -f $cybri_policy || ! ( -e $cybri_unit_file || -L $cybri_unit_file ) ]] ||' '  true ||'
add_red 93 remove_no_policy "NOT  the remove passes with no policy file and the agent's plist"
add_plant probe.zsh '  cybri_can_serve || return 1' '  true || return 1'
add_red 94 probe "NOT  it says NOT for the list of the jobs, which it cannot ask for"

# The names come from cybrid names (If70c182, helpers.zsh): the probe asks
# it for the names of the record of the key lines.
add_plant probe.zsh 'as an identity'"'"'s name" record_names_hold' 'as an identity'"'"'s name" true'
add_red 95 reserved_refused "NOT  it says NOT for the record's names"

# The type of the approver's key comes from cybrid's reader (I5179890): a
# check of the type in the install would refuse the key before the reader,
# with the install's own words. An identity's key stays ed25519 alone.
add_plant install.zsh '  approver_key=$pair' '  [[ ${pair%% *} == $cybri_key_type ]] || die "$file holds no ed25519 public key"; approver_key=$pair'
add_red 96 real_cases "NOT  cybrid's reader refuses the type of the key"
add_plant install.zsh '    [[ ${pair%% *} == $cybri_key_type ]] || die "$file holds no ed25519 public key"' '    true'
add_red 97 approver_key "NOT  the first form passes with an identity's key that is not ed25519"
# The remove stops with no cybrid while cybrid's service is there (the
# third critic-shell read of I204218a's fix, its medium 3).
add_plant helpers.zsh '    ! cybri_service_there ||' '    true ||'
add_red 98 remove_no_cybrid "NOT  the remove passes with no cybrid while the agent is in the user domain"
# The install tells a refused name from a cybrid that cannot check it (the
# third critic-shell read, its low 4).
add_plant install.zsh '  (( rc == 1 )) || die "$serving names cannot check' '  true || die "$serving names cannot check'
add_red 99 reserved_refused "NOT  it says that cybrid cannot check the name"
# The parser keeps the quote and the backslash out of the approver's type
# (the third critic-shell read, its low 5).
add_plant layout-added.zsh "cybri_type_form='[^[:space:]\"\\\\]+'" "cybri_type_form='[^[:space:]]+'"
add_red 100 record_refused "NOT  the second form passes with an approver's type that holds a quote and a backslash"
# With no cybrid and no service, the remove reads each job's lock as cybrid
# does (I8311b73, helpers.zsh), and on Linux the unit's link and the unit
# active in the user manager are signs of cybrid's service.
add_plant helpers.zsh '    [[ -z $held ]] ||' '    true ||'
add_red 101 remove_held_lock "NOT  the remove passes with no cybrid and no agent while a job's lock is held"
add_red 101 linux_service_signs "NOT  the query of the jobs passes with no cybrid and no service while a job's lock is held"
add_plant helpers.zsh '  (( rc != 10 )) || die "perl cannot open the lock $1: $words"' '  (( rc != 10 )) || return 1'
add_red 102 remove_held_lock "NOT  the remove passes with a job's lock that it cannot read"
add_plant helpers.zsh '  [[ -e $cybri_unit_file || -L $cybri_unit_file || -e $cybri_unit_wants || -L $cybri_unit_wants ]]' '  [[ -e $cybri_unit_file || -L $cybri_unit_file ]]'
add_red 103 linux_service_signs "NOT  the link in default.target.wants is a sign of the service"
add_plant helpers.zsh '    cybri_unit_placed || cybri_unit_active' '    cybri_unit_placed'
add_red 104 linux_service_signs "NOT  it asks the user manager"
# The guards of the jobs' locks and of systemctl's answer (the critic-shell
# read of dc-2): a failed read of the locks, a jobs dir that cannot be read,
# and a systemctl that cannot tell each stop the script.
add_plant helpers.zsh '    held=$(cybri_held_jobs) || die' '    held=$(cybri_held_jobs) || true; : die'
add_red 105 remove_held_lock "NOT  the remove passes with a job's lock that it cannot read"
add_plant helpers.zsh '    [[ -r $dir && -x $dir ]] || die "the script cannot read $dir"' '    true || die "the script cannot read $dir"'
add_red 106 remove_held_lock "NOT  it says that it cannot read the jobs dir"
add_plant helpers.zsh '  die "systemctl cannot tell whether $cybri_unit is active' '  (( rc == 4 )) || return 1; die "systemctl cannot tell whether $cybri_unit is active'
add_red 107 linux_service_signs "NOT  it says that systemctl cannot tell, with systemctl's words"
# The exit 4 of a unit that is not there (Ibbd3a2e): the test of 3 alone that
# was there before, and a test that takes each exit 4, whatever the load state.
add_plant helpers.zsh '  if (( rc == 4 )); then' '  if false; then'
add_red 108 linux_service_signs "NOT  it says nothing"
add_plant helpers.zsh '    [[ $load != not-found ]] || return 1' '    return 1'
add_red 109 linux_service_signs "NOT  it says that systemctl cannot tell, with the load state"

# Each case must have a plant, and each plant a case.
for name in $all_cases; do
  (( ${reds_case[(Ie)$name]} )) || {
    print -r -- "try-macos: the case $name has no plant" >&2
    exit 1
  }
done
for n in {1..${#plant_files}}; do
  (( ${reds_plant[(Ie)$n]} )) || {
    print -r -- "try-macos: the plant $n names no case" >&2
    exit 1
  }
done

missed=()
for n in {1..${#plant_files}}; do
  copy=$root/red-$n/kovacs
  mkdir -p ${copy:h}
  cp -R $here $copy
  plant "$copy/${plant_files[n]}" "${plant_olds[n]}" "${plant_news[n]}"
  for i in {1..${#reds_plant}}; do
    [[ ${reds_plant[i]} == $n ]] || continue
    name=${reds_case[i]}
    text=${reds_text[i]}
    if run_case $copy $name; then
      print -r -- "try-macos: plant $n in ${plant_files[n]}: case $name passed, and it must fail"
      sed 's/^/  | /' $root/case.$name.log
      missed+=("$n:$name")
    elif grep -qF -- "$text" $root/case.$name.log; then
      print -r -- "try-macos: plant $n in ${plant_files[n]}: case $name fails, as it must, with: $text"
    else
      print -r -- "try-macos: plant $n in ${plant_files[n]}: case $name fails, but not with: $text"
      sed 's/^/  | /' $root/case.$name.log
      missed+=("$n:$name")
    fi
  done
done
if (( ${#missed} )); then
  print -r -- "try-macos: ${#missed} reds of the plants were not as planned: ${(j:, :)missed}"
  exit 1
fi
print -r -- "try-macos: each of the ${#plant_files} plants failed each of the ${#reds_plant} cases that it names, each with its own text"
