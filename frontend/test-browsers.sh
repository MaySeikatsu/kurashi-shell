#!/usr/bin/env bash
# Zen and Firefox (I422, K100, docs/ux/browsers.md), the daemon against profiles in a HOME of the suite's own, never the real one:
#   profiles  svc.theme_export lists Zen's from its profiles.ini, the one it opens first, and Firefox's; none is hardcoded
#   link      the action writes the import first in a profile's userChrome.css and the prefs in a marked block of its user.js,
#             keeping what was there; a toggle moves the prefs; Unlink takes back exactly that
#   css       Zen's layers, not :root variables, carry the colour and the tile; translucent drops the tile and asks for its pref
#   nix develop -c frontend/test-browsers.sh
# Binaries from $KURASHI_BIN_DIR, else $CARGO_TARGET_DIR/debug.
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_SB_PREFIX:-}browsers
export KURASHI_NIRI_SB_OUT=${BROWSERS_OUT:-$ROOT/frontend/shots/browsers}
OUT=$KURASHI_NIRI_SB_OUT
SB="$ROOT/tools/bench/niri-sandbox.sh"
mkdir -p "$OUT"
fail() { echo "test-browsers: $*" >&2; "$SB" stop >/dev/null 2>&1; exit 1; }
trap '"$SB" stop >/dev/null 2>&1' EXIT
# The daemon's HOME: the action writes under it.
FAKE=$OUT/home
rm -rf "$FAKE"
mkdir -p "$FAKE/.zen/aaa.default/chrome" "$FAKE/.zen/bbb.work" "$FAKE/.mozilla/firefox/ccc.me"
printf '[General]\nVersion=2\n\n[Profile0]\nName=work\nIsRelative=1\nPath=bbb.work\n\n[Profile1]\nName=default\nIsRelative=1\nPath=aaa.default\nDefault=1\n' > "$FAKE/.zen/profiles.ini"
printf '[Install123]\nDefault=ccc.me\nLocked=1\n\n[Profile0]\nName=me\nIsRelative=1\nPath=ccc.me\n' > "$FAKE/.mozilla/firefox/profiles.ini"
printf '/* mine */\n#foo { color: red }\n' > "$FAKE/.zen/aaa.default/chrome/userChrome.css"
printf 'user_pref("mine", 1);\n' > "$FAKE/.zen/aaa.default/user.js"
CFG=$OUT/config.toml
conf() { # conf <translucent true|false> <pages true|false> [fonts true|false] [websites true|false]
  printf '[idle]\nenabled = false\n\n[theme]\nstyle = "washi"\nexport = ["zen","firefox"]\nexport_fonts = %s\nexport_fonts_pages = %s\nbrowser_translucent = %s\nbrowser_translucent_pages = %s\n\n[theme.texture]\nkind = "paper"\nscope = "shell"\n\n[desktop]\nenabled = false\n\n[modules.windows]\npreviews = false\n[modules.workspaces]\npreviews = false\n' "${3:-false}" "${4:-false}" "$1" "$2" > "$CFG"
}
conf false false
KURASHI_NIRI_SB_HOME="$FAKE" "$SB" start "$CFG" > /dev/null || fail "the sandbox did not start"
. "$OUT/niri-env.sh"
C=$XDG_CONFIG_HOME
doc() { "$SB" act --json sub svc.theme_export --count 0 2>/dev/null | head -1; }
list() { doc | jq -r ".data.targets[] | select(.name==\"$1\") | .profiles.list | map(.name + (if .default then \"*\" else \"\" end) + (if .linked then \"+\" else \"\" end)) | join(\" \")"; }
until_list() { local got=; for _ in $(seq 100); do got=$(list "$1"); [ "$got" = "$2" ] && return 0; sleep 0.2; done; fail "$1's profiles: '$got', not '$2'"; }
until_list zen "default* work"
until_list firefox "me*"
echo "profiles: from each browser's own ini, the one it opens first"

ZCSS=$FAKE/.zen/aaa.default/chrome/userChrome.css
ZJS=$FAKE/.zen/aaa.default/user.js
"$SB" act act theme.export.link '{"target":"nobody","profile":"default"}' > /dev/null 2>&1 && fail "linked a target that is no browser"
"$SB" act act theme.export.link '{"target":"zen","profile":"nobody"}' > /dev/null 2>&1 && fail "linked a profile that is not in the ini"
"$SB" act act theme.export.link '{"target":"zen","profile":"default","on":true}' > /dev/null || fail "the link action"
until_list zen "default*+ work"
sed -n 1p "$ZCSS" | grep -q "^@import url(\"file://$C/kurashi/apps/zen.css\");" || fail "the import is not first: $(sed -n 1p "$ZCSS")"
grep -q '#foo { color: red }' "$ZCSS" || fail "the user's rule went"
grep -q 'user_pref("mine", 1);' "$ZJS" || fail "the user's pref went"
grep -q 'legacyUserProfileCustomizations.stylesheets", true' "$ZJS" || fail "no stylesheets pref"
[ ! -e "$FAKE/.zen/bbb.work/chrome/userChrome.css" ] || fail "the other profile was touched"
echo "link: the import first, the prefs marked, the rest kept, the other profile alone"

Z=$C/kurashi/apps/zen.css
for _ in $(seq 100); do [ -s "$C/kurashi/apps/zen-tile.png" ] && grep -q 'zen-tile.png' "$Z" && break; sleep 0.2; done
grep -q 'zen-tile.png' "$Z" || fail "no tile in zen.css"
# (I445: the strength setting reaches the tile; the default reads twice what the old 0.8 did)
sd() { magick "$C/kurashi/apps/zen-tile.png" -colorspace gray -format "%[fx:standard_deviation*10000]" info: | cut -d. -f1; }
SD=$(sd)
"$SB" act set theme.browser_material_strength 0.8 > /dev/null || fail "theme.browser_material_strength refused"
for _ in $(seq 100); do [ "$(sd)" != "$SD" ] && break; sleep 0.2; done
WEAK=$(sd)
[ "$SD" -ge $(( WEAK * 3 / 2 )) ] || fail "the default tile ($SD) is not plainly stronger than at 0.8 ($WEAK)"
"$SB" act reset theme.browser_material_strength > /dev/null
for _ in $(seq 100); do [ "$(sd)" = "$SD" ] && break; sleep 0.2; done
echo "tile: strength $SD/10000 at the default, $WEAK at 0.8"
grep -q '.zen-browser-generic-background::after' "$Z" || fail "not on Zen's layers"
grep -q '.zen-browser-generic-background { background-color: transparent' "$Z" || fail "Zen's grey stays under the colour"
grep -q -- '--zen-border-radius: 9px' "$Z" || fail "no corners: $(grep -n radius "$Z" | head -3)"
conf true true; "$SB" config "$CFG"
for _ in $(seq 100); do grep -q 'zen.widget.linux.transparency", true' "$ZJS" && break; sleep 0.2; done
grep -q 'zen.widget.linux.transparency", true' "$ZJS" || fail "a linked profile did not get the transparency pref"
grep -q 'allow_transparent_browser", true' "$ZJS" || fail "no pages pref"
grep -q 'zen-tile.png' "$Z" && fail "the tile would close what translucency opens"
grep -q 'browser\[type="content"\]' "$Z" || fail "no translucent pages"
[ "$(grep -c 'kurashi: begin' "$ZJS")" = 1 ] || fail "the block piled up"
conf false false; "$SB" config "$CFG"
for _ in $(seq 100); do grep -q 'zen.widget.linux.transparency' "$ZJS" || break; sleep 0.2; done
grep -q 'zen.widget.linux.transparency' "$ZJS" && fail "the pref stayed after the toggle"
echo "css: Zen's layers, corners, a tile; translucent drops it and asks for the pref; a toggle moves it"

# K105: the shell's fonts on the interface and as the pages' fall-backs; forced on pages only with Websites too.
grep -q 'font-family' "$Z" && fail "a font in zen.css while Fonts in apps is off"
grep -q 'font.name.sans-serif' "$ZJS" && fail "font prefs while Fonts in apps is off"
conf false false true false; "$SB" config "$CFG"
for _ in $(seq 100); do grep -q 'font.name.sans-serif.x-western' "$ZJS" && break; sleep 0.2; done
grep -q 'font.name.sans-serif.x-western' "$ZJS" || fail "no page fonts in the linked profile"
grep -q 'font.name.monospace.x-western' "$ZJS" || fail "no monospaced page font"
grep -q 'font-family: "' "$Z" || fail "no font on Zen's interface"
grep -q 'use_document_fonts' "$ZJS" && fail "pages forced without Websites too"
fam=$("$SB" act --json sub svc.theme_export --count 0 2>/dev/null | head -1 | jq -r '.data.targets[] | select(.name=="zen") | .font.family // empty')
[ -n "$fam" ] || fail "Settings is not told Zen takes the font"
grep -q "font.name.sans-serif.x-western\", \"$fam\"" "$ZJS" || fail "the page font is not the shell's ($fam): $(grep font.name "$ZJS" | head -2)"
conf false false true true; "$SB" config "$CFG"
for _ in $(seq 100); do grep -q 'browser.display.use_document_fonts", 0' "$ZJS" && break; sleep 0.2; done
grep -q 'browser.display.use_document_fonts", 0' "$ZJS" || fail "Websites too did not force the pages"
conf false false; "$SB" config "$CFG"
for _ in $(seq 100); do grep -q 'font.name' "$ZJS" || break; sleep 0.2; done
grep -q 'font.name\|use_document_fonts' "$ZJS" && fail "the font prefs stayed after Fonts in apps went off"
grep -q 'font-family' "$Z" && fail "the interface font stayed"
echo "fonts: $fam on Zen's interface and as its pages' fall-backs; forced only with Websites too; gone when off"

# Another shell's stylesheet imported in the same profile: Settings is told, the click turns it off with a mark, and Unlink puts it back.
ORIG=$(cat "$ZCSS")
printf '@import "/c/noctalia/zen-userChrome.css";\n%s\n' "$ORIG" > "$ZCSS.new"; mv "$ZCSS.new" "$ZCSS"
"$SB" act act theme.export.link '{"target":"zen","profile":"default","on":true}' > /dev/null || fail "linking again"
row() { doc | jq -r ".data.targets[] | select(.name==\"zen\") | .profiles.list[] | select(.name==\"default\") | .$1 | join(\",\")"; }
until_row() { for _ in $(seq 100); do [ "$(row "$1")" = "$2" ] && return 0; sleep 0.2; done; fail "$1 is '$(row "$1")', want '$2'"; }
until_row others /c/noctalia/zen-userChrome.css
L1=$(grep -n 'noctalia' "$ZCSS" | cut -d: -f1); L2=$(grep -n 'kurashi/apps/zen.css' "$ZCSS" | cut -d: -f1)
[ "$L2" -gt "$L1" ] || fail "ours does not follow the other import: $(cat "$ZCSS")"
"$SB" act act theme.export.others '{"target":"nobody","profile":"default"}' > /dev/null 2>&1 && fail "others on a target that is no browser"
"$SB" act act theme.export.others '{"target":"zen","profile":"default","on":false}' > /dev/null || fail "the others action"
until_row silenced /c/noctalia/zen-userChrome.css
until_row others ""
grep -q '^/\* kurashi: off: @import "/c/noctalia/zen-userChrome.css"; \*/$' "$ZCSS" || fail "not turned off with a mark: $(cat "$ZCSS")"
"$SB" act act theme.export.others '{"target":"zen","profile":"default","on":true}' > /dev/null || fail "turning it back on"
until_row others /c/noctalia/zen-userChrome.css
"$SB" act act theme.export.others '{"target":"zen","profile":"default","on":false}' > /dev/null || fail "off again"
until_row others ""
echo "others: named, off with a mark, back on"

"$SB" act act theme.export.link '{"target":"zen","profile":"default","on":false}' > /dev/null || fail "the unlink action"
until_list zen "default* work"
[ "$(cat "$ZCSS")" = "$(printf '@import "/c/noctalia/zen-userChrome.css";\n%s' "$ORIG" | grep -v 'kurashi/apps/zen.css')" ] || fail "Unlink did not bring the other back: $(cat "$ZCSS")"
sed -i '/noctalia/d' "$ZCSS"
[ "$(cat "$ZCSS")" = "$(printf '/* mine */\n#foo { color: red }')" ] || fail "Unlink left the css otherwise: $(cat "$ZCSS")"
[ "$(cat "$ZJS")" = 'user_pref("mine", 1);' ] || fail "Unlink left user.js otherwise: $(cat "$ZJS")"
echo "unlink: back to what the user had, byte for byte"
echo "test-browsers: OK"
