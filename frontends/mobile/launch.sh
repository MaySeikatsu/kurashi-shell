#!/bin/sh
# The mobile shell (W116, docs/ux/mobile-build.md): the desktop shell's launcher (the GL pin, the image plugins, the
# allocator) started on this folder. Run instead of the desktop shell, never beside it.
case $0 in */*) here=${0%/*} ;; *) here=. ;; esac
KURASHI_FRONTEND_DIR=$here
export KURASHI_FRONTEND_DIR
exec sh "$here/../../frontend/launch.sh" "$@"
