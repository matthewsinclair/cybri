#!/usr/bin/env zsh
# vm-proof.zsh: the proof of the worker layer (ST9bc6d82/2bc7) on a Linux
# host with nix. AC-2bc7c49e.1: in a VM built from the worker module, an
# agent submits one job through fatline, and the job ends with the counts and
# the verdict of the spike's step 1 proof (devbin's howto run 2). AC-2bc7c49e.2:
# the image's build stops at a private key, a token, a password hash, or a
# machine identity, and the image holds none. With them, the checks of cc's
# rulings that the rulings marked as general knowledge.
#
# usage: zsh native/nix/worker/vm-proof.zsh <out dir>
#
# Run it from the root of a clean clone, at a commit that holds the flake's
# lock. The out dir must be new and outside the clone. The host must have
# nix with flakes, and no other process on the host's port 2222. qemu runs
# the VM with KVM when it can use the host's /dev/kvm. When it cannot, it can
# emulate the VM, more slowly: each boot's measure line tells which. Under
# nested virtualisation, eg on kovacs, which is a VM itself, the VM is slow:
# in run 5 its first boot gave no report in 900 s (hv's decision 192). So
# each boot has boot_bound for its report, from vm-boot.json, its one home,
# and the job takes the whole job bound of the VM's policy (vm-settings.json)
# in place of the task list's times. vm.nix sets the guest's own device wait
# and default start timeout to the same bound, so a slow boot runs on, and a
# boot that falls to emergency mode ends at once (hv's decision 208). With
# emulation, these bounds may not hold.
#
# Steps, each with PASS or FAIL lines in <out dir>/proof.log:
#  1. Build the VM. Its build needs the image's scan (AC .2) to pass.
#  2. Build each of the four planted images, which must fail, each with a
#     finding of its own kind.
#  3. Boot the VM with good facts: one agent key of the host, from 10.0.2.2.
#     Read the reporter's boot.txt before the first ssh login (cc's checks
#     1, 3, 5, and 7, the keys unit's, and the guest's two waits).
#  4. As the agent, through fatline: facts, a send of one commit on top of
#     the seed of devbin's repository, then the one job of howto run 2,
#     with its counts, tally, and verdict, and the job unit's memory.max
#     against the lane's limit (check 2, T7, and check 4).
#  5. Two boots with one bad fact each (check 6): a name that the policy does
#     not have, and a key whose type is not its own. The keys unit fails with
#     the plant's own line, there is no keys file and no temporary file, and
#     sshd does not run.
# Each boot writes one line in proof.log that measures it: the qemu program
# at or under the VM's run script, the accelerator that its command line asks
# for, and if it holds /dev/kvm, what systemd-detect-virt says in the VM,
# systemd-analyze's time of the boot, the guest's uptime at its report, and
# cybri-repos's state and times. A boot with no report, at its bound, because
# its VM ended first, or because the guest fell to emergency mode, writes the
# host's part of the line alone, with the reason, before the driver stops.
# Each report dir also keeps systemd-analyze blame of its boot (blame.txt).
# The driver stops each VM at the step's end, and at each exit. Its END line
# names what it leaves on the host: the out dir, with each VM's disk, and
# the nix store paths of its builds (each named in builds.txt).
emulate -L zsh
setopt err_exit no_unset pipe_fail

die() {
  print -r -- "vm-proof: $*" >&2
  exit 2
}

(( $# == 1 )) || die "usage: vm-proof.zsh <out dir>"
here=${0:A:h}
root=${here:h:h:h}
out=${1:a}
[[ ! -e $out ]] || die "$out is there already"
[[ $out != $root/* ]] || die "$out is inside the clone"
[[ -z $(git -C $root status --porcelain) ]] || die "the clone has changes"
git -C $root ls-files --error-unmatch native/nix/flake.lock >/dev/null || die "flake.lock is not committed"
for tool in nix git jq ssh ssh-keygen bash; do
  (( $+commands[$tool] )) || die "the host has no $tool"
done
mkdir -p $out/links
flake=$root/native/nix
rev=$(git -C $root rev-parse HEAD)
system=$(nix eval --raw --impure --expr builtins.currentSystem)
log=$out/proof.log
pass=0 fail=0
vm_pid=""
# The host's process tree, which host_part reads.
proc=/proc
# The time from a VM's start to its boot report, in s (hv's decisions 192 and
# 208). vm-boot.json is its one home, and vm.nix reads it too.
boot_bound=$(jq -e '.boot_bound_s | select(type == "number" and . > 0 and . == floor) | floor' $here/vm-boot.json) || die "vm-boot.json holds no boot_bound_s that is a whole number above 0"

say() { print -r -- "$*" | tee -a $log }
check() {
  # check <name> <command...>: PASS when the command exits 0.
  local name=$1
  shift
  if "$@" >>$out/checks.out 2>&1; then
    pass=$(( pass + 1 ))
    say "PASS: $name"
  else
    fail=$(( fail + 1 ))
    say "FAIL: $name"
  fi
}
build() {
  # build <attribute> <link>: nix build, its log in build.log, its path in
  # builds.txt. It returns the build's failure itself, because a check runs it
  # as a condition, where err_exit is off.
  nix build "$flake#$1" --no-update-lock-file --print-build-logs --out-link $out/links/$2 >>$out/build.log 2>&1 || return 1
  print -r -- "$1 $(readlink $out/links/$2)" >>$out/builds.txt
}
boot_value() { sed -n "s/^$2=//p" $1/report/boot.txt }
# tree_of <pid>: <pid> and each process under it, one pid on each line,
# breadth first and in pid order, read from the PPid lines of $proc. A
# process can end between the glob and the read of its status: the walk then
# skips it.
tree_of() {
  local d p ppid
  local -A parent
  local -a queue
  for d in $proc/<->(N/); do
    ppid=$(sed -n 's/^PPid:[[:space:]]*//p' $d/status 2>/dev/null) || continue
    [[ -z $ppid ]] || parent[${d:t}]=$ppid
  done
  queue=($1)
  while (( $#queue )); do
    p=$queue[1]
    shift queue
    print -r -- $p
    queue+=(${(on)${(k)parent[(R)$p]}})
  done
  return 0
}
# qemu_of <pid>: the first process of tree_of <pid> whose program is
# qemu-system-*. It prints nothing when there is none.
qemu_of() {
  local p
  for p in ${(f)"$(tree_of $1)"}; do
    if [[ $(readlink $proc/$p/exe 2>/dev/null) == */qemu-system-* ]]; then
      print -r -- $p
      return 0
    fi
  done
  return 0
}
# accel_of <pid>: the accelerators that the command line of <pid> asks qemu
# for, in their order, joined with ":": each accel= of -machine (or -M), each
# -accel, and kvm for -enable-kvm. It says "none" when no word asks, and
# "unknown" when the driver cannot read the command line.
accel_of() {
  local f=$proc/$1/cmdline w next kv
  local -a words asks
  [[ -r $f ]] || { print -r -- unknown; return 0 }
  words=(${(0)"$(<$f)"})
  while (( $#words )); do
    w=$words[1]
    shift words
    case $w in
      (-machine|--machine|-M)
        next=${words[1]-}
        for kv in ${(s:,:)next}; do
          [[ $kv != accel=* ]] || asks+=(${kv#accel=})
        done
        ;;
      (-accel|--accel)
        next=${words[1]-}
        asks+=(${next%%,*})
        ;;
      (-enable-kvm|--enable-kvm)
        asks+=(kvm)
        ;;
    esac
  done
  if (( $#asks )); then
    print -r -- ${(j.:.)asks}
  else
    print -r -- none
  fi
}
# host_part: the VM's qemu, read from the host's $proc: the qemu-system
# program at or under the run script's pid, the accelerators that its command
# line asks for, and if it holds /dev/kvm, which tells what it got, KVM or
# emulation (hv's decision 192 reads it). In nixpkgs 26.11 the run script is a
# python program, and qemu is its child. It says "unknown" for /dev/kvm when
# the driver finds no qemu, or can read no fd link of it. With no $proc, eg in
# a stub harness on macOS, the run script's program is "none".
host_part() {
  local run_exe q exe fd link kvm=no links=0 under=""
  run_exe=$(readlink $proc/$vm_pid/exe 2>/dev/null || print -r -- none)
  q=$(qemu_of $vm_pid)
  if [[ -z $q ]]; then
    print -r -- "${run_exe:t} (pid $vm_pid): no qemu-system program at or under it; holds /dev/kvm: unknown"
    return 0
  fi
  exe=$(readlink $proc/$q/exe 2>/dev/null || print -r -- none)
  for fd in $proc/$q/fd/*(N); do
    link=$(readlink $fd 2>/dev/null) || continue
    links=$(( links + 1 ))
    [[ $link != /dev/kvm ]] || kvm=yes
  done
  (( links > 0 )) || kvm=unknown
  [[ $q == $vm_pid ]] || under=", under ${run_exe:t} pid $vm_pid"
  print -r -- "${exe:t} (pid $q$under): asked for accel $(accel_of $q); holds /dev/kvm: $kvm"
}
# guest_part <run dir>: the boot's reads in the VM, from its boot.txt. Each
# time is the guest's, from its start, and systemd gives 0 for a step that
# did not start or did not end. systemd-detect-virt's answer is a record
# alone: on x86_64 it can tell KVM (kvm) from emulation (qemu), but on
# aarch64, eg kovacs, it can say qemu in both cases.
guest_part() {
  local times
  local -a t
  t=(${=$(boot_value $1 repos_times)})
  if (( $#t != 2 )) || [[ $t[1] != <-> || $t[2] != <-> ]]; then
    times="times ${t[*]:-none}"
  elif (( t[1] == 0 )); then
    times="did not start"
  elif (( t[2] == 0 )); then
    times="started at $(( t[1] / 1000000 )) s, did not end"
  else
    times="ran from $(( t[1] / 1000000 )) s to $(( t[2] / 1000000 )) s"
  fi
  print -r -- "systemd-detect-virt in the VM: $(boot_value $1 virt);" \
    "systemd-analyze: $(boot_value $1 boot_time);" \
    "boot.txt at $(boot_value $1 uptime) s of uptime;" \
    "cybri-repos: $(boot_value $1 repos_result), $times"
}
# guest_bounds_hold <run dir>: the guest's default device wait and default
# start timeout, which the reporter reads from systemd in us, are each the
# boot bound (hv's decision 208). A value that is not a whole number fails.
guest_bounds_hold() {
  local want=$(( boot_bound * 1000000 )) key value
  for key in device_timeout_us start_timeout_us; do
    value=$(boot_value $1 $key)
    [[ $value == <-> && $value == $want ]] || return 1
  done
}
# measure_line <run dir> [<why it has no boot.txt>]: the boot's measure line
# in proof.log (hv's decision 192). With no boot.txt, eg at the boot's bound,
# the line has the host's part alone, and the reason.
measure_line() {
  if [[ -e $1/report/boot.txt ]]; then
    say "vm-proof: ${1:t}: $(host_part); $(guest_part $1)"
  else
    say "vm-proof: ${1:t}: $(host_part); no boot.txt: $2"
  fi
}

# stop_of <console file>: when the console shows "You are in emergency mode",
# why the boot stopped: the last "Timed out waiting for device" line before
# it, or the emergency line itself, with no colour codes. It prints nothing
# while the console has no emergency line, because a device's timeout alone
# does not stop a boot: run 5's good boot timed out on /dev/ttyAMA0, and went
# on to its report. The console file is not there until the VM's subshell
# opens it, eg at boot's first poll, so a grep that cannot read it gives no
# line, as a console with no such line does.
stop_of() {
  setopt local_options extended_glob
  local line dev=""
  for line in ${(f)"$(LC_ALL=C grep -a -E 'Timed out waiting for device|You are in emergency mode' $1 2>/dev/null)"}; do
    line=${${line//$'\e'\[[0-9;]#[A-Za-z]/}//$'\r'/}
    if [[ $line =~ 'Timed out waiting for device.*' ]]; then
      dev=$MATCH
    elif [[ $line == *'You are in emergency mode'* ]]; then
      print -r -- ${dev:-You are in emergency mode}
      return 0
    fi
  done
  return 0
}
# alive <pid>...: each pid that still runs, one on each line.
alive() {
  local p
  for p in $@; do
    if kill -0 $p 2>/dev/null; then print -r -- $p; fi
  done
  return 0
}
# end_pids <pid>...: end each of the pids that still runs: TERM to each, and
# KILL to each that still runs after 5 s. Each that still runs 1 s after the
# KILL is a FAIL line in proof.log, with its pid and its program, because it
# can hold the next boot's port and the out dir's disk.
end_pids() {
  local i p exe
  local -a pids
  pids=(${(f)"$(alive $@)"})
  (( $#pids )) || return 0
  # kill fails when one of the pids has ended since the read, and it still
  # signals each of the others.
  kill -TERM $pids 2>/dev/null || true
  for i in {1..5}; do
    pids=(${(f)"$(alive $pids)"})
    (( $#pids )) || return 0
    sleep 1
  done
  kill -KILL $pids 2>/dev/null || true
  sleep 1
  for p in ${(f)"$(alive $pids)"}; do
    fail=$(( fail + 1 ))
    exe=$(readlink $proc/$p/exe 2>/dev/null || print -r -- unknown)
    say "FAIL: the VM's process $p (${exe:t}) still runs after KILL"
  done
}
# stop_vm <run dir> [now]: stop the VM: its run script and each process under
# it, eg qemu and its virtiofsd daemons. It reads that tree first, because the
# children of a run script that has ended are no longer under it. The driver
# asks the reporter to power the VM off, by the file stop in the report dir,
# and waits up to 120 s for the run script to end. With now, it does not ask
# or wait: a guest in emergency mode runs no reporter. Then end_pids ends each
# process of the tree that still runs.
stop_vm() {
  [[ -n $vm_pid ]] || return 0
  local run=$1 i
  local -a pids
  pids=(${(f)"$(tree_of $vm_pid)"})
  if [[ ${2-} != now ]]; then
    : >$run/report/stop
    for i in {1..120}; do
      kill -0 $vm_pid 2>/dev/null || break
      sleep 1
    done
    if kill -0 $vm_pid 2>/dev/null; then
      say "vm-proof: the VM did not power off in 120 s, so the driver ends it"
    fi
  fi
  end_pids $pids
  vm_pid=""
}
current_run=""
# cleanup: stop the VM that runs, once, and only in the driver's own shell,
# never in the subshell that starts the VM. err_exit in a function runs no
# EXIT trap, so ZERR runs it too, and a signal's trap runs it and then exits.
zmodload zsh/system
main_pid=$sysparams[pid]
cleanup() {
  [[ $sysparams[pid] == $main_pid ]] || return 0
  [[ -n $current_run ]] || return 0
  stop_vm $current_run
  current_run=""
}
trap cleanup EXIT ZERR
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

# boot <run dir> <site json>: start the VM with these facts, wait for the
# reporter's boot.txt, and write the boot's measure line, also when the boot
# ends with no boot.txt. A guest that falls to emergency mode ends the boot
# at once (hv's decision 208). The VM's run script takes $run/tmp as its
# TMPDIR itself (USE_TMPDIR), with no nix-vm.XXXXXXXXXX dir in it, so that
# its virtiofs sockets fit in a Unix socket's path. sun-path.bash checks them
# first.
boot() {
  local run=$1 i stopped
  mkdir -p $run/site $run/report $run/tmp
  bash $here/sun-path.bash $run/tmp $out/links/vm/vm/bin/run-${vm_name}-vm >>$log || die "the VM's sockets have no room under $run/tmp (proof.log)"
  chmod 0700 $run/site
  cp $2 $run/site/site.json
  current_run=$run
  (
    cd $run
    NIX_DISK_IMAGE=$run/worker.qcow2 TMPDIR=$run/tmp USE_TMPDIR=1 CYBRI_VM_SITE=$run/site CYBRI_VM_REPORT=$run/report \
      exec $out/links/vm/vm/bin/run-${vm_name}-vm >$run/console.txt 2>&1 </dev/null
  ) &
  vm_pid=$!
  for (( i = 0; i < boot_bound; i++ )); do
    if [[ -e $run/report/boot.txt ]]; then
      measure_line $run
      return 0
    fi
    if ! kill -0 $vm_pid 2>/dev/null; then
      measure_line $run "the VM ended first"
      die "the VM of $run ended before its report (console.txt)"
    fi
    stopped=$(stop_of $run/console.txt)
    if [[ -n $stopped ]]; then
      measure_line $run "the guest fell to emergency mode, seen at $i s: $stopped"
      stop_vm $run now
      die "the guest of $run fell to emergency mode before its report: $stopped (console.txt)"
    fi
    sleep 1
  done
  measure_line $run "none in $boot_bound s"
  die "no boot report in $run in $boot_bound s"
}

say "vm-proof: START $(date -u +%Y-%m-%dT%H:%M:%SZ) at $rev on $system"

# The checks of steps 1 and 2 are AT-2bc7c49e.1, for AC-2bc7c49e.2: the
# image's scan finds no secret in the image, and each plant stops its build.

# 1. The VM, and the image's scan, which its build needs.
build packages.$system.worker-vm vm
vm_name=$(sed -n 1p $out/links/vm/name)
say "$(cat $out/links/vm/image/scan.txt)"
check "the image's scan finds no secret (AC .2)" grep -q ', 0 finding(s)$' $out/links/vm/image/scan.txt

# 2. One plant of each kind stops the image's build.
for kind in private-key token password-hash machine-identity; do
  check "a planted $kind stops the image's build, with its finding" build checks.$system.worker-scan-$kind scan-$kind
done

# 3. A boot with good facts.
ssh-keygen -q -t ed25519 -N '' -C cybri:core -f $out/agent-key
read -r ktype kbody _ <$out/agent-key.pub
jq -n --arg t $ktype --arg k $kbody '{agents: [{name: "core", type: $t, key: $k, from: "10.0.2.2"}]}' >$out/site-good.json
run=$out/boot-good
boot $run $out/site-good.json
check "1: cybri's user manager runs from boot, with linger" \
  test "$(boot_value $run linger) $(boot_value $run user_manager)" = "yes active/success"
check "3: the user manager is given the memory controller" \
  zsh -c "[[ ' $(boot_value $run controllers) ' == *' memory '* ]]"
check "5: the home is root's, mode 555, and cybri can write no file of a bash login" \
  test "$(boot_value $run home) $(boot_value $run home_owner) $(boot_value $run home_mode) $(boot_value $run cybri_writes)" = "/var/empty root 555 none"
check "the keys unit wrote one line, with no temporary file" \
  test "$(boot_value $run keys_result) $(boot_value $run keys_file) $(boot_value $run keys_lines) $(boot_value $run keys_temp)" = "active/success yes 1 0"
check "the keys unit's log says one agent key" grep -q 'cybri-keys: 1 agent key(s) in ' $run/report/keys.log
check "the guest's device wait and start timeout are the boot bound (hv's decision 208)" guest_bounds_hold $run
check "sshd and cybrid run" test "$(boot_value $run sshd) $(boot_value $run cybrid)" = "active/success active/success"
# NRestarts is 0 also for a cybrid that never started, eg when cybri-repos
# fails or still runs, so check 7 reads cybrid's state too.
check "7: cybrid's first start held, with no restart" \
  test "$(boot_value $run cybrid) $(boot_value $run cybrid_restarts)" = "active/success 0"
check "sshd reads the one keys file, and no command" \
  test "$(boot_value $run sshd_authorizedkeysfile)|$(boot_value $run sshd_authorizedkeyscommand)" = "/run/cybri-keys/authorized_keys|none"
check "sshd lets in cybri alone, with no password, root, forwarding, tunnel, or user environment" \
  test "$(boot_value $run sshd_allowusers) $(boot_value $run sshd_passwordauthentication) $(boot_value $run sshd_kbdinteractiveauthentication) $(boot_value $run sshd_permitrootlogin) $(boot_value $run sshd_permituserenvironment) $(boot_value $run sshd_allowtcpforwarding) $(boot_value $run sshd_allowagentforwarding) $(boot_value $run sshd_allowstreamlocalforwarding) $(boot_value $run sshd_permittunnel) $(boot_value $run sshd_x11forwarding)" = "cybri no no no no no no no no no"
check "sshd gives cybri's sessions XDG_STATE_HOME" test "$(boot_value $run sshd_setenv)" = "XDG_STATE_HOME=/var/lib/cybri"

# 4. The agent, through fatline.
build packages.$system.cybri cybri
print -r -- "[127.0.0.1]:2222 $(cut -d' ' -f1,2 $run/report/host_key.pub)" >$out/known_hosts
agent=($out/links/cybri/bin/cybri --ssh ssh://cybri@127.0.0.1:2222 --key $out/agent-key --known-hosts $out/known_hosts)
check "4: the agent gets the worker's facts through fatline" eval '$agent facts >$out/facts.json'
check "the facts name the worker, linux, and this revision as the SOE" \
  jq -e --arg rev $rev '.host == "worker" and .os == "linux" and .soe == $rev' $out/facts.json
devbin_rev=$(cat $out/links/vm/devbin/cybri-rev)
# The agent sends one commit on top of the seed, so the worker's repository
# takes a bundle (cc's M2): the mirror fetches it into the repository that
# cybri owns.
git -c safe.directory=$out/links/vm/devbin clone -q $out/links/vm/devbin $out/devbin-clone
git -C $out/devbin-clone -c user.name=agent -c user.email=agent@host commit -q --allow-empty -m "the agent's commit"
sent_rev=$(git -C $out/devbin-clone rev-parse HEAD)
check "the agent sends a commit on top of the seed, and the worker takes it" \
  eval '$agent send devbin $sent_rev --clone $out/devbin-clone >$out/send.json'
export TASKS=$root/fixtures/devbin-0.1.36/TASKS.tsv
step1() { bash -c "source $root/tests/replay.bash; source $root/tests/step1-runs.bash; $1" _ "${@:2}" }
# work_of (tests/step1-runs.bash) gives each step its bound, and the job
# their sum. In the VM, the job takes the whole job bound of the VM's policy,
# and each step's bound grows by the same factor, rounded down, so the
# steps' bounds stay within the job's (hv's decision 192).
step1 'work_of howto-run2 "$1"' $devbin_rev >$out/work-timed.json
job_bound=$(jq '.rules.job_bound_s' $here/vm-settings.json)
jq -c --argjson bound $job_bound \
  '.bound_s as $timed | .bound_s = $bound | .steps |= map(.does.run.bound_s |= ((. * $bound / $timed) | floor))' \
  $out/work-timed.json >$out/work.json
check "the agent submits howto run 2" eval '$agent submit --request vm-howto-run2 --work $out/work.json >$out/submit.json'
job=$(jq -r '.job' $out/submit.json)
deadline=$(( $(date +%s) + job_bound + 120 ))
waited=1
while :; do
  rc=0
  $agent wait $job --bound 60 >$out/wait.json || rc=$?
  (( rc != 0 )) || { waited=0; break }
  (( rc == 5 && $(date +%s) < deadline )) || break
done
check "the job ends within its bound" test $waited = 0
verdict=$(step1 'verdict_of howto-run2')
code=$(step1 'exit_of "$1"' $verdict)
rc=0
$agent result $job --budget 262144 >$out/result.json || rc=$?
check "cybri result exits $code, for the verdict $verdict" test $rc = $code
check "the job's verdict and test counts are howto run 2's" \
  jq -e --arg v $verdict --argjson plan $(step1 'sum_of howto-run2 7') --argjson ok $(step1 'sum_of howto-run2 8') \
  --argjson not_ok $(step1 'sum_of howto-run2 9') --argjson skipped $(step1 'sum_of howto-run2 10') \
  '.state == "ended" and .verdict == $v and .tests.planned == $plan and .tests.ok == $ok and .tests.not_ok == $not_ok and .tests.skipped == $skipped and .tests.todo == 0 and .tests.bailed == false and .tests.missing == 0' \
  $out/result.json
check "the job's tasks are its calls, each one tallied" \
  jq -e --argjson calls $(step1 'calls_of howto-run2') --argjson red $(step1 'red_rows howto-run2') \
  '.tally.planned == $calls and .tally.fail == $red and .tally.pass == ($calls - $red) and .tally.incomplete == 0 and .tally.error == 0' \
  $out/result.json
limit=$(jq '.lanes.step1.memory_max_bytes' $here/vm-settings.json)
check "2: the job ran in its own unit cymgr-$job, with memory.max $limit, the lane's limit" \
  grep -qx "cymgr-$job.service $limit" $run/report/cymgr.txt
# The reporter rewrites units.txt each second, with its round first. Wait
# for three rounds after the result, so the list is one that the reporter
# wrote after the job ended, and not an old or a missing one.
tick_of() { sed -n 's/^tick //p' $run/report/units.txt 2>/dev/null | head -1 }
after=$(tick_of)
[[ -n $after ]] || after=0
for i in {1..30}; do
  now=$(tick_of)
  (( ${now:-0} < after + 3 )) || break
  sleep 1
done
check "2: the reporter still runs" zsh -c "(( ${$(tick_of):-0} >= $after + 3 ))"
check "2: the job's unit ended with the job" zsh -c "! grep -q '^cymgr-' $run/report/units.txt"
stop_vm $run
current_run=""

# 5. Two bad facts, each on a fresh boot.
# Each plant is checked by the line that keys.bash dies with, so a plant
# never passes on a fault of another kind, eg a share that is not there.
jq '.agents[0].name = "nobody"' $out/site-good.json >$out/site-name.json
jq '.agents[0].type = "ssh-rsa"' $out/site-good.json >$out/site-type.json
typeset -A plant_line=(
  name 'cybri-keys: agent nobody: the image'"'"'s policy has no identity nobody'
  type 'cybri-keys: agent core: ssh-keygen refuses the ssh-rsa key'
)
for plant in name type; do
  run=$out/boot-$plant
  boot $run $out/site-$plant.json
  check "6 ($plant): the keys unit failed" zsh -c "[[ '$(boot_value $run keys_result)' != active/success ]]"
  check "6 ($plant): for its own fault" grep -qxF -- "$plant_line[$plant]" $run/report/keys.log
  check "6 ($plant): no keys file, and no temporary file" \
    test "$(boot_value $run keys_file) $(boot_value $run keys_temp)" = "no 0"
  check "6 ($plant): sshd does not run" zsh -c "[[ '$(boot_value $run sshd)' != active/* ]]"
  stop_vm $run
  current_run=""
done

if (( fail == 0 )); then verdict=GREEN; else verdict=RED; fi
say "vm-proof: END $(date -u +%Y-%m-%dT%H:%M:%SZ), $pass passed, $fail failed, $verdict"
say "vm-proof: left on the host: $out (each VM's disk and report), and the store paths in $out/builds.txt"
(( fail == 0 ))
