#!/usr/bin/env bash
# A PipeWire of a sandbox's own, for qs-rs's live window pictures (niri hands a window over as a PipeWire stream):
#   XDG_RUNTIME_DIR=/tmp/kurashi-… frontends/qs-rs/tools/pipewire.sh
# It links streams and nothing else: every hardware monitor (sound, MIDI, Bluetooth, cameras) is off, so it neither opens
# nor lists a device of the machine. Refused in a runtime dir that is not a sandbox's or a preview's: the user's own
# PipeWire is there. niri must start after it, with `debug { dbus-interfaces-in-non-session-instances; }`.
set -eu
R=${XDG_RUNTIME_DIR:?}
case $R in /tmp/kurashi-sb-* | /tmp/kurashi-preview-*) ;; *) echo "pipewire.sh: refused: $R is not a sandbox's" >&2; exit 3 ;; esac
[ ! -S "$R/pipewire-0" ] || exit 0
for b in pipewire wireplumber; do command -v "$b" > /dev/null || { echo "pipewire.sh: no $b on the PATH" >&2; exit 1; }; done
C=$R/pipewire-config
mkdir -p "$C/wireplumber/wireplumber.conf.d" "$R/pipewire-state"
cat > "$C/wireplumber/wireplumber.conf.d/links-only.conf" <<'CONF'
wireplumber.profiles = {
  main = {
    monitor.alsa = disabled
    monitor.alsa-midi = disabled
    monitor.bluez = disabled
    monitor.bluez-midi = disabled
    monitor.libcamera = disabled
    monitor.v4l2 = disabled
    support.reserve-device = disabled
    support.logind = disabled
    support.portal-permissionstore = disabled
  }
}
CONF
export XDG_CONFIG_HOME=$C XDG_STATE_HOME=$R/pipewire-state DBUS_SYSTEM_BUS_ADDRESS=unix:path=$R/no-system-bus
setsid pipewire > "$R/pipewire.log" 2>&1 < /dev/null &
for _ in $(seq 50); do [ ! -S "$R/pipewire-0" ] || break; sleep 0.1; done
[ -S "$R/pipewire-0" ] || { echo "pipewire.sh: no socket (see $R/pipewire.log)" >&2; exit 1; }
setsid wireplumber > "$R/wireplumber.log" 2>&1 < /dev/null &
