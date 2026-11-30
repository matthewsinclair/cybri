#!/usr/bin/env zsh
# layout-added.zsh: the places, the lines, and the helpers that the host
# bank (ST1d6c2e2/81f8) adds to an install, beside those of layout.zsh.
# layout.zsh's sha256 is in each install's record, and the second form of
# install.zsh and remove.zsh each refuse a checkout whose layout.zsh is not
# the install's, so a place or a helper that comes after an install is here
# and not there. This file is only sourced: its first line names zsh so
# that tools read it as zsh. install.zsh and probe.zsh source it after
# layout.zsh, gates.zsh, and layout-macos.zsh, which its fills read, and
# tests/cases.bats and try-macos.zsh do the same for their checks.
#
# remove.zsh does not source this file. So each place here must be in the
# data dir, which the remove takes away whole, or be a line of the record of
# the key lines, which the remove takes out line by line. A guard below
# stops each script that sources this file if a place is not in the data
# dir.

# The secrets' directory (package 16, hv's decision 91): cybrid reads each
# secret's value from <state dir>/secrets/<name>, a regular file of this
# user's own with no group or other bits, of at least 8 bytes, which hv
# writes by hand at mode 0600. The install makes the directory, empty, at
# mode 0700, and writes no value in it. The guard compares the absolute
# forms, with no . or .. part, so that a place written with .. cannot pass
# it.
cybri_secrets_dir=$cybri_state_dir/secrets
if [[ ${cybri_secrets_dir:a} != ${cybri_data_dir:a}/?* ]]; then
  print -r -- "$who: the secrets' directory $cybri_secrets_dir is not in the data dir $cybri_data_dir, so the remove would leave it" >&2
  exit 2
fi

# cybri_secrets_dir_fault: why the secrets' directory is not as cybrid's
# read of a value needs, or nothing when it is: a plain directory of this
# user's own, with no group or other bits. It reads with layout.zsh's zstat.
cybri_secrets_dir_fault() {
  local dir=$cybri_secrets_dir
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
# here and in KEY_TYPES (hv's decision 95). probe.zsh's right_form takes the
# parts after the address by the index of their group, so the address form
# must keep its one group, and the other forms must have none.
cybri_address_form='[0-9]{1,3}(\.[0-9]{1,3}){3}'
cybri_key_form='[A-Za-z0-9+/]+={0,2}'
cybri_name_form='[A-Za-z0-9][A-Za-z0-9._-]{0,63}'
cybri_key_type=ssh-ed25519

# The comment that ends the approver's key line (package 17): an agent's
# line ends in cybri:<name>, and the approver's in cybri-approver:<name>, so
# that the record of the key lines tells the two apart. The line is an
# agent's line in each other part: restrict, from, and the forced command of
# cybrid bridge for the approver's name, because the host knows the approver
# by the bridge's identity.
cybri_approver_mark=cybri-approver

# cybri_approver_line <address> <name> <type> <key>: the approver's key
# line, which is cybri_key_line's line with the approver's comment.
cybri_approver_line() {
  local line
  line=$(cybri_key_line $1 $2 $3 $4)
  print -r -- "${line% cybri:$2} $cybri_approver_mark:$2"
}

# cybri_line_kind <line>: the kind and the name of a line of the record of
# the key lines, as one line, "<kind> <name>": approver and the name after
# the approver's comment, for a line that holds " cybri-approver:", or
# identity and the name after the line's last " cybri:", for each other
# line. The name can break the rule of a name, so each caller checks it.
cybri_line_kind() {
  if [[ $1 == *" $cybri_approver_mark:"* ]]; then
    print -r -- "approver ${1##* $cybri_approver_mark:}"
  else
    print -r -- "identity ${1##* cybri:}"
  fi
}

# cybri_identity_grant <name>: the identity's entry in the policy's
# identities, as the install writes it: the project devbin up to the ceiling
# build, no secret, and two transfers at once. The probe looks for the whole
# entry in the policy.
cybri_identity_grant() {
  print -r -- "\"$1\": {\"projects\": [\"devbin\"], \"ceiling\": \"build\", \"secrets\": [], \"transfers_at_once\": 2}"
}

# cybri_approver_entry <name> <key>: the policy's approver (hv's decision
# 94): its name and its public key, "<type> <base64>", with which cybrid
# checks the signature of each approval. The probe looks for the whole entry
# in the policy.
cybri_approver_entry() {
  print -r -- "{\"identity\": \"$1\", \"key\": \"$2\"}"
}

# cybri_line_key <line>: the public key of the approver's line of the record
# of the key lines, "<type> <base64>", or 1 when the line holds none.
cybri_line_key() {
  [[ $1 =~ " (${cybri_key_type}) (${cybri_key_form}) ${cybri_approver_mark}:[^ ]*\$" ]] || return 1
  print -r -- "$match[1] $match[2]"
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
