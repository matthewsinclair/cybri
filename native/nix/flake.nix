# Cybri's flake (ST9bc6d82). It lives in native/nix, beside native/rust, by
# hv's ruling (decision 28, question 1). README.md beside it says how to use
# it.
#
# - packages: cybri, cybrid, cywkr, and cybri-top, from one build of the
#   workspace in native/rust with its Cargo.lock (WP-d9ae), and of design/system,
#   which cybri-top includes.
# - nixosModules.worker: the module of a Cybri worker (worker.nix, WP-2bc7),
#   with this flake's package and revision, so that one revision names the
#   daemon's source and the SOE. A pool's image (WP-55ba) takes it.
# - packages.worker-vm: the VM of the worker's proof (worker/vm.nix), and
#   its image, which builds only when the image's scan finds no secret.
#   worker/vm-proof.zsh boots it.
# - checks: the built cybrid serves a policy, and the built cybri gets its
#   answer to facts (AC-d9ae02ee.1). The image's build stops at one plant of
#   each kind of secret (AC-2bc7c49e.2).
# - devShells: each program that bin/devbin's verbs and the bats suites call
#   (WP-8936), and a CA bundle. measure.zsh runs each verb in it.
#
# The one input is nixpkgs at its newest stable release branch, and the
# systems are named here by hand (vc decision 8, Q2). The Rust is the one of
# the locked nixpkgs, with no overlay (Q3). flake.lock fixes it, for images
# and devShells only (decision 28, question 8); Cybri's tree pins no
# toolchain for hv's hosts (decisions 20 and 23). Both Linux architectures
# are named from the start, and the first image is aarch64-linux (question
# 7).
{
  description = "Cybri: cybri, cybrid, cywkr, and cybri-top, and the devShell of Cybri's tree";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "aarch64-linux"
        "x86_64-linux"
      ];
      each = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});

      # The source: the cargo workspace, and design/system, which cybri-top's
      # web view includes at compile time by paths that climb above native/rust.
      # The root is the repository's, so each file keeps its place. A flake in
      # a git tree sees only tracked files, so target/ never comes in.
      workspace = lib.fileset.toSource {
        root = ../..;
        fileset = lib.fileset.unions [
          ../rust/Cargo.toml
          ../rust/Cargo.lock
          ../rust/crates
          ../../design/system
        ];
      };

      # VERSION is the one home of the version; the workspace manifest holds
      # the same value, and devbin doctor checks that the two agree.
      version = lib.trim (builtins.readFile ../../VERSION);

      # binaries <pkgs>: cybri, cybrid, cywkr, and cybri-top, from one build.
      # The suites run through bin/devbin, so the package's build runs no test.
      binaries =
        pkgs:
        pkgs.rustPlatform.buildRustPackage {
          pname = "cybri";
          inherit version;
          src = workspace;
          # The source's root is the repository's, so cargo runs in native/rust.
          cargoRoot = "native/rust";
          buildAndTestSubdir = "native/rust";
          cargoLock.lockFile = ../rust/Cargo.lock;
          cargoBuildFlags = [
            "--package"
            "cybri"
            "--package"
            "cybrid"
            "--package"
            "cywkr"
            "--package"
            "cybri-top"
          ];
          doCheck = false;
          meta.mainProgram = "cybri";
        };

      # facts <pkgs> <package>: the package's cybrid serves a policy from
      # step1_policy (tests/step1-policy.bash, the one writer of a test
      # policy), and its cybri asks it for facts. The answer must name the
      # policy's host, step1, and the system linux, and cybrid must stop with
      # 0 at SIGTERM, as its serve mode does. The answer is the check's
      # output. This check is AT-d9ae02ee.1, for AC-d9ae02ee.1.
      facts =
        pkgs: package:
        pkgs.runCommand "cybri-facts"
          {
            nativeBuildInputs = [
              pkgs.bash
              pkgs.jq
            ];
          }
          ''
            set -eu
            export HOME=$TMPDIR/home XDG_STATE_HOME=$TMPDIR/xdg
            mkdir -p "$HOME" "$XDG_STATE_HOME"
            source ${../../tests/step1-policy.bash}
            step1_policy "$TMPDIR/state" ${package}/bin/cywkr /nonexistent "$PATH" "$HOME" 60 '{}' >"$TMPDIR/policy.json"
            ${package}/bin/cybrid serve "$TMPDIR/policy.json" 2>"$TMPDIR/cybrid.err" &
            pid=$!
            tries=0
            until ${package}/bin/cybri facts >"$TMPDIR/facts.json" 2>"$TMPDIR/facts.err"; do
              tries=$((tries + 1))
              if [ "$tries" -ge 100 ]; then
                echo "cybrid did not answer facts within 30 s" >&2
                cat "$TMPDIR/facts.err" "$TMPDIR/cybrid.err" >&2
                kill "$pid"
                exit 1
              fi
              sleep 0.3
            done
            kill "$pid"
            stopped=0
            wait "$pid" || stopped=$?
            if [ "$stopped" -ne 0 ]; then
              echo "cybrid exited with $stopped at SIGTERM, not 0" >&2
              cat "$TMPDIR/cybrid.err" >&2
              exit 1
            fi
            if ! jq -e '.host == "step1" and .os == "linux"' "$TMPDIR/facts.json" >/dev/null; then
              echo "the facts do not name the host step1 and the system linux" >&2
              cat "$TMPDIR/facts.json" >&2
              exit 1
            fi
            cp "$TMPDIR/facts.json" "$out"
          '';

      # suiteTools <pkgs>: each program that bin/devbin's verbs and the bats
      # suites call. The devShell has them, and so does each task of the
      # worker's VM proof (worker/vm.nix).
      # git is gitMinimal: the full git's own binary holds the path of its doc
      # output, so it brings git's docs, and the image scan's findings in them,
      # into each closure that holds git (AC-2bc7c49e.2, hv's decision 184).
      suiteTools =
        pkgs: with pkgs; [
          bash
          bats
          coreutils
          diffutils
          findutils
          gawk
          gitMinimal
          gnugrep
          gnused
          gnutar
          gzip
          jq
          openssh
          parallel
          perl
          prettier
          procps
          util-linux
          which
          zsh
        ];

      # devbinSource <pkgs>: the tree of devbin's howto run 2 (2e26e1949b97),
      # the job of the worker's VM proof, from devbin's public repository,
      # where the tags cybri/howto-run1 and cybri/howto-run2 hold it (hv's
      # decision 173). The hash is of the tree, so a moved tag cannot change it.
      devbinSource =
        pkgs:
        pkgs.fetchFromGitHub {
          owner = "matthewsinclair";
          repo = "devbin";
          rev = "2e26e1949b97234abee1f6c94bc0aac026a9e182";
          hash = "sha256-QCDgwWUYycfhSqznkaeGNE0DvLKldco/ByKNAvm/lfE=";
        };

      # workerVm <system> [<module>]: the NixOS system of the worker's VM
      # proof: the worker module, worker/vm.nix, and one more module, eg a
      # plant.
      workerVm =
        system: extra:
        lib.nixosSystem {
          inherit system;
          modules = [
            self.nixosModules.worker
            (import ./worker/vm.nix { inherit devbinSource suiteTools; })
            extra
          ];
        };

      # scanned <pkgs> <config>: the image of a NixOS config, built only when
      # worker/scan.bash finds no private key, token, password hash, or machine
      # identity in any path of its closure (AC-2bc7c49e.2), past the worker
      # module's known findings (services.cybri-worker.scanKnown). It holds the
      # system and the scan's output.
      scanned =
        pkgs: config:
        let
          toplevel = config.system.build.toplevel;
        in
        pkgs.runCommand "cybri-worker-image"
          {
            nativeBuildInputs = [
              pkgs.bash
              pkgs.perl
            ];
          }
          ''
            set -eu
            if ! bash ${./worker/scan.bash} ${pkgs.closureInfo { rootPaths = [ toplevel ]; }}/store-paths ${config.services.cybri-worker.scanKnown} >scan.txt; then
              cat scan.txt >&2
              echo "the image holds a secret, so its build stops" >&2
              exit 1
            fi
            mkdir "$out"
            ln -s ${toplevel} "$out/system"
            cp scan.txt "$out/scan.txt"
          '';

      # plant <pkgs> <kind>: a directory with one planted secret of the kind,
      # made at the build, so that the tree holds no text of a secret.
      plant =
        pkgs: kind:
        pkgs.runCommand "cybri-plant-${kind}"
          {
            nativeBuildInputs = [
              pkgs.openssh
              pkgs.openssl
            ];
          }
          (
            {
              private-key = ''mkdir "$out"; ssh-keygen -q -t ed25519 -N "" -C plant -f "$out/id"; rm "$out/id.pub"'';
              # The token's prefix is split, so this file is no token.
              token = ''mkdir "$out"; printf 'TOKEN=%s%s%s\n' gh p_ "$(printf 'Z%.0s' $(seq 36))" >"$out/env"'';
              password-hash = ''mkdir "$out"; printf 'plant:%s\n' "$(openssl passwd -6 -salt plantsalt plant)" >"$out/shadow"'';
              machine-identity = ''mkdir "$out"; printf '%s\n' 0123456789abcdef0123456789abcdef >"$out/machine-id"'';
            }
            .${kind}
          );

      # The kinds of AC-2bc7c49e.2, with the word of the scan's finding.
      plantKinds = {
        private-key = "private key";
        token = "token";
        password-hash = "password hash";
        machine-identity = "machine identity";
      };

      # planted <pkgs> <kind>: the check that the image's build stops at a
      # plant of the kind, with a finding of that kind.
      planted =
        pkgs: kind:
        let
          system = pkgs.stdenv.hostPlatform.system;
          image = scanned pkgs (workerVm system { environment.etc."cybri-plant".source = plant pkgs kind; }).config;
          failed = pkgs.testers.testBuildFailure image;
        in
        pkgs.runCommand "cybri-worker-scan-${kind}" { } ''
          grep -q '^finding: ${plantKinds.${kind}}: ' ${failed}/testBuildFailure.log
          cp ${failed}/testBuildFailure.log "$out"
        '';
    in
    {
      # The worker module, with this flake's package and revision.
      nixosModules.worker = import ./worker.nix { inherit self; };

      packages = each (
        pkgs:
        let
          system = pkgs.stdenv.hostPlatform.system;
          all = binaries pkgs;
          vm = (workerVm system { }).config;
        in
        {
          default = all;
          cybri = all;
          # The worker's VM proof (worker/vm-proof.zsh): the VM, its image,
          # which needs the scan, and devbin's repository of the job.
          worker-vm = pkgs.runCommand "cybri-worker-vm" { } ''
            mkdir "$out"
            ln -s ${vm.system.build.vm} "$out/vm"
            ln -s ${scanned pkgs vm} "$out/image"
            ln -s ${vm.system.build.cybriDevbin} "$out/devbin"
            printf '%s\n' ${vm.networking.hostName} >"$out/name"
          '';
        }
      );

      checks = each (
        pkgs:
        {
          facts = facts pkgs self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        }
        // lib.mapAttrs' (kind: _: lib.nameValuePair "worker-scan-${kind}" (planted pkgs kind)) plantKinds
      );

      devShells = each (pkgs: {
        default = pkgs.mkShell {
          packages =
            (with pkgs; [
              # The Rust of the locked nixpkgs, and the gates of check all.
              cargo
              rustc
              clippy
              rustfmt
              cargo-deny
              # A CA bundle of the devShell's own, so cargo and git reach their
              # hosts over TLS. Its setup hook (pkgs/by-name/ca/cacert/setup-hook.sh
              # at the locked nixpkgs) sets NIX_SSL_CERT_FILE and SSL_CERT_FILE to
              # this bundle, unless the host's NIX_SSL_CERT_FILE names a file that
              # can be read. Then both name the host's file.
              cacert
            ])
            # bin/devbin and the bats suites.
            ++ suiteTools pkgs;
        };
      });
    };
}
