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
#   string.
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

# scan <dir>: scan.bash over one dir, in run.
scan() {
  printf '%s\n' "$1" >"$T/list"
  run bash "$WORKER/scan.bash" "$T/list"
}

@test "scan.bash passes a tree with no secret, with ssh's own programs in it" {
  mkdir -p "$T/clean/bin"
  cp "$(command -v ssh)" "$(command -v ssh-keygen)" "$T/clean/bin/"
  grep -q PRIVATE "$T/clean/bin/ssh-keygen"
  printf 'hello\n' >"$T/clean/readme"
  scan "$T/clean"
  [ "$status" -eq 0 ]
  [ "${lines[${#lines[@]} - 1]}" = "scan: 3 file(s) under 1 path(s), 0 finding(s)" ]
}

@test "scan.bash finds one plant of each kind, and prints the file, never the text" {
  local kind dir n=0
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
    scan "$T/$dir"
    printf '%s: %s\n' "$dir" "$output"
    [ "$status" -eq 1 ]
    [[ "$output" == *"finding: ${kind#*:}: $T/$dir/"* ]]
    [[ "$output" != *ZZZZ* && "$output" != *plantsalt* && "$output" != *0123456789abcdef* ]]
    n=$((n + 1))
  done
  [ "$n" -eq "$(find "$T" -mindepth 1 -maxdepth 1 -type d | wc -l)" ]
}

@test "scan.bash cannot pass an empty list or a path that is not there" {
  : >"$T/list"
  run -2 bash "$WORKER/scan.bash" "$T/list"
  printf '%s\n' "$T/none" >"$T/list"
  run -2 bash "$WORKER/scan.bash" "$T/list"
}
