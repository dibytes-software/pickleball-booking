#!/usr/bin/env bash
# Starts the finished program for a test the way Railway does: migrate, then serve. Beside it run the stand-ins for
# Resend and the watcher. Needs node and PostgreSQL 18 at DATABASE_OWNER_URL.
# usage: ops/test/start-app.sh <program> [log folder]
#   The settings are in settings.sh; one set outside wins. VENUE_SQL=<file> is run once the tables are there.
#   MIGRATE=no starts the program on the tables as they are.
# Returns when the app answers. The process numbers are in <log folder>/app.pid and <log folder>/stand-ins.pid.
set -euo pipefail
cd "$(dirname "$0")/../.."
chmod +x "$1" # an artifact of GitHub loses it
program=$(realpath "$1") logs=${2:-results/app}
mkdir -p "$logs" results/outside
source ops/test/settings.sh

[ "${MIGRATE:-yes}" = no ] || "$program" migrate
if [ -n "${VENUE_SQL:-}" ]; then psql "$DATABASE_OWNER_URL" -qv ON_ERROR_STOP=1 -f "$VENUE_SQL"; fi
if ! curl -s "http://localhost:$STAND_INS_PORT" > /dev/null; then
  nohup node ops/test/stand-ins.mjs "$STAND_INS_PORT" > "$logs/stand-ins.log" 2>&1 &
  echo $! > "$logs/stand-ins.pid"
fi
nohup env -u DATABASE_OWNER_URL "$program" serve >> "$logs/app.log" 2>&1 &
echo $! > "$logs/app.pid"
for _ in $(seq 60); do
  if curl -sf "http://localhost:$PORT/healthz" > /dev/null; then exit 0; fi
  kill -0 "$(cat "$logs/app.pid")" 2> /dev/null || break
  sleep 0.5
done
echo "The app did not start:"
tail -20 "$logs/app.log"
exit 1
