self:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.kurashi;
  # The bundled mods (`mods/<id>/`), for `firstPartyMods`.
  bundledMods = lib.attrNames (lib.filterAttrs (_: t: t == "directory") (builtins.readDir ../mods));
  firstParty = lib.filter (id: !(lib.elem id cfg.firstPartyMods.except)) bundledMods;
  wantsMod = id: cfg.firstPartyMods.enable && lib.elem id firstParty;
  wd = cfg.webdock;
  term = cfg.terminal;
  ses = cfg.sessions;
  anki = cfg.anki;
  voice = cfg.voice;
  toml = pkgs.formats.toml { };
  envList = lib.mapAttrsToList (k: v: "${k}=${v}") cfg.extraEnvironment;
  exportsTo = app: cfg.themeExport.includes && lib.elem app cfg.themeExport.apps;

  # Defaults of niri.binds.keys (niri key name -> kurashi action id, see docs/niri-binds.kdl).
  niriDefaultKeys = {
    "Mod+Space" = "launcher.toggle";
    "Mod+N" = "notifications.center";
    # K54: the sidebars (an action with arguments: the id, a space, the JSON).
    "Mod+Shift+N" = ''sidebar.toggle {"side":"right"}'';
    "Mod+A" = ''sidebar.toggle {"side":"left"}'';
    "Mod+Shift+E" = "session.menu";
    "Super+Alt+L" = "session.lock";
    "XF86AudioRaiseVolume" = "audio.volume.up";
    "XF86AudioLowerVolume" = "audio.volume.down";
    "XF86AudioMute" = "audio.mute.toggle";
    "XF86MonBrightnessUp" = "brightness.up";
    "XF86MonBrightnessDown" = "brightness.down";
  };
  # The only binds that repeat while held. Niri repeats by default, so every other bind gets
  # repeat=false: a toggle or a menu would otherwise flip on each repeat.
  niriRepeating = [ "audio.volume.up" "audio.volume.down" "brightness.up" "brightness.down" ];
  niriBindProps =
    action:
    # Session menu and lock stay reachable while a VM or remote desktop inhibits shortcuts.
    lib.optional (lib.hasPrefix "session." action) "allow-inhibiting=false"
    # Media keys work while locked, as niri's own volume keys do.
    ++ lib.optional (lib.hasPrefix "audio." action || lib.hasPrefix "brightness." action) "allow-when-locked=true"
    ++ lib.optional (!(lib.elem action niriRepeating)) "repeat=false";
  # An entry is an action id, or the id, a space and its JSON arguments (`sidebar.toggle {"side":"left"}`).
  niriBindLine =
    key: entry:
    let
      parts = builtins.match "([^ ]+) (.+)" entry;
      action = if parts == null then entry else builtins.elemAt parts 0;
      args = lib.optional (parts != null) (builtins.elemAt parts 1);
      quote = s: "\"${lib.escape [ "\\" "\"" ] s}\"";
      lhs = lib.concatStringsSep " " ([ key ] ++ niriBindProps action);
    in
    "    ${lhs} { spawn ${lib.concatMapStringsSep " " quote ([ "${cfg.package}/bin/kurashi" "act" action ] ++ args)}; }";

  # The web dock's settings are the mod's own keys (K38, K40; mods/webdock/mod.toml), written as `mods.webdock.<key>`
  # into the Nix layer. A null option writes nothing and leaves the mod's default in place.
  webdockSettingKeys = [
    "default_view" "width" "large" "edge" "unload_after" "max_loaded" "hover" "hover_takes_page" "reopen_last"
    "pinned" "reserve" "indicator" "strip" "new_tabs" "card_size" "search" "bar_site" "bar_playing"
  ];
  webdockSetting = type: description: lib.mkOption {
    type = lib.types.nullOr type;
    default = null;
    inherit description;
  };
  webdockPinToml = pin: lib.filterAttrs (_: v: v != null) { inherit (pin) id title target view profile icon background; };
  webdockToml =
    lib.filterAttrs (_: v: v != null) (lib.genAttrs webdockSettingKeys (key: wd.${key}))
    // lib.optionalAttrs (wd.pins != [ ]) { pins = map webdockPinToml wd.pins; };

  # kurashid starts the web host and opens links by name (K38: `exec:qs-webengine` and `exec:xdg-open` are looked up
  # in its PATH, which a user manager may not carry). With the dock on, the daemon's PATH starts with the dock
  # package's commands, by store path, as the other units name their tools (KURASHI_QS).
  # W83: the terminal's host (`exec:qs-terminal`) likewise.
  # W86: the sessions' noren and the tools it runs (zellij, zoxide, fzf, git, eza) likewise, only with the option on.
  sessionPackages = [ ses.package ] ++ (with pkgs; [ zellij zoxide fzf git eza ]);
  # W101: Anki with AnkiConnect (the mod starts it by name, `exec:anki`) and mpv for a card's sounds, only with the option on.
  ankiPackages = [ anki.package pkgs.mpv ];
  # W109: the voice mod runs its programs by name, one per turn: whisper.cpp (`whisper-cli`), piper, wtype, wl-copy and
  # pipewire's pw-record and pw-cat. The GPU build of whisper is the user's Nix's choice; the shell never knows.
  whisperPackage = voice.whisper.package.override (
    {
      none = { };
      vulkan = { vulkanSupport = true; };
      cuda = { cudaSupport = true; };
      rocm = { rocmSupport = true; };
    }.${voice.acceleration}
  );
  voicePackages = [ whisperPackage voice.piper.package ] ++ (with pkgs; [ wtype wl-clipboard pipewire ]);
  voiceBinds = {
    dictate = "voice.dictate";
    command = "voice.command";
    ask = "voice.ask";
    record = "voice.record";
  };
  hostPackages = lib.optional wd.enable wd.package ++ lib.optional term.enable term.package
    ++ lib.optionals ses.enable sessionPackages ++ lib.optionals anki.enable ankiPackages
    ++ lib.optionals voice.enable voicePackages;
  daemonPackage =
    if hostPackages != [ ] then
      pkgs.runCommand "kurashid-hosts" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
        mkdir -p $out/bin
        makeWrapper ${cfg.package}/bin/kurashid $out/bin/kurashid --prefix PATH : ${lib.makeBinPath hostPackages}
      ''
    else
      cfg.package;
in
{
  options.programs.kurashi = {
    enable = lib.mkEnableOption "Kurashi-shell";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi;
      description = "Kurashi package (daemon + CLI + frontend data).";
    };

    fonts = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ (pkgs.callPackage ./icon-font.nix { }) (pkgs.callPackage ./w95fa.nix { }) (pkgs.callPackage ./selawik.nix { }) (pkgs.callPackage ./handwriting-fonts.nix { }) (pkgs.callPackage ./wine-tahoma.nix { }) (pkgs.callPackage ./misaki.nix { }) ] ++ (with pkgs; [ material-symbols nunito inter jetbrains-mono monaspace noto-fonts noto-fonts-cjk-sans noto-fonts-cjk-serif quicksand comic-neue cinzel eb-garamond cormorant roboto dejavu_fonts fira-sans libre-franklin biz-ud-gothic open-dyslexic (google-fonts.override { fonts = [ "Kalam" "KleeOne" "PressStart2P" "MPLUS1p" "DotGothic16" "RobotoFlex" ]; }) ]);
      defaultText = lib.literalExpression "[ (pkgs.callPackage ./icon-font.nix { }) (pkgs.callPackage ./w95fa.nix { }) (pkgs.callPackage ./selawik.nix { }) (pkgs.callPackage ./handwriting-fonts.nix { }) (pkgs.callPackage ./wine-tahoma.nix { }) (pkgs.callPackage ./misaki.nix { }) ] ++ (with pkgs; [ material-symbols nunito inter jetbrains-mono monaspace noto-fonts noto-fonts-cjk-sans noto-fonts-cjk-serif quicksand comic-neue cinzel eb-garamond cormorant roboto dejavu_fonts fira-sans libre-franklin biz-ud-gothic open-dyslexic (google-fonts.override { fonts = [ \"Kalam\" \"KleeOne\" \"PressStart2P\" \"MPLUS1p\" \"DotGothic16\" \"RobotoFlex\" ]; }) ])";
      description = ''
        Fonts the shell draws with: its icon subset (nix/icon-font.nix, W41: the names the shell draws, also installed by
        the package), and Material Symbols (Rounded, and Sharp for line chrome) for the names the subset lacks (without
        either, components fall back to text glyphs), the looks' families (K42, K45, K53: Nunito for `sekai`, Inter for
        `glass`, JetBrains Mono for `terminal`, Noto Serif for `washi`; W25: Quicksand and Comic Neue for `kawaii`, Cinzel
        for `hallownest`, EB Garamond for `souls`, Roboto for `material`; K60: Kalam and Klee One for `kami`) and Noto CJK
        (sans and serif) for Japanese. K80 (W53.0a, docs/ux/styles.md "Fonts"): the styles' free stand-ins, every one
        OFL or free — DejaVu Sans (Lucida Grande), Fira Sans (Trebuchet MS), Libre Franklin (XP's start), BIZ UDPGothic
        (Japanese UI), Press Start 2P (16-bit pixel type) and M PLUS 1p (thin Japanese). The vendors' own families
        (Segoe, Tahoma, MS Sans Serif, SF, Lucida Grande) are never bundled and win when you have them; the stand-ins
        nixpkgs lacks come from this flake where their licence allows (W95FA, OFL: nix/w95fa.nix, W53.1; Selawik, OFL: nix/selawik.nix, and Wine's Tahoma, LGPL:
        nix/wine-tahoma.nix, W53.2; Misaki, free to use and redistribute: nix/misaki.nix, W53.5, the 8x8 Japanese pixel
        faces); W53.6: Cormorant Garamond (OFL; Garamond for `souls`, Perpetua for `hallownest`) and DotGothic16 (OFL,
        Latin and Japanese; the pixel face of `kawaii`); PixelMplus still falls back along each look's chain.
        Session 26: OpenDyslexic (OFL), a reading face many with dyslexia like, for the font family and the mix.
        Installed with fontconfig enabled; set to [ ] to manage fonts yourself.
      '';
    };

    tools = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = with pkgs; [ wlsunset wf-recorder cava ];
      defaultText = lib.literalExpression "with pkgs; [ wlsunset wf-recorder cava ]";
      description = ''
        Programs kurashid runs (K47), installed with the user's packages (NixOS puts the per-user profile on the
        user manager's PATH): wlsunset for night light, wf-recorder for the screen recorder, cava for the media level bars
        (K48; it runs only while a media view with bars is on screen, and without it the bars are a still mark). gpu-screen-recorder is preferred when it is installed (it needs the NixOS module's
        {option}`programs.kurashi.gpuScreenRecorder.enable` for its capability wrapper). Without a program, the
        quick settings tile says why instead of acting. Idle (dim, lock, screens off, suspend) is the daemon's own:
        no swayidle or hypridle is needed — turn those off, or set `idle.enabled = false`.
      '';
    };

    clipboardHistory = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Keep a clipboard history with cliphist (Home-Manager's services.cliphist), which the launcher shows after `;`.";
    };

    themeExport = {
      apps = lib.mkOption {
        type = lib.types.listOf (lib.types.enum [ "gtk3" "gtk4" "qt" "qt5" "kde" "foot" "kitty" "alacritty" "ghostty" "niri" "gsettings" ]);
        default = [ ];
        example = [ "gtk3" "gtk4" "foot" "gsettings" ];
        description = ''
          Apps that follow the shell (K49, `theme.export`): kurashid writes their colour files, and the icon theme and fonts
          their templates name, whenever the theme changes (templates/README.md lists them). `gsettings` is the one target
          that writes the desktop's settings instead of a file: the colour scheme, the font and the icon theme of
          `org.gnome.desktop.interface`, only where they differ, for GNOME, GTK 4 and libadwaita apps. It adds `gsettings`
          to the PATH. Set as a Nix value of `theme.export`.
        '';
      };
      includes = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = ''
          Add the line each app needs to read its colour file, through that app's own Home-Manager module when it is
          enabled here (gtk, foot, kitty, alacritty, ghostty). niri needs `include "kurashi.kdl"` after your own layout,
          window-rule and animations blocks; Qt (qt6ct/qt5ct) and KDE (kdeglobals) need their lines by hand. Settings shows
          each line. This module does not write qt6ct.conf or kdeglobals, so their icon theme and font stay yours.
        '';
      };
    };

    settings = lib.mkOption {
      inherit (toml) type;
      default = { };
      example = lib.literalExpression ''{ theme.colors.palette = "wa-iro"; edges.top.bar = false; edges.bottom.bar = true; }'';
      description = ''
        Declarative settings, written to {file}`~/.config/kurashi/managed.toml`.
        They form the `nix` provenance layer (K15): above schema defaults, below theme
        recipes, profiles and live user changes — Settings shows "set by Home-Manager".
        The live user file {file}`config.toml` stays writable by the daemon.
      '';
    };

    palettes = lib.mkOption {
      type = lib.types.attrsOf toml.type;
      default = { };
      example = lib.literalExpression ''
        {
          ume = {
            label = "Ume";
            dark = { surface = "#231a1e"; on_surface = "#f2e4e8"; accent = "#e88aa6";
                     secondary = "#8fb3d9"; tertiary = "#b6d38f"; warning = "#e8b36a"; };
          };
        }
      '';
      description = ''
        Your own palettes (I453), each written to {file}`~/.config/kurashi/palettes/<name>.toml` in the
        bundled palettes' format (`label`, `[dark]` and/or `[light]` roles, optional `[dark.terminal]`).
        They are listed under "Your own" in Settings › Appearance › Colours beside the palettes made there;
        Settings shows these as read-only (the files are links into the store). Pick one with
        `settings.theme.colors.palette = "<name>"`. Names are file names: a–z, 0–9 and -.
      '';
    };

    enforce = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Treat {option}`settings` as forced values (`forced:nix`): they win over profiles and
        user changes, and Settings shows those controls as locked with the reason.
      '';
    };

    extraEnvironment = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = { };
      example = { RUST_LOG = "kurashid=debug"; };
      description = ''
        Extra environment variables for both services. `KURASHI_DATA_DIR` is deliberately not
        set: the package's wrappers point the binaries at its own data (nix/package.nix, I291).
      '';
    };

    frontend = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Run the Quickshell frontend as a systemd user service next to kurashid.";
      };
      package = lib.mkPackageOption pkgs "quickshell" { };
      shell = lib.mkOption {
        type = lib.types.enum [ "desktop" "mobile" ];
        default = "desktop";
        description = ''
          Which shell runs on the daemon: the desktop one, or the experimental one for phones and handhelds with one or two
          screens (docs/ux/mobile.md). For the mobile shell set `theme.density = "airy"` and `dock.enabled = true` in
          `programs.kurashi.settings`: its favourites are `dock.pinned`.
        '';
      };
    };

    systemd.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Run kurashid (and the frontend) as systemd user services bound to the graphical session.";
    };

    niri.binds = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = ''
          Write {file}`~/.config/niri/kurashi-binds.kdl`, a `binds` block for the keys of
          {option}`programs.kurashi.niri.binds.keys`. niri reads it once its config includes it
          (`include "kurashi-binds.kdl"`, niri 25.11 or later). Put the include after your own
          `binds {}` block: later binds override earlier ones. On older niri, paste the `binds`
          block into your config instead. Nothing is written while this is off.

          The daemon can write the same file from the `keys.*` settings instead (K64), so the shortcuts can be
          changed in Settings → Keys with a shortcut recorder. To move there: set this option to `false` (Home-Manager
          then removes its link) and turn writing on — in Settings, or declaratively with
          `programs.kurashi.settings.keys.write = true` (and `programs.kurashi.settings.keys.<action>` for combos other
          than the defaults; the include line stays the same). There is no silent overlap: while this option is on,
          the file is Home-Manager's store link, which kurashid never overwrites — Settings says so and names this
          option — and setting both gives an evaluation warning.
        '';
      };

      keys = lib.mkOption {
        type = lib.types.attrsOf (lib.types.nullOr (lib.types.strMatching "[a-z0-9._-]+( [{].*[}])?"));
        default = { };
        example = lib.literalExpression ''{ "Mod+L" = "session.lock"; XF86AudioMute = null; }'';
        description = ''
          niri key name to kurashi action id (the argument of `kurashi act`), optionally followed by a
          space and the action's JSON arguments. Entries add to the defaults and override them for the
          same key; `null` removes a default. The defaults:
          `Mod+Space` launcher.toggle, `Mod+N` notifications.center, `Mod+Shift+N` and `Mod+A`
          `sidebar.toggle {"side":"right"}` and `{"side":"left"}`, `Mod+Shift+E` session.menu,
          `Super+Alt+L` session.lock, `XF86AudioRaiseVolume` and `XF86AudioLowerVolume`
          audio.volume.up and audio.volume.down, `XF86AudioMute` audio.mute.toggle,
          `XF86MonBrightnessUp` and `XF86MonBrightnessDown` brightness.up and brightness.down.
          The niri defaults for the same keys are replaced (see docs/niri-binds.kdl).
          The web dock adds its own key, {option}`programs.kurashi.webdock.keybind`.
        '';
      };
    };

    # Every first-party mod on at once (session 37, the user): the bundled mods' ids are read from the source tree, so a
    # new mod is on with the next update without a line here. The mods with options of their own (the terminal, Anki,
    # voice, the sessions, the web dock) get those switched on too, by default: each can still be set to false.
    firstPartyMods = {
      enable = lib.mkEnableOption "every first-party mod, loaded and on, and the options of the mods that need a package";
      except = lib.mkOption {
        type = lib.types.listOf lib.types.str;
        default = [ ];
        example = [ "easter-eggs" "webdock" ];
        description = "Bundled mods left out (their ids, the folder names under `mods/`).";
      };
    };

    terminal = {
      enable = lib.mkEnableOption "the terminal (W83, docs/ux/terminal.md): its host package (`qs-terminal`) and the mod turned on; its settings are the mod's own keys (`programs.kurashi.settings.mods.terminal`)";

      package = lib.mkOption {
        type = lib.types.package;
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.quickshell-terminal;
        description = ''
          The terminal's host: `qs-terminal` (Quickshell with QMLTermWidget). Installed only while
          {option}`programs.kurashi.terminal.enable` is set.
        '';
      };

      keybind = lib.mkOption {
        type = lib.types.nullOr (lib.types.strMatching "[A-Za-z0-9_+-]+");
        default = "Mod+Grave";
        description = ''
          Niri key that drops the terminal out or puts it away on the focused output (`terminal.toggle`, run through
          `kurashi act`; Yakuake's F12 without taking F12). Written only while
          {option}`programs.kurashi.niri.binds.enable` is set. `null` adds no bind.
        '';
      };
    };

    voice = {
      enable = lib.mkEnableOption ''
        the voice mod (W109, docs/ux/voice.md): whisper.cpp, piper, wtype, wl-clipboard and pipewire's tools on the daemon's
        PATH, and the mod `voice` turned on. Speech is recognised on this machine; a model is downloaded only after you say
        yes in the mod's Setup (or shipped by {option}`programs.kurashi.voice.model.file`); its other settings are the mod's
        own keys (`programs.kurashi.settings.mods.voice`)'';

      acceleration = lib.mkOption {
        type = lib.types.enum [ "none" "vulkan" "cuda" "rocm" ];
        default = "none";
        description = ''
          The whisper.cpp build: on the CPU, or on the GPU through Vulkan, CUDA or ROCm (the package's `vulkanSupport`,
          `cudaSupport`, `rocmSupport`). CUDA and ROCm build from source unless a binary cache has them.
        '';
      };

      whisper.package = lib.mkPackageOption pkgs "whisper-cpp" { };
      piper.package = lib.mkPackageOption pkgs "piper-tts" { };

      model = {
        name = lib.mkOption {
          type = lib.types.nullOr (lib.types.enum [
            "tiny" "tiny.en" "base" "base.en" "small" "small.en" "medium" "large-v3-turbo-q5_0" "large-v3-turbo"
          ]);
          default = null;
          description = "The recognizer's model (`mods.voice.model`). `null` leaves the mod's default (base) and Settings in charge.";
        };
        file = lib.mkOption {
          type = lib.types.nullOr lib.types.path;
          default = null;
          example = lib.literalExpression ''
            pkgs.fetchurl {
              url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
              hash = "sha256-…";
            }'';
          description = "A ggml model file Nix ships (`mods.voice.model_file`): then nothing is downloaded.";
        };
      };

      tts.voice = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "ja_JP-test-medium";
        description = ''
          The Piper voice for spoken replies (`mods.voice.voice`): a name from rhasspy/piper-voices (downloaded with
          consent), or the absolute path of an `.onnx` whose `.onnx.json` lies next to it (e.g. a store path inside a
          package). `null` leaves the mod's default.
        '';
      };

      keybinds = lib.mapAttrs (
        what: action:
        lib.mkOption {
          type = lib.types.nullOr (lib.types.strMatching "[A-Za-z0-9_+-]+");
          default = { dictate = "Mod+Alt+Space"; command = "Mod+Alt+C"; ask = "Mod+Alt+A"; record = "Mod+Alt+R"; }.${what};
          description = ''
            Niri key for `${action}` (a toggle: niri has no key release). Written only while
            {option}`programs.kurashi.niri.binds.enable` is set. `null` adds no bind.
          '';
        }
      ) voiceBinds;
    };

    anki = {
      enable = lib.mkEnableOption ''
        the Anki mod (W101, docs/ux/anki.md): Anki with the AnkiConnect add-on and mpv (a card's sounds) on the daemon's
        PATH and in home.packages, and the mod `anki` turned on. The mod starts Anki when a review, an add or a sync needs it
        (hidden by default) and closes the one it started; its settings are the mod's own keys
        (`programs.kurashi.settings.mods.anki`)'';

      package = lib.mkOption {
        type = lib.types.package;
        default = pkgs.anki.withAddons [ pkgs.ankiAddons.anki-connect ];
        defaultText = lib.literalExpression "pkgs.anki.withAddons [ pkgs.ankiAddons.anki-connect ]";
        description = ''
          Anki with AnkiConnect (add-on 2055492159). Another build works if its `bin/anki` has AnkiConnect, e.g.
          `pkgs.anki.withAddons [ (pkgs.ankiAddons.anki-connect.withConfig { config.apiKey = "…"; }) ]`.
        '';
      };

      service = {
        enable = lib.mkEnableOption ''
          Anki kept running for the whole session as a systemd user service (`kurashi-anki`), so AnkiConnect always
          answers and Anki syncs on its own when the session ends. Sets the mod's `start` to `service`: the mod then never
          starts or closes Anki'';

        hidden = lib.mkOption {
          type = lib.types.bool;
          default = true;
          description = ''
            Run the service's Anki on no screen (`QT_QPA_PLATFORM=offscreen`). A hidden Anki cannot ask anything, and
            it waits for ever where it would ask (checked with Anki 26.09): its very first start (the language), a
            profile to choose, a full sync's direction. Start Anki once on a screen first — by hand, or with this false —
            to choose the language and log in to AnkiWeb. While it runs, Anki started by hand only hands over to it (one
            Anki per user) and shows no window: stop the service to open Anki's own window.
          '';
        };
      };
    };

    sessions = {
      enable = lib.mkEnableOption ''
        work sessions (W86, docs/ux/sessions.md): noren (the zellij session manager) with zellij, zoxide, fzf, git and
        eza on the daemon's PATH and in home.packages, and the mod `sessions` turned on. Off by default: nothing of it
        is installed without this option. Its settings are the mod's own keys (`programs.kurashi.settings.mods.sessions`)'';

      package = lib.mkOption {
        type = lib.types.package;
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.noren;
        defaultText = lib.literalExpression "kurashi.packages.\${system}.noren";
        description = ''
          The noren package (github:MaySeikatsu/noren, its `noren` binary). Installed only while
          {option}`programs.kurashi.sessions.enable` is set.
        '';
      };
    };

    webdock = {
      enable = lib.mkEnableOption "the web dock (K38): its host package, the mod turned on, and the pins and settings below";

      package = lib.mkOption {
        type = lib.types.package;
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.kurashi-webdock;
        description = ''
          The web dock's package: `qs-webengine` (the patched Quickshell with QtWebEngine, K39) and `xdg-open`.
          It is installed only while {option}`programs.kurashi.webdock.enable` is set, so the base closure
          stays free of QtWebEngine.
        '';
      };

      pins = lib.mkOption {
        type = lib.types.listOf (lib.types.submodule {
          options = {
            id = lib.mkOption {
              type = lib.types.strMatching "[a-z0-9-]{1,32}";
              description = "Slug, unique among the pins.";
            };
            title = lib.mkOption {
              type = lib.types.str;
              description = "The pin's name in the dock.";
            };
            target = lib.mkOption {
              type = lib.types.strMatching "(https?|file)://.+|mod:.+";
              description = "A site (`https://`, `http://` or `file://`), or a view of a mod (`mod:<id>:<panel>`).";
            };
            view = webdockSetting (lib.types.enum [ "default" "mobile" "desktop" ]) "The site's view; `default` (or null) takes {option}`programs.kurashi.webdock.default_view`.";
            profile = webdockSetting lib.types.str "The storage profile: pins with one profile share its logins and view; null takes the pin's id.";
            icon = webdockSetting lib.types.str "The pin's icon; null leaves it empty (the site's favicon, else a letter tile).";
            background = webdockSetting lib.types.bool "Keep the site running in the background: never frozen while loaded, never unloaded by the dock's own rules (a player that goes on playing; it costs memory and CPU all day). Mod default: false.";
          };
        });
        default = [ ];
        example = lib.literalExpression ''
          [
            { id = "news"; title = "News"; target = "https://example.org/news"; view = "mobile"; }
            { id = "sysmon"; title = "System"; target = "mod:sysmon:panel"; }
          ]
        '';
        description = ''
          The pins, in order (the mod's `pins` records, K38). Settings shows them as set by Home-Manager;
          {option}`programs.kurashi.enforce` makes them forced. Ids must be unique.
        '';
      };

      keybind = lib.mkOption {
        type = lib.types.nullOr (lib.types.strMatching "[A-Za-z0-9_+-]+");
        default = "Mod+B";
        description = ''
          Niri key that toggles the dock (`webdock.toggle`, run through `kurashi act`). It is one of the
          {option}`programs.kurashi.niri.binds.keys`, so it is written only while
          {option}`programs.kurashi.niri.binds.enable` is set. `null` adds no bind.
        '';
      };

      default_view = webdockSetting (lib.types.enum [ "mobile" "desktop" ]) "The view of a pin that says `default`: mobile (phone width, mobile user agent) or desktop (mod default: mobile).";
      width = webdockSetting (lib.types.ints.between 360 720) "Phone width in pixels (mod default: 412).";
      card_size = webdockSetting (lib.types.enum [ "dock" "phone" "tablet" "wide" ]) "The page's size in the bar module's card, one for all pins: `dock` is the edge card's size (`width` wide, twice that tall), the others a phone's, a tablet's or a small laptop's screen (mod default: dock).";
      large = webdockSetting (lib.types.ints.between 50 95) "The large size, as a percentage of the output's width (mod default: 90).";
      edge = webdockSetting (lib.types.enum [ "right" "left" "top" "bottom" ]) "The screen edge the dock sits at (mod default: right).";
      unload_after = webdockSetting (lib.types.ints.between 0 1440) "Minutes without a shown site before the web engine stops; 0 keeps it running while the dock is on (mod default: 60).";
      max_loaded = webdockSetting (lib.types.ints.between 1 12) "Sites kept loaded at once, the shown one included (mod default: 4).";
      hover = webdockSetting lib.types.bool "Reveal the dock when the pointer rests on its edge; off, only the keybind and the bar button show it (mod default: true).";
      search = webdockSetting lib.types.str "Where a word typed into the address field is looked up; `{q}` stands for the words (mod default: DuckDuckGo).";
      bar_site = webdockSetting lib.types.bool "The bar module shows the open site's image beside its icon (mod default: false).";
      bar_playing = webdockSetting lib.types.bool "While a site plays sound, the bar module shows its image and the page's title (mod default: false).";
      hover_takes_page = webdockSetting lib.types.bool "A hover reveal of the edge dock takes a pin's page from the bar's card or the sidebar; off, only a click, the dock's key or Show here moves it (mod default: true).";
      reopen_last = webdockSetting lib.types.bool "A reveal opens the page that was open; clicking its icon puts it away (mod default: true).";
      pinned = webdockSetting lib.types.bool "The strip stays while the pointer is elsewhere (mod default: false).";
      reserve = webdockSetting lib.types.bool "Windows make room for the strip while the dock is kept open; the page card always floats over them (mod default: false).";
      indicator = webdockSetting lib.types.bool "The edge indicator, drawn while the dock is hidden (mod default: true).";
      strip = webdockSetting (lib.types.ints.between 40 64) "Width of the icon strip in pixels (mod default: 56).";
      new_tabs = webdockSetting (lib.types.enum [ "dock" "browser" ]) "Links that open a new tab: into the dock (the link replaces the page, Back returns), or into the default browser (mod default: dock).";
    };
  };

  config = lib.mkMerge [
    (lib.mkIf (cfg.enable && cfg.firstPartyMods.enable) {
      programs.kurashi.settings.mods = {
        loaded = firstParty;
        enabled = firstParty;
      };
      programs.kurashi.terminal.enable = lib.mkDefault (wantsMod "terminal");
      programs.kurashi.anki.enable = lib.mkDefault (wantsMod "anki");
      programs.kurashi.voice.enable = lib.mkDefault (wantsMod "voice");
      programs.kurashi.sessions.enable = lib.mkDefault (wantsMod "sessions");
      programs.kurashi.webdock.enable = lib.mkDefault (wantsMod "webdock");
    })

    # I453: the user's palettes, one file each; the daemon lists them under "Your own" (read-only: links).
    (lib.mkIf (cfg.enable && cfg.palettes != { }) {
      xdg.configFile = lib.mapAttrs' (
        name: palette:
        lib.nameValuePair "kurashi/palettes/${name}.toml" {
          source = toml.generate "kurashi-palette-${name}.toml" ({ category = "custom"; } // palette // { inherit name; });
        }
      ) cfg.palettes;
    })
    (lib.mkIf cfg.enable {
      # wl-copy: the launcher copies a calculation (K42 session).
      # The gsettings theme target runs `gsettings` from the daemon's PATH (glib's bin output holds it, K49).
      home.packages = [ cfg.package pkgs.wl-clipboard ] ++ cfg.fonts ++ cfg.tools
        ++ lib.optional (lib.elem "gsettings" cfg.themeExport.apps) (lib.getBin pkgs.glib);
      fonts.fontconfig.enable = lib.mkIf (cfg.fonts != [ ]) (lib.mkDefault true);
      services.cliphist.enable = lib.mkIf cfg.clipboardHistory (lib.mkDefault true);

      # Defaults as entries with mkDefault: a user entry for the same key wins, the others merge in.
      programs.kurashi.niri.binds.keys = lib.mapAttrs (_: lib.mkDefault) niriDefaultKeys;

      # K64: the daemon writes the same file from keys.* when keys.write is on; Home-Manager's link wins (kurashid never
      # overwrites it), so asking for both is said here rather than left to surprise.
      warnings = lib.optional (cfg.niri.binds.enable && ((cfg.settings.keys or { }).write or false) == true) ''
        programs.kurashi.niri.binds.enable and programs.kurashi.settings.keys.write are both set: Home-Manager writes
        niri/kurashi-binds.kdl, so kurashid leaves it alone and the keys.* settings have no effect. Turn
        niri.binds.enable off to edit the shortcuts in Settings → Keys.
      '';

      assertions = [
        {
          assertion = lib.all (key: builtins.match "[A-Za-z0-9_+-]+" key != null) (lib.attrNames cfg.niri.binds.keys);
          message = "programs.kurashi.niri.binds.keys: niri key names may use letters, digits, _, + and - only.";
        }
        {
          # The daemon's own rule for a user palette's name (kurashi_theme::palette::check_name).
          assertion = lib.all (name: builtins.match "[a-z0-9][a-z0-9-]{0,47}" name != null) (lib.attrNames cfg.palettes);
          message = "programs.kurashi.palettes: names are file names of a–z, 0–9 and - (at most 48), starting with a letter or digit.";
        }
      ];

      # `settings` may be empty while `enforce` is set; the file is still written then so the
      # flag is never silently dropped.
      xdg.configFile."kurashi/managed.toml" = lib.mkIf (cfg.settings != { } || cfg.enforce) {
        source = toml.generate "kurashi-managed.toml" (cfg.settings // { _managed.enforce = cfg.enforce; });
      };

      # niri reads this only when its config includes it (see programs.kurashi.niri.binds.enable).
      xdg.configFile."niri/kurashi-binds.kdl" = lib.mkIf cfg.niri.binds.enable {
        text = ''
          // Generated by Home-Manager from programs.kurashi.niri.binds: change the options, not this file.
          // Include it after your own binds {} block in ~/.config/niri/config.kdl (niri 25.11 or later).
          binds {
          ${lib.concatStringsSep "\n" (
            lib.mapAttrsToList niriBindLine (lib.filterAttrs (_: action: action != null) cfg.niri.binds.keys)
          )}
          }

          // Kurashi's panels blur the windows behind them, not only the wallpaper (niri's layer surfaces blur in xray mode
          // otherwise).
          layer-rule {
              match namespace="^kurashi-" layer="top"
              match namespace="^kurashi-" layer="overlay"
              background-effect {
                  xray false
              }
          }
        '';
      };

      # K49: the apps that follow the theme, as Nix values, and their include lines through their own modules.
      programs.kurashi.settings.theme = lib.mkIf (cfg.themeExport.apps != [ ]) { export = cfg.themeExport.apps; };
      gtk.gtk3.extraCss = lib.mkIf (exportsTo "gtk3" && config.gtk.enable) (lib.mkAfter "@import 'kurashi-colors.css';");
      gtk.gtk4.extraCss = lib.mkIf (exportsTo "gtk4" && config.gtk.enable) (lib.mkAfter "@import 'kurashi-colors.css';");
      programs.foot.settings.main.include = lib.mkIf (exportsTo "foot" && config.programs.foot.enable)
        "${config.xdg.configHome}/foot/kurashi-colors.ini";
      programs.kitty.extraConfig = lib.mkIf (exportsTo "kitty" && config.programs.kitty.enable) (lib.mkAfter "include kurashi-colors.conf");
      programs.alacritty.settings.general.import = lib.mkIf (exportsTo "alacritty" && config.programs.alacritty.enable)
        [ "${config.xdg.configHome}/alacritty/kurashi-colors.toml" ];
      programs.ghostty.settings.theme = lib.mkIf (exportsTo "ghostty" && config.programs.ghostty.enable) (lib.mkDefault "kurashi");

      systemd.user.services.kurashid = lib.mkIf cfg.systemd.enable {
        Unit = {
          Description = "Kurashi shell daemon";
          PartOf = [ "graphical-session.target" ];
          After = [ "graphical-session.target" ];
        };
        Service = {
          Type = "simple";
          ExecStart = "${daemonPackage}/bin/kurashid";
          Restart = "on-failure";
          # Backoff 1 s -> 30 s so a crash loop does not spin (Ma).
          RestartSec = 1;
          RestartSteps = 5;
          RestartMaxDelaySec = 30;
          Environment = envList;
        };
        Install.WantedBy = [ "graphical-session.target" ];
      };

      # Wants (not Requires or BindsTo): a daemon restart must not take the frontend down; it reconnects itself. (Session 33,
      # the user's shell did not come back after a rebuild: with Requires, Home-Manager's switch stopped kurashid — its
      # unit had changed — which stopped the frontend too, and started only the daemon again.)
      systemd.user.services.kurashi-frontend = lib.mkIf (cfg.systemd.enable && cfg.frontend.enable) {
        Unit = {
          Description = "Kurashi shell frontend (Quickshell)";
          PartOf = [ "graphical-session.target" ];
          Wants = [ "kurashid.service" ];
          After = [ "graphical-session.target" "kurashid.service" ];
        };
        Service = {
          Type = "simple";
          # launch.sh pins the EGL vendor of the GPU the session renders on (K16, K-hybrid-egl). It asks
          # wayland-info for the compositor's main device, which the service gets by store path like qs.
          ExecStart = "${cfg.package}/share/kurashi/${
            if cfg.frontend.shell == "mobile" then "frontends/mobile" else "frontend"
          }/launch.sh";
          Restart = "on-failure";
          RestartSec = 1;
          RestartSteps = 5;
          RestartMaxDelaySec = 30;
          Environment = envList ++ [
            "KURASHI_QS=${lib.getExe' cfg.frontend.package "qs"}"
            "KURASHI_WAYLAND_INFO=${lib.getExe' pkgs.wayland-utils "wayland-info"}"
          ];
        };
        Install.WantedBy = [ "graphical-session.target" ];
      };
    })

    (lib.mkIf term.enable {
      assertions = [
        {
          assertion = cfg.enable;
          message = "programs.kurashi.terminal.enable needs programs.kurashi.enable = true.";
        }
      ];
      warnings = lib.optional (term.keybind != null && !cfg.niri.binds.enable) ''
        programs.kurashi.terminal.keybind (${term.keybind}) writes no bind: binds go to niri/kurashi-binds.kdl,
        which needs programs.kurashi.niri.binds.enable = true (or set keybind to null).
      '';
      home.packages = [ term.package ];
      programs.kurashi.niri.binds.keys = lib.mkIf (term.keybind != null) {
        ${term.keybind} = lib.mkDefault "terminal.toggle";
      };
      programs.kurashi.settings.mods = {
        loaded = [ "terminal" ];
        enabled = [ "terminal" ];
      };
    })

    (lib.mkIf voice.enable (
      let
        keys = lib.filterAttrs (_: k: k != null) voice.keybinds;
        settings = lib.filterAttrs (_: v: v != null) {
          model = voice.model.name;
          model_file = if voice.model.file == null then null else "${voice.model.file}";
          voice = voice.tts.voice;
        };
      in
      {
        assertions = [
          {
            assertion = cfg.enable;
            message = "programs.kurashi.voice.enable needs programs.kurashi.enable = true.";
          }
        ];
        warnings = lib.optional (keys != { } && !cfg.niri.binds.enable) ''
          programs.kurashi.voice.keybinds write no bind: binds go to niri/kurashi-binds.kdl, which needs
          programs.kurashi.niri.binds.enable = true (or set each keybind to null).
        '';
        home.packages = voicePackages;
        programs.kurashi.niri.binds.keys = lib.mapAttrs' (
          what: key: lib.nameValuePair key (lib.mkDefault voiceBinds.${what})
        ) keys;
        programs.kurashi.settings.mods = {
          loaded = [ "voice" ];
          enabled = [ "voice" ];
          voice = lib.mkIf (settings != { }) settings;
        };
      }
    ))

    (lib.mkIf anki.enable {
      assertions = [
        {
          assertion = cfg.enable;
          message = "programs.kurashi.anki.enable needs programs.kurashi.enable = true.";
        }
      ];
      home.packages = ankiPackages;
      programs.kurashi.settings.mods = {
        loaded = [ "anki" ];
        enabled = [ "anki" ];
        anki = lib.mkIf anki.service.enable { start = "service"; };
      };
      systemd.user.services.kurashi-anki = lib.mkIf anki.service.enable {
        Unit = {
          Description = "Anki for the Kurashi shell (AnkiConnect)";
          PartOf = [ "graphical-session.target" ];
          After = [ "graphical-session.target" ];
        };
        Service = {
          Type = "simple";
          ExecStart = "${anki.package}/bin/anki";
          Environment = lib.optional anki.service.hidden "QT_QPA_PLATFORM=offscreen";
          Restart = "on-failure";
          RestartSec = 5;
          # Anki closes on SIGTERM and syncs on its way out: give it the time.
          TimeoutStopSec = 60;
        };
        Install.WantedBy = [ "graphical-session.target" ];
      };
    })

    (lib.mkIf (anki.service.enable && !anki.enable) {
      assertions = [
        {
          assertion = false;
          message = "programs.kurashi.anki.service.enable needs programs.kurashi.anki.enable = true.";
        }
      ];
    })

    (lib.mkIf ses.enable {
      assertions = [
        {
          assertion = cfg.enable;
          message = "programs.kurashi.sessions.enable needs programs.kurashi.enable = true.";
        }
      ];
      home.packages = sessionPackages;
      programs.kurashi.settings.mods = {
        loaded = [ "sessions" ];
        enabled = [ "sessions" ];
      };
    })

    (lib.mkIf wd.enable {
      assertions = [
        {
          assertion = cfg.enable;
          message = "programs.kurashi.webdock.enable needs programs.kurashi.enable = true.";
        }
        {
          assertion = lib.length (lib.unique (map (pin: pin.id) wd.pins)) == lib.length wd.pins;
          message = "programs.kurashi.webdock.pins: each pin id may appear once.";
        }
      ];
      warnings = lib.optional (wd.keybind != null && !cfg.niri.binds.enable) ''
        programs.kurashi.webdock.keybind (${wd.keybind}) writes no bind: binds go to niri/kurashi-binds.kdl,
        which needs programs.kurashi.niri.binds.enable = true (or set keybind to null).
      '';

      home.packages = [ wd.package ];

      # The dock's bind joins the niri binds; a user entry for the same key wins.
      programs.kurashi.niri.binds.keys = lib.mkIf (wd.keybind != null) {
        ${wd.keybind} = lib.mkDefault "webdock.toggle";
      };

      # The mod is loaded and on (K25: enabled is a subset of loaded). Its settings form the Nix layer of
      # `mods.webdock`; lists from other modules of `settings.mods` merge in.
      programs.kurashi.settings.mods = {
        loaded = [ "webdock" ];
        enabled = [ "webdock" ];
        webdock = webdockToml;
      };
    })
  ];
}
