{
  description = "Kurashi's shell in Slint (W120.5)";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      each =
        f:
        nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: f nixpkgs.legacyPackages.${system});
      # Opened with dlopen at run time.
      loaded = pkgs: [
        pkgs.wayland
        pkgs.libxkbcommon
        pkgs.fontconfig
      ];
    in
    {
      packages = each (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "kurashi-slint";
          version = "0.1.0";
          # The client crate lies beside this folder.
          src = nixpkgs.lib.fileset.toSource {
            root = ../.;
            fileset = nixpkgs.lib.fileset.unions [
              # (what is only read or run by hand is left out: a changed word is no reason to compile again)
              ./Cargo.toml
              ./Cargo.lock
              ./src
              ./tree
              ../shared/kurashi-client
              ../shared/kurashi-polkit
            ];
          };
          sourceRoot = "source/slint";
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [
            pkgs.pkg-config
            pkgs.makeWrapper
            pkgs.mold
          ];
          buildInputs = loaded pkgs;
          doCheck = false;
          postFixup = ''
            wrapProgram $out/bin/kurashi-slint \
              --prefix LD_LIBRARY_PATH : ${nixpkgs.lib.makeLibraryPath (loaded pkgs)}
          '';
          meta = {
            mainProgram = "kurashi-slint";
            # Slint is taken under its GPL-3.0-only option.
            license = nixpkgs.lib.licenses.gpl3Only;
          };
        };
      });

      devShells = each (pkgs: {
        default = pkgs.mkShell {
          packages = [
            pkgs.cargo
            pkgs.rustc
            pkgs.clippy
            pkgs.rustfmt
            pkgs.cargo-nextest
            pkgs.pkg-config
            pkgs.mold
          ]
          ++ loaded pkgs;
          LD_LIBRARY_PATH = nixpkgs.lib.makeLibraryPath (loaded pkgs);
          CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
        };
      });
    };
}
