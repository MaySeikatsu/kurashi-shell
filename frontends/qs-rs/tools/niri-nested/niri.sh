#!@sh@
# `niri -c <config>` for a sandbox or the preview: a PipeWire of its own (tools/pipewire.sh; it refuses any other runtime
# dir), the ScreenCast interface switched on in that config, then the niri that casts while nested. Everything else
# (`niri msg`) goes straight through.
if [ "${1:-}" = -c ] && [ -w "${2:-}" ]; then
  PATH="$PATH:@path@" @sh@ @pipewire@ && ! grep -q dbus-interfaces-in-non-session-instances "$2" \
    && printf 'debug { dbus-interfaces-in-non-session-instances; }\n' >> "$2"
fi
exec @niri@ "$@"
