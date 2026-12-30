#!/usr/bin/env bash
# Starts the finished program for a test the way Railway does: migrate, then serve. Beside it run the stand-ins for
# Resend and the watcher. Needs node and PostgreSQL 18 at DATABASE_OWNER_URL.
# usage: ops/test/start-app.sh <program> [log folder]
#   A value set outside wins over the ones below. VENUE_SQL=<file> is run once the tables are there.
# Returns when the app answers. The process numbers are in <log folder>/app.pid and <log folder>/stand-ins.pid.
set -euo pipefail
cd "$(dirname "$0")/../.."
chmod +x "$1" # an artifact of GitHub loses it
program=$(realpath "$1") logs=${2:-results/app}
mkdir -p "$logs/outside" # where the copies go instead of the storage outside
set -a
# Made up for tests. No value here opens anything anywhere.
: "${DATABASE_OWNER_URL:=postgres://postgres:ci-only@localhost:5432/booking}"
# In CI DATABASE_URL is the login of the owner of the tables, for sqlx. The app must never run with that one.
DATABASE_URL=${APP_DATABASE_URL:-postgres://booking_app:madeupmadeupmadeup@localhost:5432/booking}
: "${PORT:=8080}"
: "${PUBLIC_URL:=http://localhost:$PORT}"
: "${SECRET_KEY:=bWFkZS11cC1tYWRlLXVwLW1hZGUtdXAtbWFkZS11cCE=}"
: "${STAND_INS_PORT:=8025}"
: "${RESEND_URL:=http://localhost:$STAND_INS_PORT}"
: "${RESEND_API_KEY:=made-up}"
: "${RESEND_WEBHOOK_SECRET:=whsec_bWFkZS11cC1mb3ItdGVzdHM=}"
: "${MAIL_FROM:=Test Courts <courts@example.com>}"
: "${METRICS_TOKEN:=made-up}"
: "${LIMIT_FACTOR:=100}"
: "${COPY_ENDPOINT:=file://$PWD/$logs/outside}"
: "${COPY_BUCKET:=made-up}"
: "${COPY_KEY_ID:=made-up}"
: "${COPY_KEY_SECRET:=made-up}"
: "${COPY_PUBLIC_KEY:=$(cat ops/test/copy-key.pub)}"
: "${WATCH_HOURLY_COPY_URL:=$RESEND_URL/watch/hourly-copy}"
: "${WATCH_NIGHTLY_CHECK_URL:=$RESEND_URL/watch/nightly-check}"
: "${WATCH_EMAILS_URL:=$RESEND_URL/watch/emails}"
set +a

"$program" migrate
if [ -n "${VENUE_SQL:-}" ]; then psql "$DATABASE_OWNER_URL" -qv ON_ERROR_STOP=1 -f "$VENUE_SQL"; fi
nohup node ops/test/stand-ins.mjs "$STAND_INS_PORT" > "$logs/stand-ins.log" 2>&1 &
echo $! > "$logs/stand-ins.pid"
nohup env -u DATABASE_OWNER_URL "$program" serve > "$logs/app.log" 2>&1 &
echo $! > "$logs/app.pid"
for _ in $(seq 60); do
  if curl -sf "http://localhost:$PORT/healthz" > /dev/null; then exit 0; fi
  kill -0 "$(cat "$logs/app.pid")" 2> /dev/null || break
  sleep 0.5
done
echo "The app did not start:"
tail -20 "$logs/app.log"
exit 1
