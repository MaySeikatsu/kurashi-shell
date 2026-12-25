{
  description = "Kurashi-shell (暮らし) — a quiet, honest, moddable Wayland shell";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  # Each experimental frontend has its own toolchain and a shared client on its branch.
  inputs.shell-frontend-qs-rs.url = "github:MaySeikatsu/kurashi-shell/exp/frontend-qs-rs?dir=frontends/qs-rs";
  inputs.shell-frontend-gpui.url = "github:MaySeikatsu/kurashi-shell/exp/frontend-gpui?dir=frontends/gpui";
  inputs.shell-frontend-iced.url = "github:MaySeikatsu/kurashi-shell/exp/frontend-iced?dir=frontends/iced";
  inputs.shell-frontend-pleamar.url = "github:MaySeikatsu/kurashi-shell/exp/frontend-pleamar?dir=frontends/pleamar";
  inputs.shell-frontend-slint.url = "github:MaySeikatsu/kurashi-shell/exp/frontend-slint?dir=frontends/slint";

  # Rust builds with a cached dependency derivation (I292).
  inputs.crane.url = "github:ipetkov/crane";
  # W58 (K79): niri `main` has ext-image-copy-capture cursor sessions (niri#4554, 849c576); no release does yet. Used
  # only by the NixOS module's `programs.kurashi.pointerLight.enable` (locked and fetched with the flake; built only
  # then). Back to nixpkgs'
  # niri once a release has them (BACKLOG I316).
  inputs.niri-main = {
    url = "github:niri-wm/niri/849c576ffc902c9a6f249d9371a1e95fb63cf553";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  # W86: noren (the zellij session manager) for the sessions mod; built only with `programs.kurashi.sessions.enable`.
  inputs.noren = {
    url = "github:MaySeikatsu/noren";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { self, nixpkgs, crane, ... }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAll (pkgs: rec {
        kurashi = pkgs.callPackage ./nix/package.nix { craneLib = crane.mkLib pkgs; };
        kurashi-frontend = import ./nix/frontend.nix { inherit pkgs; inherit (self) inputs; };
        # The web dock's host process (K38, K39); not part of the base closure.
        quickshell-webengine = pkgs.callPackage ./nix/quickshell-webengine.nix { };
        # The web dock's package (K38): the host plus xdg-open. Home-Manager and NixOS install it with the dock on.
        kurashi-webdock = pkgs.callPackage ./nix/webdock.nix { inherit quickshell-webengine; };
        # The terminal mod's QML terminal (W83) and its host's Quickshell, `qs-terminal`; not in the base closure.
        qmltermwidget = pkgs.callPackage ./nix/qmltermwidget.nix { };
        quickshell-terminal = pkgs.callPackage ./nix/quickshell-terminal.nix { inherit qmltermwidget; };
        # The sessions mod's noren (W86); not in the base closure.
        noren = self.inputs.noren.packages.${pkgs.stdenv.hostPlatform.system}.default;
        default = kurashi;
      });

      # `nix run .#<app>`: default (live session), settings, mock, sandbox. See nix/apps.nix.
      apps = nixpkgs.lib.genAttrs systems (
        system:
        (import ./nix/apps.nix {
          pkgs = nixpkgs.legacyPackages.${system};
          inherit (self.packages.${system}) kurashi kurashi-frontend;
        }).apps
      );

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          name = "kurashi";
          # The package is a join (nix/package.nix); its Rust build inputs come from passthru.
          packages = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi.rustNativeBuildInputs
            ++ self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi.rustBuildInputs
            ++ (with pkgs; [
            # Rust
            cargo rustc clippy rustfmt rust-analyzer cargo-nextest
            # K153: `just sweep` (old artifacts out of target/) and mold for the dev loop's links (measured on machine A,
            # session 34: kurashid's link 13 s → 2.4 s, the three binaries after a leaf edit 16.5 s → 5 s). Only the dev
            # shell links with it: `nix build` (crane) keeps the default linker.
            cargo-sweep mold
            # Workflow
            # python3 with fontTools: tools/check-icon-names.sh (W41, row 446) regenerates nix/icon-names.txt from the font;
            # dbus-python and pygobject: tools/bench/fake_portal.py, a stand-in desktop portal for the tests (session 33)
            just jq (python3.withPackages (ps: [ ps.fonttools ps.dbus-python ps.pygobject3 ])) git
            # Shader checks (the ghostty material shader, W37 row 402)
            glslang
            # Frontend default (K3 candidate 1) + headless test compositor; niri nested in it is the lead platform for
            # visual checks (tools/bench/niri-sandbox.sh), imagemagick joins its bursts
            quickshell sway grim wayland-utils niri imagemagick
            # Shaders (K59, K83): `just shaders` compiles frontend/shaders/**/*.{frag,vert} with `qsb`
            glslang
            qt6.qtshadertools
            # Web dock host (K39) + typing into it in sandbox tests
            self.packages.${pkgs.stdenv.hostPlatform.system}.quickshell-webengine
            # The terminal mod's host (W83), so the sandbox daemon finds `qs-terminal` on PATH
            self.packages.${pkgs.stdenv.hostPlatform.system}.quickshell-terminal
            # I331: `wtype` types only into a sandbox (its runtime dir under /tmp/kurashi-sb-*), never into the session's
            # own focused window: an agent once ran it from its own shell and its keys reached the user's display.
            (writeShellScriptBin "wtype" ''
              case "''${XDG_RUNTIME_DIR:-}" in
                /tmp/kurashi-sb-*) exec ${wtype}/bin/wtype "$@" ;;
              esac
              echo "wtype: refused: XDG_RUNTIME_DIR is not a kurashi sandbox (/tmp/kurashi-sb-*), so the keys would reach your own session's focused window (I331). Run it through the sandbox: tools/bench/niri-sandbox.sh spawn wtype ..." >&2
              exit 2
            '')
            # Bench harness
            strace (pkgs.perf or linuxPackages.perf) procps dbus hyperfine
          ]);
          RUST_BACKTRACE = "1";
          CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
          CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
          # The fonts the shell draws with (HM `programs.kurashi.fonts`), visible to fontconfig through its
          # xdg data dirs, so sandbox screenshots show icons and every decor look without a system install.
          # The icon subset first (W41, row 445): the theme prefers it, and Material Symbols is the fallback.
          shellHook = ''
            export XDG_DATA_DIRS="${pkgs.lib.concatMapStringsSep ":" (f: "${f}/share") (with pkgs; [ (callPackage ./nix/icon-font.nix { }) (callPackage ./nix/w95fa.nix { }) (callPackage ./nix/selawik.nix { }) (callPackage ./nix/handwriting-fonts.nix { }) (callPackage ./nix/wine-tahoma.nix { }) (callPackage ./nix/misaki.nix { }) fira-sans libre-franklin material-symbols nunito inter jetbrains-mono noto-fonts noto-fonts-cjk-serif cinzel eb-garamond cormorant (google-fonts.override { fonts = [ "Kalam" "KleeOne" "PressStart2P" "MPLUS1p" "DotGothic16" "RobotoFlex" ]; }) ])}''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
            echo "kurashi dev shell — 'just' lists tasks"
          '';
        };
      });

      nixosModules.default = import ./nix/nixos-module.nix self;
      homeManagerModules.default = import ./nix/hm-module.nix self;

      checks = forAll (pkgs: {
        build = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi;
        # The workspace's `cargo test` (I293): out of the package build, reusing its dependency artifacts.
        tests = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi.cargoTests;
        # The `nix run` apps start the wrapped binaries (KURASHI_DATA_DIR), never the unwrapped ones: lib.getBin once took a
        # passthru named `bin` for the package's bin output and the default app ran a daemon without its data (session 17).
        apps-wrapped = let
          kurashi = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi;
          app = self.apps.${pkgs.stdenv.hostPlatform.system}.default.program;
        in pkgs.runCommand "kurashi-apps-wrapped" { } ''
          grep -q 'PATH="${kurashi}/bin' ${app}
          grep -q KURASHI_DATA_DIR ${kurashi}/bin/kurashid
          touch $out
        '';
        # K39: the base closure has no QtWebEngine, the web dock's closure has one (nix/tests/closure.nix).
        webdock-closure = import ./nix/tests/closure.nix {
          inherit pkgs;
          base = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi;
          webdock = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi-webdock;
        };
      });

      formatter = forAll (pkgs: pkgs.nixfmt-rfc-style);
    };
}
