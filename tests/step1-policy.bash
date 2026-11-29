# step1-policy.bash: the policy of step 1's replay (ST1d6c2e2/5b9ddc6c),
# which step1.bats writes for its one cybrid, and which cases.bats checks
# with cybrid cases (ST1d6c2e2/81f8, package 12). Each of the two files
# loads this one, so the policy has one writer.
#
# The jq program below holds jq's own variables in single quotes on purpose,
# so that no shell expands them.
# shellcheck disable=SC2016

# step1_policy <state dir> <cywkr> <devbin repository> <task PATH> <task HOME>
# <job bound in s> <tools as JSON>: the policy as one object of JSON.
#
# The policy has no identities field: step 1 runs as the host's own user,
# which needs no entry and gets the policy's local rights. Its ceiling is
# build, so test bats runs with no approval, and the policy has no approver,
# no secret, and no devbin manifest. The verb's arguments are those of each
# row: one file, then --filter-tags or --filter with its value. Its
# min_free_bytes, which the reader needs, keeps 1 GiB free on the disk of the
# state directory, as kovacs's policy does. The floor stops only a send to
# the mirror, and step 1 sends nothing.
step1_policy() {
  jq -n --arg state "$1" --arg cywkr "$2" --arg repo "$3" \
    --arg path "$4" --arg home "$5" --argjson bound "$6" \
    --argjson tools "$7" '{
      host: "step1",
      state_dir: $state,
      max_connections: 4,
      local: {ceiling: "build", secrets: [], transfers_at_once: 4},
      approver: null,
      secrets: {},
      devbin: {manifests: []},
      min_free_bytes: 1073741824,
      lanes: {step1: {jobs_at_once: 1, memory_max_bytes: null}},
      launcher: {path: $cywkr, args: []},
      rules: {job_bound_s: $bound, tasks_at_once: 1, grace_ms: 5000},
      tools: $tools,
      projects: {devbin: {
        repository: $repo,
        surface: {path: "bin/devbin", args: []},
        verbs: {"test bats": {
          class: "build",
          lens: "tap",
          secrets: [],
          args: {
            options: {"--filter": {value: {text: 512}}, "--filter-tags": {value: {text: 64}}},
            values: {"type": {file: null}, min: 1, max: 1}
          }
        }},
        lane: "step1",
        env: ({PATH: $path, HOME: $home} + (if env.LANG then {LANG: env.LANG} else {} end))
      }}
    }'
}
