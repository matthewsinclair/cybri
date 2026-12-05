# Cybri's flake (ST9bc6d82). It lives in native/nix, beside native/rust, by
# hv's ruling (decision 28, question 1). README.md beside it says how to use
# it.
#
# - packages: cybri, cybrid, cywkr, and cybri-top, from one build of the
#   workspace in native/rust with its Cargo.lock (WP-d9ae), and of design/system,
#   which cybri-top includes. No worker image is built yet. The first one
#   (WP-55ba) is to take cybrid and cywkr from here, so that one revision
#   names the daemon's source and the SOE.
# - checks: the built cybrid serves a policy, and the built cybri gets its
#   answer to facts (AC-d9ae02ee.1).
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
    in
    {
      packages = each (
        pkgs:
        let
          all = binaries pkgs;
        in
        {
          default = all;
          cybri = all;
        }
      );

      checks = each (pkgs: {
        facts = facts pkgs self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      });

      devShells = each (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            # The Rust of the locked nixpkgs, and the gates of check all.
            cargo
            rustc
            clippy
            rustfmt
            cargo-deny
            # bin/devbin and the bats suites.
            bash
            bats
            coreutils
            diffutils
            findutils
            gawk
            git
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
            # A CA bundle of the devShell's own, so cargo and git reach their
            # hosts over TLS. Its setup hook (pkgs/by-name/ca/cacert/setup-hook.sh
            # at the locked nixpkgs) sets NIX_SSL_CERT_FILE and SSL_CERT_FILE to
            # this bundle, unless the host's NIX_SSL_CERT_FILE names a file that
            # can be read. Then both name the host's file.
            cacert
          ];
        };
      });
    };
}
