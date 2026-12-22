# The frontend: the scenes, their fonts, and the program that starts pleamar on them.
{
  lib,
  rustPlatform,
  makeWrapper,
  pleamar,
  icons,
}:
rustPlatform.buildRustPackage {
  pname = "kurashi-pleamar";
  version = "0.1.0";
  # The client and the polkit agent lie beside this folder.
  src = lib.fileset.toSource {
    root = ../../.;
    fileset = lib.fileset.unions [
      ../bridge
      ../scene
      ../../shared/kurashi-client
      ../../shared/kurashi-polkit
    ];
  };
  sourceRoot = "source/pleamar/bridge";
  cargoLock.lockFile = ../bridge/Cargo.lock;
  nativeBuildInputs = [ makeWrapper ];
  postInstall = ''
    mkdir -p $out/share/kurashi-pleamar/fonts
    cp -r ../scene/. $out/share/kurashi-pleamar/
    rm -rf $out/share/kurashi-pleamar/fonts/*
    cp ${icons}/*.ttf $out/share/kurashi-pleamar/fonts/
    wrapProgram $out/bin/kurashi-pleamar \
      --prefix PATH : $out/bin \
      --set-default KURASHI_PLEAMAR_BIN ${lib.getExe pleamar} \
      --set-default KURASHI_PLEAMAR_SCENES $out/share/kurashi-pleamar
  '';
  meta = {
    description = "Kurashi's shell in pleamar";
    license = lib.licenses.gpl3Plus;
    mainProgram = "kurashi-pleamar";
    platforms = lib.platforms.linux;
  };
}
