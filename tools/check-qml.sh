#!/bin/sh
# What the QML engine only says at run time (session 39; part of `just check`):
#  1. QtQuick.Effects' RectangularShadow keeps memory for every one made (B156): the shell draws components/RectShadow.
#  2. The two component folders offer only what their qmldir lists: a component missing there is "not a type", and the
#     window that uses it does not start. (The decor packs' folders are loaded by path and list their base types only.)
#  3. Settings links the motion forms and, one by one, the parts they stand on: one it lacks made its preview fade where
#     the shell folds (S40).
set -eu
cd "$(dirname "$0")/.."
bad=0
if grep -rnE '(^|[^A-Za-z])RectangularShadow *\{' --include='*.qml' frontend settings greeter mods; then
    echo "check-qml: use RectShadow (components/RectShadow.qml): RectangularShadow leaks (B156)" >&2
    bad=1
fi
for dir in frontend/components settings/components; do
    d=$dir/qmldir
    for f in "$dir"/[A-Z]*.qml; do
        [ -e "$f" ] || continue
        n=${f##*/}
        grep -qE "(^|[ /])$n\$" "$d" || { echo "check-qml: $f is not in $d" >&2; bad=1; }
    done
done
for f in frontend/components/motion/[A-Z]*.qml; do
    n=${f##*/}
    [ "$n" != ShapeForm.qml ] || continue   # (the shell's surfaces load the shape forms; FormHost never does)
    grep -qE "(^|[^A-Za-z.])${n%.qml} *\{" frontend/components/motion/forms/*.qml || continue
    [ -e "settings/components/motion/$n" ] && grep -qE " $n\$" settings/components/motion/qmldir \
        || { echo "check-qml: a motion form uses $n: link it in settings/components/motion and its qmldir" >&2; bad=1; }
done
exit $bad
