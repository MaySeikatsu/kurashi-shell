# qs-rs (github.com/snowarch/qs-rs, LGPL-3.0-only): Quickshell's QML host rewritten in Rust, built from one pinned,
# reviewed commit (docs/tasks/W120-frontends.md, "The outside code, reviewed"). Its sources are fetched here and never
# copied into this repository; what our frontend needs and it lacks is a patch in ./patches, each with its reason on top.
# The binary answers to `qs`, as upstream's does. Its own bundle script (which downloads a Qt) is not used.
{
  lib,
  rustPlatform,
  fetchFromGitHub,
  pkg-config,
  wayland-scanner,
  qt6,
  kdePackages,
  wayland,
  wayland-protocols,
  libGL,
  jemalloc,
  pipewire,
  pam,
}:
let
  # cxx-qt asks one qmake for every module's headers and libraries: nixpkgs keeps each module in a store path of its own.
  qtEnv = qt6.env "qs-rs-qt" [
    qt6.qtdeclarative
    qt6.qtwayland
    qt6.qtmultimedia
    qt6.qtshadertools
  ];
in
rustPlatform.buildRustPackage (finalAttrs: {
  pname = "qs-rs";
  version = "0.1.21";

  src = fetchFromGitHub {
    owner = "snowarch";
    repo = "qs-rs";
    rev = "473a412cae2f63f287fdf4da71bcdb19b712b6f7";
    hash = "sha256-yJM47tjPzB4PifkMh9cz+wFJ1I6+XCAajvG12/pxwVo=";
  };
  cargoHash = "sha256-0R7nqGarWoFUjN4cZWwpHaOnCpZ4R02NJmFSRWO8bjE=";

  # Against the pinned commit, in file-name order. The one that adds a crate changes Cargo.lock, so the vendoring sees it.
  cargoPatches = [ ./patches/01-greetd.patch ];
  patches = map (f: ./patches + "/${f}") (
    lib.filter (f: lib.hasSuffix ".patch" f && f != "01-greetd.patch") (lib.attrNames (builtins.readDir ./patches))
  );

  nativeBuildInputs = [
    pkg-config
    rustPlatform.bindgenHook
    wayland-scanner
    qt6.wrapQtAppsHook
  ];
  buildInputs = [
    qt6.qtbase
    qt6.qtdeclarative
    qt6.qtwayland
    qt6.qtsvg
    qt6.qtmultimedia
    kdePackages.layer-shell-qt
    wayland
    wayland-protocols
    libGL
    jemalloc
    pipewire
    pam
  ];
  # (not `env`: qtbase's setup hook sets QMAKE to its own, which knows no other module)
  preBuild = ''
    export QMAKE=${qtEnv}/bin/qmake6
  '';

  # Its QML tests want a compositor and a bus: our own suites run against the built host instead (README.md).
  doCheck = false;

  postInstall = ''
    mv $out/bin/qs-rs $out/bin/qs
  '';

  meta = {
    description = "Quickshell's QML host rewritten in Rust, with the patches Kurashi's frontend needs";
    homepage = "https://github.com/snowarch/qs-rs";
    license = lib.licenses.lgpl3Only;
    platforms = lib.platforms.linux;
    mainProgram = "qs";
  };
})
