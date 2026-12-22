#!/usr/bin/env bash
# The mobile shell's rules that need no screen (W116): which output has which role and class (state/roles.js, run by qs
# with Qt's offscreen platform), that the shared folders are the links shared/links.txt names, that no look's, profile's
# or device's name is in the code, and that both languages have the same words, each of them used. Seconds.
#   nix develop -c frontends/mobile/test-roles.sh
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
FAILS=0
ok() { echo "ok: $*"; }
bad() { echo "FAIL: $*"; FAILS=$((FAILS + 1)); }
T=$(mktemp -d "${TMPDIR:-/tmp}/kurashi-roles.XXXXXX")
trap 'rm -rf "$T"' EXIT

cp "$HERE/state/roles.js" "$T/"
cat > "$T/shell.qml" <<'QML'
import QtQuick
import Quickshell
import "roles.js" as R

ShellRoot {
    id: t
    function is(what, got, want) {
        var a = JSON.stringify(got), b = JSON.stringify(want)
        console.log((a === b ? "CASE ok: " : "CASE FAIL: ") + what + (a === b ? "" : ": " + a + ", not " + b))
    }
    // (density in device px per mm: a 6 in 1080p panel has 14.5)
    function s(name, x, y, w, h, dpr, density) { return { name: name, x: x, y: y, width: w, height: h, dpr: dpr, density: density } }
    function roles(list, env, last) { var r = R.rolesOf(list, R.parseScreens(env || ""), last || ""); return [r.main, r.companion] }
    Component.onCompleted: {
        var top = s("A", 0, 0, 853, 480, 2.25, 14.4), low = s("B", 178, 480, 496, 432, 2.5, 16.5)
        var tv = s("TV", 0, 0, 1920, 1080, 1, 1.4), phone = s("P", 0, 1080, 360, 780, 3, 15.8), odd = s("X", 0, 0, 853, 480, 2.25, 0)
        is("one screen", roles([phone]), ["P", ""])
        is("no screen", roles([]), ["", ""])
        is("two small ones, one above the other", roles([top, low]), ["A", "B"])
        is("the same, listed the other way round", roles([low, top]), ["A", "B"])
        is("two small ones side by side", roles([top, s("B", 853, 0, 496, 432, 2.5, 16.5)]), ["A", ""])
        is("one above the other, but hardly overlapping", roles([top, s("B", 700, 480, 496, 432, 2.5, 16.5)]), ["A", ""])
        is("a phone under a television", roles([tv, phone], "", "P"), ["P", ""])
        is("a size nobody told", roles([odd, low]), ["X", ""])
        is("three screens", roles([top, low, tv]), ["A", ""])
        is("the word: single", roles([top, low], "single"), ["A", ""])
        is("the word: single on one", roles([top, low], "single=B"), ["B", ""])
        is("the word: a pair", roles([tv, phone], "main=TV,companion=P"), ["TV", "P"])
        is("the word: main alone", roles([tv, phone], "main=P"), ["P", "TV"])
        is("the word: a companion that is not there", roles([top], "main=A,companion=B"), ["A", ""])
        is("the word: the lower screen by itself", roles([low], "companion=B"), ["", "B"])
        is("the main screen stays", roles([tv, phone], "", "P"), ["P", ""])
        is("the main screen went", roles([tv], "", "P"), ["TV", ""])
        is("classes", [[360, 780], [780, 360], [853, 480], [496, 432], [1280, 800], [800, 1280]].map(function (x) { return R.classOf(x[0], x[1]) }),
            ["narrow", "wide", "wide", "deck", "large", "large"])
        is("insets for all", R.insetsOf("44,0,20,0", "A"), { top: 44, right: 0, bottom: 20, left: 0 })
        is("insets for one", [R.insetsOf("A:10,0,0,0;B:0,5,0,5", "B").right, R.insetsOf("A:10,0,0,0", "B").top], [5, 0])
        is("insets that are none", R.insetsOf("a,b", "A"), { top: 0, right: 0, bottom: 0, left: 0 })
        console.log("CASE end")
        Qt.callLater(Qt.quit)
    }
}
QML
mkdir -m 700 "$T/run"
env -u WAYLAND_DISPLAY -u DISPLAY XDG_RUNTIME_DIR="$T/run" XDG_CACHE_HOME="$T/cache" HOME="$T" QT_QPA_PLATFORM=offscreen \
  timeout 30 qs --no-color -p "$T/shell.qml" > "$T/log" 2>&1 || true
grep -q "CASE end" "$T/log" || { bad "the cases did not run"; tail -5 "$T/log"; }
while read -r l; do case $l in ok:*) ok "${l#ok: }" ;; FAIL:*) bad "${l#FAIL: }" ;; esac; done \
  < <(sed -n 's/.*CASE \(ok: .*\|FAIL: .*\)/\1/p' "$T/log")

n=0
while read -r link target; do
  case $link in ''|'#'*) continue ;; esac
  n=$((n + 1))
  [ "$(readlink "$HERE/$link")" = "$target" ] && [ -e "$HERE/$link" ] || bad "link $link is not $target"
done < "$HERE/shared/links.txt"
have=$(find "$HERE" -type l | wc -l)
[ "$have" = "$n" ] && ok "$n links, all listed" || bad "$have links, $n listed"

# Names: looks and profiles come from their folders; devices by the names the brief talks about.
names=$(cd "$ROOT" && ls looks/*.toml | sed 's!.*/!!; s!\.toml!!' | grep -vx -e glass -e material -e soft -e terminal | paste -sd'|')
code=$(find "$HERE" \( -path "$HERE/dev" -o -path "$HERE/shots" \) -prune -o -type f \( -name '*.qml' -o -name '*.js' \) -print)
# shellcheck disable=SC2086
if grep -nwiE "$names|[a-z0-9]+-desk|ayn|thor|odin|retroid|pixel ?[0-9]|steam ?deck|DSI-[0-9]" $code; then bad "a look's, a profile's or a device's name in the code"; else ok "no look's, profile's or device's name in the code"; fi

keys() { grep -oE '^"?[a-z0-9_.]+"? *=' "$ROOT/i18n/$1/mobile.toml" | tr -d '" =' | sort; }
if [ -n "$(diff <(keys en) <(keys ja))" ]; then bad "English and Japanese differ: $(diff <(keys en) <(keys ja) | grep '^[<>]' | paste -sd' ')"
else ok "$(keys en | wc -l) words in both languages"; fi
# shellcheck disable=SC2086
missing=$(grep -ohE '"mobile\.[a-z0-9_.]+[a-z0-9]"' $code | tr -d '"' | sort -u | comm -23 - <(keys en))
[ -z "$missing" ] && ok "every word the code asks for is there" || bad "no such word: $missing"

[ "$FAILS" = 0 ] || { echo "test-roles: $FAILS failure(s)"; exit 1; }
echo "test-roles: ok"
