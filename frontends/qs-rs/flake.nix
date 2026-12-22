{
  description = "Kurashi's frontend on qs-rs: the host, patched, and its launcher";

  # The same nixpkgs as the shell's flake.lock: qs-rs uses Qt's private headers, so it must meet the Qt it was built with.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/1d060086d60cb76a40cf37109f979d88a5bd6396";

  outputs = { self, nixpkgs }:
    let
      forAll = f: nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAll (pkgs: rec {
        qs-rs = pkgs.callPackage ./package.nix { };
        qmltermwidget = pkgs.callPackage ../../nix/qmltermwidget.nix { };
        host = pkgs.callPackage ./host.nix { inherit qs-rs qmltermwidget; };
        default = host;
      });
    };
}
