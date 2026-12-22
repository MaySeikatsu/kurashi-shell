# The host's bin/ as our frontend, daemon and suites look it up: `qs` (the shell, Settings, the lock, the greeter),
# `qs-webengine` (the web dock's host) and `qs-terminal` (the terminal's), all three qs-rs. The import paths of the two
# are nix/quickshell-webengine.nix's and nix/quickshell-terminal.nix's.
{
  lib,
  qt6,
  makeWrapper,
  runCommand,
  qmltermwidget,
  qs-rs,
}:
let
  webengine = lib.makeSearchPath "lib/qt-6/qml" [
    qt6.qtwebengine
    qt6.qtwebchannel
    qt6.qtpositioning
  ];
in
runCommand "kurashi-host-qs-rs-${qs-rs.version}"
  {
    nativeBuildInputs = [ makeWrapper ];
    meta.mainProgram = "qs";
  }
  ''
    mkdir -p $out/bin
    ln -s ${qs-rs}/bin/qs $out/bin/qs
    makeWrapper ${qs-rs}/bin/qs $out/bin/qs-webengine --prefix NIXPKGS_QT6_QML_IMPORT_PATH : ${webengine}
    makeWrapper ${qs-rs}/bin/qs $out/bin/qs-terminal \
      --prefix NIXPKGS_QT6_QML_IMPORT_PATH : ${qmltermwidget}/${qt6.qtbase.qtQmlPrefix}
  ''
