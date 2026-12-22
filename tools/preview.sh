#!/usr/bin/env bash
# Look at one of the shell's frontends in a window on your desktop: a niri inside your compositor, with its own daemon.
#
#   tools/preview.sh shell|mobile|gpui|pleamar|qs-rs|iced|slint [config.toml|showcase] [wallpaper]
#
# "showcase" opens the look made for that toolkit (docs/ux/showcases.md), where its branch has one.
#
# Close the window (or Ctrl+C) to end it. In it: Alt+Space the launcher, Alt+S quick settings, Alt+B the right sidebar,
# Alt+Comma Settings, Alt+T a terminal, Alt+Q closes a window. Your own session, settings and mods are not touched: the
# preview has a home, a config, a session bus and a runtime dir of its own under /tmp, and no system bus and no sound
# server, so Wi-Fi, Bluetooth, power and volume say that they are unavailable and cannot change anything of yours.
#
# Each frontend is built by nix from its branch of this checkout (a first build takes minutes, later ones none).
# KURASHI_PREVIEW_REF: another ref for it.
set -euo pipefail
what=${1:-}
root=$(cd "$(dirname "$0")/.." && pwd)
branch() { case $what in shell) echo main ;; mobile) echo exp/mobile ;; *) echo "exp/frontend-$what" ;; esac; }
flake() { printf 'git+file://%s?ref=%s%s' "$root" "${KURASHI_PREVIEW_REF:-$1}" "${2:+&dir=$2}"; }
case $what in
  shell) ref=$(flake main)#kurashi ;;
  mobile) ref=$(flake exp/mobile)#kurashi ;;
  gpui) ref=$(flake exp/frontend-gpui frontends/gpui) ;;
  pleamar) ref=$(flake exp/frontend-pleamar frontends/pleamar) ;;
  iced) ref=$(flake exp/frontend-iced frontends/iced) ;;
  slint) ref=$(flake exp/frontend-slint frontends/slint) ;;
  qs-rs) ref=$(flake exp/frontend-qs-rs frontends/qs-rs)#host ;;
  *) sed -n '2,14p' "$0"; exit 2 ;;
esac
if [ "${2:-}" = showcase ]; then
  git -C "$root" cat-file -e "${KURASHI_PREVIEW_REF:-$(branch)}:frontends/$what/showcase" 2>/dev/null \
    || { echo "preview: $what has no showcase yet" >&2; exit 1; }
fi
# The dev shell brings niri, Quickshell and the tools.
if [ -z "${KURASHI_PREVIEW_IN:-}" ]; then
  export KURASHI_PREVIEW_IN=1
  exec nix develop "$root" -c "$0" "$@"
fi
host=${WAYLAND_DISPLAY:-}
case $host in "") echo "preview: no Wayland session here" >&2; exit 1 ;; /*) ;; *) host=$XDG_RUNTIME_DIR/$host ;; esac

echo "preview: building $what …"
pkg=$(nix build --no-link --print-out-paths "$ref" | head -1)
base=$pkg
case $what in shell | mobile) ;; *) base=$(KURASHI_PREVIEW_REF='' nix build --no-link --print-out-paths "git+file://$root?ref=main#kurashi" | head -1) ;; esac
bg=$(nix build --no-link --print-out-paths nixpkgs#swaybg | head -1)

T=${KURASHI_PREVIEW_TMP:-/tmp}
# clean <dir>: ends what carries that runtime dir (nothing else does) and removes it.
clean() {
  local sig f
  for sig in TERM KILL; do
    for f in $(grep -lzxF "XDG_RUNTIME_DIR=$1" /proc/[0-9]*/environ 2>/dev/null); do
      f=${f#/proc/}
      [ "${f%/environ}" = $$ ] || kill -$sig "${f%/environ}" 2>/dev/null || true
    done
    sleep 0.5
  done
  rm -rf -- "$1"
}
# What a preview left that was cut off: its niri is gone.
for d in $(find "$T" -maxdepth 1 -name 'kurashi-preview-*' -user "$(id -u)" -mmin +2); do
  pgrep -f "niri -c $d/niri.kdl" > /dev/null || clean "$d"
done
R=$(mktemp -d "$T/kurashi-preview-XXXXXX")
chmod 700 "$R"
# (a closed terminal or a second Ctrl+C must not cut the cleaning short)
end() {
  trap - EXIT
  trap '' INT TERM HUP
  clean "$R"
}
trap end EXIT
trap 'exit 130' INT TERM HUP
mkdir -p "$R"/{home,config/kurashi,state,data,cache,shim}

show=
if [ "${2:-}" = showcase ]; then
  git -C "$root" archive "${KURASHI_PREVIEW_REF:-$(branch)}" "frontends/$what/showcase" | tar -x -C "$R"
  show=$R/frontends/$what/showcase
  cp -r "$show/config/." "$R/config/kurashi/"
  if [ -d "$show/mods" ]; then mkdir -p "$R/data/kurashi" && cp -r "$show/mods" "$R/data/kurashi/"; fi
elif [ -n "${2:-}" ]; then cp -L "$2" "$R/config/kurashi/config.toml"; else cat > "$R/config/kurashi/config.toml" <<'TOML'
[idle]
enabled = false
[theme]
style = "glass"
[layout.frame]
enabled = true
[mods]
loaded = ["timer", "tasks", "calendar", "sysmon", "weather", "health"]
enabled = ["timer", "tasks", "calendar", "sysmon", "weather", "health"]
TOML
fi
chmod u+w "$R/config/kurashi/config.toml"
wall=${3:-$R/wall.png}
[ -n "${3:-}" ] || [ -z "$show" ] || for w in "$show"/wall.png "$show"/wall.jpg "$show"/wall.webp; do [ -f "$w" ] && wall=$w; done
[ "$wall" != "$R/wall.png" ] || magick -size 480x270 plasma:'#33507a-#c8785a' -blur 0x6 -resize 1920x1080 "$wall"

# What the daemon and the window start. Settings opens as `qs -p …/settings`: the other toolkits bring their own.
qs=$(command -v qs)
case $what in
  shell) run="KURASHI_QS=$qs sh $base/share/kurashi/frontend/launch.sh" ;;
  mobile) run="KURASHI_QS=$qs sh $base/share/kurashi/frontends/mobile/launch.sh" ;;
  qs-rs)
    PATH=$pkg/bin:$PATH
    # (its showcase shows live windows: a niri that casts them when nested, with a PipeWire of the preview's own)
    [ -z "$show" ] || PATH=$(nix build --no-link --print-out-paths "$(flake exp/frontend-qs-rs frontends/qs-rs)#niri-nested")/bin:$PATH
    run="KURASHI_QS=$pkg/bin/qs KURASHI_IMAGE_FORMATS=all sh $base/share/kurashi/frontend/launch.sh" ;;
  gpui | pleamar | iced | slint)
    bin=$pkg/bin/kurashi-$what
    printf '#!/bin/sh\ncase "$*" in *" ipc "*) exit 1 ;; */settings*) exec %s settings ;; esac\nexec %s "$@"\n' "$bin" "$qs" > "$R/shim/qs"
    chmod +x "$R/shim/qs"
    PATH=$R/shim:$PATH
    run=$bin ;;
esac
cat > "$R/start.sh" <<EOF
#!/bin/sh
$bg/bin/swaybg -i '$wall' -m fill > /dev/null 2>&1 &
env ${show:+KURASHI_SHOWCASE=$show} $base/bin/kurashid > '$R/kurashid.log' 2>&1 &
i=0; while [ ! -S "\$KURASHI_SOCKET" ] && [ \$i -lt 100 ]; do sleep 0.1; i=\$((i + 1)); done
exec env ${show:+KURASHI_SHOWCASE=$show} $run > '$R/frontend.log' 2>&1
EOF
cat > "$R/niri.kdl" <<EOF
blur { on; passes 3; offset 3; noise 0.02; saturation 1.5; }
prefer-no-csd
hotkey-overlay { skip-at-startup; }
layout { gaps 12; }
spawn-at-startup "sh" "$R/start.sh"
binds {
  Mod+Space { spawn "$base/bin/kurashi" "act" "launcher.toggle"; }
  Mod+S { spawn "$base/bin/kurashi" "act" "quick.toggle"; }
  Mod+B { spawn "$base/bin/kurashi" "act" "sidebar.right.toggle"; }
  Mod+Comma { spawn "$base/bin/kurashi" "act" "settings.open"; }
  Mod+T { spawn "sh" "-c" "exec \${TERMINAL:-foot}"; }
  Mod+Q { close-window; }
  Mod+Left { focus-column-left; }
  Mod+Right { focus-column-right; }
}
EOF
# (no service directories: the preview's bus starts nothing of the desktop's)
cat > "$R/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:path=$R/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
EOF
export XDG_RUNTIME_DIR=$R WAYLAND_DISPLAY=$host HOME=$R/home KURASHI_SOCKET=$R/kurashi.sock
export XDG_CONFIG_HOME=$R/config XDG_STATE_HOME=$R/state XDG_DATA_HOME=$R/data XDG_CACHE_HOME=$R/cache XDG_DOWNLOAD_DIR=$R/home
export DBUS_SESSION_BUS_ADDRESS=unix:path=$R/bus DBUS_SYSTEM_BUS_ADDRESS=unix:path=$R/no-system-bus
export PULSE_SERVER=unix:$R/no-pulse PULSE_RUNTIME_PATH=$R/no-pulse KURASHI_POLKIT_AGENT=0
unset DISPLAY NIRI_SOCKET SWAYSOCK HYPRLAND_INSTANCE_SIGNATURE KURASHI_DATA_DIR KURASHI_FRONTEND_DIR SSH_AUTH_SOCK
dbus-daemon --config-file="$R/bus.conf" --fork
echo "preview: $what is starting; close its window to end it (logs in $R while it runs)"
# (in the background: a signal to this script is only answered while it waits)
niri -c "$R/niri.kdl" > "$R/niri.log" 2>&1 &
wait $! || { [ -d "$R" ] || exit 0; tail -5 "$R/niri.log"; exit 1; }
