# pleamar from its pinned commit (flake.nix), with our patches; the reason for each is at its top. Its installer, its
# updater and its home-manager module are not used.
{
  lib,
  src,
  rustPlatform,
  pkg-config,
  makeWrapper,
  wayland,
  libxkbcommon,
  vulkan-loader,
  fontconfig,
  pam,
}:
rustPlatform.buildRustPackage {
  pname = "pleamar-kurashi";
  version = (lib.importTOML "${src}/Cargo.toml").package.version;
  inherit src;
  patches = [
    ./patches/no-skill.patch
    ./patches/rest.patch
    ./patches/namespace.patch
    ./patches/reserve.patch
    ./patches/no-socket.patch
    ./patches/rows.patch
    ./patches/caret.patch
    ./patches/resize.patch
  ];
  cargoLock.lockFile = "${src}/Cargo.lock";
  nativeBuildInputs = [
    pkg-config
    makeWrapper
  ];
  buildInputs = [
    wayland
    libxkbcommon
    pam
  ];
  # Its tests want a screen.
  doCheck = false;
  postFixup = ''
    wrapProgram $out/bin/pleamar \
      --prefix LD_LIBRARY_PATH : ${
        lib.makeLibraryPath [
          vulkan-loader
          wayland
          libxkbcommon
        ]
      } \
      --set-default FONTCONFIG_FILE ${fontconfig.out}/etc/fonts/fonts.conf \
      --set PLEAMAR_NO_SKILL_REFRESH 1
  '';
  meta = {
    description = "The scene language Kurashi's pleamar frontend is written in, pinned and patched";
    homepage = "https://github.com/k4ditano/pleamar";
    license = lib.licenses.bsd3;
    mainProgram = "pleamar";
    platforms = lib.platforms.linux;
  };
}
