# vm.nix: the VM of the worker's proof (ST9bc6d82/2bc7, AC-2bc7c49e.1). It
# is the worker module with the VM test's settings, and a TEST-ONLY layer.
# vm-proof.zsh boots it on a Linux host with nix. No pool's image takes this
# file: an image of WP-55ba takes worker.nix and its own settings.
#
# The worker's part, as a pool's image has it:
# - services.cybri-worker with the settings of vm-settings.json, the cases
#   of vm-cases.json, devbin's howto run 2 as the seed of devbin's
#   repository, the tools of the job, and the task's PATH.
#
# The TEST-ONLY part, which no pool's image has:
# - qemu's VM, with the host's port 2222 forwarded to the guest's sshd. The
#   host is the agent, and its connections come from 10.0.2.2, qemu's
#   gateway.
# - The site's facts by a read-only share of the host's dir
#   $CYBRI_VM_SITE at /run/cybri-site, the module's default place of the
#   facts. The keys unit and sshd start at boot, as in the module: a bad fact
#   is one more boot.
# - The reporter, cybri-vm-report (vm-report.bash), which writes what the
#   driver checks into a share of the host's dir $CYBRI_VM_REPORT at
#   /run/cybri-report, and powers the VM off when the driver asks.
# - The guest's own waits in its boot: each device's wait and the default
#   start timeout of units, in the initrd and in the main system, are the
#   driver's bound for a boot's report, from vm-boot.json. So only the
#   driver's bound says that a boot failed (hv's decision 208).
{
  devbinSource,
  suiteTools,
}:
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:
let
  settings = lib.importJSON ./vm-settings.json;

  # The driver's bound for each boot's report, in s. vm-boot.json is its one
  # home, and vm-proof.zsh reads it too. It is not in vm-settings.json,
  # because the policy does not have it.
  bounds = lib.importJSON ./vm-boot.json;

  # devbin's howto run 2 as a git repository with one commit. The date and
  # the names are fixed, so the revision is the same at each build. The
  # revision is in the file cybri-rev beside the repository's own files.
  devbinRepo =
    pkgs.runCommand "devbin-howto-run2.git"
      {
        nativeBuildInputs = [ pkgs.git ];
      }
      ''
        set -eu
        cp -R ${devbinSource pkgs} work
        chmod -R u+w work
        cd work
        export HOME=$TMPDIR GIT_CONFIG_NOSYSTEM=1
        export GIT_AUTHOR_NAME=cybri GIT_AUTHOR_EMAIL=cybri@worker GIT_AUTHOR_DATE='2026-11-27T00:00:00Z'
        export GIT_COMMITTER_NAME=cybri GIT_COMMITTER_EMAIL=cybri@worker GIT_COMMITTER_DATE='2026-11-27T00:00:00Z'
        git init -q -b main
        git add -A
        git commit -q -m "devbin's howto run 2 (2e26e1949b97)"
        git clone -q --bare . "$out"
        git rev-parse HEAD >"$out/cybri-rev"
      '';

  # The task's tools: the ones that bin/devbin's verbs and the bats suites
  # call, as the devShell has them.
  taskEnv = pkgs.buildEnv {
    name = "cybri-worker-task-tools";
    paths = suiteTools pkgs;
  };

  # The version of each tool that the calls use, as tests/step1-runs.bash's
  # tools_json gives it.
  tools =
    pkgs.runCommand "cybri-worker-tools.json"
      {
        nativeBuildInputs = [
          pkgs.bash
          taskEnv
        ];
      }
      ''
        set -eu
        export HOME=$TMPDIR
        source ${../../../tests/step1-runs.bash}
        tools_json >"$out"
      '';
in
{
  imports = [ "${modulesPath}/virtualisation/qemu-vm.nix" ];

  networking.hostName = settings.host;
  system.stateVersion = "26.11";

  services.cybri-worker = {
    enable = true;
    inherit (settings) identities lanes rules;
    host = settings.host;
    maxConnections = settings.max_connections;
    minFreeBytes = settings.min_free_bytes;
    projects = lib.recursiveUpdate settings.projects {
      devbin.env.PATH = "${taskEnv}/bin";
    };
    # devbin's repository starts from howto run 2's, so the job's revision is
    # there. other starts empty.
    seeds.devbin = devbinRepo;
    inherit tools;
    cases = ./vm-cases.json;
  };

  # The task's HOME, as vm-settings.json names it.
  systemd.tmpfiles.rules = [ "d /var/lib/cybri-task-home 0700 cybri cybri -" ];

  system.build.cybriDevbin = devbinRepo;

  # TEST-ONLY from here on.

  # The guest's waits are the driver's bound for a boot's report: each
  # device's wait, the root file system's too, and the default start timeout
  # of units. The run script appends the system's kernel parameters, and
  # systemd reads these two in the initrd and in the main system. Under
  # nested KVM and load, the initrd's wait of 90 s for the root disk ran out
  # in run 6, and the guest stayed in emergency mode (hv's decision 208).
  boot.kernelParams = [
    "systemd.default_device_timeout_sec=${toString bounds.boot_bound_s}"
    "systemd.default_timeout_start_sec=${toString bounds.boot_bound_s}"
  ];

  virtualisation = {
    memorySize = 6144;
    # 2, not 4, for run 9 (hv's decision 222): kovacs has 4 CPUs of its own,
    # so the VM's vCPUs no longer take each one of them.
    cores = 2;
    diskSize = 16384;
    graphics = false;
    forwardPorts = [
      {
        from = "host";
        host.address = "127.0.0.1";
        host.port = 2222;
        guest.port = 22;
      }
    ];
    sharedDirectories = {
      cybri-site = {
        source = ''"$CYBRI_VM_SITE"'';
        target = "/run/cybri-site";
      };
      cybri-report = {
        source = ''"$CYBRI_VM_REPORT"'';
        target = "/run/cybri-report";
      };
    };
    fileSystems."/run/cybri-site".options = [ "ro" ];
  };

  # The keys unit reads the facts from the share, so it waits for its mount.
  systemd.services.cybri-keys.unitConfig.RequiresMountsFor = [ "/run/cybri-site" ];

  systemd.services.cybri-vm-report = {
    description = "TEST-ONLY: the reporter of the worker's VM proof";
    wantedBy = [ "multi-user.target" ];
    after = [
      "cybri-keys.service"
      "sshd.service"
      "cybrid.service"
      "user@950.service"
    ];
    unitConfig.RequiresMountsFor = [ "/run/cybri-report" ];
    path = [
      config.systemd.package
      config.services.openssh.package
      pkgs.coreutils
      pkgs.findutils
      pkgs.gnugrep
      pkgs.util-linux
    ];
    serviceConfig = {
      Type = "simple";
      ExecStart = "${pkgs.bash}/bin/bash ${./vm-report.bash} /run/cybri-report";
    };
  };
}
