#!/bin/sh
# Lays a showcase's own files over the shell without touching it (W121.2):
#   overlay.sh <the shell's frontend/ or settings/ dir> <showcase dir>   prints the dir to run instead
# A copy of frontend/ and settings/ in the runtime dir gets what <showcase>/frontend/ adds (new files only: one that would
# replace a file of the shell is refused); everything beside them is linked. Made again when the shell or the showcase is
# another one. Any failure prints the dir it was given, so the shell starts as it is.
set -eu
src=$1 show=$2
plain() { [ -z "${1:-}" ] || echo "showcase: $1" >&2; echo "$src"; exit 0; }
[ -d "$show/frontend" ] && [ -d "${XDG_RUNTIME_DIR:-}" ] || plain
part=${src##*/}
case $part in frontend | settings) ;; *) plain ;; esac
root=$(cd "$src/.." && pwd)
out=$XDG_RUNTIME_DIR/kurashi-showcase
stamp="$root $show $(stat -c %Y "$root/frontend/shell.qml" 2> /dev/null)"
if [ "$(cat "$out/stamp" 2> /dev/null)" != "$stamp" ]; then
  new=$out.$$
  rm -rf "$new" && mkdir -p "$new/frontend" "$new/settings" || plain "no room in $XDG_RUNTIME_DIR"
  for d in frontend settings; do
    for e in "$root/$d"/*; do
      case ${e##*/} in shots | test-* | *.sh) ;; *) cp -r --preserve=timestamps "$e" "$new/$d/" || plain "copying $e failed" ;; esac
    done
  done
  for e in "$root"/*; do case ${e##*/} in frontend | settings) ;; *) ln -s "$e" "$new/" ;; esac; done
  chmod -R u+w "$new/frontend" "$new/settings"
  for f in $(cd "$show/frontend" && find -L . -type f); do
    [ ! -e "$new/frontend/$f" ] || { rm -rf "$new"; plain "$f is a file of the shell: not replaced"; }
  done
  cp -rL "$show/frontend/." "$new/frontend/"
  echo "$stamp" > "$new/stamp"
  rm -rf "$out" && mv "$new" "$out"
fi
echo "$out/$part"
