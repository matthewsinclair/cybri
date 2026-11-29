#!/usr/bin/env zsh
# layout-added.zsh: the places, the lines, and the helpers that the host
# bank (ST1d6c2e2/81f8) adds to an install, beside those of layout.zsh.
# layout.zsh's sha256 is in each install's record, and the second form of
# install.zsh and remove.zsh each refuse a checkout whose layout.zsh is not
# the install's, so a place or a helper that comes after an install is here
# and not there. This file is only sourced: its first line names zsh so
# that tools read it as zsh. install.zsh and probe.zsh source it after
# layout.zsh.
#
# remove.zsh does not source this file. So each place here must be in the
# data dir, which the remove takes away whole, or be a line of the record of
# the key lines, which the remove takes out line by line. A guard below
# stops each script that sources this file if a place is not in the data
# dir.

# The secrets' directory (package 16, hv's decision 91): cybrid reads each
# secret's value from <state dir>/secrets/<name>, a regular file of this
# user's own with no group or other bits, which hv writes by hand at mode
# 0600. The install makes the directory, empty, at mode 0700, and writes no
# value in it. The guard compares the absolute forms, with no . or ..
# part, so that a place written with .. cannot pass it.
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
# or '.'. A key's type is ed25519 alone. probe.zsh's right_form takes the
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
