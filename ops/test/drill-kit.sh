# Sourced by drills.sh and outages.sh, after check.sh: 200 sales, the app, and short words for what is done with them.
# $1 is the program.
chmod +x "$1"
program=$(realpath "$1")
out=$PWD/results/$(basename "$0" .sh)
tmp=$(mktemp -d)
mkdir -p "$out"
today=$(TZ=Asia/Manila date +%F)

open_the_venue() {
  source ops/test/settings.sh
  cat crates/server/src/testkit.sql ops/test/sales.sql > "$tmp/start.sql"
  VENUE_SQL=$tmp/start.sql bash ops/test/start-app.sh "$program" "$out"
}
close_the_venue() {
  kill "$(cat "$out/app.pid")" "$(cat "$out/stand-ins.pid")"
  rm -rf "$tmp"
}
ask() { psql "$DATABASE_OWNER_URL" -X -qAt -v ON_ERROR_STOP=1 -c "$1"; }
database() { echo "${DATABASE_OWNER_URL%/*}/$1"; }
empty() { ask "create database $1"; }
# The watcher hears about emails every 2 minutes, so this waits a little longer than that.
wait_for() { for _ in $(seq 150); do "$@" && return 0; sleep 1; done; return 1; }
# usage: clock <moment in Manila, such as 2027-03-03T19:00:00>
clock() { curl -sf -X POST "$PUBLIC_URL/test/clock" -H 'content-type: application/json' -H "origin: $PUBLIC_URL" -d "{\"at\":\"$1+08:00\",\"runs\":true}"; }
signals() { curl -sf "$RESEND_URL/signals" | grep -oE "\"name\":\"$1\",\"ok\":$2" | wc -l; }
heard() { [ "$(signals "$1" "$2")" -gt 0 ]; }
