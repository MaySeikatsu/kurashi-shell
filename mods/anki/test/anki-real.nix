# The real Anki for mods/anki/test/test-anki-real.sh (W101b): the Home-Manager default (Anki with AnkiConnect), with
# AnkiConnect on a port of its own (18765), so a check never meets the user's own Anki on 8765, and every request it
# serves logged (`apiLogPath`), so the check can count them (Ma: nothing while nothing changes).
#   nix build --impure --expr '(import ./mods/anki/test/anki-real.nix) {
#     pkgs = (builtins.getFlake (toString ./.)).inputs.nixpkgs.legacyPackages.x86_64-linux; }'
{
  pkgs,
  port ? 18765,
  log ? "/tmp/kurashi-anki-real-api.log",
}:
pkgs.anki.withAddons [
  (pkgs.ankiAddons.anki-connect.withConfig {
    config = {
      webBindPort = port;
      apiLogPath = log;
    };
  })
]
