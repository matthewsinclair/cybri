#!/usr/bin/env zsh
# install.zsh: the spike's install of Cybri on kovacs, in hv's own account
# (ST1d6c2e2/530a, hv's decisions 16 and 29). With remove.zsh, it is the
# tree's record of each file and each line that the spike puts on kovacs.
# Nothing in it needs root or changes Molt, and no private key goes through
# it: --key takes the file of a public key.
#
# Run it on kovacs, in a clean checkout of the Cybri tree at the revision
# under test, after bin/devbin build has built the release binaries there.
#
# Usage:
#   install.zsh [--dry-run] --from <address> --key <name>=<public key file>...
#   install.zsh [--dry-run] --binaries
#
# The first form refuses to start if one of the install's places is there
# already (layout.zsh), so that each place that remove.zsh takes away is the
# install's own. It also refuses an authorized_keys that is not one plain
# file of this user's own, and a user manager that sets XDG_STATE_HOME to
# another place than the layout's. It writes each record before the thing
# that the record names, so that a stop part way leaves nothing that the
# remove cannot find. Then it puts these in place, in this order:
#   1. the binaries cybri, cybrid, and cywkr of this checkout's build, in the
#      bin dir, with the revision and the sha256 of each in the record;
#   2. the policy file, from policy.json.in, with this account's places and
#      one identity for each key, which can use the project devbin;
#   3. a bare mirror for each project: devbin's is empty, and proof's holds
#      one commit of proof/, whose id is the same on each install;
#   4. cybrid's user unit, which runs cybrid serve <policy file> with the
#      default KillMode, then systemctl --user daemon-reload and
#      enable --now, and a check that cybrid answers facts;
#   5. one line for each key, appended to authorized_keys after it is in the
#      record, in the form of hv's decision 29: restrict, from="<address>",
#      and command="<bin dir>/cybrid bridge --identity <name>", then the
#      public key and the comment cybri:<name>. If the file's last line has
#      no newline, the install first records the file's sha256, and then
#      ends that line.
# The address is an argument, so the tree does not hold it.
#
# The second form puts this checkout's binaries in place of the ones in the
# record, each by a rename, so that the running cybrid's file is not
# written, and restarts cybrid's unit. Each job runs on in its own unit.
#
# --dry-run prints each step, with each exact key line, and changes nothing.
emulate -R zsh
setopt err_exit pipe_fail no_unset

who=install
here=${0:A:h}
source $here/layout.zsh
checkout=${here:h:h}
build=$checkout/native/rust/target/release

usage() {
  print -r -- "usage: install.zsh [--dry-run] --from <address> --key <name>=<public key file>..." >&2
  print -r -- "       install.zsh [--dry-run] --binaries" >&2
  exit 2
}

dry=() from=() keys=() binaries=()
zparseopts -D -F -- -dry-run=dry -from:=from -key+:=keys -binaries=binaries || usage
(( $# == 0 )) || usage

# The revision of this checkout. The checkout must be clean, and no file of
# the Rust tree may be newer than the build, so that the binaries are the
# revision's: a checkout gives each file that it changes the time of the
# checkout.
revision() {
  local state newer
  state=$(git -C $checkout status --porcelain)
  [[ -z $state ]] || die "the checkout $checkout is not clean"
  newer=$(find $checkout/native/rust -path $checkout/native/rust/target -prune -o -type f -newer $build/cybrid -print -quit)
  [[ -z $newer ]] || die "$newer is newer than the build: run bin/devbin build again"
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

# Each identity's name and its key line, from each --key <name>=<file>, as
# zparseopts keeps them: an option, then its value. A name takes the rule of
# the model's IdentityName (model::ids): 1 to 64 bytes, an ASCII letter or
# digit first, then ASCII letters, digits, -, _, or '.'. The file holds one
# ed25519 public key that authorized_keys does not hold, and that no other
# --key of this install names.
names=() seen=() lines=()
read_keys() {
  local opt spec name file type key rest
  (( ${#keys} )) || usage
  for opt spec in "${keys[@]}"; do
    [[ $spec == ?*=?* ]] || usage
    name=${spec%%=*} file=${spec#*=}
    [[ $name =~ '^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$' ]] || die "the identity $name breaks the rule of an IdentityName"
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

# Puts one binary in place by a rename in the bin dir, so that no running
# program's file is written.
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

# Writes the policy file from its template, with this account's places, and
# one identity for each key, with a grant for the project devbin.
put_policy() {
  local text identities="" map name
  text=$(<$here/policy.json.in)
  for name in $names; do
    identities+="${identities:+, }\"$name\": {\"projects\": [\"devbin\"]}"
  done
  map="{$identities}"
  text=${text//@IDENTITIES@/$map}
  text=${text//@HOME@/$HOME}
  text=${text//@BIN_DIR@/$cybri_bin_dir}
  text=${text//@STATE_DIR@/$cybri_state_dir}
  text=${text//@REPOS_DIR@/$cybri_repos_dir}
  text=${text//@CACHE_DIR@/$cybri_cache_dir}
  [[ $text != *@* ]] || die "policy.json.in has a place that the install does not fill"
  say "write $cybri_policy"
  (( ${#dry} )) || print -r -- $text >$cybri_policy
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
# the newline.
put_key_lines() {
  local line
  cybri_check_keys_file
  if [[ -s $cybri_authorized_keys && -n "$(tail -c 1 -- $cybri_authorized_keys)" ]]; then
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

if (( ${#binaries} )); then
  (( ${#from} == 0 && ${#keys} == 0 )) || usage
  [[ -f $cybri_binaries_record ]] || die "no record at $cybri_binaries_record: run the first form first"
  cybri_layout_recorded || die "no record of the install's layout at $cybri_layout_record"
  check_state_home
  check_build
  rev=$(revision)
  for name in $cybri_binaries; do
    line=$(cybri_record_line $cybri_bin_dir/$name $name)
    cybri_holds -xF -- "$line" $cybri_binaries_record || die "$cybri_bin_dir/$name is not the binary in the record"
  done
  # The record holds the old binaries and the new ones while the binaries
  # change, and then the new ones alone.
  new=("revision $rev")
  for name in $cybri_binaries; do
    line=$(cybri_record_line $build/$name $name)
    new+=($line)
  done
  say "add the new binaries to $cybri_binaries_record"
  (( ${#dry} )) || print -rl -- ${new[2,-1]} >>$cybri_binaries_record
  for name in $cybri_binaries; do
    put_binary $name
  done
  say "keep only the new binaries in $cybri_binaries_record"
  (( ${#dry} )) || print -rl -- $new >$cybri_binaries_record
  run systemctl --user restart $cybri_unit
  (( ${#dry} )) || check_active
  say "done: the binaries of $rev are in place"
  exit 0
fi

(( ${#from} )) || usage
address=${from[-1]}
[[ $address =~ '^[0-9]{1,3}(\.[0-9]{1,3}){3}$' ]] || die "--from takes one IPv4 address"
check_free
check_state_home
check_build
rev=$(revision)
read_keys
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
put_binaries $rev
put_policy
put_mirrors
put_unit
put_key_lines
say "done: probe.zsh shows each place"
