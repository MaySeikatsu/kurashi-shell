{
  description = "Kurashi's shell on iced (W120.4)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # The same compiler as the GPUI frontend, so the two are measured alike.
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      each =
        f:
        nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
      rust =
        pkgs:
        pkgs.rust-bin.stable."1.100.0".minimal.override {
          extensions = [
            "clippy"
            "rustfmt"
          ];
        };
      # Opened with dlopen at run time.
      loaded = pkgs: [
        pkgs.wayland
        pkgs.vulkan-loader
        pkgs.libGL
        pkgs.libxkbcommon
        pkgs.fontconfig
      ];
      linked = pkgs: [
        pkgs.fontconfig
        pkgs.freetype
        pkgs.libxkbcommon
        pkgs.wayland
      ];
    in
    {
      packages = each (pkgs: {
        default =
          (pkgs.makeRustPlatform {
            cargo = rust pkgs;
            rustc = rust pkgs;
          }).buildRustPackage
            {
              pname = "kurashi-iced";
              version = "0.1.0";
              # The client crate lies beside this folder.
              src = nixpkgs.lib.fileset.toSource {
                root = ../.;
                fileset = nixpkgs.lib.fileset.unions [
                  # (a changed text or picture is no new program)
                  (nixpkgs.lib.fileset.difference ./. (
                    nixpkgs.lib.fileset.unions [
                      ./showcase
                      ./tools
                      ./test.sh
                      ./README.md
                      ./NOTES.md
                      ./PARITY.md
                    ]
                  ))
                  ../shared/kurashi-client
                  ../shared/kurashi-polkit
                ];
              };
              sourceRoot = "source/iced";
              cargoLock.lockFile = ./Cargo.lock;
              nativeBuildInputs = [
                pkgs.pkg-config
                pkgs.makeWrapper
                pkgs.mold
              ];
              buildInputs = linked pkgs;
              doCheck = false;
              postFixup = ''
                wrapProgram $out/bin/kurashi-iced \
                  --prefix LD_LIBRARY_PATH : ${nixpkgs.lib.makeLibraryPath (loaded pkgs)}
              '';
              meta.mainProgram = "kurashi-iced";
            };
      });

      devShells = each (pkgs: {
        default = pkgs.mkShell {
          packages = [
            (rust pkgs)
            pkgs.cargo-nextest
            pkgs.pkg-config
            pkgs.mold
          ]
          ++ linked pkgs;
          LD_LIBRARY_PATH = nixpkgs.lib.makeLibraryPath (loaded pkgs);
          CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
        };
      });
    };
}
