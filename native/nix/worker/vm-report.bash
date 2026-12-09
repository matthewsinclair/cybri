#!/usr/bin/env bash
# vm-report.bash: TEST-ONLY. The reporter of the worker's VM proof
# (ST9bc6d82/2bc7). vm.nix runs it as root in the proof's VM alone. No
# pool's image has it. It writes what vm-proof.zsh checks into the report
# dir, a share of a dir on the host, and changes nothing in the VM but its
# own power at the end.
#
# usage: vm-report.bash <report dir>
#
# boot.txt, once, when the boot is done and before the driver's first ssh
# login: one "key=value" line for each read, for cc's checks 1, 3, 5, and 7,
# for the keys unit (ruling 3), for the repositories unit, and for the boot's
# measure line in proof.log (hv's decision 192):
#   system                  systemctl is-system-running when the wait ends
#   virt                    systemd-detect-virt's answer. On aarch64 it can
#                           say qemu with KVM too: the driver's host part of
#                           the measure line tells KVM from emulation
#   boot_time               the first line of systemd-analyze time, or of its
#                           error when the boot has not ended
#   linger, user_manager    loginctl's Linger of cybri, and user@950's state
#   controllers             the controllers that user@950.service delegates
#   keys_result             the keys unit's ActiveState and Result
#   keys_file, keys_lines   if sshd's keys file is there, and its lines
#   keys_temp               the temporary files of the keys unit left beside it
#   repos_result            the repositories unit's ActiveState and Result
#   repos_times             the start and the end of that unit's step, in us
#                           of the monotonic clock (from the boot's start), 0
#                           for a start or an end that has not happened
#   sshd, cybrid            the state of each unit
#   cybrid_restarts         NRestarts of cybrid's unit. It is 0 also when
#                           cybrid never started, so check 7 reads it with
#                           cybrid's state
#   home_owner, home_mode   the account's home
#   cybri_writes            each file of a bash login that cybri can write
#   sshd_*                  sshd's own settings for cybri from 10.0.2.2 (sshd -T)
#   device_timeout_us       systemd's DefaultDeviceTimeoutUSec, by busctl, or
#                           none when the read fails (hv's decision 208)
#   start_timeout_us        systemd's DefaultTimeoutStartUSec, the same way
#   uptime                  the guest's uptime in s when the reads end
# blame.txt: systemd-analyze blame of this boot, each unit's time.
# busctl.err: busctl's error text of each read of a systemd time that
# failed, for a device_timeout_us or a start_timeout_us of none.
# host_key.pub: sshd's ed25519 host key, for the driver's known hosts.
# keys.log: the keys unit's journal of this boot, so the driver can see why
# it failed.
# cymgr.txt: while the VM runs, one line for each job unit that it saw, with
# its cgroup's memory.max (check 2 and cc's read of T7).
# units.txt: rewritten each second: "tick <round>", then the cymgr units that
# run now.
# It powers the VM off when the driver writes the file "stop" in the report
# dir, after it writes "stopped".
set -euo pipefail

report=$1
uid=950
cgroup=/sys/fs/cgroup/user.slice/user-$uid.slice/user@$uid.service

# The boot is done when systemd says so, or after 300 s.
for _ in $(seq 300); do
  state=$(systemctl is-system-running 2>/dev/null || true)
  [ "$state" = starting ] || break
  sleep 1
done

unit_state() {
  printf '%s/%s' "$(systemctl show -P ActiveState "$1")" "$(systemctl show -P Result "$1")"
}

# manager_usec <property>: a time of systemd's manager in us, by busctl, or
# none when the read fails or gives no whole number. busctl prints a time
# as "t <us>". A value of none keeps its cause in busctl.err in the report
# dir: busctl's error text, then a line with busctl's exit, or with the
# answer that does not parse (issue I57d63f7).
manager_usec() {
  local out rc=0 re='^t ([0-9]+)$'
  out=$(busctl get-property org.freedesktop.systemd1 /org/freedesktop/systemd1 \
    org.freedesktop.systemd1.Manager "$1" 2>>"$report/busctl.err") || rc=$?
  if ((rc == 0)) && [[ $out =~ $re ]]; then
    printf '%s' "${BASH_REMATCH[1]}"
    return 0
  fi
  if ((rc != 0)); then
    printf '%s: busctl exited %s\n' "$1" "$rc" >>"$report/busctl.err"
  else
    printf '%s: the answer does not parse: %s\n' "$1" "$out" >>"$report/busctl.err"
  fi
  printf 'none'
}

{
  printf 'system=%s\n' "$state"
  printf 'virt=%s\n' "$(systemd-detect-virt 2>&1 || true)"
  printf 'boot_time=%s\n' "$(systemd-analyze time 2>&1 | head -n 1)"
  printf 'linger=%s\n' "$(loginctl show-user cybri -P Linger 2>/dev/null || printf 'none')"
  printf 'user_manager=%s\n' "$(unit_state "user@$uid.service")"
  printf 'controllers=%s\n' "$(cat "$cgroup/cgroup.controllers" 2>/dev/null || printf 'none')"
  printf 'keys_result=%s\n' "$(unit_state cybri-keys.service)"
  if [ -f /run/cybri-keys/authorized_keys ]; then
    printf 'keys_file=yes\n'
    printf 'keys_lines=%s\n' "$(wc -l </run/cybri-keys/authorized_keys)"
  else
    printf 'keys_file=no\n'
    printf 'keys_lines=0\n'
  fi
  printf 'keys_temp=%s\n' "$(find /run/cybri-keys -maxdepth 1 -name '.keys*' | wc -l)"
  printf 'repos_result=%s\n' "$(unit_state cybri-repos.service)"
  printf 'repos_times=%s %s\n' "$(systemctl show -P ExecMainStartTimestampMonotonic cybri-repos.service)" \
    "$(systemctl show -P ExecMainExitTimestampMonotonic cybri-repos.service)"
  printf 'sshd=%s\n' "$(unit_state sshd.service)"
  printf 'cybrid=%s\n' "$(unit_state cybrid.service)"
  printf 'cybrid_restarts=%s\n' "$(systemctl show -P NRestarts cybrid.service)"
  printf 'home=%s\n' "$(getent passwd cybri | cut -d: -f6)"
  printf 'home_owner=%s\n' "$(stat -c %U /var/empty)"
  printf 'home_mode=%s\n' "$(stat -c %a /var/empty)"
  writes=""
  for f in /var/empty /var/empty/.bashrc /var/empty/.bash_profile /var/empty/.profile \
    /var/empty/.bash_login /etc /etc/profile /etc/profile.local /etc/bashrc /etc/bashrc.local \
    /etc/bash.bashrc /etc/inputrc; do
    [ -e "$f" ] || continue
    if runuser -u cybri -- test -w "$f"; then
      writes+="${writes:+ }$f"
    fi
  done
  printf 'cybri_writes=%s\n' "${writes:-none}"
  if sshd -T -C user=cybri,host=agent,addr=10.0.2.2 >"$report/sshd-T.txt" 2>&1; then
    for key in authorizedkeysfile authorizedkeyscommand allowusers passwordauthentication \
      kbdinteractiveauthentication permitrootlogin permituserenvironment allowtcpforwarding \
      allowagentforwarding allowstreamlocalforwarding permittunnel x11forwarding setenv; do
      printf 'sshd_%s=%s\n' "$key" "$(grep -i "^$key " "$report/sshd-T.txt" | cut -d' ' -f2- || true)"
    done
  else
    printf 'sshd_T=failed\n'
  fi
  printf 'device_timeout_us=%s\n' "$(manager_usec DefaultDeviceTimeoutUSec)"
  printf 'start_timeout_us=%s\n' "$(manager_usec DefaultTimeoutStartUSec)"
  printf 'uptime=%s\n' "$(cut -d' ' -f1 /proc/uptime)"
} >"$report/boot.tmp"
cp /etc/ssh/ssh_host_ed25519_key.pub "$report/host_key.pub" 2>/dev/null || true
journalctl -b -u cybri-keys.service -o cat >"$report/keys.log" 2>&1 || true
systemd-analyze blame >"$report/blame.txt" 2>&1 || true
mv "$report/boot.tmp" "$report/boot.txt"

: >"$report/cymgr.txt"
tick=0
until [ -e "$report/stop" ]; do
  tick=$((tick + 1))
  found=$(find "$cgroup" -type d -name 'cymgr-*' 2>/dev/null || true)
  # The first line counts the rounds, so the driver can tell a list that is
  # empty now from one that the reporter no longer writes.
  printf 'tick %s\n' "$tick" >"$report/units.tmp"
  for dir in $found; do
    line="$(basename "$dir") $(cat "$dir/memory.max" 2>/dev/null || printf 'none')"
    printf '%s\n' "$line" >>"$report/units.tmp"
    grep -qxF -- "$line" "$report/cymgr.txt" || printf '%s\n' "$line" >>"$report/cymgr.txt"
  done
  mv "$report/units.tmp" "$report/units.txt"
  sleep 1
done
printf 'stopped\n' >"$report/stopped"
systemctl poweroff
