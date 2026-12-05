# policy.jq: the policy of a worker (ST9bc6d82/2bc7, cc's ruling 4), from
# the image's settings. worker.nix runs it at the image's build, and
# tests/worker.bats runs it with the VM test's settings, so the worker's
# policy has this one writer. It is one more writer of the policy's shape,
# beside tests/step1-policy.bash and the spike's policy.json.in files: a
# change to the shape changes each of them.
#
# Input: the settings, one object with the keys host, max_connections,
# min_free_bytes, identities, projects, lanes, rules, and tools.
# identities maps each name to {projects, ceiling, transfers_at_once}.
# Arguments: $state_dir, cybrid's state directory; $cywkr, the image's own
# cywkr; $soe, the full revision of the flake that built the image, or "" for
# a tree with changes.
#
# The image fixes each field that the settings do not give:
# - jobs_run_in is systemd_user, and launcher is the image's cywkr (ruling 1);
# - approver is null, and secrets is {}, so each identity's secrets and each
#   verb's secrets are []: no verb that publishes runs on a worker, and no
#   secret goes to one. A setting that names a secret stops the build;
# - local is the least, ceiling read, no secret, and one transfer, because
#   until 42ac a local caller on a worker is a task (T1);
# - devbin.manifests is [];
# - soe is the flake's revision. It is left out for a tree with changes,
#   because the reader takes a field that may be left out as never null.
# The settings cannot set these fields: a key of the settings that this file
# does not read stops the build.

def known: ["host", "max_connections", "min_free_bytes", "identities", "projects", "lanes", "rules", "tools"];

(keys - known) as $extra
| if ($extra | length) > 0 then
    error("the worker's settings have keys that the image fixes or does not know: \($extra | join(", "))")
  else . end
| ([.identities[]?.secrets[]?, .projects[]?.verbs[]?.secrets[]?] | unique) as $named
| if ($named | length) > 0 then
    error("the worker's settings name secrets, and a worker gets none: \($named | join(", "))")
  else . end
| {
    host: .host,
    state_dir: $state_dir,
    max_connections: .max_connections,
    identities: (.identities | map_values({
      projects: .projects,
      ceiling: .ceiling,
      secrets: [],
      transfers_at_once: .transfers_at_once
    })),
    local: {ceiling: "read", secrets: [], transfers_at_once: 1},
    approver: null,
    secrets: {},
    devbin: {manifests: []},
    min_free_bytes: .min_free_bytes,
    lanes: .lanes,
    launcher: {path: $cywkr, args: []},
    rules: .rules,
    tools: .tools,
    projects: (.projects | map_values(.verbs |= map_values(.secrets = []))),
    jobs_run_in: "systemd_user"
  }
| if $soe == "" then . else .soe = $soe end
