#!@sh@
# `qs`: qs-rs. With KURASHI_SHOWCASE set, the directory after -p is the shell with a showcase laid over it (overlay.sh).
if [ -n "${KURASHI_SHOWCASE:-}" ] && [ "${1:-}" = -p ] && [ -d "${2:-}" ]; then
  dir=$(@sh@ @overlay@ "${2%/}" "$KURASHI_SHOWCASE") && shift 2 && set -- -p "$dir" "$@"
fi
exec @qs@ "$@"
