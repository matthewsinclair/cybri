#!/usr/bin/env bats
#
# worker.bats: the worker layer's scripts (ST9bc6d82/2bc7), on any host, with
# no nix. The VM proof (native/nix/worker/vm-proof.zsh) runs the same scripts
# in the image on a Linux host with nix. This file proves them where the tree
# is built:
# - policy.jq writes the worker's policy (cc's ruling 4). The release build's
#   cybrid reads it, and the VM test's cases hold on it, read for linux, as
#   the image's build checks them.
# - keys.bash writes sshd's one keys file from the site's facts (ruling 3),
#   and at each planted fault writes none, removes the one there, and leaves
#   no temporary file.
# - repos.bash makes each project's repository from its seed, keeps one
#   that is there, and stops at a seed or a place that is wrong.
# - scan.bash finds one plant of each kind of secret (AC-2bc7c49e.2), and
#   passes ssh's own programs, which hold the BEGIN line of a key as a
#   string. With the image's list of known findings (scan-known.tsv), it
#   passes each listed file, stops at a finding in any other file or version,
#   and stops at an entry that no file meets.
# - the image's git is gitMinimal, in suiteTools and in the paths of cybrid
#   and cybri-repos, so git's doc output stays out of the image (hv's
#   decision 184).
# - sun-path.bash checks that the VM's virtiofs sockets fit in a Unix
#   socket's path, and vm-proof.zsh's boot runs it on the TMPDIR that it
#   gives the VM with USE_TMPDIR (hv's decision 185).
# - vm-proof.zsh after run 6 (hv's decision 208): its measure reads the qemu
#   at or under the VM's run script, vm-boot.json is the boot bound's one
#   home for vm.nix and the driver, a boot ends at once when the guest falls
#   to emergency mode, a stop ends the run script and each process under
#   it, and a check holds the guest's two waits to the bound. The stop also
#   ends each process of the run script's group, signals a pid only while
#   its start time is the one read, and walks a cycle of parents once.
#   vm-report.bash reads the two waits from systemd by busctl, and keeps
#   busctl's error text and the cause of each none. Each test runs the driver's own functions, taken from the file by
#   name.
# Each plant is made in the test's own temp dir, so the tree holds no text
# of a secret. The test needs the release build of bin/devbin build, and
# fails with no build: it never skips.

bats_require_minimum_version 1.5.0

setup() {
  ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  WORKER="$ROOT/native/nix/worker"
  CYBRID="$ROOT/native/rust/target/release/cybrid"
  [ -x "$CYBRID" ] || {
    printf 'no release build of cybrid at %s: run bin/devbin build first\n' "$CYBRID" >&2
    return 1
  }
  T="$BATS_TEST_TMPDIR"
}

teardown() {
  # Each fake run script of a boot test writes its pid: end each that runs.
  local f
  for f in "$BATS_TEST_TMPDIR"/fake-*.pid; do
    [ -f "$f" ] || continue
    kill -KILL "$(cat "$f")" 2>/dev/null || true
  done
}

# render <soe>: the VM test's settings as worker.nix gives them to
# policy.jq, with test values for the store paths that vm.nix adds, and the
# policy that policy.jq writes, in $T/policy.json.
render() {
  jq '.projects.devbin.repository = "/nix/store/devbin.git"
    | .projects.other.repository = "/nix/store/devbin.git"
    | .projects.devbin.env.PATH = "/nix/store/tools/bin"
    | .tools = {bats: "Bats 1.13.0"}' "$WORKER/vm-settings.json" >"$T/settings.json"
  jq --arg state_dir /var/lib/cybri/state --arg cywkr /nix/store/cybri/bin/cywkr --arg soe "$1" \
    -f "$WORKER/policy.jq" "$T/settings.json" >"$T/policy.json"
}

@test "policy.jq writes a policy that cybrid reads, and the VM test's cases hold on it, read for linux" {
  render ""
  run -0 "$CYBRID" cases --os linux "$T/policy.json" "$WORKER/vm-cases.json"
  total="$(jq '.cases | length' "$WORKER/vm-cases.json")"
  [ "$total" -gt 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "$total of $total cases hold, read for linux" ]
}

@test "policy.jq fixes what the image fixes: systemd_user, the image's cywkr, no approver, no secret, the least local rights" {
  render ""
  jq -e '.jobs_run_in == "systemd_user" and .launcher == {path: "/nix/store/cybri/bin/cywkr", args: []}
    and .approver == null and .secrets == {} and .devbin.manifests == []
    and .local == {ceiling: "read", secrets: [], transfers_at_once: 1}
    and .state_dir == "/var/lib/cybri/state"
    and ([.identities[].secrets] | all(. == []))
    and ([.projects[].verbs[].secrets] | all(. == []))' "$T/policy.json"
}

@test "policy.jq refuses settings that name a secret, of an identity or of a verb" {
  local where
  for where in '.identities.core.secrets = ["key-a"]' '.projects.devbin.verbs["test bats"].secrets = ["key-b"]'; do
    jq "$where" "$WORKER/vm-settings.json" >"$T/settings.json"
    run ! jq --arg state_dir /s --arg cywkr /c --arg soe "" -f "$WORKER/policy.jq" "$T/settings.json"
    [[ "$output" == *"the worker's settings name secrets, and a worker gets none: key-"[ab]* ]]
  done
}

@test "policy.jq gives the SOE for a clean tree, and leaves soe out for a tree with changes" {
  render 0123456789abcdef0123456789abcdef01234567
  jq -e '.soe == "0123456789abcdef0123456789abcdef01234567"' "$T/policy.json"
  render ""
  jq -e 'has("soe") | not' "$T/policy.json"
}

@test "policy.jq refuses a key of the settings that the image fixes" {
  jq '.approver = {identity: "hv", key: "k"}' "$WORKER/vm-settings.json" >"$T/settings.json"
  run ! jq --arg state_dir /s --arg cywkr /c --arg soe "" -f "$WORKER/policy.jq" "$T/settings.json"
  [[ "$output" == *"keys that the image fixes or does not know: approver"* ]]
}

# facts <name> <type> <key> <from>: the site's facts with one agent.
facts() {
  jq -n --arg n "$1" --arg t "$2" --arg k "$3" --arg f "$4" '{agents: [{name: $n, type: $t, key: $k, from: $f}]}'
}

# A key of the test's own, in KTYPE and KBODY, and a good facts file.
agent_key() {
  ssh-keygen -q -t ed25519 -N '' -C test -f "$T/agent"
  read -r KTYPE KBODY _ <"$T/agent.pub"
  facts core "$KTYPE" "$KBODY" 10.0.2.2 >"$T/good.json"
  mkdir -p "$T/keys"
}

@test "keys.bash writes one line for each agent, with the image's cybrid as its forced command, mode 0644" {
  render ""
  agent_key
  run -0 bash "$WORKER/keys.bash" "$T/good.json" "$T/policy.json" "$CYBRID" "$T/keys/authorized_keys"
  want="restrict,from=\"10.0.2.2\",command=\"$CYBRID bridge --identity core\" $KTYPE $KBODY cybri:core"
  [ "$(cat "$T/keys/authorized_keys")" = "$want" ]
  [ "$(ls -A "$T/keys")" = "authorized_keys" ]
  mode="$(stat -c %a "$T/keys/authorized_keys" 2>/dev/null || stat -f %Lp "$T/keys/authorized_keys")"
  [ "$mode" = 644 ]
  ssh-keygen -l -f "$T/keys/authorized_keys" >/dev/null
}

@test "keys.bash writes no keys file at each bad fact, removes the one there, and leaves no temporary file" {
  render ""
  agent_key
  facts nobody "$KTYPE" "$KBODY" 10.0.2.2 >"$T/plant-name.json"
  facts core ssh-rsa "$KBODY" 10.0.2.2 >"$T/plant-type.json"
  facts core "$KTYPE" "$KBODY" '10.0.2.2",command="sh' >"$T/plant-from.json"
  facts 'core x' "$KTYPE" "$KBODY" 10.0.2.2 >"$T/plant-form.json"
  facts core "$KTYPE" 'AAAA not base64' 10.0.2.2 >"$T/plant-key.json"
  jq '.agents[0].extra = "x"' "$T/good.json" >"$T/plant-field.json"
  jq 'del(.agents[0].from)' "$T/good.json" >"$T/plant-missing.json"
  jq '.agents += .agents' "$T/good.json" >"$T/plant-twice.json"
  jq '.agents = []' "$T/good.json" >"$T/plant-none.json"
  jq '.extra = 1' "$T/good.json" >"$T/plant-top.json"
  local plant planted=0
  for plant in name type from form key field missing twice none top; do
    bash "$WORKER/keys.bash" "$T/good.json" "$T/policy.json" "$CYBRID" "$T/keys/authorized_keys"
    [ -f "$T/keys/authorized_keys" ]
    run -1 bash "$WORKER/keys.bash" "$T/plant-$plant.json" "$T/policy.json" "$CYBRID" "$T/keys/authorized_keys"
    printf '%s: %s\n' "$plant" "$output"
    [ -z "$(ls -A "$T/keys")" ]
    planted=$((planted + 1))
  done
  [ "$planted" -eq "$(ls "$T"/plant-*.json | wc -l)" ]
}

@test "repos.bash makes each repository from its seed or empty, and keeps one that is there" {
  local seed="$T/seed"
  git init -q "$seed"
  git -C "$seed" -c user.name=t -c user.email=t@t commit -q --allow-empty -m seed
  mkdir -p "$T/repos"
  run -0 bash "$WORKER/repos.bash" devbin "$seed" "$T/repos/devbin.git" other - "$T/repos/other.git"
  [ "$(git --git-dir="$T/repos/devbin.git" rev-parse HEAD)" = "$(git -C "$seed" rev-parse HEAD)" ]
  [ "$(git --git-dir="$T/repos/devbin.git" rev-parse --is-bare-repository)" = true ]
  [ "$(git --git-dir="$T/repos/other.git" rev-parse --is-bare-repository)" = true ]
  run ! git --git-dir="$T/repos/other.git" rev-parse --verify --quiet HEAD
  # A revision that an agent sent stays at the next start.
  git -C "$seed" -c user.name=t -c user.email=t@t commit -q --allow-empty -m sent
  git -C "$seed" push -q "$T/repos/devbin.git" HEAD:refs/heads/sent
  run -0 bash "$WORKER/repos.bash" devbin "$seed" "$T/repos/devbin.git"
  [[ "$output" == *"devbin: $T/repos/devbin.git is there"* ]]
  git --git-dir="$T/repos/devbin.git" rev-parse --verify --quiet refs/heads/sent
  [ "$(ls -A "$T/repos")" = "$(printf 'devbin.git\nother.git')" ]
}

@test "repos.bash stops at a seed that is not there, or a place that holds no repository, and leaves no part" {
  mkdir -p "$T/repos" "$T/repos/notgit.git"
  run -1 bash "$WORKER/repos.bash" devbin "$T/none" "$T/repos/devbin.git"
  [[ "$output" == *"devbin: no seed at $T/none"* ]]
  run -1 bash "$WORKER/repos.bash" other - "$T/repos/notgit.git"
  [[ "$output" == *"other: $T/repos/notgit.git is there, and it is not a git repository"* ]]
  [ "$(ls -A "$T/repos")" = notgit.git ]
}

# TAB: the separator of the known findings file.
TAB=$'\t'

# scan <known findings> <path>...: scan.bash over the paths, with the known
# findings file, in run.
scan() {
  local known="$1"
  shift
  printf '%s\n' "$@" >"$T/list"
  run bash "$WORKER/scan.bash" "$T/list" "$known"
}

# no_known: an empty known findings file, and its path.
no_known() {
  : >"$T/no-known.tsv"
  printf '%s\n' "$T/no-known.tsv"
}

# dummy_hash: the form of sshd's dummy hash for its timing-safe failure path
# ($2a$10$ and 53 x), a false positive of the VM proof's run on kovacs. It is
# built from parts, as the plants are.
dummy_hash() {
  printf '$2a$10$%s' "$(printf 'x%.0s' $(seq 53))"
}

# finding_of <kind> <file>: a file that holds a finding of the kind, made
# here, so that the tree holds no text of a secret.
finding_of() {
  case "$1" in
    "password hash") printf 'x%sy\n' "$(dummy_hash)" >"$2" ;;
    "private key")
      ssh-keygen -q -t rsa -b 2048 -m PEM -N '' -C plant -f "$2"
      rm "$2.pub"
      ;;
    *) return 1 ;;
  esac
}

# known_tree <dir>: under <dir>, a fake store path for each package of the
# image's scan-known.tsv, with a file at each entry's path that holds a
# finding of the entry's kind. It prints each store path once, sorted.
known_tree() {
  local name path kind reason root
  while IFS=$'\t' read -r name path kind reason; do
    case "$name" in '#'* | '') continue ;; esac
    root="$1/00000000000000000000000000000000-$name"
    mkdir -p "$(dirname "$root/$path")"
    finding_of "$kind" "$root/$path"
    printf '%s\n' "$root"
  done <"$WORKER/scan-known.tsv" | sort -u
}

# entries: the number of entries of the image's scan-known.tsv.
entries() {
  grep -cv -e '^#' -e '^$' "$WORKER/scan-known.tsv"
}

@test "scan.bash passes a tree with no secret, with ssh's own programs in it" {
  mkdir -p "$T/clean/bin"
  cp "$(command -v ssh)" "$(command -v ssh-keygen)" "$T/clean/bin/"
  grep -q PRIVATE "$T/clean/bin/ssh-keygen"
  printf 'hello\n' >"$T/clean/readme"
  scan "$(no_known)" "$T/clean"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "scan: 3 file(s) under 1 path(s), 0 known, 0 finding(s)" ]
}

@test "scan.bash finds one plant of each kind with the image's known findings loaded, and prints the file, never the text" {
  local kind dir n=0 roots
  roots=($(known_tree "$T/store"))
  mkdir -p "$T/private-key" "$T/pem-key" "$T/token" "$T/password-hash" "$T/machine-id" "$T/host-key"
  ssh-keygen -q -t ed25519 -N '' -C plant -f "$T/private-key/id"
  rm "$T/private-key/id.pub"
  ssh-keygen -q -t rsa -b 2048 -m PEM -N '' -C plant -f "$T/pem-key/id"
  rm "$T/pem-key/id.pub"
  printf 'TOKEN=%s%s%s\n' gh p_ "$(printf 'Z%.0s' $(seq 36))" >"$T/token/env"
  printf 'plant:%s\n' "$(openssl passwd -6 -salt plantsalt plant)" >"$T/password-hash/shadow"
  printf '%s\n' 0123456789abcdef0123456789abcdef >"$T/machine-id/machine-id"
  ssh-keygen -q -t ed25519 -N '' -C plant -f "$T/host-key/ssh_host_ed25519_key"
  rm "$T/host-key/ssh_host_ed25519_key.pub"
  for kind in private-key:"private key" pem-key:"private key" token:token password-hash:"password hash" \
    machine-id:"machine identity" host-key:"machine identity"; do
    dir="${kind%%:*}"
    scan "$WORKER/scan-known.tsv" "${roots[@]}" "$T/$dir"
    printf '%s: %s\n' "$dir" "$output"
    [ "$status" -eq 1 ]
    [[ "$output" == *"finding: ${kind#*:}: $T/$dir/"* ]]
    ! grep -q "^finding: .*$T/store/" <<<"$output" || false
    [ "$(grep -c '^known: ' <<<"$output")" -eq "$(entries)" ]
    [[ "$output" != *ZZZZ* && "$output" != *plantsalt* && "$output" != *0123456789abcdef* && "$output" != *xxxxxxxxxx* ]]
    n=$((n + 1))
  done
  [ "$n" -eq "$(find "$T" -mindepth 1 -maxdepth 1 -type d ! -name store | wc -l)" ]
}

@test "scan.bash passes each file of the image's known findings, with a known line for each" {
  local roots root name path kind reason
  roots=($(known_tree "$T/store"))
  scan "$WORKER/scan-known.tsv" "${roots[@]}"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  while IFS=$'\t' read -r name path kind reason; do
    case "$name" in '#'* | '') continue ;; esac
    [[ "$output" == *"known: $kind: $T/store/00000000000000000000000000000000-$name/$path"* ]]
  done <"$WORKER/scan-known.tsv"
  [ "${lines[${#lines[@]} - 1]}" = "scan: $(entries) file(s) under ${#roots[@]} path(s), $(entries) known, 0 finding(s)" ]
}

@test "scan.bash stops at a finding in another file of a listed package, or of another kind in a listed file" {
  local roots ssh_root
  roots=($(known_tree "$T/store"))
  ssh_root="$T/store/00000000000000000000000000000000-openssh-10.6p2"
  grep -q "^openssh-10.6p2${TAB}libexec/sshd-session${TAB}password hash${TAB}" "$WORKER/scan-known.tsv"
  finding_of "password hash" "$ssh_root/libexec/other"
  scan "$WORKER/scan-known.tsv" "${roots[@]}"
  printf '%s\n' "$output"
  [ "$status" -eq 1 ]
  [[ "$output" == *"finding: password hash: $ssh_root/libexec/other"* ]]
  rm "$ssh_root/libexec/other"
  printf 'TOKEN=%s%s%s\n' gh p_ "$(printf 'Z%.0s' $(seq 36))" >>"$ssh_root/libexec/sshd-session"
  scan "$WORKER/scan-known.tsv" "${roots[@]}"
  printf '%s\n' "$output"
  [ "$status" -eq 1 ]
  [[ "$output" == *"known: password hash: $ssh_root/libexec/sshd-session"* ]]
  [[ "$output" == *"finding: token: $ssh_root/libexec/sshd-session"* ]]
}

@test "scan.bash stops at a listed path in a package of another version" {
  local roots other
  roots=($(known_tree "$T/store"))
  other="$T/store/00000000000000000000000000000000-openssh-10.7p1"
  mkdir -p "$other/libexec"
  finding_of "password hash" "$other/libexec/sshd-session"
  scan "$WORKER/scan-known.tsv" "${roots[@]}" "$other"
  printf '%s\n' "$output"
  [ "$status" -eq 1 ]
  [[ "$output" == *"finding: password hash: $other/libexec/sshd-session"* ]]
}

@test "scan.bash cannot pass a known entry that no file meets, or a list it cannot read as entries" {
  local roots kept=() root
  roots=($(known_tree "$T/store"))
  for root in "${roots[@]}"; do
    [[ "$root" == *-nettle-3.10.2 ]] || kept+=("$root")
  done
  [ "${#kept[@]}" -eq $((${#roots[@]} - 1)) ]
  scan "$WORKER/scan-known.tsv" "${kept[@]}"
  printf '%s\n' "$output"
  [ "$status" -eq 2 ]
  [[ "$output" == *"scan: known entry not met: nettle-3.10.2${TAB}lib/libnettle.so.8.11${TAB}password hash"* ]]
  printf 'openssh-10.6p2\tlibexec/sshd-session\tpassword hash\n' >"$T/three.tsv"
  scan "$T/three.tsv" "${roots[@]}"
  [ "$status" -eq 2 ]
  [[ "$output" == *"a line is not name, path, kind, and reason"* ]]
  grep -v '^#' "$WORKER/scan-known.tsv" | head -1 >"$T/twice.tsv"
  grep -v '^#' "$WORKER/scan-known.tsv" | head -1 >>"$T/twice.tsv"
  scan "$T/twice.tsv" "${roots[@]}"
  [ "$status" -eq 2 ]
  [[ "$output" == *"a line is there twice"* ]]
  printf '%s\n' "${roots[@]}" >"$T/list"
  run -2 bash "$WORKER/scan.bash" "$T/list"
}

@test "scan.bash cannot pass an empty list or a path that is not there" {
  : >"$T/list"
  run -2 bash "$WORKER/scan.bash" "$T/list" "$(no_known)"
  printf '%s\n' "$T/none" >"$T/list"
  run -2 bash "$WORKER/scan.bash" "$T/list" "$(no_known)"
}

# nix_list <file> <start pattern>: the elements of the first Nix list that
# opens (a line that ends in [) after the first line that matches the start
# pattern, one in each line, with no comment line.
nix_list() {
  awk -v start="$2" '
    !on && $0 ~ start { on = 1; next }
    on && /\[$/ && !open { open = 1; next }
    on && open && /^[[:space:]]*\];?$/ { exit }
    on && open && !/^[[:space:]]*#/ { gsub(/^[[:space:]]+|[[:space:]]+$/, ""); print }
  ' "$1"
}

@test "the image's git is gitMinimal, in suiteTools and in the paths of cybrid and cybri-repos, so git's doc output stays out of the image" {
  local tools path repos
  tools="$(nix_list "$ROOT/native/nix/flake.nix" '^ *suiteTools =$')"
  path="$(nix_list "$ROOT/native/nix/worker.nix" "cybrid starts each job's cymgr with systemd-run")"
  repos="$(nix_list "$ROOT/native/nix/worker.nix" "repos.bash clones with the image's git")"
  printf 'suiteTools:\n%s\ncybrid path:\n%s\ncybri-repos path:\n%s\n' "$tools" "$path" "$repos"
  [ "$(grep -c . <<<"$tools")" -gt 1 ]
  [ "$(grep -c . <<<"$path")" -gt 1 ]
  [ "$(grep -c . <<<"$repos")" -gt 1 ]
  grep -qx gitMinimal <<<"$tools"
  ! grep -qx git <<<"$tools" || false
  grep -qx pkgs.gitMinimal <<<"$path"
  ! grep -qx pkgs.git <<<"$path" || false
  grep -qx pkgs.gitMinimal <<<"$repos"
  ! grep -qx pkgs.git <<<"$repos" || false
}

# run_script <file>: a fake run script of the VM, with the qemu words of
# NixOS's qemu-vm module for the proof's shares and its own.
run_script() {
  local tag
  {
    printf '#!/bin/sh\nexport NIX_VIRTIOFS_DIR=$(mktemp -d)\nexec qemu \\\n'
    for tag in cybri-report cybri-site nix-store shared xchg; do
      printf '    -chardev socket,id=%s,path=$NIX_VIRTIOFS_DIR/%s \\\n' "$tag" "$tag"
      printf '    -device vhost-user-fs-pci,chardev=%s,tag=%s \\\n' "$tag" "$tag"
    done
    printf '    "$@"\n'
  } >"$1"
}

# OUT4: the form of the out dir of the VM proof's run 4 on kovacs, with an
# account name of the same length. Its first boot failed at a socket path of
# 109 bytes, under the old TMPDIR form.
OUT4=/home/agent/work/cybri-dc/vm/out-20261205T135441Z

@test "sun-path.bash passes run 4's boot dir as the run script's own TMPDIR, and stops at the old form with nix-vm.XXXXXXXXXX in it" {
  local now old
  now=$OUT4/boot-good/tmp/tmp.XXXXXXXXXX/cybri-report
  old=$OUT4/boot-good/tmp/nix-vm.XXXXXXXXXX/tmp.XXXXXXXXXX/cybri-report
  [ "${#now}" -le 107 ] && [ "${#old}" -gt 107 ]
  run_script "$T/run-vm"
  run bash "$WORKER/sun-path.bash" "$OUT4/boot-good/tmp" "$T/run-vm"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "sun-path: the longest socket, $now, is ${#now} bytes of 107" ]
  run bash "$WORKER/sun-path.bash" "$OUT4/boot-good/tmp/nix-vm.XXXXXXXXXX" "$T/run-vm"
  printf '%s\n' "$output"
  [ "$status" -eq 1 ]
  [[ "$output" == "sun-path: the socket $old is ${#old} bytes, over the 107 that Linux allows"* ]]
}

@test "sun-path.bash passes a socket path of 107 bytes and stops at one of 108" {
  local rest dir
  run_script "$T/run-vm"
  rest=/tmp.XXXXXXXXXX/cybri-report
  dir=/$(printf 'd%.0s' $(seq $((107 - ${#rest} - 1))))
  run bash "$WORKER/sun-path.bash" "$dir" "$T/run-vm"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [[ "$output" == *", is 107 bytes of 107" ]]
  run bash "$WORKER/sun-path.bash" "${dir}d" "$T/run-vm"
  printf '%s\n' "$output"
  [ "$status" -eq 1 ]
  [[ "$output" == *" is 108 bytes, over the 107 that Linux allows"* ]]
}

@test "sun-path.bash cannot pass a run script that names no socket, or one it cannot read" {
  printf '#!/bin/sh\nexec qemu "$@"\n' >"$T/no-sockets"
  run -2 bash "$WORKER/sun-path.bash" /short "$T/no-sockets"
  [[ "$output" == *"names no virtiofs socket"* ]]
  run -2 bash "$WORKER/sun-path.bash" /short "$T/none"
  run -2 bash "$WORKER/sun-path.bash" /short
}

# fns_of <script> <name>...: the text of the named functions of a script: a
# one-line function, or the lines from "<name>() {" to the first line "}".
# It fails when the script has no such function.
fns_of() {
  local file="$1" name
  shift
  for name in "$@"; do
    awk -v n="$name() {" '
      !on && $0 == n { on = 1 }
      !on && index($0, n) == 1 { print; found = 1; exit }
      on { print }
      on && $0 == "}" { found = 1; exit }
      END { exit !found }
    ' "$file" || {
      printf '%s has no function %s\n' "$file" "$name" >&2
      return 1
    }
  done
}

# proof_zsh <code>: run <code> in zsh with vm-proof.zsh's options, after the
# functions in $T/fns.zsh, in run. fd 3 is bats' own, so no process that
# the code starts keeps it open.
proof_zsh() {
  {
    printf 'emulate -L zsh\nsetopt err_exit no_unset pipe_fail\n'
    cat "$T/fns.zsh"
    printf '%s\n' "$1"
  } >"$T/harness.zsh"
  run zsh -f "$T/harness.zsh" 3>&-
}

@test "vm-proof.zsh's boot gives the run script its TMPDIR with USE_TMPDIR, and checks that same dir with sun-path.bash first" {
  local boot
  boot="$(fns_of "$WORKER/vm-proof.zsh" boot)"
  printf '%s\n' "$boot"
  grep -q 'bash \$here/sun-path.bash \$run/tmp \$out/links/vm/vm/bin/run-\${vm_name}-vm ' <<<"$boot"
  grep -q ' TMPDIR=\$run/tmp USE_TMPDIR=1 ' <<<"$boot"
  [ "$(grep -n 'sun-path.bash' <<<"$boot" | cut -d: -f1)" -lt "$(grep -n 'exec setsid \$out/links/vm/vm/bin/run-' <<<"$boot" | cut -d: -f1)" ]
}

# proc_entry <pid> <ppid> <program> [<fd link>...]: one process of a fake
# /proc in $T/proc: its exe link, its status with its PPid, and its fd links.
proc_entry() {
  local d="$T/proc/$1" link i=0
  mkdir -p "$d/fd"
  ln -s "$3" "$d/exe"
  printf 'Name:\t%s\nUmask:\t0022\nState:\tS (sleeping)\nPid:\t%s\nPPid:\t%s\n' "${3##*/}" "$1" "$2" >"$d/status"
  shift 3
  for link in "$@"; do
    ln -s "$link" "$d/fd/$i"
    i=$((i + 1))
  done
}

# proc_cmdline <pid> <word>...: the command line of a process of the fake
# /proc, each word ended by a NUL, as Linux gives it.
proc_cmdline() {
  local d="$T/proc/$1"
  shift
  printf '%s\0' "$@" >"$d/cmdline"
}

# proc_threads <pid> <name>...: the threads of a process of the fake /proc,
# each with its comm, as task/<n>/comm.
proc_threads() {
  local d="$T/proc/$1/task" name i=0
  shift
  for name in "$@"; do
    mkdir -p "$d/$i"
    printf '%s\n' "$name" >"$d/$i/comm"
    i=$((i + 1))
  done
}

# Programs of the fake /proc, by the forms of nixpkgs 26.11's store paths.
# The kernel gives a running qemu's program as the wrapped file, which the
# compiled wrapper qemu-system-aarch64 execs (kovacs-sysadm's ls of run 7's
# qemu, 2026-12-09 07:31:33Z).
PYTHON=/nix/store/00000000000000000000000000000000-python3-3.14.0/bin/python3.14
QEMU=/nix/store/00000000000000000000000000000000-qemu-host-cpu-only-11.1.2/bin/qemu-system-aarch64
QEMU_WRAPPED=/nix/store/00000000000000000000000000000000-qemu-host-cpu-only-11.1.2/bin/.qemu-system-aarch64-wrapped
VIRTIOFSD=/nix/store/00000000000000000000000000000000-virtiofsd-1.13.2/bin/virtiofsd
# qemu's KVM fds for a VM of 4 vCPUs.
KVM_FDS=('anon_inode:kvm-vm' 'anon_inode:kvm-vcpu:0' 'anon_inode:kvm-vcpu:1' 'anon_inode:kvm-vcpu:2' 'anon_inode:kvm-vcpu:3')

@test "vm-proof.zsh's host part names the qemu under the run script, the accel that it asks for, and that it holds /dev/kvm" {
  proc_entry 100 1 "$PYTHON" /dev/null 'pipe:[7]'
  proc_entry 101 100 "$QEMU" /dev/null /dev/kvm "${KVM_FDS[@]}"
  proc_cmdline 101 qemu-system-aarch64 -machine virt,gic-version=max,accel=kvm:tcg -cpu max -m 6144
  proc_entry 102 100 "$VIRTIOFSD" /dev/null
  # A qemu outside the run script's tree. Its pid sorts first in $proc.
  proc_entry 1000 1 "$QEMU" /dev/kvm
  proc_cmdline 1000 qemu-system-aarch64 -accel tcg
  fns_of "$WORKER/vm-proof.zsh" tree_of is_qemu qemu_of accel_of tree_list vcpu_threads host_part >"$T/fns.zsh"
  proof_zsh "proc=$T/proc vm_pid=100; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "qemu-system-aarch64 (pid 101, under python3.14 pid 100): asked for accel kvm:tcg; holds /dev/kvm: yes; kvm fds: vm 1, vcpus 4; vcpu threads: none" ]
}

@test "vm-proof.zsh's host part finds nixpkgs' wrapped qemu, as run 7's qemu ran, and names its program as the kernel gives it" {
  proc_entry 110 1 "$PYTHON" /dev/null
  proc_entry 111 110 "$QEMU_WRAPPED" /dev/null /dev/kvm "${KVM_FDS[@]}"
  proc_cmdline 111 qemu-system-aarch64 -machine virt,accel=kvm:tcg
  proc_entry 112 110 "$VIRTIOFSD" /dev/null
  fns_of "$WORKER/vm-proof.zsh" tree_of is_qemu qemu_of accel_of tree_list vcpu_threads host_part >"$T/fns.zsh"
  proof_zsh "proc=$T/proc vm_pid=110; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = ".qemu-system-aarch64-wrapped (pid 111, under python3.14 pid 110): asked for accel kvm:tcg; holds /dev/kvm: yes; kvm fds: vm 1, vcpus 4; vcpu threads: none" ]
}

@test "vm-proof.zsh's is_qemu takes qemu-system-<arch> and its wrapped form by base name, and no other program" {
  local name
  fns_of "$WORKER/vm-proof.zsh" is_qemu >"$T/fns.zsh"
  for name in "$QEMU" "$QEMU_WRAPPED" /x/bin/qemu-system-x86_64 qemu-system-aarch64 .qemu-system-aarch64-wrapped; do
    proof_zsh "is_qemu '$name'"
    printf 'qemu: %s %s\n' "$name" "$status"
    [ "$status" -eq 0 ]
  done
  for name in /x/bin/qemu-img /x/bin/.qemu-img-wrapped /x/bin/xqemu-system-aarch64 /x/bin/qemu-system- \
    /x/bin/qemu-system-aarch64-wrapped-x /x/bin/..qemu-system-aarch64 /x/bin/qemu-kvm "$PYTHON" "$VIRTIOFSD" ''; do
    proof_zsh "is_qemu '$name'"
    printf 'not qemu: %s %s\n' "$name" "$status"
    [ "$status" -eq 1 ]
  done
}

@test "vm-proof.zsh's host part tells KVM from emulation by qemu's KVM fds, and says when /dev/kvm or the vCPU threads disagree" {
  local want=() i=0 pid
  fns_of "$WORKER/vm-proof.zsh" tree_of is_qemu qemu_of accel_of tree_list vcpu_threads host_part >"$T/fns.zsh"
  # KVM: the KVM fds and /dev/kvm, and qemu 11's vCPU thread names.
  proc_entry 120 1 "$QEMU_WRAPPED" /dev/kvm "${KVM_FDS[@]}"
  proc_threads 120 .qemu-system-aa 'CPU 0/KVM' 'CPU 1/KVM' 'CPU 2/KVM' 'CPU 3/KVM'
  want+=("kvm fds: vm 1, vcpus 4; vcpu threads: KVM 4, TCG 0")
  # Emulation: no KVM fd, no /dev/kvm, and TCG's thread names.
  proc_entry 121 1 "$QEMU_WRAPPED" /dev/null
  proc_threads 121 .qemu-system-aa 'CPU 0/TCG' 'CPU 1/TCG' 'CPU 2/TCG' 'CPU 3/TCG'
  want+=("kvm fds: vm 0, vcpus 0; vcpu threads: KVM 0, TCG 4")
  # A probe: qemu opened /dev/kvm and emulates.
  proc_entry 122 1 "$QEMU_WRAPPED" /dev/kvm
  proc_threads 122 'CPU 0/TCG'
  want+=("kvm fds: vm 0, vcpus 0; vcpu threads: KVM 0, TCG 1; kvm reads disagree")
  # The KVM fds say KVM, and the thread names say TCG.
  proc_entry 123 1 "$QEMU_WRAPPED" /dev/kvm "${KVM_FDS[@]}"
  proc_threads 123 'CPU 0/TCG'
  want+=("kvm fds: vm 1, vcpus 4; vcpu threads: KVM 0, TCG 1; kvm reads disagree")
  # The KVM fds say emulation, and the thread names say KVM.
  proc_entry 124 1 "$QEMU_WRAPPED" /dev/null
  proc_threads 124 'CPU 0/KVM'
  want+=("kvm fds: vm 0, vcpus 0; vcpu threads: KVM 1, TCG 0; kvm reads disagree")
  # A VM fd with no vCPU fd is not a VM that KVM made.
  proc_entry 125 1 "$QEMU_WRAPPED" /dev/kvm 'anon_inode:kvm-vm'
  want+=("kvm fds: vm 1, vcpus 0; vcpu threads: none; kvm reads disagree")
  # No thread names, eg an older qemu: none, which is never a disagreement.
  proc_entry 126 1 "$QEMU_WRAPPED" /dev/kvm "${KVM_FDS[@]}"
  proc_threads 126 .qemu-system-aa .qemu-system-aa
  want+=("kvm fds: vm 1, vcpus 4; vcpu threads: none")
  # No fd link that the driver can read.
  proc_entry 127 1 "$QEMU_WRAPPED"
  want+=("kvm fds: unknown; vcpu threads: none")
  # The KVM fds say KVM, and qemu does not hold /dev/kvm.
  proc_entry 128 1 "$QEMU_WRAPPED" /dev/null "${KVM_FDS[@]}"
  want+=("kvm fds: vm 1, vcpus 4; vcpu threads: none; kvm reads disagree")
  for pid in 120 121 122 123 124 125 126 127 128; do
    proof_zsh "proc=$T/proc vm_pid=$pid; host_part"
    printf '%s\n' "$output"
    [ "$status" -eq 0 ]
    [ "${output#*; kvm fds: }" = "${want[$i]#kvm fds: }" ]
    i=$((i + 1))
  done
}

@test "vm-proof.zsh's host part reads each accel form, and says no or unknown for /dev/kvm when qemu has no such fd or none at all" {
  fns_of "$WORKER/vm-proof.zsh" tree_of is_qemu qemu_of accel_of tree_list vcpu_threads host_part >"$T/fns.zsh"
  # Fds, and none of them /dev/kvm: emulation.
  proc_entry 200 1 "$PYTHON" /dev/null
  proc_entry 201 200 "$QEMU" /dev/null /dev/urandom
  proc_cmdline 201 qemu-system-aarch64 -machine virt -accel tcg,thread=multi
  proof_zsh "proc=$T/proc vm_pid=200; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "qemu-system-aarch64 (pid 201, under python3.14 pid 200): asked for accel tcg; holds /dev/kvm: no; kvm fds: vm 0, vcpus 0; vcpu threads: none" ]
  # No fd link that the driver can read: unknown.
  proc_entry 300 1 "$PYTHON" /dev/null
  proc_entry 301 300 "$QEMU"
  proc_cmdline 301 qemu-system-aarch64 -accel kvm -accel tcg
  proof_zsh "proc=$T/proc vm_pid=300; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "qemu-system-aarch64 (pid 301, under python3.14 pid 300): asked for accel kvm:tcg; holds /dev/kvm: unknown; kvm fds: unknown; vcpu threads: none" ]
  # The run script's pid is qemu itself, eg an older run script that execs it.
  proc_entry 400 1 "$QEMU" /dev/kvm "${KVM_FDS[@]}"
  proc_cmdline 400 qemu-system-aarch64 -enable-kvm -M virt
  proof_zsh "proc=$T/proc vm_pid=400; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "qemu-system-aarch64 (pid 400): asked for accel kvm; holds /dev/kvm: yes; kvm fds: vm 1, vcpus 4; vcpu threads: none" ]
  # A command line that the driver cannot read, and one that asks for none.
  proc_entry 401 1 "$QEMU" /dev/kvm "${KVM_FDS[@]}"
  proof_zsh "proc=$T/proc vm_pid=401; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "qemu-system-aarch64 (pid 401): asked for accel unknown; holds /dev/kvm: yes; kvm fds: vm 1, vcpus 4; vcpu threads: none" ]
  proc_entry 402 1 "$QEMU" /dev/kvm "${KVM_FDS[@]}"
  proc_cmdline 402 qemu-system-aarch64 -machine virt -cpu max
  proof_zsh "proc=$T/proc vm_pid=402; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "qemu-system-aarch64 (pid 402): asked for accel none; holds /dev/kvm: yes; kvm fds: vm 1, vcpus 4; vcpu threads: none" ]
}

@test "vm-proof.zsh's host part lists the run script's tree when it finds no qemu under it, or no process tree" {
  fns_of "$WORKER/vm-proof.zsh" tree_of is_qemu qemu_of accel_of tree_list vcpu_threads host_part >"$T/fns.zsh"
  proc_entry 500 1 "$PYTHON" /dev/null /dev/kvm
  proc_entry 501 500 "$VIRTIOFSD" /dev/null
  proc_entry 503 500 /x/bin/qemu-img
  proc_entry 502 1 "$QEMU" /dev/kvm
  proof_zsh "proc=$T/proc vm_pid=500; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "python3.14 (pid 500): no qemu-system program at or under it; tree: python3.14 500, virtiofsd 501, qemu-img 503; holds /dev/kvm: unknown; kvm fds: unknown" ]
  proof_zsh "proc=$T/none vm_pid=600; host_part"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "none (pid 600): no qemu-system program at or under it; tree: none 600; holds /dev/kvm: unknown; kvm fds: unknown" ]
}

@test "vm-boot.json is the boot bound's one home: vm.nix sets the guest's two waits to it, and vm-proof.zsh reads it" {
  local params want line bad
  jq -e 'keys == ["boot_bound_s"] and (.boot_bound_s | type == "number" and . > 0 and . == floor)' "$WORKER/vm-boot.json"
  grep -qxF '  bounds = lib.importJSON ./vm-boot.json;' "$WORKER/vm.nix"
  params="$(nix_list "$WORKER/vm.nix" "The guest's waits are the driver's bound")"
  want="$(printf '%s\n' '"systemd.default_device_timeout_sec=${toString bounds.boot_bound_s}"' \
    '"systemd.default_timeout_start_sec=${toString bounds.boot_bound_s}"')"
  printf 'kernelParams:\n%s\n' "$params"
  [ "$params" = "$want" ]
  [ "$(grep -c '^boot_bound=' "$WORKER/vm-proof.zsh")" -eq 1 ]
  line="$(grep '^boot_bound=' "$WORKER/vm-proof.zsh")"
  fns_of "$WORKER/vm-proof.zsh" die >"$T/fns.zsh"
  mkdir -p "$T/here"
  printf '{"boot_bound_s": 77}\n' >"$T/here/vm-boot.json"
  proof_zsh "here=$T/here; $line; print -r -- \$boot_bound"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = 77 ]
  for bad in '{"boot_bound_s": 0}' '{"boot_bound_s": -5}' '{"boot_bound_s": 1.5}' '{"boot_bound_s": "1800"}' '{}' 'not json'; do
    printf '%s\n' "$bad" >"$T/here/vm-boot.json"
    proof_zsh "here=$T/here; $line; print -r -- \$boot_bound"
    printf '%s: %s\n' "$bad" "$output"
    [ "$status" -eq 2 ]
    [ "${lines[${#lines[@]} - 1]}" = "vm-proof: vm-boot.json holds no boot_bound_s that is a whole number above 0" ]
  done
}

# The console lines of the VM proof's runs on kovacs, byte for byte, with no
# newline: run 6's first boot timed out on its root disk and fell to
# emergency mode, and run 5's good boot timed out on its serial getty and
# went on.
RUN6_DEVICE=$'\e[K[\e[0;1;31m TIME \e[0m] Timed out waiting for device \e[0;1;39m/dev/disk/by-label/nixos\e[0m.\r\r'
RUN6_EMERGENCY=$'You are in emergency mode. After logging in, type "journalctl -xb" to view\r'
RUN5_DEVICE=$'\e[K[\e[0;1;31m TIME \e[0m] Timed out waiting for device \e[0;1;39m/dev/ttyAMA0\e[0m.\r\r'
RUN5_TARGET=$'[\e[0;32m  OK  \e[0m] Reached target \e[0;1;39mMulti-User System\e[0m.\r\r'

@test "vm-proof.zsh's stop_of reads a fall to emergency mode from the console, with the last device timeout before it" {
  fns_of "$WORKER/vm-proof.zsh" stop_of >"$T/fns.zsh"
  printf '%s\n' "$RUN6_DEVICE" "$RUN6_EMERGENCY" >"$T/run6"
  proof_zsh "stop_of $T/run6"
  printf 'run 6: %s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "Timed out waiting for device /dev/disk/by-label/nixos." ]
  printf '%s\n' "$RUN5_DEVICE" "$RUN5_TARGET" >"$T/run5"
  proof_zsh "stop_of $T/run5"
  printf 'run 5: %s\n' "$output"
  [ "$status" -eq 0 ]
  [ -z "$output" ]
  printf '%s\n' "$RUN5_DEVICE" "$RUN6_DEVICE" "$RUN6_EMERGENCY" "$RUN5_DEVICE" >"$T/two"
  proof_zsh "stop_of $T/two"
  printf 'two: %s\n' "$output"
  [ "$output" = "Timed out waiting for device /dev/disk/by-label/nixos." ]
  printf '%s\n' "$RUN5_TARGET" "$RUN6_EMERGENCY" >"$T/alone"
  proof_zsh "stop_of $T/alone"
  printf 'alone: %s\n' "$output"
  [ "$output" = "You are in emergency mode" ]
  proof_zsh "stop_of $T/none"
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

# boot_setup <name> <ends>: what vm-proof.zsh's boot needs for the boot dir
# $T/o/boot-<name>: a fake run script; a stub sun-path.bash in $T/here; the
# facts; and the functions of boot and stop_vm in $T/fns.zsh. The fake starts
# a child that runs on, as qemu does, writes its own pid and the child's in
# $T/fake-<name>.pid and $T/fake-<name>-child.pid, gives each a status with
# its PPid in the fake process tree $T/proc, and puts $T/console on its
# stdout, the boot's console.txt. With <ends> hang, it then waits for its
# child, as a guest that runs no reporter. With <ends> stop, it writes a boot
# report, waits for the file stop, and ends, and its child runs on under pid
# 1, as a daemon that outlives its run script.
boot_setup() {
  mkdir -p "$T/o/links/vm/vm/bin" "$T/here" "$T/proc"
  cat >"$T/o/links/vm/vm/bin/run-t-vm" <<EOF
#!/bin/sh
sleep 300 &
child=\$!
printf '%s\n' "\$\$" >"$T/fake-$1.pid"
printf '%s\n' "\$child" >"$T/fake-$1-child.pid"
mkdir -p "$T/proc/\$\$" "$T/proc/\$child"
printf 'PPid:\t1\n' >"$T/proc/\$\$/status"
printf 'PPid:\t%s\n' "\$\$" >"$T/proc/\$child/status"
cat "$T/console"
if [ "$2" = end ]; then
  exit 0
fi
if [ "$2" = stop ]; then
  printf 'uptime=1\n' >"\$CYBRI_VM_REPORT/boot.txt"
  while [ ! -e "\$CYBRI_VM_REPORT/stop" ]; do sleep 0.2; done
  rm -r "$T/proc/\$\$"
  printf 'PPid:\t1\n' >"$T/proc/\$child/status"
  exit 0
fi
wait
EOF
  chmod +x "$T/o/links/vm/vm/bin/run-t-vm"
  printf 'exit 0\n' >"$T/here/sun-path.bash"
  # macOS has no setsid: a stand-in that makes a session, and so a process
  # group, as util-linux's does. It fails for a group leader, where
  # util-linux's would fork, so a test shows when boot's premise is false.
  mkdir -p "$T/bin"
  cat >"$T/bin/setsid" <<'EOF'
#!/usr/bin/perl
use POSIX ();
POSIX::setsid() or die "setsid: $!\n";
exec @ARGV or die "setsid: $!\n";
EOF
  chmod +x "$T/bin/setsid"
  # macOS has no vmstat: a stand-in that writes a line each 0.2 s until it
  # is ended.
  cat >"$T/bin/vmstat" <<'EOF'
#!/bin/sh
while :; do echo "vmstat $*"; sleep 0.2; done
EOF
  chmod +x "$T/bin/vmstat"
  PATH="$T/bin:$PATH"
  printf '{}\n' >"$T/site.json"
  fns_of "$WORKER/vm-proof.zsh" die say boot_value tree_of is_qemu qemu_of accel_of tree_list vcpu_threads host_part guest_part \
    measure_line speed_poll speed_line early_poll load_poll stop_of stat_field group_of alive end_pids vmstat_end stop_vm boot >"$T/fns.zsh"
}

# boot_code <name> <bound> [<one-boot s> [<early min s> [<early max s>]]]:
# the code that boots $T/o/boot-<name> with that bound, in the one-boot mode
# when its time is given, and the fake process tree. It leaves the speed and
# the early line of a boot before, which boot must reset.
boot_code() {
  printf 'typeset -A speed_at; speed_at=(root 99 login 99); proc=%s out=%s log=%s here=%s vm_name=t boot_bound=%s one_boot=%s early_min_s=%s early_max_s=%s early_done=1 load_every_s=10 vmstat_pid= vm_pid= current_run= pass=0 fail=0; boot %s %s\n' \
    "$T/proc" "$T/o" "$T/o/proof.log" "$T/here" "$2" "${3-}" "${4:-10}" "${5:-60}" "$T/o/boot-$1" "$T/site.json"
}

@test "vm-proof.zsh's boot ends at once when the guest falls to emergency mode, with run 6's device timeout as the reason, and ends the run script and its child" {
  local start elapsed bound=20 pid
  printf '%s\n' "$RUN6_DEVICE" "$RUN5_TARGET" "$RUN6_EMERGENCY" >"$T/console"
  boot_setup x hang
  start=$SECONDS
  proof_zsh "$(boot_code x "$bound")"
  elapsed=$((SECONDS - start))
  printf '%s\n' "$output"
  [ "$status" -eq 2 ]
  [ "${lines[${#lines[@]} - 1]}" = "vm-proof: the guest of $T/o/boot-x fell to emergency mode before its report: Timed out waiting for device /dev/disk/by-label/nixos. (console.txt)" ]
  grep -qE '^vm-proof: boot-x: none \(pid [0-9]+\): no qemu-system program at or under it; tree: none [0-9]+, none [0-9]+; holds /dev/kvm: unknown; kvm fds: unknown; no boot.txt: the guest fell to emergency mode, seen at [0-9]+ s: Timed out waiting for device /dev/disk/by-label/nixos\.$' "$T/o/proof.log"
  ! grep -q -e 'did not power off' -e '^FAIL' "$T/o/proof.log" || false
  [ ! -e "$T/o/boot-x/report/stop" ]
  for pid in "$(cat "$T/fake-x.pid")" "$(cat "$T/fake-x-child.pid")"; do
    ! kill -0 "$pid" 2>/dev/null || false
  done
  [ "$elapsed" -lt "$bound" ]
}

@test "vm-proof.zsh's boot goes on past a device timeout alone, as run 5's good boot did, to its bound" {
  local bound=4
  printf '%s\n' "$RUN5_DEVICE" "$RUN5_TARGET" >"$T/console"
  boot_setup y hang
  proof_zsh "$(boot_code y "$bound")"
  printf '%s\n' "$output"
  [ "$status" -eq 2 ]
  [ "${lines[${#lines[@]} - 1]}" = "vm-proof: no boot report in $T/o/boot-y in $bound s" ]
  grep -qE "^vm-proof: boot-y: .*; no boot.txt: none in $bound s\$" "$T/o/proof.log"
  ! grep -q 'emergency' "$T/o/proof.log" || false
}

@test "vm-proof.zsh's stop_vm reads the VM's process tree before the power-off, so it ends a child that outlives the run script" {
  local bound=20 pid
  printf '%s\n' "$RUN5_TARGET" >"$T/console"
  boot_setup z stop
  # boot starts the run script by setsid, so its pid is its process group.
  proof_zsh "$(boot_code z "$bound"); print -r -- \"group=\$(ps -o pgid= -p \$vm_pid | tr -d ' ') pid=\$vm_pid\"; stop_vm $T/o/boot-z; print -r -- \"fail=\$fail\""
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "fail=0" ]
  [[ "${lines[${#lines[@]} - 2]}" =~ ^group=([0-9]+)\ pid=([0-9]+)$ ]] || false
  [ "${BASH_REMATCH[1]}" = "${BASH_REMATCH[2]}" ]
  [ -e "$T/o/boot-z/report/stop" ]
  ! grep -q -e 'did not power off' -e '^FAIL' "$T/o/proof.log" || false
  for pid in "$(cat "$T/fake-z.pid")" "$(cat "$T/fake-z-child.pid")"; do
    ! kill -0 "$pid" 2>/dev/null || false
  done
}

@test "vm-proof.zsh's stop_vm sends TERM and then KILL to the run script and each process under it, and gives a FAIL line for each that still runs" {
  local pids=(700 701 702) ppids=(1 700 700) exes=("$PYTHON" "$QEMU" "$VIRTIOFSD") want="" i
  for i in "${!pids[@]}"; do
    proc_entry "${pids[$i]}" "${ppids[$i]}" "${exes[$i]}"
    want+="FAIL: the VM's process ${pids[$i]} (${exes[$i]##*/}) still runs after KILL"$'\n'
  done
  # A qemu outside the tree, which gets no signal.
  proc_entry 703 1 "$QEMU"
  fns_of "$WORKER/vm-proof.zsh" say tree_of stat_field group_of alive end_pids vmstat_end stop_vm >"$T/fns.zsh"
  # A kill that ends no process and logs each call, so each pid still runs,
  # and a sleep that does not wait.
  proof_zsh "kill() { print -r -- \"kill \$*\" >>$T/kills; [[ \$1 == -0 ]] }
sleep() { : }
proc=$T/proc log=$T/proof.log vm_pid=${pids[0]} fail=0
stop_vm $T/run now
print -r -- \"fail=\$fail vm_pid=[\$vm_pid]\""
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "fail=${#pids[@]} vm_pid=[]" ]
  [ "$(grep -v '^kill -0 ' "$T/kills")" = "$(printf 'kill -%s %s\n' TERM "${pids[*]}" KILL "${pids[*]}")" ]
  [ "$(cat "$T/proof.log")" = "${want%$'\n'}" ]
}

# proc_stat <pid> <name> <ppid> <pgrp> <start>: the stat line of a process of
# the fake /proc, as Linux gives it: the name in brackets, the process group
# in field 5, and the start time in field 22.
proc_stat() {
  printf '%s (%s) S %s %s %s 0 -1 4194560 0 0 0 0 0 0 0 0 20 0 1 0 %s 0 0\n' "$1" "$2" "$3" "$4" "$4" "$5" >"$T/proc/$1/stat"
}

# stop_code <code>: <code> run with a kill that logs each call and ends no
# process, whose kill -0 succeeds for a pid of the fake /proc alone, and a
# sleep that does not wait, then a line with fail and vm_pid.
stop_code() {
  printf '%s\n' "kill() { print -r -- \"kill \$*\" >>$T/kills; [[ \$1 == -0 && -d $T/proc/\$2 ]] }
sleep() { : }
proc=$T/proc log=$T/proof.log fail=0
$1
print -r -- \"fail=\$fail vm_pid=[\$vm_pid]\""
}

@test "vm-proof.zsh's stop_vm finds the VM's processes by their process group after the run script has ended, and ends each" {
  # The run script, pid 710, has ended. Its qemu and virtiofsd have pid 1 as
  # their parent now, and keep its process group. A process of another group
  # gets no signal.
  proc_entry 711 1 "$QEMU_WRAPPED"
  proc_stat 711 '.qemu-system-a) x' 1 710 2001
  proc_entry 712 1 "$VIRTIOFSD"
  proc_stat 712 virtiofsd 1 710 2002
  proc_entry 713 1 "$QEMU"
  proc_stat 713 qemu-system-aar 1 713 2003
  fns_of "$WORKER/vm-proof.zsh" say tree_of stat_field group_of alive end_pids vmstat_end stop_vm >"$T/fns.zsh"
  proof_zsh "$(stop_code "vm_pid=710; stop_vm $T/run now")"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "fail=2 vm_pid=[]" ]
  [ "$(grep -v '^kill -0 ' "$T/kills")" = "$(printf 'kill -%s 711 712\n' TERM KILL)" ]
  [ "$(cat "$T/proof.log")" = "$(printf '%s\n' "FAIL: the VM's process 711 (.qemu-system-aarch64-wrapped) still runs after KILL" \
    "FAIL: the VM's process 712 (virtiofsd) still runs after KILL")" ]
}

@test "vm-proof.zsh's end_pids signals a pid only while it is the process that was read, by its start time" {
  # 721 ended before the TERM, and its pid is a new process's now. 723 ends
  # at the TERM, and its pid is given out again before the KILL. 722 runs on.
  proc_entry 721 1 "$QEMU"
  proc_stat 721 other 1 721 9999
  proc_entry 722 1 "$QEMU"
  proc_stat 722 qemu-system-aar 1 720 2002
  proc_entry 723 1 "$VIRTIOFSD"
  fns_of "$WORKER/vm-proof.zsh" say stat_field alive end_pids >"$T/fns.zsh"
  # A kill that logs each call and ends no process, and at the TERM gives
  # 723's pid to a new process, with a new start time.
  proc_stat 723 other 1 723 8888
  mv "$T/proc/723/stat" "$T/stat-723-new"
  proc_stat 723 virtiofsd 1 720 2003
  proof_zsh "kill() {
  print -r -- \"kill \$*\" >>$T/kills
  [[ \$1 != -TERM ]] || cp $T/stat-723-new $T/proc/723/stat
  [[ \$1 == -0 && -d $T/proc/\$2 ]]
}
sleep() { : }
proc=$T/proc log=$T/proof.log fail=0
end_pids 721:2001 722:2002 723:2003
print -r -- \"fail=\$fail\""
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "fail=1" ]
  [ "$(grep -v '^kill -0 ' "$T/kills")" = "$(printf 'kill -TERM 722 723\nkill -KILL 722\n')" ]
  [ "$(cat "$T/proof.log")" = "FAIL: the VM's process 722 (qemu-system-aarch64) still runs after KILL" ]
}

@test "vm-proof.zsh's tree_of gives each pid once, so a cycle of parents in /proc ends the walk" {
  # Two stale reads: 300's parent is 301, and 301's parent is 300.
  proc_entry 300 301 "$QEMU"
  proc_entry 301 300 "$VIRTIOFSD"
  proc_entry 302 301 "$VIRTIOFSD"
  fns_of "$WORKER/vm-proof.zsh" tree_of >"$T/fns.zsh"
  {
    printf 'emulate -L zsh\nsetopt err_exit no_unset pipe_fail\n'
    cat "$T/fns.zsh"
    printf 'proc=%s; tree_of 300\n' "$T/proc"
  } >"$T/harness.zsh"
  # A walk that does not end is stopped at 10 s.
  run perl -e 'alarm shift; exec @ARGV or die' 10 zsh -f "$T/harness.zsh" 3>&-
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "$(printf '%s\n' 300 301 302)" ]
}

# load_code <code>: a harness of load_poll and stat_field on the fake
# $T/proc, where qemu_of gives $QEMU_PID, then <code>.
load_code() {
  fns_of "$WORKER/vm-proof.zsh" stat_field load_poll >"$T/fns.zsh"
  printf '%s\n' "qemu_of() { print -r -- \${QEMU_PID-} }" \
    "proc=$T/proc vm_pid=1 load_every_s=10 load_next=0" "$1"
}

# vcpu_task <qemu pid> <tid> <name> <utime> <stime>: one thread of qemu in
# the fake $T/proc, with its name and its user and system time.
vcpu_task() {
  mkdir -p "$T/proc/$1/task/$2"
  printf '%s\n' "$3" >"$T/proc/$1/task/$2/comm"
  printf '%s (%s) S 1 %s %s 0 0 0 0 0 0 0 %s %s 0 0\n' "$2" "$3" "$1" "$1" "$4" "$5" >"$T/proc/$1/task/$2/stat"
}

@test "vm-proof.zsh's load_poll writes a row each 10 s: the load, the CPU pressure, the steal, and each vCPU thread's CPU time" {
  mkdir -p "$T/proc/pressure" "$T/o"
  printf '1.50 0.75 0.25 3/200 999\n' >"$T/proc/loadavg"
  printf 'some avg10=12.50 avg60=3.00 avg300=1.00 total=100\nfull avg10=4.25 avg60=1.00 avg300=0.50 total=50\n' >"$T/proc/pressure/cpu"
  printf 'cpu  100 20 30 400 5 0 6 789 0 0\ncpu0 1 2 3 4 5 6 7 8 0 0\n' >"$T/proc/stat"
  vcpu_task 500 501 'CPU 0/KVM' 100 20
  vcpu_task 500 502 'CPU 1/KVM' 300 4
  vcpu_task 500 503 'virtio-blk' 7 7
  QEMU_PID=500 proof_zsh "$(load_code "for s in 0 3 9 10 12 25; do load_poll $T/o \$s; done")"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  local row s want=""
  for s in 0 10 25; do
    row="$s"$'\t''1.50'$'\t''0.75'$'\t''0.25'$'\t''12.50'$'\t''4.25'$'\t''789'$'\t''0/KVM:120,1/KVM:304'
    want+="$row"$'\n'
  done
  [ "$(cat "$T/o/load.tsv")" = "${want%$'\n'}" ]
}

@test "vm-proof.zsh's load_poll writes none for each read that it cannot make, and never stops the boot" {
  mkdir -p "$T/proc" "$T/o"
  vcpu_task 500 501 'CPU 0/KVM' 100 20
  rm "$T/proc/500/task/501/stat"
  QEMU_PID=500 proof_zsh "$(load_code "load_poll $T/o 0; QEMU_PID=; load_poll $T/o 10")"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  local none="none"$'\t''none'$'\t''none'$'\t''none'$'\t''none'$'\t''none'$'\t''none'
  [ "$(cat "$T/o/load.tsv")" = "0"$'\t'"$none"$'\n'"10"$'\t'"$none" ]
}

@test "vm-proof.zsh's boot writes load.tsv and vmstat's record for the whole boot, and stop_vm ends vmstat" {
  local bound=20
  printf '%s\n' "$RUN5_TARGET" >"$T/console"
  boot_setup w hang
  proof_zsh "$(boot_code w "$bound" 3)"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$(head -n 1 "$T/o/boot-w/load.tsv")" = "s"$'\t''load1'$'\t''load5'$'\t''load15'$'\t''cpu_some_avg10'$'\t''cpu_full_avg10'$'\t''steal_ticks'$'\t''vcpu_ticks' ]
  [ "$(sed -n 2p "$T/o/boot-w/load.tsv" | cut -f1)" = 0 ]
  grep -qx 'vmstat 5' "$T/o/boot-w/vmstat.txt"
  # The stand-in writes each 0.2 s while it runs: once ended, its record
  # stops growing.
  local before
  before="$(wc -l <"$T/o/boot-w/vmstat.txt")"
  command sleep 1
  [ "$(wc -l <"$T/o/boot-w/vmstat.txt")" -eq "$before" ]
}

# Run 7's console lines, byte for byte, with no newline (boot-good, lines 105,
# 135, 238, 609, and 1143): the initrd and the system each reach Basic
# System, and qemu's own line runs on after the login prompt.
RUN7_BASIC=$'[\e[0;32m  OK  \e[0m] Reached target \e[0;1;39mBasic System\e[0m.\r\r'
RUN7_ROOT=$'\eM\r\e[K[\e[0;32m  OK  \e[0m] Found device \e[0;1;39m/dev/disk/by-label/nixos\e[0m.\r\r'
RUN7_SWITCH=$'[\e[0;32m  OK  \e[0m] Reached target \e[0;1;39mSwitch Root\e[0m.\r\r'
RUN7_LOGIN='worker login: qemu-system-aarch64: Unexpected end-of-file before all data were read'

@test "vm-proof.zsh's speed line gives the host's seconds to each boot step at its first poll, with basic after the switch root, and not seen for the rest" {
  fns_of "$WORKER/vm-proof.zsh" say speed_poll speed_line >"$T/fns.zsh"
  printf '%s\n' "$RUN7_BASIC" "$RUN7_ROOT" >"$T/c1"
  printf '%s\n' "$RUN7_BASIC" "$RUN7_ROOT" "$RUN7_SWITCH" 'Run nixos-help; worker login: is no prompt' >"$T/c2"
  printf '%s\n' "$RUN7_BASIC" "$RUN7_ROOT" "$RUN7_SWITCH" 'Run nixos-help; worker login: is no prompt' "$RUN7_BASIC" >"$T/c3"
  printf '%s\n' "$RUN7_BASIC" "$RUN7_ROOT" "$RUN7_SWITCH" "$RUN7_BASIC" 'other login: x' "$RUN7_LOGIN" >"$T/c4"
  proof_zsh "typeset -A speed_at; vm_name=worker log=$T/log
speed_poll $T/c1 5; speed_line /x/boot-s
speed_poll $T/c2 9; speed_line /x/boot-s
speed_poll $T/c3 12; speed_poll $T/c4 20; speed_poll $T/c4 30; speed_line /x/boot-s"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "$(printf '%s\n' \
    'vm-proof: boot-s: speed: root disk 5 s, switch root not seen, basic not seen, login not seen' \
    'vm-proof: boot-s: speed: root disk 5 s, switch root 9 s, basic not seen, login not seen' \
    'vm-proof: boot-s: speed: root disk 5 s, switch root 9 s, basic 12 s, login 20 s')" ]
  proof_zsh "typeset -A speed_at; vm_name=worker log=$T/log; speed_poll $T/none 3; speed_line /x/boot-n"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = 'vm-proof: boot-n: speed: root disk not seen, switch root not seen, basic not seen, login not seen' ]
  # A prompt after a reverse index, a carriage return, and an erase, as the
  # console gives them.
  printf '%s\n' $'\eM\r\e[Kworker login: ' >"$T/c5"
  proof_zsh "typeset -A speed_at; vm_name=worker log=$T/log; speed_poll $T/c5 7; speed_line /x/boot-l"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = 'vm-proof: boot-l: speed: root disk not seen, switch root not seen, basic not seen, login 7 s' ]
  # The polls stop at the login: a step that the console shows after it is
  # not seen.
  printf '%s\n' "$RUN7_SWITCH" "$RUN7_LOGIN" >"$T/c6"
  proof_zsh "typeset -A speed_at; vm_name=worker log=$T/log; speed_poll $T/c6 4; speed_poll $T/c4 8; speed_line /x/boot-m"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = 'vm-proof: boot-m: speed: root disk not seen, switch root 4 s, basic not seen, login 4 s' ]
}

@test "vm-proof.zsh's early line comes once, at the first poll from 10 s on that finds qemu, or at 60 s with the tree's list" {
  local fns="tree_of is_qemu qemu_of accel_of tree_list vcpu_threads host_part say early_poll"
  # shellcheck disable=SC2086
  fns_of "$WORKER/vm-proof.zsh" $fns >"$T/fns.zsh"
  proc_entry 130 1 "$PYTHON" /dev/null
  proc_entry 131 130 "$QEMU_WRAPPED" /dev/kvm "${KVM_FDS[@]}"
  proof_zsh "early_min_s=10 early_max_s=60 early_done=0 proc=$T/proc vm_pid=130 log=$T/log
early_poll /x/boot-e 5; early_poll /x/boot-e 10; early_poll /x/boot-e 11; print -r -- done=\$early_done"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "$(printf '%s\n' \
    'vm-proof: boot-e: early, at 10 s: .qemu-system-aarch64-wrapped (pid 131, under python3.14 pid 130): asked for accel unknown; holds /dev/kvm: yes; kvm fds: vm 1, vcpus 4; vcpu threads: none' \
    'done=1')" ]
  proc_entry 140 1 "$PYTHON" /dev/null
  proc_entry 141 140 "$VIRTIOFSD" /dev/null
  proof_zsh "early_min_s=10 early_max_s=60 early_done=0 proc=$T/proc vm_pid=140 log=$T/log
early_poll /x/boot-f 10; early_poll /x/boot-f 59; early_poll /x/boot-f 60; early_poll /x/boot-f 61; print -r -- done=\$early_done"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "$output" = "$(printf '%s\n' \
    'vm-proof: boot-f: early, at 60 s: python3.14 (pid 140): no qemu-system program at or under it; tree: python3.14 140, virtiofsd 141; holds /dev/kvm: unknown; kvm fds: unknown' \
    'done=1')" ]
}

@test "vm-proof.zsh takes --one-boot with its time in s, and refuses a missing or bad time" {
  local bad
  fns_of "$WORKER/vm-proof.zsh" die parse_args >"$T/fns.zsh"
  proof_zsh "parse_args --one-boot 600 /o; print -r -- \"[\$one_boot] [\$out_arg]\""
  [ "$status" -eq 0 ]
  [ "$output" = "[600] [/o]" ]
  proof_zsh "parse_args /o; print -r -- \"[\$one_boot] [\$out_arg]\""
  [ "$status" -eq 0 ]
  [ "$output" = "[] [/o]" ]
  for bad in "--one-boot /o" "/o /p" "" "--one-boot 600 /o /p"; do
    proof_zsh "parse_args $bad"
    printf '%s: %s\n' "$bad" "$output"
    [ "$status" -eq 2 ]
    [ "$output" = "vm-proof: usage: vm-proof.zsh [--one-boot <s>] <out dir>" ]
  done
  for bad in abc 0 -5 1.5 "''"; do
    proof_zsh "parse_args --one-boot $bad /o"
    printf '%s: %s\n' "$bad" "$output"
    [ "$status" -eq 2 ]
    [[ "$output" == "vm-proof: the one-boot time must be a whole number of s above 0, not "* ]] || false
  done
}

@test "vm-proof.zsh's one-boot mode runs the boot for its time, writes the early, measure, and speed lines, stops the VM at once, and returns, also at a report or an emergency" {
  local start elapsed pid
  printf '%s\n' "$RUN7_BASIC" "$RUN7_ROOT" >"$T/console"
  boot_setup w hang
  start=$SECONDS
  proof_zsh "$(boot_code w 20 3 1 2); print -r -- \"returned early_done=\$early_done fail=\$fail\""
  elapsed=$((SECONDS - start))
  printf '%s\n' "$output"
  cat "$T/o/proof.log"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "returned early_done=1 fail=0" ]
  grep -qE '^vm-proof: boot-w: early, at [12] s: none \(pid [0-9]+\): no qemu-system program at or under it; tree: none [0-9]+, none [0-9]+; holds /dev/kvm: unknown; kvm fds: unknown$' "$T/o/proof.log"
  grep -qE '^vm-proof: boot-w: none \(pid [0-9]+\): .*; no boot.txt: none in 3 s$' "$T/o/proof.log"
  grep -qE '^vm-proof: boot-w: speed: root disk [0-9]+ s, switch root not seen, basic not seen, login not seen$' "$T/o/proof.log"
  ! grep -q -e 'did not power off' -e '^FAIL' "$T/o/proof.log" || false
  [ ! -e "$T/o/boot-w/report/stop" ]
  for pid in "$(cat "$T/fake-w.pid")" "$(cat "$T/fake-w-child.pid")"; do
    ! kill -0 "$pid" 2>/dev/null || false
  done
  [ "$elapsed" -lt 20 ]
  # A boot report before the mode's time ends the boot as well, at once.
  boot_setup v stop
  proof_zsh "$(boot_code v 20 20 1 2); print -r -- returned"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "returned" ]
  grep -qE '^vm-proof: boot-v: none \(pid [0-9]+\): .*; boot.txt at 1 s of uptime; ' "$T/o/proof.log"
  grep -qE '^vm-proof: boot-v: speed: ' "$T/o/proof.log"
  [ ! -e "$T/o/boot-v/report/stop" ]
  for pid in "$(cat "$T/fake-v.pid")" "$(cat "$T/fake-v-child.pid")"; do
    ! kill -0 "$pid" 2>/dev/null || false
  done
  # A fall to emergency mode ends the boot at once, and the mode returns.
  printf '%s\n' "$RUN6_DEVICE" "$RUN6_EMERGENCY" >"$T/console"
  boot_setup u hang
  proof_zsh "$(boot_code u 20 20 1 2); print -r -- returned"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "returned" ]
  grep -qE '^vm-proof: boot-u: .*; no boot.txt: the guest fell to emergency mode, seen at [0-9]+ s: Timed out waiting for device /dev/disk/by-label/nixos\.$' "$T/o/proof.log"
  for pid in "$(cat "$T/fake-u.pid")" "$(cat "$T/fake-u-child.pid")"; do
    ! kill -0 "$pid" 2>/dev/null || false
  done
  # A VM that ends before its report ends the boot, and the mode returns
  # after it ends the run script's child.
  printf '%s\n' "$RUN7_BASIC" >"$T/console"
  boot_setup s end
  proof_zsh "$(boot_code s 20 20 1 2); print -r -- returned"
  printf '%s\n' "$output"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "returned" ]
  grep -qE '^vm-proof: boot-s: .*; no boot.txt: the VM ended first$' "$T/o/proof.log"
  grep -qE '^vm-proof: boot-s: speed: ' "$T/o/proof.log"
  ! kill -0 "$(cat "$T/fake-s-child.pid")" 2>/dev/null || false
}

@test "vm-proof.zsh's one-boot END says MEASURE ONLY, never GREEN or RED, and succeeds only with step 1 passed and the early line written" {
  local row early fail want
  fns_of "$WORKER/vm-proof.zsh" say one_boot_end >"$T/fns.zsh"
  for row in "1 0 ok" "0 0 no" "1 1 no"; do
    read -r early fail want <<<"$row"
    rm -f "$T/log"
    proof_zsh "out=/o log=$T/log pass=1 fail=$fail early_done=$early; if one_boot_end; then print -r -- ok; else print -r -- no; fi"
    printf '%s: %s\n' "$row" "$output"
    [ "$status" -eq 0 ]
    [ "${lines[${#lines[@]} - 1]}" = "$want" ]
    grep -qE "^vm-proof: END [0-9TZ:-]+, 1 passed, $fail failed, MEASURE ONLY, not a proof of AC-2bc7c49e\\.1\$" "$T/log"
    ! grep -q -e GREEN -e RED "$T/log" || false
  done
}

@test "vm-proof.zsh's one-boot mode skips step 2's plants and steps 4 and 5, and ends right after the good boot" {
  local f="$WORKER/vm-proof.zsh" guard plants fi_line boot_line end_line step4 checks
  guard="$(grep -n '^if \[\[ -z \$one_boot \]\]; then$' "$f" | cut -d: -f1)"
  plants="$(grep -n '^  for kind in private-key token password-hash machine-identity; do$' "$f" | cut -d: -f1)"
  fi_line="$(awk -v g="$guard" 'NR > g && $0 == "fi" { print NR; exit }' "$f")"
  boot_line="$(grep -n '^boot \$run \$out/site-good.json$' "$f" | cut -d: -f1)"
  end_line="$(grep -n '^  if one_boot_end; then exit 0; else exit 2; fi$' "$f" | cut -d: -f1)"
  checks="$(grep -n '^check "1: cybri' "$f" | cut -d: -f1)"
  step4="$(grep -n '^# 4\. The agent, through fatline\.$' "$f" | cut -d: -f1)"
  printf 'guard %s plants %s fi %s boot %s end %s checks %s step4 %s\n' "$guard" "$plants" "$fi_line" "$boot_line" "$end_line" "$checks" "$step4"
  # One check on each line: bats stops at a failed command, but not at one
  # before the last && of a list.
  [ "$guard" -lt "$plants" ]
  [ "$plants" -lt "$fi_line" ]
  [ "$fi_line" -lt "$boot_line" ]
  [ "$boot_line" -lt "$end_line" ]
  [ "$end_line" -lt "$checks" ]
  [ "$checks" -lt "$step4" ]
  [ "$(sed -n "$((boot_line + 3)),$((end_line - 1))p" "$f")" = "$(printf '%s\n' 'if [[ -n $one_boot ]]; then' '  current_run=""')" ]
}

@test "vm-proof.zsh's check of the guest's two waits passes only when each is the boot bound in us" {
  local bound want row dev start rc
  bound="$(jq -e '.boot_bound_s' "$WORKER/vm-boot.json")"
  want=$((bound * 1000000))
  fns_of "$WORKER/vm-proof.zsh" boot_value guest_bounds_hold >"$T/fns.zsh"
  mkdir -p "$T/run/report"
  # Each row: the device wait, the start timeout ("-" for no line), and the
  # check's exit.
  for row in "$want $want 0" "none $want 1" "$want none 1" "- $want 1" "$want - 1" \
    "90000000 $want 1" "$want 90000000 1" "${want}x $want 1" "$bound $bound 1"; do
    read -r dev start rc <<<"$row"
    {
      printf 'system=running\n'
      [ "$dev" = - ] || printf 'device_timeout_us=%s\n' "$dev"
      [ "$start" = - ] || printf 'start_timeout_us=%s\n' "$start"
      printf 'uptime=12.5\n'
    } >"$T/run/report/boot.txt"
    proof_zsh "boot_bound=$bound; guest_bounds_hold $T/run"
    printf '%s: exit %s\n' "$row" "$status"
    [ "$status" -eq "$rc" ]
  done
}

@test "vm-report.bash reads the guest's two systemd waits by busctl, each a whole number or none, and keeps busctl's error text and the cause of each none" {
  local dev_line start_line row out err rc want errs=""
  dev_line='  printf '\''device_timeout_us=%s\n'\'' "$(manager_usec DefaultDeviceTimeoutUSec)"'
  start_line='  printf '\''start_timeout_us=%s\n'\'' "$(manager_usec DefaultTimeoutStartUSec)"'
  grep -qxF -- "$dev_line" "$WORKER/vm-report.bash"
  grep -qxF -- "$start_line" "$WORKER/vm-report.bash"
  mkdir -p "$T/bin" "$T/report"
  cat >"$T/bin/busctl" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$BUSCTL_LOG"
[ -z "$BUSCTL_OUT" ] || printf '%s\n' "$BUSCTL_OUT"
[ -z "$BUSCTL_ERR" ] || printf '%s\n' "$BUSCTL_ERR" >&2
exit "$BUSCTL_RC"
EOF
  chmod +x "$T/bin/busctl"
  fns_of "$WORKER/vm-report.bash" manager_usec >"$T/fns.bash"
  # Each row: what busctl prints, its error text, its exit, and the answer.
  for row in "t 1800000000||0|1800000000" "|Failed to get property DefaultDeviceTimeoutUSec: Unknown property|1|none" \
    "t 1800000000||1|none" "garbage||0|none" "t 18x||0|none" "t 1800000000 t 1||0|none"; do
    IFS='|' read -r out err rc want <<<"$row"
    [ -z "$err" ] || errs+="$err"$'\n'
    # A value of none gets its cause after busctl's own text: the exit, or the
    # answer that does not parse.
    if [ "$want" = none ] && [ "$rc" -ne 0 ]; then
      errs+="DefaultDeviceTimeoutUSec: busctl exited $rc"$'\n'
    elif [ "$want" = none ]; then
      errs+="DefaultDeviceTimeoutUSec: the answer does not parse: $out"$'\n'
    fi
    run env BUSCTL_LOG="$T/busctl.log" BUSCTL_OUT="$out" BUSCTL_ERR="$err" BUSCTL_RC="$rc" PATH="$T/bin:$PATH" \
      bash -c 'set -euo pipefail; report=$2; source "$1"; manager_usec DefaultDeviceTimeoutUSec' _ "$T/fns.bash" "$T/report"
    printf '%s: %s\n' "$row" "$output"
    [ "$status" -eq 0 ]
    [ "$output" = "$want" ]
  done
  [ "$(sort -u "$T/busctl.log")" = "get-property org.freedesktop.systemd1 /org/freedesktop/systemd1 org.freedesktop.systemd1.Manager DefaultDeviceTimeoutUSec" ]
  # busctl's error text and each cause line are in busctl.err, in turn, and
  # are all that is there.
  [ -n "$errs" ]
  [ "$(cat "$T/report/busctl.err")" = "${errs%$'\n'}" ]
}
