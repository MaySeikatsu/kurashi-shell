# The suites' pace on a busy machine (S40): a fixed wait of a second or more grows with the load, so a card that needs 5 s
# to open while the machine also builds is not read as missing. tools/test-suites.sh hands it to every bash of a suite
# (BASH_ENV); frontend/test-lib.sh's waits use tl_pace for their deadlines. On a quiet machine the factor is 1 and
# nothing changes. Short sleeps stay as written: they pick a moment within a motion. KURASHI_TEST_PACE=<n> sets the factor.
_TL_CPUS=$(nproc 2>/dev/null || echo 1)
# tl_pace: the factor times 100, from 100 to 500.
tl_pace() {
  local l
  if [ -n "${KURASHI_TEST_PACE:-}" ]; then echo $(( KURASHI_TEST_PACE * 100 )); return 0; fi
  read -r l _ < /proc/loadavg || l=0.00
  l=$(( 10#${l%.*} * 100 / _TL_CPUS * 2 ))
  [ "$l" -ge 100 ] || l=100
  [ "$l" -le 500 ] || l=500
  echo "$l"
}
# tl_sleep <seconds>: a short wait at the machine's pace too (between two key presses, whose answer must be on screen).
tl_sleep() { command sleep "$(awk -v s="$1" -v p="$(tl_pace)" 'BEGIN { printf "%.2f", s * p / 100 }')"; }
sleep() {
  case ${1:-} in
    [1-9]|[1-9][0-9]|[1-9].*|[1-9][0-9].*)
      if [ $# = 1 ] && [ "$(tl_pace)" -gt 100 ]; then tl_sleep "$1"; return; fi ;;
  esac
  command sleep "$@"
}
