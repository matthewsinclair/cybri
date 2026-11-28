#!/usr/bin/env zsh
# gates.zsh: the places and the tools of devbin's gates in the spike's
# install on kovacs (ST1d6c2e2/530a, hv's decision 42). install.zsh and
# probe.zsh source it after layout.zsh. It is not in the install's record of
# its layout, so it can change while layout.zsh stays the install's. The
# remove needs none of it: each place here is in the install's data dir,
# which the remove takes away.
#
# devbin's gates run with a HOME of their own and a PATH of a links dir and
# the system's dirs. No dir of Homebrew and no dir of the account is on that
# PATH, so the gates cannot run brew. Each tool that the gates ran in window
# 2 from a dir that is not a system dir has a link of its own, to that file.
# A tool in a system dir needs no link, because the PATH holds that dir.

# The gates' HOME: an empty dir of the install's own. With no CARGO_HOME,
# cargo's home and its caches are in it too.
gates_home=$cybri_data_dir/gates-home

# The gates' links dir, and devbin's PATH in the policy.
gates_bin=$cybri_data_dir/gates-bin
gates_system_dirs=(/usr/sbin /usr/bin /sbin /bin)
gates_path=$gates_bin:${(j.:.)gates_system_dirs}

# Where the install looks for each tool: the dirs of devbin's PATH in window
# 2, in its order. So each link names the file that the gates ran then.
gates_sources=(
  $HOME/.local/bin $HOME/.cargo/bin
  /home/linuxbrew/.linuxbrew/bin /home/linuxbrew/.linuxbrew/sbin
  /usr/local/sbin /usr/local/bin
  $gates_system_dirs
)

# The tools that devbin's gates run, from cc's read of devbin's gates at
# 2a8c48c6b472: the tools that the gates die without, the tools whose tests
# skip or fail without them, and cargo's proxies. The proxies are here
# because rustup puts the gates' own $HOME/.cargo/bin, which is empty, first
# on a proxied tool's PATH, so cargo finds rustc only by a link. A tool that
# the install does not find gets no link, and the gates' tests that need it
# skip.
gates_tools=(
  bash git intent jq bats shellcheck parallel perl
  cargo rustc rustdoc rustfmt cargo-fmt cargo-clippy clippy-driver
  zsh xmllint zip unzip expect ruby prettier gzip script ps lsof
)

# The tools that the gates must not run (hv's decision 42). The install
# refuses a list of tools that names one, and the probe checks that none is
# on devbin's PATH.
gates_never=(brew)

# gates_first <name> <dir>...: prints the first file of that name in the
# dirs that is a file that runs, and fails if there is none.
gates_first() {
  local name=$1 dir
  shift
  for dir; do
    if [[ -f $dir/$name && -x $dir/$name ]]; then
      print -r -- $dir/$name
      return 0
    fi
  done
  return 1
}

# gates_target <tool>: the tool's first file in gates_sources.
gates_target() {
  gates_first $1 $gates_sources
}

# gates_in_system <file>: true if the file is in one of the system's dirs,
# which devbin's PATH holds, so that its tool needs no link.
gates_in_system() {
  (( ${gates_system_dirs[(Ie)${1:h}]} ))
}

# gates_found <program>: true if devbin's PATH finds the program: a tool of
# gates_tools that the install finds, by its link or in a system dir, or
# another program in a system dir.
gates_found() {
  if (( ${gates_tools[(Ie)$1]} )); then
    gates_target $1 >/dev/null
  else
    gates_first $1 $gates_system_dirs >/dev/null
  fi
}

# gates_runs <file>: true if the file can run with devbin's PATH: a file
# with no "#!" line, a script whose "#!" line names an interpreter that is a
# file that runs, or a script whose "#!" line runs a program through env that
# devbin's PATH finds. So a prettier that starts "#!/usr/bin/env node" gets
# no link, because node is not a tool of the gates.
gates_runs() {
  local -a lines words
  lines=(${(f)"$(head -c 256 -- $1)"})
  [[ ${lines[1]-} == '#!'* ]] || return 0
  words=(${=${lines[1]#\#!}})
  if [[ ${words[1]-} == */env ]]; then
    words=(${${words[2,-1]}:#-*})
    words=(${words:#*=*})
    (( ${#words} )) && gates_found $words[1]
  else
    [[ -f ${words[1]-} && -x ${words[1]-} ]]
  fi
}
