#!/usr/bin/env zsh
# layout-added.zsh: the places, the lines, and the helpers that the host
# bank (ST1d6c2e2/81f8) adds to an install, beside those of layout.zsh.
# layout.zsh's sha256 is in each install's record, and the second form of
# install.zsh and remove.zsh each refuse a checkout whose layout.zsh is not
# the install's, so a place or a helper that comes after an install is here
# and not there. This file is only sourced: its first line names zsh so
# that tools read it as zsh. load.zsh sources it, after the files that its
# fills read.
#
# remove.zsh does not source this file. So each place that the host bank
# adds must be in the data dir, which the remove takes away whole, or be a
# line of the record of the key lines, which the remove takes out line by
# line. The secrets' directory is cybrid's place (cybrid places), and the
# install and the probe check that it is in the data dir
# (cybri_in_data_dir).

# cybri_in_data_dir <path>: true if the path is in the data dir, which the
# remove takes away whole. It compares the absolute forms, with no . or ..
# part, so that a path written with .. cannot pass it.
cybri_in_data_dir() {
  [[ ${1:a} == ${cybri_data_dir:a}/?* ]]
}

# The secrets' directory (package 16, hv's decision 91): cybrid reads each
# secret's value from <state dir>/secrets/<name>, a regular file of this
# user's own with no group or other bits, of at least 8 bytes, which hv
# writes by hand at mode 0600. Its place is cybrid's (cybrid places, the
# place secrets). The install makes the directory, empty, at mode 0700, and
# writes no value in it.
#
# cybri_secrets_dir_fault <dir>: why the secrets' directory is not as
# cybrid's read of a value needs, or nothing when it is: a plain directory
# of this user's own, with no group or other bits. It reads with layout.zsh's
# zstat.
cybri_secrets_dir_fault() {
  local dir=$1
  local -a info
  if [[ ! -d $dir || -L $dir ]]; then
    print -r -- "$dir is not a plain directory"
    return 0
  fi
  if [[ ! -O $dir ]]; then
    print -r -- "$dir is not this user's own"
    return 0
  fi
  zstat -A info -L -o +mode -- $dir
  (( (8#${info[1]} & 8#077) == 0 )) || print -r -- "$dir has group or other bits, mode ${info[1]}"
}

# The forms of the parts of a key line, as extended regular expressions with
# no anchor: the one IPv4 address of its from option, its key in base64, and
# a name, which keeps the rule of the model's IdentityName (model::ids): 1 to
# 64 bytes, an ASCII letter or digit first, then ASCII letters, digits, -, _,
# or '.'. A key's type is ed25519 alone, for an agent's key line (hv's
# decision 29) and for the approver's key (hv's decision 95). The types that
# the policy's reader takes for the approver's key have their home in Rust,
# host::approval's KEY_TYPES, so this type must be one of them, which
# tests/cases.bats checks. A touch key for the approver needs a later change
# here and in KEY_TYPES (hv's decision 95). cybri_line_parts takes the parts
# after the address by the index of their group, so the address form must
# keep its one group, and the other forms must have none.
cybri_address_form='[0-9]{1,3}(\.[0-9]{1,3}){3}'
cybri_key_form='[A-Za-z0-9+/]+={0,2}'
cybri_name_form='[A-Za-z0-9][A-Za-z0-9._-]{0,63}'
cybri_key_type=ssh-ed25519

# The rules of an identity's name, which have their home in Rust: the form
# of model::ids's IdentityName, and the reserved name of the host's own user
# in a comlog (host::admission::LOCAL), which the host's policy refuses for
# an identity and for the approver. The scripts keep these copies, because
# they parse key lines by the form, and the install refuses a name before
# any change, with its own words. tests/cases.bats checks that they agree
# with cybrid's reader on the edge names. cybri_identity_name <name> is true
# if the name has the form. cybri_not_reserved <what> <name> stops the
# script if the name is the reserved name.
cybri_reserved_name=local
cybri_identity_name() {
  [[ $1 =~ "^${cybri_name_form}\$" ]]
}
cybri_not_reserved() {
  [[ $2 != $cybri_reserved_name ]] || die "$1 is $2, the name of the host's own user, which the policy refuses"
}

# The comment that ends the approver's key line (package 17): an agent's
# line ends in cybri:<name>, and the approver's in cybri-approver:<name>, so
# that the record of the key lines tells the two apart. The line is an
# agent's line in each other part: restrict, from, and the forced command of
# cybrid bridge for the approver's name, because the host knows the approver
# by the bridge's identity.
cybri_approver_mark=cybri-approver

# The mark of an identity's key line, which ends in cybri:<name>. layout.zsh's
# cybri_key_line writes it, and each install records that file, so the
# literal stays there too.
cybri_identity_mark=cybri

# cybri_approver_line <address> <name> <type> <key>: the approver's key
# line, which is cybri_key_line's line with the approver's comment.
cybri_approver_line() {
  local line
  line=$(cybri_key_line $1 $2 $3 $4)
  print -r -- "${line% $cybri_identity_mark:$2} $cybri_approver_mark:$2"
}

# cybri_line_parts <line>: the parts of a key line of the install's form, as
# one line, "<kind> <address> <name> <type> <key>": kind is identity for a
# line that ends in the identity's mark, and approver for a line that ends in
# the approver's mark. The line must be the one that cybri_key_line, or
# cybri_approver_line for the approver, makes of its parts, byte for byte:
# restrict, from with one IPv4 address, the bridge's forced command for the
# name by the bin dir's absolute path, a key of the install's type in
# base64, and the mark with the name. It gives 1, and prints nothing, for
# each other line. It is the one parser of a key line: the reader of the
# record (cybri_read_key_record) and the probe's report of each line call
# it.
cybri_line_parts() {
  local address type key mark name kind line
  [[ $1 =~ "^restrict,from=\"(${cybri_address_form})\",command=\"[^\"]*\" (${cybri_key_type}) (${cybri_key_form}) (${cybri_identity_mark}|${cybri_approver_mark}):(${cybri_name_form})\$" ]] || return 1
  address=$match[1] type=$match[3] key=$match[4] mark=$match[5] name=$match[6]
  if [[ $mark == $cybri_approver_mark ]]; then
    kind=approver
    line=$(cybri_approver_line $address $name $type $key)
  else
    kind=identity
    line=$(cybri_key_line $address $name $type $key)
  fi
  [[ $1 == $line ]] || return 1
  print -r -- "$kind $address $name $type $key"
}

# cybri_identity_grant <name>: the identity's entry in the policy's
# identities, as the install writes it: the project devbin up to the ceiling
# build, no secret, and two transfers at once. The probe compares the whole
# policy with the fill (cybri_fill_policy).
cybri_identity_grant() {
  print -r -- "\"$1\": {\"projects\": [\"devbin\"], \"ceiling\": \"build\", \"secrets\": [], \"transfers_at_once\": 2}"
}

# cybri_approver_entry <name> <key>: the policy's approver (hv's decision
# 94): its name and its public key, "<type> <base64>", with which cybrid
# checks the signature of each approval. The probe compares the whole policy
# with the fill (cybri_fill_policy).
cybri_approver_entry() {
  print -r -- "{\"identity\": \"$1\", \"key\": \"$2\"}"
}

# cybri_read_key_record: reads the record of the key lines by the one set of
# rules of a valid record, and sets cybri_record_names, each identity's name
# in the record's order, cybri_record_approver and cybri_record_approver_key,
# the approver's name and public key ("<type> <base64>"), or empty with no
# approver's line, and cybri_record_address, the one address of the lines.
# It stops the script with the fault for a record that it cannot read or
# that has no line, an empty line, a line that is not a key line of the
# install's form (cybri_line_parts), lines of more than one address, a
# second approver's line, an identity's name that comes twice, no
# identity's line, and an approver that is an identity too. grep finds an
# empty line, because a read by $(<file) drops the empty lines at the
# file's end. The install's second form reads the record with it, and the
# probe runs it in a subshell, as one check. remove.zsh keeps its own read,
# because it takes lines out by their exact text.
cybri_read_key_record() {
  local record=$cybri_keys_record text line parts
  local -a part
  cybri_record_names=() cybri_record_approver= cybri_record_approver_key= cybri_record_address=
  [[ -s $record ]] || die "no line in $record: run the first form first"
  ! cybri_holds -x '' -- $record || die "$record has an empty line"
  text=$(<$record)
  for line in "${(@f)text}"; do
    parts=$(cybri_line_parts "$line") || die "a line of $record is not a key line of the install's form: $(cybri_masked $line)"
    part=(${(s: :)parts})
    [[ -z $cybri_record_address || $cybri_record_address == $part[2] ]] || die "the lines of $record name more than one address"
    cybri_record_address=$part[2]
    if [[ $part[1] == approver ]]; then
      [[ -z $cybri_record_approver ]] || die "$record holds the line of a second approver, $part[3]"
      cybri_record_approver=$part[3]
      cybri_record_approver_key="$part[4] $part[5]"
    else
      (( ! ${cybri_record_names[(Ie)$part[3]]} )) || die "the identity $part[3] comes twice in $record"
      cybri_record_names+=($part[3])
    fi
  done
  (( ${#cybri_record_names} )) || die "no identity's name in $record"
  [[ -z $cybri_record_approver ]] || (( ! ${cybri_record_names[(Ie)$cybri_record_approver]} )) ||
    die "the approver $cybri_record_approver in $record is an identity's name too"
}

# cybri_fill_policy <approver> <approver key> <name>...: the policy from its
# template, with this account's places, the gates' HOME and PATH, one
# identity for each name, with its grant (cybri_identity_grant), and the
# approver's entry (cybri_approver_entry), or null for an empty <approver>.
# It refuses an approver with no key. The template is policy.json.in, or on
# macOS layout-macos.zsh's cybri_policy_template, gyges's, and there the fill
# also gives the task's HOME and PATH of layout-macos.zsh. It changes
# nothing, and it refuses a template with a place that it does not fill.
# install.zsh writes its output, and the tree's test of the cases reads it.
cybri_fill_policy() {
  local approver=$1 key=$2 template=${cybri_policy_template:-$here/policy.json.in} text identities="" map name
  shift 2
  text=$(<$template)
  if [[ -n $cybri_macos ]]; then
    text=${text//@TASK_HOME@/$cybri_task_home}
    text=${text//@TASK_PATH@/$cybri_macos_path}
  fi
  for name in "$@"; do
    identities+="${identities:+, }$(cybri_identity_grant "$name")"
  done
  map="{$identities}"
  text=${text//@IDENTITIES@/$map}
  if [[ -n $approver ]]; then
    [[ -n $key ]] || die "no public key of the approver $approver"
    text=${text//@APPROVER@/$(cybri_approver_entry $approver $key)}
  else
    text=${text//@APPROVER@/null}
  fi
  text=${text//@GATES_HOME@/$gates_home}
  text=${text//@GATES_PATH@/$gates_path}
  text=${text//@HOME@/$HOME}
  text=${text//@BIN_DIR@/$cybri_bin_dir}
  text=${text//@STATE_DIR@/$cybri_state_dir}
  text=${text//@REPOS_DIR@/$cybri_repos_dir}
  text=${text//@CACHE_DIR@/$cybri_cache_dir}
  [[ $text != *@* ]] || die "${template:t} has a place that the install does not fill"
  print -r -- $text
}

# The cases of the policy (package 12, hv's decision 89, question 2): the
# decisions that the filled policy must give, which cybrid cases checks,
# each in a file beside its template: cases.json.in for kovacs's
# policy.json.in, and cases-gyges.json.in for gyges's. A case's identity is
# @IDENTITY@, or null for the host's own user. Each identity has the same
# grant, so the install checks the cases once for each identity's name.
cybri_cases_template=$here/cases.json.in
[[ -z $cybri_macos ]] || cybri_cases_template=$here/cases-gyges.json.in

# cybri_fill_cases <template> <name>: the cases of <template>, with the
# identity <name> in the place of each @IDENTITY@. It refuses a template
# with a place that it does not fill.
cybri_fill_cases() {
  local text
  text=$(<$1)
  text=${text//@IDENTITY@/\"$2\"}
  [[ $text != *@* ]] || die "${1:t} has a place that the install does not fill"
  print -r -- $text
}

# The record of a build that another host made, eg rhadamanth's for gyges,
# beside the binaries in its release dir: the line "tree <id>", with the id
# of the native/rust tree that the build read, and one line for each binary,
# its sha256, two spaces, and its name (cybri_record_line). The binaries'
# dep-info files name the other host's paths, so the install checks a copied
# build by this record (cybri_check_copied).
cybri_copied_name=copied-build.sha256

# cybri_copied_record <release dir> [<tree>]: writes the record of the build
# in the release dir, for the tree given, or for the native/rust tree of the
# checkout that holds the release dir. With no tree given, it refuses a
# checkout whose native/rust differs from its HEAD, and a binary that is not
# the build of the sources as they are (cybri_check_fresh), so that the tree
# that it records is the tree that the build read. On rhadamanth, the person
# who copies a build to another host runs it in that build's checkout, and
# try-macos.zsh writes the records of its fake checkouts with it, for a tree
# that it gives.
cybri_copied_record() {
  local release=$1 tree=${2-} checkout=${1:h:h:h:h} name text state
  if [[ -z $tree ]]; then
    state=$(git -C $checkout status --porcelain -- native/rust)
    [[ -z $state ]] ||
      die "the native/rust of $checkout differs from its HEAD, so the build would not be the tree that the record names"
    for name in $cybri_binaries; do
      cybri_check_fresh $release $name
    done
    tree=$(git -C $checkout rev-parse HEAD:native/rust)
  fi
  text="tree $tree"
  for name in $cybri_binaries; do
    text+=$'\n'"$(cybri_record_line $release/$name $name)"
  done
  print -r -- $text >$release/$cybri_copied_name
}

# cybri_check_copied <release dir> <checkout>: refuses a copied build that
# is not a build of the checkout's Rust tree: the record must name one tree,
# which must be the checkout's native/rust, and each binary of the release
# dir must have its sha256 in the record.
cybri_check_copied() {
  local release=$1 checkout=$2 record=$1/$cybri_copied_name text name line tree
  local -a lines trees
  text=$(<$record)
  lines=(${(f)text})
  trees=(${${(M)lines:#tree *}#tree })
  (( ${#trees} == 1 )) && [[ $trees[1] =~ '^[0-9a-f]{40}$' ]] ||
    die "$record names no tree, or more than one"
  tree=$(git -C $checkout rev-parse HEAD:native/rust)
  [[ $tree == $trees[1] ]] ||
    die "this checkout's native/rust is $tree, not the tree $trees[1] that the copied build read"
  for name in $cybri_binaries; do
    line=$(cybri_record_line $release/$name $name)
    (( ${lines[(Ie)$line]} )) || die "$release/$name is not the binary in $record"
  done
}

# cybri_check_fresh <build dir> <name>: refuses the built binary <name> of
# the build dir if it is not the build of the sources as they are: cargo's
# dep-info file beside it must list each source file that the build read,
# and each one must be there and no newer than the binary. cargo writes the
# file as one line, "<binary>: <source> <source>...". The lines go into an
# array first: a split that gives one line is a scalar in zsh, and its [1]
# is the line's first character. install.zsh checks each binary of a build
# with it, and tests/cases.bats and try-macos.zsh each binary of this
# checkout that they run.
cybri_check_fresh() {
  local name=$2 bin=$1/$2 dep=$1/$2.d text src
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
