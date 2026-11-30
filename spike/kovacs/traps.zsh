#!/usr/bin/env zsh
# traps.zsh: the traps that run a script's cleanup when the script stops, for
# remove.zsh and try-macos.zsh. The script names its cleanup function in
# cybri_cleanup, and then sources this file at its top level. It must be a
# sourced fragment and not a function, because zsh runs an EXIT trap that a
# function sets when that function returns. The traps are EXIT at the top
# level; ZERR, because zsh runs no EXIT trap when a command that fails ends
# the script in a function under err_exit; and the signals HUP, INT, and
# TERM, after which the script exits with 129, 130, or 143. A subshell keeps
# the traps, so the cleanup runs only in the script's own process. remove.zsh
# sources this file from the checkout, with helpers.zsh, by vc's ruling of
# 2026-11-29. This file is only sourced: its first line names zsh so that
# tools read it as zsh.
zmodload zsh/system
cybri_main_pid=$sysparams[pid]

# cybri_clean_up: the script's cleanup, in the script's own process alone.
cybri_clean_up() {
  (( sysparams[pid] == cybri_main_pid )) || return 0
  $cybri_cleanup
}
trap cybri_clean_up EXIT ZERR
trap 'cybri_clean_up; exit 129' HUP
trap 'cybri_clean_up; exit 130' INT
trap 'cybri_clean_up; exit 143' TERM
