# Sourced by the shell tests. "check <name> <command>" prints one line per test, in the words cargo uses,
# and adds it to $RESULTS, from which the proof list is built. A check that shows two rows has two names in one string.
# End the script with "exit $failed".
set -uo pipefail
RESULTS=${RESULTS:-$PWD/results/$(basename "$0" .sh).txt}
mkdir -p "$(dirname "$RESULTS")" && : > "$RESULTS"
failed=0
check() {
  local names=$1 name result=ok
  shift
  (set -e; "$@")
  [ $? = 0 ] || { result=FAILED; failed=1; }
  for name in $names; do echo "test $name ... $result"; done | tee -a "$RESULTS"
}
# refuses <words expected in the answer> <command>: passes only if the command fails and says so
refuses() {
  local words=$1 answer
  shift
  if answer=$("$@" 2>&1); then echo "was accepted: $*"; return 1; fi
  grep -qE "$words" <<<"$answer" || { echo "failed for another reason:"; tail -20 <<<"$answer"; return 1; }
}
