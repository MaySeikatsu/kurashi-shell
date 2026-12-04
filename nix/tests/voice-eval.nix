# Evaluation tests for the voice mod's Home-Manager options (W109, docs/ux/voice.md "Recognizer", "Keyboard and a11y"):
# off ships nothing; on ships whisper.cpp, piper, wtype, wl-clipboard and pipewire on kurashid's PATH and turns the mod
# on; `acceleration` picks the GPU build; `model.*` and `tts.voice` become the mod's settings; `keybinds` go to niri's
# binds file; firstPartyMods turns it on unless excepted; it needs programs.kurashi.enable. Nothing is built or activated.
#   timeout 3600 nix build --no-link --impure -f nix/tests/voice-eval.nix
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
  whisperStub = (bin "whisper-stub" "whisper-cli").overrideAttrs (_: { passthru.override = a: bin "whisper-${if a.vulkanSupport or false then "vulkan" else if a.cudaSupport or false then "cuda" else "cpu"}" "whisper-cli"; });
  piperStub = bin "piper-stub" "piper";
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
          programs.kurashi = kurashi // { voice = (kurashi.voice or { }) // { whisper.package = whisperStub; piper.package = piperStub; }; };
        };
    };

  off = hm { enable = true; };
  on = hm {
    enable = true;
    voice.enable = true;
  };
  vulkan = hm {
    enable = true;
    voice = {
      enable = true;
      acceleration = "vulkan";
    };
  };
  shipped = hm {
    enable = true;
    niri.binds.enable = true;
    voice = {
      enable = true;
      model = {
        name = "small";
        file = model;
      };
      tts.voice = "ja_JP-test-medium";
      keybinds.ask = null;
    };
  };
  all = hm {
    enable = true;
    firstPartyMods.enable = true;
  };
  allButVoice = hm {
    enable = true;
    firstPartyMods = {
      enable = true;
      except = [ "voice" ];
    };
  };
  noKurashi = hm { voice.enable = true; };
  model = pkgs.writeText "ggml-small.bin" "model";

  refused = c: !(builtins.tryEval (builtins.seq c.config.home.packages true)).success;
  names = c: map (p: p.name or "") c.config.home.packages;
  hasName = c: n: lib.elem n (names c);
  daemonExec = c: one c.config.systemd.user.services.kurashid.Service.ExecStart;
  mods = c: c.config.programs.kurashi.settings.mods or { loaded = [ ]; enabled = [ ]; };
  binds = c: c.config.programs.kurashi.niri.binds.keys;

  checks = [
    [ "off: no whisper, no piper" (!(hasName off "whisper-stub") && !(hasName off "piper-stub")) ]
    [ "off: kurashid runs the package directly" (daemonExec off == "${stub}/bin/kurashid") ]
    [ "off: the mod is not turned on" (!(lib.elem "voice" ((mods off).enabled or [ ]))) ]
    [ "on: whisper (CPU), piper, wtype, wl-clipboard, pipewire installed" (hasName on "whisper-cpu" && hasName on "piper-stub" && lib.any (lib.hasPrefix "wtype") (names on) && lib.any (lib.hasPrefix "wl-clipboard") (names on) && lib.any (lib.hasPrefix "pipewire") (names on)) ]
    [ "on: kurashid starts through the PATH wrapper" (daemonExec on != "${stub}/bin/kurashid") ]
    [ "on: the mod is loaded and on" (lib.elem "voice" (mods on).loaded && lib.elem "voice" (mods on).enabled) ]
    [ "on: no mod settings written" (!((mods on) ? voice)) ]
    [ "vulkan: the Vulkan build" (hasName vulkan "whisper-vulkan" && !(hasName vulkan "whisper-cpu")) ]
    [ "shipped: model, file and voice written" ((mods shipped).voice == { model = "small"; model_file = "${model}"; voice = "ja_JP-test-medium"; }) ]
    [ "shipped: the binds, ask left out" ((binds shipped)."Mod+Alt+Space" == "voice.dictate" && (binds shipped)."Mod+Alt+C" == "voice.command" && (binds shipped)."Mod+Alt+R" == "voice.record" && !((binds shipped) ? "Mod+Alt+A")) ]
    [ "firstPartyMods: voice on with its programs" (hasName all "whisper-cpu" && lib.elem "voice" (mods all).enabled) ]
    [ "firstPartyMods except voice: none of it" (!(hasName allButVoice "whisper-cpu") && !(lib.elem "voice" (mods allButVoice).enabled)) ]
    [ "voice needs programs.kurashi.enable" (refused noKurashi) ]
    [ "the valid configurations are accepted" (!(refused on) && !(refused off) && !(refused shipped) && !(refused vulkan)) ]
  ];
  failed = map (c: lib.head c) (lib.filter (c: !(lib.elemAt c 1)) checks);
in
assert lib.assertMsg (failed == [ ]) "voice-eval failed: ${lib.concatStringsSep ", " failed}";
pkgs.runCommand "kurashi-voice-eval"
  {
    managedShipped = shipped.config.xdg.configFile."kurashi/managed.toml".source;
    bindsShipped = shipped.config.xdg.configFile."niri/kurashi-binds.kdl".source;
    kurashidOn = daemonExec on;
  }
  ''
    grep -q 'enabled = .*"voice"' $managedShipped
    grep -q 'model = "small"' $managedShipped
    grep -q 'voice.dictate' $bindsShipped
    ! grep -q 'voice.ask' $bindsShipped
    grep -q 'whisper-cpu/bin' $kurashidOn
    grep -q 'piper-stub/bin' $kurashidOn
    touch $out
  ''
