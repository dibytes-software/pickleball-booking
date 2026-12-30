# Sourced by the shell tests. "check <name> <command>" prints one line per test, in the words cargo uses,
# and adds it to $RESULTS, from which the proof list is built. End the script with "exit $failed".
set -uo pipefail
RESULTS=${RESULTS:-results/$(basename "$0" .sh).txt}
mkdir -p "$(dirname "$RESULTS")" && : > "$RESULTS"
failed=0
check() {
  local name=$1 result=ok
  shift
  (set -e; "$@")
  [ $? = 0 ] || { result=FAILED; failed=1; }
  echo "test $name ... $result" | tee -a "$RESULTS"
}
# refuses <words expected in the answer> <command>: passes only if the command fails and says so
refuses() {
  local words=$1 answer
  shift
  if answer=$("$@" 2>&1); then echo "was accepted: $*"; return 1; fi
  grep -qE "$words" <<<"$answer" || { echo "failed for another reason:"; tail -20 <<<"$answer"; return 1; }
}
