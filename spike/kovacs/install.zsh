#!/usr/bin/env zsh
# install.zsh: the spike's install of Cybri on kovacs, in hv's own account
# (ST1d6c2e2/530a, hv's decisions 16, 29, and 42). With remove.zsh, it is
# the tree's record of each file and each line that the install puts on
# kovacs. README.md, beside it, records what else the spike puts on kovacs,
# and how each part goes. Nothing in it needs root or changes Molt, and no
# private key goes through it: --key takes the file of a public key.
#
# Run it on kovacs, in a clean checkout of the Cybri tree at the revision
# under test, after bin/devbin build has built the release binaries there.
#
# Usage:
#   install.zsh [--dry-run] --from <address> --key <name>=<public key file>...
#               [--approver <name>=<public key file>]
#   install.zsh [--dry-run] [--binaries] [--policy [--approver <name>=<public key file>]]
#
# The first form refuses to start if one of the install's places is there
# already (layout.zsh), so that each place that remove.zsh takes away is the
# install's own. It also refuses an authorized_keys that is not one plain
# file of this user's own, and a user manager that sets XDG_STATE_HOME to
# another place than the layout's. Its last check runs the cases of the
# policy (check_cases, package 12) with the build's cybrid on the filled
# policy, and stops on a miss. It makes each check before its first
# change, and it writes each record before the thing that the record names,
# so that a stop part way leaves nothing that the remove cannot find: so the
# name of each temp file, from which a new binary or a new policy goes into
# its place by a rename, goes into the record of the temp files first
# (helpers.zsh). Then it
# puts these in place, in this order:
#   1. devbin's gates' HOME and their links dir, in the install's data dir
#      (gates.zsh): one link for each tool that the gates run whose file,
#      the first in the dirs of devbin's PATH in window 2, is not in a
#      system dir, to that file, and none to brew;
#   2. the binaries cybri, cybrid, and cywkr of this checkout's build, in the
#      bin dir, with the revision and the sha256 of each in the record;
#   3. the policy file, from policy.json.in, with this account's places, the
#      gates' HOME, and a PATH for devbin of the links dir and the system's
#      dirs alone, one identity for each key, whose grant can use the
#      project devbin up to the ceiling build, and the approver's name and
#      public key, or null with no --approver (hv's decision 94: cybrid
#      checks the signature of each approval with that key);
#   4. a bare mirror for each project: devbin's is empty, and proof's holds
#      one commit of proof/, whose id is the same on each install;
#   5. the secrets' directory, in the state dir, at mode 0700 and empty
#      (layout-added.zsh): hv writes each secret's value there by hand;
#   6. cybrid's user unit, which runs cybrid serve <policy file> with the
#      default KillMode, then systemctl --user daemon-reload and
#      enable --now, and a check that cybrid answers facts;
#   7. one line for each key, appended to authorized_keys after it is in the
#      record, in the form of hv's decision 29: restrict, from="<address>",
#      and command="<bin dir>/cybrid bridge --identity <name>", then the
#      public key and the comment cybri:<name>. The approver's line has the
#      same form, with the comment cybri-approver:<name>. If the file's last
#      line has no newline, the install first records the file's sha256, and
#      then ends that line.
# The address is an argument, so the tree does not hold it.
#
# The second form changes an install, from a checkout whose layout.zsh is
# the install's. It makes each check of each part before the first change.
# --binaries puts this checkout's binaries in place of the ones in the
# record, each by a rename, so that the running cybrid's file is not
# written. --policy makes the gates' HOME and their links dir again, makes
# the secrets' directory if it is not there, and writes the policy from this
# checkout's template, for the identities and the approver in the record of
# the key lines, with the approver's public key from its line, by a rename.
# --approver, with --policy, also names a new approver in the policy, with
# its public key, and appends its key line, after it is in the record, with
# the address of the record's lines. The form refuses an
# approver when the record holds one, and when the first form ended the last
# line of authorized_keys and that line has no newline again
# (check_newline). Before its first change, --policy runs the cases of the
# policy (check_cases) with the binary that will serve the new policy: this
# checkout's build with --binaries, else the binary in the bin dir. So a
# binary that cannot read the new policy, or that has no mode cases, stops
# the form before any change. Then the form restarts cybrid's unit once.
# Each job runs on in its own unit.
#
# A build is this checkout's when each source file that cargo's dep-info
# file beside a binary lists is there and no newer than that binary. cargo
# relinks a binary only when one of its own inputs changes, so a change that
# no binary reads needs no new build. cargo does not list Cargo.lock or a
# Cargo.toml, so a change to them alone, with no build after it, is not seen.
#
# --dry-run prints each step, with each exact key line, and changes nothing.
#
# On macOS, eg gyges (ST1d6c2e2/977d), layout-macos.zsh puts cybrid's
# launchd agent in the place of the user unit, and the steps change so:
#   1. the install makes the empty task's HOME of gyges's policy, and no
#      gates' dir;
#   3. the policy comes from policy-gyges.json.in, with the task's HOME and
#      PATH;
#   4. the install makes the mirror of devbin alone;
#   6. the install writes the agent's plist in its data dir, and bootstraps
#      it into the account's user domain of launchd. It refuses a user
#      domain that holds the agent already.
# The second form refuses an agent that is not in the user domain, eg after
# a restart of the host, before its first change. It restarts the agent
# with launchctl kickstart, and waits until the old cybrid has gone before
# it reads facts. A build that
# another host made, eg rhadamanth's for gyges, comes with the record
# copied-build.sha256 beside the binaries (check_copied).
emulate -R zsh
setopt err_exit pipe_fail no_unset

who=install
here=${0:A:h}
source $here/load.zsh
checkout=${here:h:h}
build=$checkout/native/rust/target/release
copied_build=$build/copied-build.sha256

usage() {
  print -r -- "usage: install.zsh [--dry-run] --from <address> --key <name>=<public key file>... [--approver <name>=<public key file>]" >&2
  print -r -- "       install.zsh [--dry-run] [--binaries] [--policy [--approver <name>=<public key file>]]" >&2
  exit 2
}

dry=() from=() keys=() approver=() binaries=() policy=()
zparseopts -D -F -- -dry-run=dry -from:=from -key+:=keys -approver+:=approver -binaries=binaries -policy=policy || usage
(( $# == 0 && ${#approver} <= 2 )) || usage

# Refuses a checkout that is not clean, so that each file that the install
# takes from it is the revision's.
clean_checkout() {
  local state
  state=$(git -C $checkout status --porcelain)
  [[ -z $state ]] || die "the checkout $checkout is not clean"
}

# Refuses a build that another host made, if it is not a build of this
# checkout's Rust tree. Its dep-info files name the other host's paths, so
# the copy comes with a record of its own beside the binaries,
# copied-build.sha256: a line "tree <id>" with the id of the native/rust
# tree that the build read, and a line "<sha256>  <name>" for each binary.
# This checkout's native/rust must be that tree, and each binary must have
# its sha256 in the record.
check_copied() {
  local text name line tree
  local -a lines trees
  text=$(<$copied_build)
  lines=(${(f)text})
  trees=(${${(M)lines:#tree *}#tree })
  (( ${#trees} == 1 )) && [[ $trees[1] =~ '^[0-9a-f]{40}$' ]] ||
    die "$copied_build names no tree, or more than one"
  tree=$(git -C $checkout rev-parse HEAD:native/rust)
  [[ $tree == $trees[1] ]] ||
    die "this checkout's native/rust is $tree, not the tree $trees[1] that the copied build read"
  for name in $cybri_binaries; do
    line=$(cybri_record_line $build/$name $name)
    (( ${lines[(Ie)$line]} )) || die "$build/$name is not the binary in $copied_build"
  done
}

# The revision of this checkout. The checkout must be clean, and each binary
# must be its build: by cargo's dep-info files, or, for a copied build, by
# its record.
revision() {
  local name
  clean_checkout
  if [[ -e $copied_build ]]; then
    check_copied
  else
    for name in $cybri_binaries; do
      cybri_check_fresh $build $name
    done
  fi
  git -C $checkout rev-parse HEAD
}

# Refuses a build that does not hold each binary.
check_build() {
  local name
  for name in $cybri_binaries; do
    [[ -f $build/$name && -x $build/$name ]] || die "no built $name in $build: run bin/devbin build first"
  done
}

# Refuses each place of the install that is there already, also as a link
# that points to no file, and an authorized_keys that is not one plain file.
check_free() {
  local place name
  for name in $cybri_binaries; do
    [[ ! -e $cybri_bin_dir/$name && ! -L $cybri_bin_dir/$name ]] || die "$cybri_bin_dir/$name is there already"
  done
  for place in $cybri_dirs $cybri_unit_file; do
    [[ ! -e $place && ! -L $place ]] || die "$place is there already"
  done
  if [[ -n $cybri_macos ]] && cybri_agent_loaded; then
    die "the account's user domain of launchd holds the service $cybri_unit already"
  fi
  cybri_check_keys_file
}

# Refuses a user manager that sets XDG_STATE_HOME to a place other than the
# layout's, because cybrid then makes its socket in that place. On macOS the
# agent's plist sets XDG_STATE_HOME to the layout's, so there is nothing to
# check.
check_state_home() {
  local env state_home
  [[ -z $cybri_macos ]] || return 0
  env=$(systemctl --user show-environment)
  state_home=${${(M)${(f)env}:#XDG_STATE_HOME=*}#XDG_STATE_HOME=}
  [[ -z $state_home || $state_home == ${cybri_socket_dir:h} ]] ||
    die "the user manager sets XDG_STATE_HOME=$state_home, so cybrid's socket would not be in $cybri_socket_dir"
}

# Refuses a list of the gates' tools that names a tool that the gates must
# not run.
check_gates_tools() {
  local tool
  for tool in $gates_never; do
    (( ! ${gates_tools[(Ie)$tool]} )) || die "gates.zsh names $tool among the gates' tools, which the gates must not run"
  done
}

# True if the name keeps the rule of the model's IdentityName (model::ids),
# by its form in layout-added.zsh.
identity_name() {
  [[ $1 =~ "^${cybri_name_form}\$" ]]
}

# The name that stands for the host's own user in a comlog
# (host::admission::LOCAL). The host's policy refuses an identity and an
# approver of that name, so the install refuses it before any change.
# not_reserved <what> <name> stops the install if the name is that name.
reserved_name=local
not_reserved() {
  [[ $2 != $reserved_name ]] || die "$1 is $2, the name of the host's own user, which the policy refuses"
}

# True if the value of --key or --approver has the form <name>=<file>, with
# a name and a file. zparseopts keeps the value of --key=<name>=<file> as
# =<name>=<file>, which has no name, so the usage stops it.
name_and_file() {
  [[ $1 =~ '^[^=]+=.' ]]
}

# The type and the key of the one ed25519 public key in the file $1, as one
# line, "<type> <key>". The type is layout-added.zsh's cybri_key_type, one of
# the types of host::approval's KEY_TYPES (hv's decision 95). It refuses a
# file that is not there, a file that
# holds a private key, a second line, no key line, a key of another type or
# not in base64, a key that ssh-keygen cannot read, eg a cut one, which the
# policy would hold and which would verify no signature, and a key that
# authorized_keys holds. A caller reads it by an assignment with || exit 1,
# because its die ends only the subshell of $(...).
read_key_file() {
  local file=$1 type= key= rest=
  local -a file_lines
  [[ -f $file ]] || die "no public key file $file"
  if cybri_holds -F -- 'PRIVATE KEY' $file; then
    die "$file holds a private key: give the file of the public key"
  fi
  file_lines=(${(f)"$(<$file)"})
  (( ${#file_lines} <= 1 )) || die "$file holds more than one line: give the file of one public key"
  read -r type key rest <$file || [[ -n $type ]] || die "no key line in $file"
  [[ $type == $cybri_key_type ]] || die "$file holds no ed25519 public key"
  [[ $key =~ "^${cybri_key_form}\$" ]] || die "$file holds no key in base64"
  print -r -- "$type $key" | ssh-keygen -l -f - >/dev/null 2>&1 || die "ssh-keygen cannot read the key in $file"
  if cybri_holds -F -- "$key" $cybri_authorized_keys; then
    die "the key of $file is in $cybri_authorized_keys already"
  fi
  print -r -- "$type $key"
}

# Each identity's name and its key line, from each --key <name>=<file>, as
# zparseopts keeps them: an option, then its value. A name keeps the rule of
# identity_name, and is not the host's reserved name (not_reserved). The
# file holds one ed25519 public key that authorized_keys does not hold, and
# that no other --key of this install names.
names=() seen=() lines=()
read_keys() {
  local opt spec name file pair key
  (( ${#keys} )) || usage
  for opt spec in "${keys[@]}"; do
    name_and_file "$spec" || usage
    name=${spec%%=*} file=${spec#*=}
    identity_name "$name" || die "the identity $name breaks the rule of an IdentityName"
    not_reserved "the identity" "$name"
    (( ! ${names[(Ie)$name]} )) || die "the identity $name comes twice"
    pair=$(read_key_file $file) || exit 1
    key=${pair#* }
    (( ! ${seen[(Ie)$key]} )) || die "the key of $file comes twice in this install"
    names+=($name)
    seen+=($key)
    lines+=("$(cybri_key_line $address $name ${pair%% *} $key)")
  done
}

# The approver (package 17, hv's decision 91), from --approver <name>=<file>:
# its name, which keeps the rule of identity_name, is not the host's
# reserved name, and is no identity's; its public key, which the policy holds
# for cybrid's check of each approval's signature (hv's decision 94); and its
# key line for the address $1 (cybri_approver_line), which joins lines. The
# file holds one ed25519 public key that authorized_keys does not hold, and
# that no --key of this install names.
approver_name= approver_key=
read_approver() {
  local spec=$approver[2] file pair key
  name_and_file "$spec" || usage
  approver_name=${spec%%=*} file=${spec#*=}
  identity_name "$approver_name" || die "the approver $approver_name breaks the rule of an IdentityName"
  not_reserved "the approver" "$approver_name"
  (( ! ${names[(Ie)$approver_name]} )) || die "the approver $approver_name is an identity's name too"
  pair=$(read_key_file $file) || exit 1
  key=${pair#* }
  (( ! ${seen[(Ie)$key]} )) || die "the key of $file is an identity's key too"
  seen+=($key)
  approver_key=$pair
  lines+=("$(cybri_approver_line $1 $approver_name ${pair%% *} $key)")
}

# The identities' names, from the record of the key lines: the comment
# cybri:<name> at the end of each line. A line that ends in the approver's
# comment, cybri-approver:<name>, gives the approver's name instead
# (cybri_line_kind, layout-added.zsh), and its public key (cybri_line_key),
# and the record holds one such line at most. It refuses a record that it
# cannot read, an empty line, a name that breaks the rule, the host's
# reserved name, a name that comes twice, an approver's line with no key, an
# approver that is an identity too, and a record with no identity. grep
# finds an empty line, as in the remove's check of the record, because a
# read by $(<file) drops the empty lines at the file's end.
read_names() {
  local text line kind name
  [[ -s $cybri_keys_record ]] || die "no line in $cybri_keys_record: run the first form first"
  ! cybri_holds -x '' -- $cybri_keys_record || die "$cybri_keys_record has an empty line"
  text=$(<$cybri_keys_record)
  for line in "${(@f)text}"; do
    kind=$(cybri_line_kind "$line")
    name=${kind#* }
    if [[ $kind == approver\ * ]]; then
      identity_name "$name" ||
        die "a line of $cybri_keys_record ends in no approver's name: $(cybri_masked $line)"
      not_reserved "the approver in $cybri_keys_record" "$name"
      [[ -z $approver_name ]] || die "$cybri_keys_record holds the line of a second approver, $name"
      approver_name=$name
      approver_key=$(cybri_line_key "$line") ||
        die "a line of $cybri_keys_record holds no approver's key: $(cybri_masked $line)"
      continue
    fi
    identity_name "$name" ||
      die "a line of $cybri_keys_record ends in no identity's name: $(cybri_masked $line)"
    not_reserved "an identity in $cybri_keys_record" "$name"
    (( ! ${names[(Ie)$name]} )) || die "the identity $name comes twice in $cybri_keys_record"
    names+=($name)
  done
  (( ${#names} )) || die "no identity's name in $cybri_keys_record"
  [[ -z $approver_name ]] || (( ! ${names[(Ie)$approver_name]} )) ||
    die "the approver $approver_name in $cybri_keys_record is an identity's name too"
}

# The address of the record's key lines, from the from option of each line:
# one IPv4 address, the same in each line. The second form gives it to a new
# approver's line, so that the form needs no --from.
record_address() {
  local text line address=
  text=$(<$cybri_keys_record)
  for line in "${(@f)text}"; do
    [[ $line =~ "^restrict,from=\"(${cybri_address_form})\"," ]] ||
      die "a line of $cybri_keys_record has no from option with one address: $(cybri_masked $line)"
    [[ -z $address || $address == $match[1] ]] || die "the lines of $cybri_keys_record name more than one address"
    address=$match[1]
  done
  print -r -- $address
}

# note_temp <file>: records the name of a temp file (helpers.zsh) in the
# record of the temp files, if the record does not hold it yet, before the
# install writes the file. So the remove can find each temp file that a stop
# part way left, by its name in the record. The config dir is there before
# the first temp file.
note_temp() {
  (( ! ${#dry} )) || return 0
  if [[ -f $cybri_temps_record ]] && cybri_holds -xF -- $1 $cybri_temps_record; then
    return 0
  fi
  print -r -- $1 >>$cybri_temps_record
}

# Puts one binary in place by a rename in the bin dir, so that no running
# program's file is written. The new file has its temp name (helpers.zsh),
# which the remove takes away if a stop leaves it.
put_binary() {
  local name=$1 next
  next=$(cybri_binary_next $name)
  note_temp $next
  run install -m 0755 $build/$name $next
  run mv -f -- $next $cybri_bin_dir/$name
}

# binaries_record <rev>: the text of the record of this checkout's build:
# the line "revision <rev>", and then one cybri_record_line for each binary.
# The first form writes it, and the second form's check sets new from it. A
# caller reads it by a plain assignment, so that err_exit stops the install
# when a digest fails: a || after the assignment would turn err_exit off in
# it, and the record would get a line with no digest.
binaries_record() {
  local name
  print -r -- "revision $1"
  for name in $cybri_binaries; do
    cybri_record_line $build/$name $name
  done
}

# Writes the record of the revision and of each binary's sha256, from the
# build, and then puts each binary in place.
put_binaries() {
  local name text
  text=$(binaries_record $1)
  say "write $cybri_binaries_record"
  (( ${#dry} )) || print -r -- $text >$cybri_binaries_record
  for name in $cybri_binaries; do
    put_binary $name
  done
}

# Checks the cases of this checkout (cybri_cases_template, layout-added.zsh)
# on the filled policy $policy_text, with the binary $1 that will serve that
# policy, once for each identity, before the first change (package 12, hv's
# decision 89). cybrid cases reads the policy on a pipe through /dev/stdin,
# and each filled cases text by a process substitution, so the check writes
# no file. The fill comes first, on its own, so that its refusal stops the
# install: a process substitution loses its exit. On the host, cybrid reads
# the policy for its own OS, as its serve does. Each exit that is not 0
# stops the install, with cybrid's lines: a miss, a policy or a cases file
# that cybrid cannot read, or a binary with no mode cases, eg each build
# before the host bank.
check_cases() {
  local bin=$1 name rc out filled
  local -a lines
  for name in $names; do
    filled=$(cybri_fill_cases $cybri_cases_template $name) || exit 1
    rc=0
    out=$(print -r -- $policy_text | $bin cases /dev/stdin <(print -r -- $filled) 2>&1) || rc=$?
    if (( rc != 0 )); then
      print -r -- $out >&2
      die "the cases of ${cybri_cases_template:t} for $name do not hold with $bin, exit $rc: its lines are above"
    fi
    lines=(${(f)out})
    say "the cases of ${cybri_cases_template:t} for $name, with $bin: ${lines[-1]-no line}"
  done
}

# Writes the filled policy $1 beside the policy, under its temp name
# (helpers.zsh), and puts it in the policy's place by a rename, so that
# cybrid never reads half a file. The remove takes the temp file away if a
# stop leaves it.
write_policy() {
  local next
  next=$(cybri_policy_next)
  say "write $cybri_policy"
  (( ${#dry} )) || {
    note_temp $next
    print -r -- $1 >$next
    mv -f -- $next $cybri_policy
  }
}

# Makes the gates' HOME and their links dir, if they are not there, and puts
# in the links dir one link for each tool of gates_tools whose first file in
# gates_sources is not in a system dir, to that file (gates.zsh). A tool gets
# no link if it has no file, if its file is in a system dir, which devbin's
# PATH holds, or if its file cannot run with devbin's PATH. A link that is
# not made again goes away.
put_gates_dirs() {
  local tool target link
  local -a linked in_system missing cannot
  run mkdir -p -m 0700 $gates_home $gates_bin
  for tool in $gates_tools; do
    if ! target=$(gates_target $tool); then
      missing+=($tool)
    elif gates_in_system $target; then
      in_system+=($tool)
    elif ! gates_runs $target; then
      cannot+=($tool)
    else
      run ln -sfn -- $target $gates_bin/$tool
      linked+=($tool)
      continue
    fi
    [[ ! -L $gates_bin/$tool ]] || run rm -f -- $gates_bin/$tool
  done
  for link in $gates_bin/*(N@); do
    (( ${gates_tools[(Ie)${link:t}]} )) || run rm -f -- $link
  done
  say "the gates' links dir has a link for: ${(j:, :)linked:-no tool}"
  (( ! ${#in_system} )) ||
    say "devbin's PATH finds these tools in the system's dirs, with no link: ${(j:, :)in_system}"
  (( ! ${#cannot} )) ||
    say "no link for these tools, whose file cannot run with devbin's PATH: ${(j:, :)cannot}"
  (( ! ${#missing} )) ||
    say "no file for these tools in devbin's PATH of window 2: ${(j:, :)missing}: the gates' tests that need them skip"
}

# The dirs of a task: on macOS, the empty task's HOME of gyges's policy; on
# Linux, the gates' HOME and their links dir.
put_task_dirs() {
  if [[ -n $cybri_macos ]]; then
    run mkdir -p -m 0700 $cybri_task_home
  else
    put_gates_dirs
  fi
}

# Refuses a secrets' directory (layout-added.zsh) that is there and is not a
# plain directory of this user's own with no group or other bits, as
# cybrid's read of a value needs. Its files are hv's values, which the
# install neither reads nor changes. It changes nothing.
check_secrets_dir() {
  local fault
  [[ -e $cybri_secrets_dir || -L $cybri_secrets_dir ]] || return 0
  fault=$(cybri_secrets_dir_fault)
  [[ -z $fault ]] || die $fault
}

# Makes the secrets' directory, empty, at mode 0700, if it is not there. The
# first form makes it in its new state dir, so it is empty.
put_secrets_dir() {
  local dir=$cybri_secrets_dir
  if [[ -e $dir || -L $dir ]]; then
    say "the secrets' directory $dir is there, and the install leaves it as it is"
    return 0
  fi
  run mkdir -m 0700 -- $dir
  say "the secrets' directory $dir is empty: hv writes each secret's value there by hand, at mode 0600"
}

# Refuses a list of the gates' tools that names a tool that the gates must
# not run, on Linux, where the gates run.
check_task_tools() {
  [[ -n $cybri_macos ]] || check_gates_tools
}

# Makes the one commit of proof/, from the files that the checkout's HEAD
# holds, in a work tree of its own, with git's own defaults and no config of
# the account's, so that its id is the same on each install. Then it pushes
# the commit to the main of the mirror. The author is the spike, at an
# address that no mail reaches. The work tree is in the install's data dir,
# so that if a step fails, the remove takes it away with that dir.
commit_proof() {
  local mirror=$1 work=$cybri_data_dir/proof-work main
  mkdir -m 0700 -- $work
  (
    export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
    export GIT_AUTHOR_NAME='Cybri spike' GIT_AUTHOR_EMAIL=spike@cybri.invalid
    export GIT_AUTHOR_DATE=2026-11-28T00:00:00Z
    export GIT_COMMITTER_NAME=$GIT_AUTHOR_NAME GIT_COMMITTER_EMAIL=$GIT_AUTHOR_EMAIL
    export GIT_COMMITTER_DATE=$GIT_AUTHOR_DATE
    git -C $work init --quiet --initial-branch=main
    git -C $checkout archive HEAD:spike/kovacs/proof | tar -x -C $work
    git -C $work add --all
    git -C $work commit --quiet --message 'proof: a job that holds its task for a time (ST1d6c2e2/530a)'
    git -C $work push --quiet $mirror main
  )
  rm -rf -- "${work:?}"
  main=$(git -C $mirror rev-parse main)
  say "the main of $mirror is $main"
}

# Makes a bare mirror for each project: devbin's is empty, and proof's, if
# the layout has the project proof, holds the one commit of proof/.
put_mirrors() {
  local project
  for project in $cybri_projects; do
    run git init --quiet --bare $cybri_repos_dir/$project.git
  done
  (( ${cybri_projects[(Ie)proof]} )) || return 0
  say "commit proof/ in $cybri_repos_dir/proof.git"
  (( ${#dry} )) || commit_proof $cybri_repos_dir/proof.git
}

# The word for cybrid's service in the install's lines: its user unit on
# Linux, and its launchd agent on macOS.
service_word=unit
[[ -z $cybri_macos ]] || service_word=agent

# True if cybrid's service is there to start cybrid: on Linux, its unit is
# active; on macOS, its agent is in the user domain, where launchd starts it
# again if it stops.
service_active() {
  if [[ -n $cybri_macos ]]; then
    cybri_agent_loaded
  else
    systemctl --user is-active --quiet $cybri_unit
  fi
}

# The service's last lines: on Linux, the unit's journal; on macOS,
# launchctl's print of the agent and the ends of its two log files. Only
# check_active's stop reads them, so a read that fails is no stop here: the
# stop comes next with its own words.
service_lines() {
  if [[ -n $cybri_macos ]]; then
    launchctl print $cybri_agent || true
    tail -n 20 -- $cybri_agent_out $cybri_agent_err || true
  else
    journalctl --user --unit $cybri_unit --lines 20 --no-pager || true
  fi
}

# Waits up to 30 s until cybrid answers facts on its socket. If cybrid's
# service is not there in that time, it shows cybri's own answer and the
# service's last lines, and stops the install. A failure of those reads is
# no stop here, because the stop comes next with its own words.
check_active() {
  local socket=$cybri_socket_dir/cybrid.sock deadline=$(( SECONDS + 30 ))
  until $cybri_bin_dir/cybri --socket $socket facts >/dev/null 2>&1; do
    if (( SECONDS >= deadline )) || ! service_active; then
      $cybri_bin_dir/cybri --socket $socket facts >&2 || true
      service_lines >&2
      die "cybrid's $service_word does not answer facts: cybri's answer and the $service_word's last lines are above${cybri_macos:+. The agent stays in the user domain, where launchd starts cybrid again, until remove.zsh takes it away}"
    fi
    sleep 1
  done
  say "cybrid's $service_word is active, and cybrid answers facts on $socket"
}

# Writes the agent's plist, checks that plutil reads it, and bootstraps it
# into the account's user domain of launchd, which starts cybrid.
put_agent() {
  say "write $cybri_unit_file"
  (( ${#dry} )) || {
    cybri_agent_plist >$cybri_unit_file
    plutil -lint -s $cybri_unit_file || die "plutil does not read $cybri_unit_file as a plist"
  }
  run launchctl bootstrap $cybri_agent_domain $cybri_unit_file
  (( ${#dry} )) || check_active
}

# Writes cybrid's user unit, which keeps the default KillMode, and starts it.
# On macOS it puts the agent in place instead (put_agent).
put_unit() {
  if [[ -n $cybri_macos ]]; then
    put_agent
    return 0
  fi
  local unit="[Unit]
Description=cybrid, the Cybri daemon, for the build spike (ST1d6c2e2)

[Service]
ExecStart=$cybri_bin_dir/cybrid serve $cybri_policy

[Install]
WantedBy=default.target"
  run mkdir -p ${cybri_unit_file:h}
  say "write $cybri_unit_file"
  (( ${#dry} )) || print -r -- $unit >$cybri_unit_file
  run systemctl --user daemon-reload
  run systemctl --user enable --now $cybri_unit
  (( ${#dry} )) || check_active
}

# Appends each key line to the record, and then to authorized_keys, after a
# second check of the file. If the file's last line has no newline, the
# install first records the file's sha256, and then ends that line. So the
# remove can take the newline away again when the file is that file with
# the newline. The last byte comes by an assignment, so that a tail that
# fails stops the install.
put_key_lines() {
  local line last_byte=
  cybri_check_keys_file
  [[ ! -s $cybri_authorized_keys ]] || last_byte=$(tail -c 1 -- $cybri_authorized_keys)
  if [[ -n $last_byte ]]; then
    say "end the last line of $cybri_authorized_keys, after its sha256 is in $cybri_newline_record"
    (( ${#dry} )) || {
      cybri_digest $cybri_authorized_keys >$cybri_newline_record
      print >>$cybri_authorized_keys
    }
  fi
  for line in $lines; do
    say "append to $cybri_authorized_keys: $line"
    (( ${#dry} )) || {
      print -r -- $line >>$cybri_keys_record
      print -r -- $line >>$cybri_authorized_keys
    }
  done
}

# Refuses, before any change, the second form's append of a key line when
# the last line of authorized_keys has no newline and the record of the
# newline that the first form added is there: a second record would take
# the place of the first, and the remove would then keep a newline that the
# file did not have before the install. The last byte comes by an
# assignment, so that a tail that fails stops the install.
check_newline() {
  local last_byte=
  [[ -e $cybri_newline_record ]] || return 0
  [[ ! -s $cybri_authorized_keys ]] || last_byte=$(tail -c 1 -- $cybri_authorized_keys)
  [[ -z $last_byte ]] ||
    die "the last line of $cybri_authorized_keys has no newline, and $cybri_newline_record holds the newline that the install added: end that line by hand, as the install left it"
}

# The second form's checks, which change nothing: check_binaries sets rev
# and the new record, and check_policy sets names and the filled policy.
check_binaries() {
  local name line text
  check_build
  rev=$(revision)
  for name in $cybri_binaries; do
    line=$(cybri_record_line $cybri_bin_dir/$name $name)
    cybri_holds -xF -- "$line" $cybri_binaries_record || die "$cybri_bin_dir/$name is not the binary in the record"
  done
  text=$(binaries_record $rev)
  new=(${(f)text})
}
check_policy() {
  local address serving=$cybri_bin_dir/cybrid
  clean_checkout
  read_names
  check_task_tools
  check_secrets_dir
  if (( ${#approver} )); then
    [[ -z $approver_name ]] || die "$cybri_keys_record holds the approver $approver_name already"
    cybri_check_keys_file
    check_newline
    address=$(record_address) || exit 1
    read_approver $address
  fi
  policy_text=$(cybri_fill_policy "$approver_name" "$approver_key" $names)
  # The binary that will serve the new policy: this checkout's build with
  # --binaries, else the binary in the bin dir.
  (( ! ${#binaries} )) || serving=$build/cybrid
  check_cases $serving
}

# The second form's changes, after each check. The record holds the old
# binaries and the new ones while the binaries change, and then the new ones
# alone.
change_binaries() {
  local name
  say "add the new binaries to $cybri_binaries_record"
  (( ${#dry} )) || print -rl -- ${new[2,-1]} >>$cybri_binaries_record
  for name in $cybri_binaries; do
    put_binary $name
  done
  say "keep only the new binaries in $cybri_binaries_record"
  (( ${#dry} )) || print -rl -- $new >$cybri_binaries_record
  done_words+=("the binaries of $rev")
}
change_policy() {
  put_task_dirs
  put_secrets_dir
  write_policy $policy_text
  done_words+=("the policy of $(git -C $checkout rev-parse HEAD), for the identities ${(j:, :)names}${approver_name:+ and the approver $approver_name}")
  (( ${#lines} )) || return 0
  put_key_lines
  done_words+=("the key line of the approver $approver_name")
}

if (( ${#binaries} || ${#policy} )); then
  (( ${#from} == 0 && ${#keys} == 0 )) || usage
  (( ! ${#approver} || ${#policy} )) || usage
  [[ -f $cybri_binaries_record ]] || die "no record at $cybri_binaries_record: run the first form first"
  cybri_layout_recorded || die "no record of the install's layout at $cybri_layout_record"
  [[ -z $cybri_macos ]] || cybri_macos_recorded ||
    die "no record of the install's layout-macos.zsh at $cybri_macos_record"
  [[ -z $cybri_macos ]] || cybri_agent_loaded ||
    die "the service $cybri_unit is not in the account's user domain of launchd, eg after a restart of the host: run the remove, and then the first form"
  check_state_home
  rev= new=() policy_text= done_words=()
  (( ! ${#binaries} )) || check_binaries
  (( ! ${#policy} )) || check_policy
  (( ! ${#binaries} )) || change_binaries
  (( ! ${#policy} )) || change_policy
  if [[ -n $cybri_macos ]]; then
    old_pid=$(cybri_agent_pid)
    run launchctl kickstart -k $cybri_agent
    (( ${#dry} )) || [[ -z $old_pid ]] || cybri_wait_gone $old_pid "the old cybrid"
  else
    run systemctl --user restart $cybri_unit
  fi
  (( ${#dry} )) || check_active
  say "done: ${(j: and :)done_words} in place"
  exit 0
fi

(( ${#from} )) || usage
address=${from[-1]}
[[ $address =~ "^${cybri_address_form}\$" ]] || die "--from takes one IPv4 address"
check_free
check_state_home
check_build
check_task_tools
rev=$(revision)
read_keys
(( ! ${#approver} )) || read_approver $address
policy_text=$(cybri_fill_policy "$approver_name" "$approver_key" $names)
check_cases $build/cybrid
absent=()
for place in $cybri_parent_dirs; do
  [[ -e $place ]] || absent+=($place)
done
say "revision $rev, for the identities ${(j:, :)names}${approver_name:+, and the approver $approver_name}"
# The config dir first, and then the records of the directories that the
# install makes and of the layout, before any other place.
run mkdir -p -m 0700 $cybri_config_dir
[[ -z $cybri_macos ]] || say "write $cybri_macos_record"
say "write $cybri_dirs_record and $cybri_layout_record"
(( ${#dry} )) || {
  # On macOS the record of layout-macos.zsh comes first, so that a stop
  # between the two records leaves no record of layout.zsh without it,
  # which the remove would refuse.
  [[ -z $cybri_macos ]] || cybri_digest $here/layout-macos.zsh >$cybri_macos_record
  : >$cybri_dirs_record
  (( ! ${#absent} )) || print -rl -- $absent >$cybri_dirs_record
  cybri_digest $here/layout.zsh >$cybri_layout_record
}
run mkdir -p -m 0700 $cybri_data_dir
run mkdir -p $cybri_bin_dir $cybri_state_dir $cybri_repos_dir $cybri_cache_dir/devbin-gate
put_task_dirs
put_binaries $rev
write_policy $policy_text
put_mirrors
put_secrets_dir
put_unit
put_key_lines
say "done: probe.zsh shows each place"
