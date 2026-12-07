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

@test "vm-proof.zsh's boot gives the run script its TMPDIR with USE_TMPDIR, and checks that same dir with sun-path.bash first" {
  local boot
  boot="$(sed -n '/^boot() {$/,/^}$/p' "$WORKER/vm-proof.zsh")"
  printf '%s\n' "$boot"
  grep -q 'bash \$here/sun-path.bash \$run/tmp \$out/links/vm/vm/bin/run-\${vm_name}-vm ' <<<"$boot"
  grep -q ' TMPDIR=\$run/tmp USE_TMPDIR=1 ' <<<"$boot"
  [ "$(grep -n 'sun-path.bash' <<<"$boot" | cut -d: -f1)" -lt "$(grep -n 'exec \$out/links/vm/vm/bin/run-' <<<"$boot" | cut -d: -f1)" ]
}
