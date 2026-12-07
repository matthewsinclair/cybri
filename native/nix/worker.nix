# worker.nix: the NixOS module of a Cybri worker (ST9bc6d82/2bc7), by cc's
# four rulings for the worker layer (2026-12-04, under hv's decision 163).
# flake.nix gives it as nixosModules.worker, with the flake's own package
# and revision.
#
# 1. Jobs: cybrid runs as a system service under the worker's one account,
#    and the policy's jobs_run_in is systemd_user. Each job runs in a unit
#    cymgr-<job id> of that account's user manager, which linger starts at
#    boot with no login.
# 2. Accounts: one account, cybri, for cybrid, its jobs, and the agents' ssh
#    login. Its home is root's, so no file that the login reads is a task's
#    to write. XDG_STATE_HOME names cybrid's state home in cybrid's unit and,
#    by sshd's SetEnv, in each ssh session, so cybrid and the bridge compute
#    one socket path (wire::socket).
# 3. Keys: sshd reads the agents' keys from one file, root's, in /run. The
#    start step cybri-keys writes it whole from the site's facts before sshd
#    starts, and at a fault writes none, so sshd does not start. The image
#    holds no key line.
# 4. Policy: the image writes it. The policy's settings are options of this
#    module, and worker/policy.jq renders them at the image's build into the
#    store. cybrid's own read of it, `cybrid cases --os linux` with the
#    image's cases, stops the build at a miss.
#
# Each project's repository is a bare repository under the state home that
# cybri owns, so an agent's send can reach it. The unit cybri-repos
# (worker/repos.bash) makes it from the image's seed when it is not there,
# once at each boot, before cybrid starts. While cybri-repos is active, a
# restart of cybrid does not run it again: a boot, or a restart of
# cybri-repos, makes a repository that is not there. After cybri-repos fails,
# a start of cybrid runs it again, because cybrid requires it.
#
# T1 (a task opens cybrid's socket and names any identity) stays open on a
# worker until WP-42ac moves the tasks to an account of their own.
#
# The facts of general knowledge that the rulings marked (gk) are checked by
# the VM proof (worker/vm-proof.zsh), not here.
{ self }:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.cybri-worker;
  json = pkgs.formats.json { };

  # The account's fixed uid names its user manager's unit and runtime dir.
  account = "cybri";
  uid = 950;
  # cybrid's state home: XDG_STATE_HOME of cybrid and of each ssh session. The
  # socket is $XDG_STATE_HOME/cybri/cybrid.sock (wire::socket). The policy's
  # state_dir is apart from the socket's dir (cc, 2026-12-05).
  stateHome = "/var/lib/cybri";
  stateDir = "${stateHome}/state";
  # The mode of the state home and of each of its dirs, in cybrid's unit and
  # in cybri-repos's, so the two units cannot differ (cc, 2026-12-06).
  stateMode = "0700";
  # Each project's repository: a bare repository that cybri owns, so the
  # mirror can fetch each bundle that an agent sends into it (host/mirror.rs:
  # the mirror of a project is the policy's repository of it). The unit
  # cybri-repos makes it from the image's seed when it is not there (cc, M2).
  reposDir = "${stateHome}/repos";
  repoOf = name: "${reposDir}/${name}.git";
  # sshd's one keys file, root's, outside every home. /run starts empty at
  # each boot, so the start step writes it whole each time.
  keysDir = "/run/cybri-keys";
  keysFile = "${keysDir}/authorized_keys";

  cybrid = "${cfg.package}/bin/cybrid";

  # The settings of the policy, in the keys of policy.jq's input.
  settings = json.generate "cybri-worker-settings.json" {
    inherit (cfg) host identities;
    projects = lib.mapAttrs (name: project: project // { repository = repoOf name; }) cfg.projects;
    max_connections = cfg.maxConnections;
    min_free_bytes = cfg.minFreeBytes;
    lanes = cfg.lanes;
    rules = cfg.rules;
  };

  # The policy, in the store, so a task cannot change it (T3). The build
  # stops when policy.jq refuses the settings, or when cybrid's read of the
  # policy misses a case of cfg.cases.
  policy =
    pkgs.runCommand "cybri-worker-policy.json"
      {
        nativeBuildInputs = [ pkgs.jq ];
      }
      ''
        set -eu
        jq -s '.[0] + {tools: .[1]}' ${settings} ${cfg.tools} >settings.json
        jq --arg state_dir ${stateDir} --arg cywkr ${cfg.package}/bin/cywkr --arg soe ${lib.escapeShellArg cfg.soe} \
          -f ${./worker/policy.jq} settings.json >policy.json
        HOME=$TMPDIR ${cybrid} cases --os linux policy.json ${cfg.cases}
        cp policy.json "$out"
      '';

  # repos.bash's arguments: each project's name, its seed or -, and its
  # repository.
  repoArgs = lib.concatMapStringsSep " " (
    name: "${name} ${toString (cfg.seeds.${name} or "-")} ${repoOf name}"
  ) (lib.attrNames cfg.projects);

  keys = pkgs.writeShellScript "cybri-keys" ''
    exec ${pkgs.bash}/bin/bash ${./worker/keys.bash} "$@"
  '';
in
{
  options.services.cybri-worker = {
    enable = lib.mkEnableOption "a Cybri worker: cybrid under its own account, and sshd for the agents";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "cybri's flake's own package";
      description = "The package of cybri, cybrid, and cywkr.";
    };

    soe = lib.mkOption {
      type = lib.types.str;
      default = self.rev or "";
      defaultText = lib.literalExpression ''self.rev or ""'';
      description = "The SOE version: the full revision of the flake that built the image, or empty for a tree with changes. The policy leaves soe out when it is empty.";
    };

    host = lib.mkOption {
      type = lib.types.str;
      default = config.networking.hostName;
      defaultText = lib.literalExpression "config.networking.hostName";
      description = "The host's name in the policy and in each job's record.";
    };

    identities = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options = {
            projects = lib.mkOption {
              type = lib.types.listOf lib.types.str;
              description = "The projects that the identity can use.";
            };
            ceiling = lib.mkOption {
              type = lib.types.enum [
                "read"
                "build"
                "change"
              ];
              description = "The highest class of verb that the identity runs with no approval: read, build, or change. A publish verb always waits for a grant, and a worker has no approver, so cybrid refuses a job above the ceiling with approver_missing.";
            };
            transfers_at_once = lib.mkOption {
              type = lib.types.ints.positive;
              default = 2;
              description = "The most transfers that the identity holds open at one time.";
            };
          };
        }
      );
      description = "The agents' identities and their grants. Each name in the site's facts must be one of them. Each identity gets no secret.";
    };

    projects = lib.mkOption {
      type = json.type;
      description = "The projects, in the policy's form with no repository: the module gives each one its repository under cybrid's state home. A verb that names a secret stops the build.";
    };

    seeds = lib.mkOption {
      type = lib.types.attrsOf lib.types.path;
      default = { };
      description = "For each project, a git repository that its repository starts from, eg one that holds the revisions that the image's jobs run. A project with no seed starts empty.";
    };

    lanes = lib.mkOption {
      type = json.type;
      description = "The lanes, in the policy's form: cybrid's admission on the worker (decision 28, ruling ten).";
    };

    rules = lib.mkOption {
      type = json.type;
      description = "What the host gives each job, in the policy's form.";
    };

    tools = lib.mkOption {
      type = lib.types.path;
      default = json.generate "cybri-worker-tools.json" { };
      defaultText = lib.literalExpression "{ }";
      description = "A JSON file of the version of each tool that the jobs use, eg the output of a build that asks each tool.";
    };

    maxConnections = lib.mkOption {
      type = lib.types.ints.positive;
      default = 4;
      description = "The most connections that cybrid serves at one time.";
    };

    minFreeBytes = lib.mkOption {
      type = lib.types.ints.unsigned;
      default = 1073741824;
      description = "The floor of free space on the disk of cybrid's state directory.";
    };

    cases = lib.mkOption {
      type = lib.types.path;
      description = "The image's cases file. cybrid cases checks the policy with it at the image's build.";
    };

    scanKnown = lib.mkOption {
      type = lib.types.path;
      default = ./worker/scan-known.tsv;
      defaultText = lib.literalExpression "./worker/scan-known.tsv";
      description = "The known findings of the image's scan (worker/scan.bash): constants in packages' compiled files, each with the store name and version, the path in the package, the kind, and a reason. A finding not on the list stops the image's build, and so does an entry that the scan does not meet.";
    };

    facts = lib.mkOption {
      type = lib.types.str;
      default = "/run/cybri-site/site.json";
      description = "Where the start step reads the site's facts at each start. The target layer puts them there (WP-55ba for a pool). The image holds none.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = config.users.users.${account}.openssh.authorizedKeys.keys == [ ];
        message = "a Cybri worker takes the agents' keys from the site's facts alone, not from users.users.${account}.openssh.authorizedKeys";
      }
      {
        assertion = config.users.users.${account}.openssh.authorizedKeys.keyFiles == [ ];
        message = "a Cybri worker takes the agents' keys from the site's facts alone, not from users.users.${account}.openssh.authorizedKeys";
      }
      {
        assertion = lib.all (project: !(project ? repository)) (lib.attrValues cfg.projects);
        message = "a Cybri worker gives each project its repository under ${reposDir}; set a seed in services.cybri-worker.seeds, not a repository";
      }
      {
        assertion = lib.all (name: cfg.projects ? ${name}) (lib.attrNames cfg.seeds);
        message = "each seed of services.cybri-worker.seeds must name a project";
      }
    ];

    system.build.cybriPolicy = policy;

    # The image's scan (AC-2bc7c49e.2) reads each path of the closure. A NixOS
    # that lib.nixosSystem builds from a flake pins nixpkgs' source in the
    # flake registry and in NIX_PATH (nixos/modules/misc/nixpkgs-flake.nix),
    # and so puts that whole tree in the closure, its test keys and hashes
    # with it. The docs put the NixOS manual and each package's doc output in
    # it. A worker runs no nix command for a person and has no reader of docs,
    # so it has neither.
    nixpkgs.flake.setFlakeRegistry = false;
    nixpkgs.flake.setNixPath = false;
    documentation.enable = false;

    # The account: no password, no sudo, no extra group. Its home is root's
    # and the account cannot write it. sshd needs a login shell to run a
    # forced command.
    users.groups.${account}.gid = uid;
    users.users.${account} = {
      inherit uid;
      group = account;
      isSystemUser = true;
      home = "/var/empty";
      createHome = false;
      shell = pkgs.bashInteractive;
      extraGroups = lib.mkForce [ ];
      linger = true;
    };

    systemd.tmpfiles.rules = [
      "d ${keysDir} 0755 root root -"
    ];

    systemd.services.cybrid = {
      description = "cybrid, the Voice of this Cybri worker";
      wantedBy = [ "multi-user.target" ];
      wants = [ "user@${toString uid}.service" ];
      after = [
        "user@${toString uid}.service"
        "systemd-tmpfiles-setup.service"
      ];
      # cybrid starts each job's cymgr with systemd-run --user.
      path = [
        config.systemd.package
        # gitMinimal, as the flake's suiteTools: it has no doc output.
        pkgs.gitMinimal
        pkgs.coreutils
      ];
      environment = {
        XDG_STATE_HOME = stateHome;
        XDG_RUNTIME_DIR = "/run/user/${toString uid}";
      };
      serviceConfig = {
        User = account;
        Group = account;
        ExecStart = "${cybrid} serve ${policy}";
        # The account is the one writer of the state home and its dirs.
        StateDirectory = [
          "cybri"
          "cybri/state"
          "cybri/repos"
        ];
        StateDirectoryMode = stateMode;
        Restart = "on-failure";
      };
    };

    # The projects' repositories, before cybrid starts: once at each boot, as
    # the account, from the seeds where they are not there yet. A oneshot has
    # no start timeout, so a slow clone cannot fail cybrid's start, and while
    # it is active, a restart of cybrid does not run it again (cc,
    # 2026-12-06).
    systemd.services.cybri-repos = {
      description = "the projects' repositories of this Cybri worker, from the image's seeds";
      requiredBy = [ "cybrid.service" ];
      before = [ "cybrid.service" ];
      # repos.bash clones with the image's git: gitMinimal, as in cybrid's path.
      path = [
        pkgs.gitMinimal
        pkgs.coreutils
      ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        User = account;
        Group = account;
        ExecStart = "${pkgs.bash}/bin/bash ${./worker/repos.bash} ${repoArgs}";
        StateDirectory = [
          "cybri"
          "cybri/repos"
        ];
        StateDirectoryMode = stateMode;
      };
    };

    systemd.services.cybri-keys = {
      description = "the agents' keys file of this Cybri worker, from the site's facts";
      wantedBy = [ "multi-user.target" ];
      requiredBy = [ "sshd.service" ];
      before = [ "sshd.service" ];
      after = [ "systemd-tmpfiles-setup.service" ];
      path = [
        pkgs.jq
        pkgs.openssh
        pkgs.coreutils
      ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${keys} ${cfg.facts} ${policy} ${cybrid} ${keysFile}";
      };
    };

    services.openssh = {
      enable = true;
      authorizedKeysInHomedir = false;
      authorizedKeysFiles = lib.mkForce [ keysFile ];
      settings = {
        AllowUsers = [ account ];
        PasswordAuthentication = false;
        KbdInteractiveAuthentication = false;
        PermitRootLogin = "no";
        X11Forwarding = false;
        AllowAgentForwarding = false;
        AllowTcpForwarding = "no";
        AllowStreamLocalForwarding = "no";
        PermitTunnel = "no";
        PermitUserEnvironment = false;
      };
      extraConfig = ''
        Match User ${account}
          SetEnv XDG_STATE_HOME=${stateHome}
      '';
    };
  };
}
