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
#   install.zsh [--dry-run] [--binaries] [--policy]
#
# The first form refuses to start if one of the install's places is there
# already (layout.zsh), so that each place that remove.zsh takes away is the
# install's own. It also refuses an authorized_keys that is not one plain
# file of this user's own, and a user manager that sets XDG_STATE_HOME to
# another place than the layout's. It makes each check before its first
# change, and it writes each record before the thing that the record names,
# so that a stop part way leaves nothing that the remove cannot find. Then it
# puts these in place, in this order:
#   1. devbin's gates' HOME and their links dir, in the install's data dir
#      (gates.zsh): one link for each tool that the gates run whose file,
#      the first in the dirs of devbin's PATH in window 2, is not in a
#      system dir, to that file, and none to brew;
#   2. the binaries cybri, cybrid, and cywkr of this checkout's build, in the
#      bin dir, with the revision and the sha256 of each in the record;
#   3. the policy file, from policy.json.in, with this account's places, the
#      gates' HOME, and a PATH for devbin of the links dir and the system's
#      dirs alone, and one identity for each key, which can use the project
#      devbin;
#   4. a bare mirror for each project: devbin's is empty, and proof's holds
#      one commit of proof/, whose id is the same on each install;
#   5. cybrid's user unit, which runs cybrid serve <policy file> with the
#      default KillMode, then systemctl --user daemon-reload and
#      enable --now, and a check that cybrid answers facts;
#   6. one line for each key, appended to authorized_keys after it is in the
#      record, in the form of hv's decision 29: restrict, from="<address>",
#      and command="<bin dir>/cybrid bridge --identity <name>", then the
#      public key and the comment cybri:<name>. If the file's last line has
#      no newline, the install first records the file's sha256, and then
#      ends that line.
# The address is an argument, so the tree does not hold it.
#
# The second form changes an install, from a checkout whose layout.zsh is
# the install's. It makes each check of each part before the first change.
# --binaries puts this checkout's binaries in place of the ones in the
# record, each by a rename, so that the running cybrid's file is not
# written. --policy makes the gates' HOME and their links dir again, and
# writes the policy from this checkout's template, for the identities in the
# record of the key lines, by a rename. Then the form restarts cybrid's unit
# once. Each job runs on in its own unit. --policy alone writes this
# checkout's template for the binaries that are in place, so those binaries
# must read it; else give --binaries too.
#
# A build is this checkout's when each source file that cargo's dep-info
# file beside a binary lists is there and no newer than that binary. cargo
# relinks a binary only when one of its own inputs changes, so a change that
# no binary reads needs no new build. cargo does not list Cargo.lock or a
# Cargo.toml, so a change to them alone, with no build after it, is not seen.
#
# --dry-run prints each step, with each exact key line, and changes nothing.
emulate -R zsh
setopt err_exit pipe_fail no_unset

who=install
here=${0:A:h}
source $here/layout.zsh
source $here/gates.zsh
checkout=${here:h:h}
build=$checkout/native/rust/target/release

usage() {
  print -r -- "usage: install.zsh [--dry-run] --from <address> --key <name>=<public key file>..." >&2
  print -r -- "       install.zsh [--dry-run] [--binaries] [--policy]" >&2
  exit 2
}

dry=() from=() keys=() binaries=() policy=()
zparseopts -D -F -- -dry-run=dry -from:=from -key+:=keys -binaries=binaries -policy=policy || usage
(( $# == 0 )) || usage

# Refuses a checkout that is not clean, so that each file that the install
# takes from it is the revision's.
clean_checkout() {
  local state
  state=$(git -C $checkout status --porcelain)
  [[ -z $state ]] || die "the checkout $checkout is not clean"
}

# Refuses the build of the binary $1 if it is not this checkout's: cargo's
# dep-info file beside it must list each source file that the build read,
# and each one must be there and no newer than the binary. cargo writes the
# file as one line, "<binary>: <source> <source>...". The lines go into an
# array first: a split that gives one line is a scalar in zsh, and its [1]
# is the line's first character.
check_fresh() {
  local name=$1 bin=$build/$1 dep=$build/$1.d text src
  local -a lines srcs
  [[ -f $dep ]] || die "no $dep beside the build of $name: run bin/devbin build again"
  text=$(<$dep)
  lines=(${(f)text})
  srcs=(${(s: :)${${lines[1]-}#*: }})
  (( ${#srcs} )) || die "$dep lists no source file of $name"
  for src in $srcs; do
    [[ $src != *\\* ]] || die "$dep has a path with a backslash, which this check cannot read: $src"
    [[ -e $src ]] || die "$src, which the build of $name read, is not there: run bin/devbin build again"
    [[ ! $src -nt $bin ]] || die "$src is newer than the build of $name: run bin/devbin build again"
  done
}

# The revision of this checkout. The checkout must be clean, and each binary
# must be its build.
revision() {
  local name
  clean_checkout
  for name in $cybri_binaries; do
    check_fresh $name
  done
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
  cybri_check_keys_file
}

# Refuses a user manager that sets XDG_STATE_HOME to a place other than the
# layout's, because cybrid then makes its socket in that place.
check_state_home() {
  local env state_home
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

# True if the name keeps the rule of the model's IdentityName (model::ids):
# 1 to 64 bytes, an ASCII letter or digit first, then ASCII letters, digits,
# -, _, or '.'.
identity_name() {
  [[ $1 =~ '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' ]]
}

# Each identity's name and its key line, from each --key <name>=<file>, as
# zparseopts keeps them: an option, then its value. A name keeps the rule of
# identity_name. The file holds one ed25519 public key that authorized_keys
# does not hold, and that no other --key of this install names.
names=() seen=() lines=()
read_keys() {
  local opt spec name file type key rest
  (( ${#keys} )) || usage
  for opt spec in "${keys[@]}"; do
    [[ $spec == ?*=?* ]] || usage
    name=${spec%%=*} file=${spec#*=}
    identity_name $name || die "the identity $name breaks the rule of an IdentityName"
    (( ! ${names[(Ie)$name]} )) || die "the identity $name comes twice"
    [[ -f $file ]] || die "no public key file $file"
    if cybri_holds -F -- 'PRIVATE KEY' $file; then
      die "$file holds a private key: give the file of the public key"
    fi
    type= key= rest=
    read -r type key rest <$file || [[ -n $type ]] || die "no key line in $file"
    [[ $type == ssh-ed25519 ]] || die "$file holds no ed25519 public key"
    [[ $key =~ '^[A-Za-z0-9+/]+={0,2}$' ]] || die "$file holds no key in base64"
    (( ! ${seen[(Ie)$key]} )) || die "the key of $file comes twice in this install"
    if cybri_holds -F -- "$key" $cybri_authorized_keys; then
      die "the key of $file is in $cybri_authorized_keys already"
    fi
    names+=($name)
    seen+=($key)
    lines+=("$(cybri_key_line $address $name $type $key)")
  done
}

# The identities' names, from the record of the key lines: the comment
# cybri:<name> at the end of each line. It refuses a record that it cannot
# read, an empty line, a name that breaks the rule, a name that comes twice,
# and a record with no name. grep finds an empty line, as in the remove's
# check of the record, because a read by $(<file) drops the empty lines at
# the file's end.
read_names() {
  local text line name
  [[ -s $cybri_keys_record ]] || die "no line in $cybri_keys_record: run the first form first"
  ! cybri_holds -x '' -- $cybri_keys_record || die "$cybri_keys_record has an empty line"
  text=$(<$cybri_keys_record)
  for line in "${(@f)text}"; do
    name=${line##* cybri:}
    identity_name $name ||
      die "a line of $cybri_keys_record ends in no identity's name: $(cybri_masked $line)"
    (( ! ${names[(Ie)$name]} )) || die "the identity $name comes twice in $cybri_keys_record"
    names+=($name)
  done
  (( ${#names} )) || die "no identity's name in $cybri_keys_record"
}

# Puts one binary in place by a rename in the bin dir, so that no running
# program's file is written. remove.zsh's binary_next names the same new
# file, which it takes away if a stop leaves it.
put_binary() {
  local name=$1 next=$cybri_bin_dir/.$1.cybri-next
  run install -m 0755 $build/$name $next
  run mv -f -- $next $cybri_bin_dir/$name
}

# Writes the record of the revision and of each binary's sha256, from the
# build, and then puts each binary in place.
put_binaries() {
  local rev=$1 name line
  local -a record
  record=("revision $rev")
  for name in $cybri_binaries; do
    line=$(cybri_record_line $build/$name $name)
    record+=($line)
  done
  say "write $cybri_binaries_record"
  (( ${#dry} )) || print -rl -- $record >$cybri_binaries_record
  for name in $cybri_binaries; do
    put_binary $name
  done
}

# Prints the policy from its template, with this account's places, the
# gates' HOME and PATH, and one identity for each name, with a grant for the
# project devbin. It changes nothing, and it refuses a template with a place
# that it does not fill.
fill_policy() {
  local text identities="" map name
  text=$(<$here/policy.json.in)
  for name in $names; do
    identities+="${identities:+, }\"$name\": {\"projects\": [\"devbin\"]}"
  done
  map="{$identities}"
  text=${text//@IDENTITIES@/$map}
  text=${text//@GATES_HOME@/$gates_home}
  text=${text//@GATES_PATH@/$gates_path}
  text=${text//@HOME@/$HOME}
  text=${text//@BIN_DIR@/$cybri_bin_dir}
  text=${text//@STATE_DIR@/$cybri_state_dir}
  text=${text//@REPOS_DIR@/$cybri_repos_dir}
  text=${text//@CACHE_DIR@/$cybri_cache_dir}
  [[ $text != *@* ]] || die "policy.json.in has a place that the install does not fill"
  print -r -- $text
}

# Writes the filled policy $1 beside the policy, and puts it in the policy's
# place by a rename, so that cybrid never reads half a file. remove.zsh's
# policy_next names the same new file, which it takes away if a stop leaves
# it.
write_policy() {
  local next=$cybri_policy.cybri-next
  say "write $cybri_policy"
  (( ${#dry} )) || {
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

# Makes a bare mirror for each project: devbin's is empty, and proof's holds
# the one commit of proof/.
put_mirrors() {
  local project
  for project in $cybri_projects; do
    run git init --quiet --bare $cybri_repos_dir/$project.git
  done
  say "commit proof/ in $cybri_repos_dir/proof.git"
  (( ${#dry} )) || commit_proof $cybri_repos_dir/proof.git
}

# Waits up to 30 s until cybrid answers facts on its socket. If cybrid's
# unit is not active in that time, it shows cybri's own answer and the
# unit's last lines, and stops the install. journalctl's failure is no stop
# here, because the stop comes next with its own words.
check_active() {
  local socket=$cybri_socket_dir/cybrid.sock deadline=$(( SECONDS + 30 ))
  until $cybri_bin_dir/cybri --socket $socket facts >/dev/null 2>&1; do
    if (( SECONDS >= deadline )) || ! systemctl --user is-active --quiet $cybri_unit; then
      $cybri_bin_dir/cybri --socket $socket facts >&2 || true
      journalctl --user --unit $cybri_unit --lines 20 --no-pager >&2 || true
      die "cybrid's unit does not answer facts: cybri's answer and the unit's last lines are above"
    fi
    sleep 1
  done
  say "cybrid's unit is active, and cybrid answers facts on $socket"
}

# Writes cybrid's user unit, which keeps the default KillMode, and starts it.
put_unit() {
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

# The second form's checks, which change nothing: check_binaries sets rev
# and the new record, and check_policy sets names and the filled policy.
check_binaries() {
  local name line
  check_build
  rev=$(revision)
  for name in $cybri_binaries; do
    line=$(cybri_record_line $cybri_bin_dir/$name $name)
    cybri_holds -xF -- "$line" $cybri_binaries_record || die "$cybri_bin_dir/$name is not the binary in the record"
  done
  new=("revision $rev")
  for name in $cybri_binaries; do
    line=$(cybri_record_line $build/$name $name)
    new+=($line)
  done
}
check_policy() {
  clean_checkout
  read_names
  check_gates_tools
  policy_text=$(fill_policy)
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
  put_gates_dirs
  write_policy $policy_text
  done_words+=("the policy of $(git -C $checkout rev-parse HEAD), for the identities ${(j:, :)names}")
}

if (( ${#binaries} || ${#policy} )); then
  (( ${#from} == 0 && ${#keys} == 0 )) || usage
  [[ -f $cybri_binaries_record ]] || die "no record at $cybri_binaries_record: run the first form first"
  cybri_layout_recorded || die "no record of the install's layout at $cybri_layout_record"
  check_state_home
  rev= new=() policy_text= done_words=()
  (( ! ${#binaries} )) || check_binaries
  (( ! ${#policy} )) || check_policy
  (( ! ${#binaries} )) || change_binaries
  (( ! ${#policy} )) || change_policy
  run systemctl --user restart $cybri_unit
  (( ${#dry} )) || check_active
  say "done: ${(j: and :)done_words} in place"
  exit 0
fi

(( ${#from} )) || usage
address=${from[-1]}
[[ $address =~ '^[0-9]{1,3}(\.[0-9]{1,3}){3}$' ]] || die "--from takes one IPv4 address"
check_free
check_state_home
check_build
check_gates_tools
rev=$(revision)
read_keys
policy_text=$(fill_policy)
absent=()
for place in $cybri_parent_dirs; do
  [[ -e $place ]] || absent+=($place)
done
say "revision $rev, for the identities ${(j:, :)names}"
# The config dir first, and then the records of the directories that the
# install makes and of the layout, before any other place.
run mkdir -p -m 0700 $cybri_config_dir
say "write $cybri_dirs_record and $cybri_layout_record"
(( ${#dry} )) || {
  : >$cybri_dirs_record
  (( ! ${#absent} )) || print -rl -- $absent >$cybri_dirs_record
  cybri_digest $here/layout.zsh >$cybri_layout_record
}
run mkdir -p -m 0700 $cybri_data_dir
run mkdir -p $cybri_bin_dir $cybri_state_dir $cybri_repos_dir $cybri_cache_dir/devbin-gate
put_gates_dirs
put_binaries $rev
write_policy $policy_text
put_mirrors
put_unit
put_key_lines
say "done: probe.zsh shows each place"
