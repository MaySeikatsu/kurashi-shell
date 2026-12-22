{
  description = "Kurashi's shell in pleamar (W120.3)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # v0.8.16, the commit that was reviewed (docs/tasks/W120-frontends.md). Another one is reviewed first.
    pleamar-src = {
      url = "github:k4ditano/pleamar/12142614a58d1bb77b96d7ffc96a7b5a6a01be51";
      flake = false;
    };
  };

  outputs =
    { nixpkgs, pleamar-src, ... }:
    let
      each =
        f:
        nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = each (pkgs: rec {
        pleamar = pkgs.callPackage ./nix/pleamar.nix { src = pleamar-src; };
        icons = pkgs.callPackage ./nix/icons.nix { };
        default = pkgs.callPackage ./nix/shell.nix { inherit pleamar icons; };
      });

      devShells = each (pkgs: {
        default = pkgs.mkShell {
          packages = [
            pkgs.cargo
            pkgs.rustc
            pkgs.clippy
            pkgs.rustfmt
            pkgs.cargo-nextest
          ];
        };
      });
    };
}
