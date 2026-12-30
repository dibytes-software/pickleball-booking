#!/usr/bin/env bash
# Starts the finished program with five years of made-up data, at 5 PM in Manila. usage: ops/load/start.sh <program>
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p results
cat crates/server/src/testkit.sql ops/load/five-years.sql > results/venue.sql
# The limits per connection are only raised on a test copy, and a test copy needs one address for all its emails.
time TEST_COPY=true MAIL_ONLY_TO=load@example.com LIMIT_FACTOR=1000 COPY_ENDPOINT=file:///tmp VENUE_SQL=results/venue.sql bash ops/test/start-app.sh "$1"
rm results/venue.sql
at=$(psql "${DATABASE_OWNER_URL:-$DATABASE_URL}" -qAtXc "select max(play_day) - 30 || 'T17:00:00+08:00' from booking")
curl -sf localhost:8080/test/clock -H 'content-type: application/json' -H 'origin: http://localhost:8080' -d "{\"at\":\"$at\",\"runs\":true}"
