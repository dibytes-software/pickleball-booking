#!/usr/bin/env bash
# Starts the finished program with five years of made-up data, at 5 PM in Manila. usage: ops/load/start.sh <program>
# With REAL_FILES=1 the papers and pictures are as large as real ones (five-years.sql).
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p results
{ echo "\\set real_files ${REAL_FILES:-0}"; cat crates/server/src/testkit.sql ops/load/five-years.sql; } > results/venue.sql
# 5 PM from the first moment: an email made at 5:06 would wait until a clock that was set back to 5 PM gets there.
export TEST_CLOCK=$(TZ=Asia/Manila date +%F)T17:00:00+08:00
# The limits per connection are only raised on a test copy, and a test copy needs one address for all its emails.
time TEST_COPY=true MAIL_ONLY_TO=load@example.com LIMIT_FACTOR=1000 COPY_ENDPOINT=file:///tmp VENUE_SQL=results/venue.sql bash ops/test/start-app.sh "$1"
rm results/venue.sql
