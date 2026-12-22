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
        # A niri that casts windows when it is nested, for the sandbox and the preview: niri with tools/niri-nested/casts.patch,
        # and a `niri` that starts a PipeWire of the sandbox's own first (tools/niri-nested/niri.sh).
        niri-casts = pkgs.niri.overrideAttrs (old: {
          pname = "niri-casts";
          patches = (old.patches or [ ]) ++ [ ./tools/niri-nested/casts.patch ];
          doCheck = false;
          doInstallCheck = false;
        });
        niri-nested = pkgs.runCommand "niri-nested" { } ''
          mkdir -p $out/bin
          substitute ${./tools/niri-nested/niri.sh} $out/bin/niri --subst-var-by sh ${pkgs.runtimeShell} \
            --subst-var-by niri ${niri-casts}/bin/niri --subst-var-by pipewire ${./tools/pipewire.sh} \
            --subst-var-by path ${pkgs.lib.makeBinPath [ pkgs.pipewire pkgs.wireplumber pkgs.util-linux pkgs.coreutils ]}
          chmod +x $out/bin/niri
        '';
        default = host;
      });
    };
}
