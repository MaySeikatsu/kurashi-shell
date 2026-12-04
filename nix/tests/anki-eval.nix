# Evaluation tests for the Anki mod's Home-Manager options (W101, docs/ux/anki.md "Running Anki"): off ships nothing (no
# Anki, the daemon unwrapped, the mod not turned on); on ships Anki with AnkiConnect and mpv in home.packages and on
# kurashid's PATH and turns the mod on; `anki.package` overrides Anki; `service.enable` adds the user service (hidden by
# default), sets the mod's `start` to `service`, and needs `anki.enable`. Nothing is built or activated.
#   timeout 3600 nix build --no-link --impure -f nix/tests/anki-eval.nix
let
  lock = (builtins.fromJSON (builtins.readFile ../../flake.lock)).nodes.nixpkgs.locked;
  nixpkgsSrc = builtins.fetchTree {
    type = "github";
    inherit (lock) owner repo rev narHash;
  };
  hmSrc = builtins.fetchTree {
    type = "github";
    owner = "nix-community";
    repo = "home-manager";
    rev = "aa23f720d022187228bc264f759aef6b80233bcf";
    narHash = "sha256-+lrD+sxc2RKUWXRBAcggn7uBCFeJgnV75jD/cz7gJRA=";
  };
  pkgs = import nixpkgsSrc { system = builtins.currentSystem; };
  inherit (pkgs) lib;
  system = pkgs.stdenv.hostPlatform.system;
  one = x: if lib.isList x then lib.concatStringsSep " " x else x;

  bin = name: exe: pkgs.runCommand name { } ''
    mkdir -p $out/bin
    touch $out/bin/${exe}
    chmod +x $out/bin/${exe}
  '';
  stub = pkgs.runCommand "kurashi-stub" { } ''
    mkdir -p $out/bin $out/share/kurashi/frontend
    touch $out/bin/kurashid $out/bin/kurashi $out/share/kurashi/frontend/shell.qml
    chmod +x $out/bin/kurashid $out/bin/kurashi
  '';
  ankiStub = bin "anki-stub" "anki";
  self.packages.${system} = {
    kurashi = stub;
    kurashi-webdock = bin "kurashi-webdock-stub" "qs-webengine";
    quickshell-terminal = bin "kurashi-terminal-stub" "qs-terminal";
    noren = bin "noren-stub" "noren";
  };

  hm =
    kurashi:
    import "${hmSrc}/modules" {
      inherit pkgs;
      check = false;
      configuration =
        { ... }:
        {
          imports = [ (import ../hm-module.nix self) ];
          home = {
            username = "tester";
            homeDirectory = "/home/tester";
            stateVersion = "24.11";
          };
          programs.kurashi = kurashi;
        };
    };

  off = hm { enable = true; };
  on = hm {
    enable = true;
    anki = {
      enable = true;
      package = ankiStub;
    };
  };
  default = hm {
    enable = true;
    anki.enable = true;
  };
  service = hm {
    enable = true;
    anki = {
      enable = true;
      package = ankiStub;
      service.enable = true;
    };
  };
  shown = hm {
    enable = true;
    anki = {
      enable = true;
      package = ankiStub;
      service = {
        enable = true;
        hidden = false;
      };
    };
  };
  serviceAlone = hm {
    enable = true;
    anki.service.enable = true;
  };
  noKurashi = hm { anki.enable = true; };

  refused = c: !(builtins.tryEval (builtins.seq c.config.home.packages true)).success;
  has = c: p: lib.elem p.outPath (map (x: x.outPath) c.config.home.packages);
  daemonExec = c: one c.config.systemd.user.services.kurashid.Service.ExecStart;
  units = c: c.config.systemd.user.services;
  defaultAnki = lib.findFirst (p: lib.hasInfix "anki" (p.name or "")) null default.config.home.packages;

  checks = [
    [ "off: no Anki" (!(lib.any (p: lib.hasInfix "anki" (p.name or "")) off.config.home.packages)) ]
    [ "off: kurashid runs the package directly" (daemonExec off == "${stub}/bin/kurashid") ]
    [ "off: no service" (!(units off ? kurashi-anki)) ]
    [ "on: Anki and mpv are installed" (has on ankiStub && has on pkgs.mpv) ]
    [ "on: kurashid starts through the PATH wrapper" (daemonExec on != "${stub}/bin/kurashid") ]
    [ "on: no service without service.enable" (!(units on ? kurashi-anki)) ]
    [ "default: Anki with AnkiConnect" (defaultAnki != null && lib.hasInfix "with-addons" defaultAnki.name) ]
    [ "service: the unit runs the package's anki" (lib.hasPrefix "${ankiStub}/bin/anki" (one (units service).kurashi-anki.Service.ExecStart)) ]
    [ "service: hidden by default" (lib.elem "QT_QPA_PLATFORM=offscreen" (units service).kurashi-anki.Service.Environment) ]
    [ "service: shown when asked" ((units shown).kurashi-anki.Service.Environment == [ ]) ]
    [ "service needs anki.enable" (refused serviceAlone) ]
    [ "anki needs programs.kurashi.enable" (refused noKurashi) ]
    [ "the valid configurations are accepted" (!(refused on) && !(refused off) && !(refused service) && !(refused default)) ]
  ];
  failed = map (c: lib.head c) (lib.filter (c: !(lib.elemAt c 1)) checks);
in
assert lib.assertMsg (failed == [ ]) "anki-eval failed: ${lib.concatStringsSep ", " failed}";
pkgs.runCommand "kurashi-anki-eval"
  {
    managedOn = on.config.xdg.configFile."kurashi/managed.toml".source;
    managedService = service.config.xdg.configFile."kurashi/managed.toml".source;
    managedOff = off.config.xdg.configFile."kurashi/managed.toml".source or "/dev/null";
    kurashidOn = daemonExec on;
  }
  ''
    grep -q 'loaded = .*"anki"' $managedOn
    grep -q 'enabled = .*"anki"' $managedOn
    ! grep -q '"anki"' $managedOff
    ! grep -q 'start = "service"' $managedOn
    grep -q 'start = "service"' $managedService
    grep -q '${ankiStub}/bin' $kurashidOn
    grep -q '${pkgs.mpv}/bin' $kurashidOn
    touch $out
  ''
