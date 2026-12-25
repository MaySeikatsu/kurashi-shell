# The entry point is called by frontend/launch.sh with the usual qs arguments.
# Only the two Qt hosts use those arguments. The other four clients draw their own UI.
{ pkgs, inputs }:
let
  inherit (pkgs) lib;
  package = name: inputs."shell-frontend-${name}".packages.${pkgs.stdenv.hostPlatform.system}.default;
in
pkgs.writeShellApplication {
  name = "kurashi-frontend";
  runtimeInputs = [ pkgs.coreutils pkgs.jq ];
  text = ''
    # A graphical session starts kurashid and this service together. The daemon may
    # already have bound its socket without being ready to answer config requests.
    choice=
    for _ in {1..50}; do
      if choice=$("''${KURASHI_CLI:-kurashi}" --json get settings.frontend | jq -er .value); then
        break
      fi
      sleep 0.1
    done
    stable="''${KURASHI_QUICKSHELL:-${lib.getExe' pkgs.quickshell "qs"}}"
    case "$choice" in
      qs-rs) cmd=(${lib.getExe (package "qs-rs")} "$@") ;;
      gpui) cmd=(${lib.getExe (package "gpui")}) ;;
      iced) cmd=(${lib.getExe (package "iced")}) ;;
      pleamar) cmd=(${lib.getExe (package "pleamar")}) ;;
      slint) cmd=(${lib.getExe (package "slint")}) ;;
      *) exec "$stable" "$@" ;;
    esac

    # A failed experiment must leave the user a shell from which to open Settings.
    # A service stop sends SIGTERM to the whole control group, including this script.
    if "''${cmd[@]}"; then exit 0; fi
    echo "kurashi: $choice failed, falling back to Quickshell" >&2
    exec "$stable" "$@"
  '';
}
