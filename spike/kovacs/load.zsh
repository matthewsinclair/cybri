#!/usr/bin/env zsh
# load.zsh: sources the spike's layout files in their order, and then the
# shared helpers (helpers.zsh), for each script that needs all of them:
# install.zsh, probe.zsh, try-macos.zsh's scripts_call, and tests/cases.bats.
# Each caller sets who and here first, as layout.zsh says. layout-added.zsh
# comes after layout.zsh, gates.zsh, and layout-macos.zsh, because its fills
# read them, and layout-macos.zsh changes some values of layout.zsh on macOS,
# eg cybri_projects. A caller that left out a file or changed the order
# would miss such a change. remove.zsh does not source this file: it sources
# only layout.zsh and layout-macos.zsh, which each install records, by
# design, and the helpers. This file is only sourced: its first line names
# zsh so that tools read it as zsh.
source $here/layout.zsh
source $here/gates.zsh
source $here/layout-macos.zsh
source $here/layout-added.zsh
source $here/helpers.zsh
