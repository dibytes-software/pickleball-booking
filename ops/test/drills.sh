#!/usr/bin/env bash
# What happens when something breaks: the copies are fetched and restored, a night without a copy is reported, a damaged
# copy is found, the app's login cannot destroy anything, a hard stop loses no answer, an update can be undone.
# With stand-ins for the storage and the watcher.
# Needs docker, node, pwsh, rclone, age 1.3, the tools of PostgreSQL 18, and an empty PostgreSQL 18.
# usage: ops/test/drills.sh <program> [the program of the version before]
source "$(dirname "$0")/check.sh"
RUSTFS=rustfs/rustfs@sha256:2b7ab5b97481d4670de29826b09999ec809ad94e1825cec39642023477742620 # 1.1.0
chmod +x "$1"
program=$(realpath "$1") before=${2:-}
out=$PWD/results/drills
tmp=$(mktemp -d)
mkdir -p "$out"

# ---- a storage of our own, the owner's key, 200 sales, and the app
COPY_ENDPOINT=http://localhost:9000 COPY_BUCKET=pickleball COPY_KEY_ID=madeup COPY_KEY_SECRET=madeupmadeup
docker run -d --name storage -p 9000:9000 -e RUSTFS_ACCESS_KEY=$COPY_KEY_ID -e RUSTFS_SECRET_KEY=$COPY_KEY_SECRET $RUSTFS > /dev/null
export RCLONE_CONFIG=/dev/null RCLONE_CONFIG_COPIES_TYPE=s3 RCLONE_CONFIG_COPIES_PROVIDER=Other RCLONE_CONFIG_COPIES_ENDPOINT=$COPY_ENDPOINT
export RCLONE_CONFIG_COPIES_ACCESS_KEY_ID=$COPY_KEY_ID RCLONE_CONFIG_COPIES_SECRET_ACCESS_KEY=$COPY_KEY_SECRET
for _ in $(seq 60); do rclone mkdir copies:pickleball 2> /dev/null && break; sleep 1; done
age-keygen -pq -o "$tmp/key" 2> /dev/null
COPY_PUBLIC_KEY=$(age-keygen -y "$tmp/key")
export COPY_ENDPOINT COPY_BUCKET COPY_KEY_ID COPY_KEY_SECRET COPY_PUBLIC_KEY
source ops/test/settings.sh
cat crates/server/src/testkit.sql ops/test/sales.sql > "$tmp/start.sql"
VENUE_SQL=$tmp/start.sql bash ops/test/start-app.sh "$program" "$out" || exit 1

today=$(TZ=Asia/Manila date +%F)
lay() { rclone lsf "copies:pickleball/$1/about.json" 2> /dev/null | grep -q about.json; }
wait_for() { for _ in $(seq 100); do "$@" && return 0; sleep 1; done; return 1; }
clock() { curl -sf -X POST "$PUBLIC_URL/test/clock" -H 'content-type: application/json' -H "origin: $PUBLIC_URL" -d "{\"at\":\"$1+08:00\",\"runs\":true}"; }
signals() { curl -sf "$RESEND_URL/signals" | grep -oE "\"name\":\"$1\",\"ok\":$2" | wc -l; }
database() { echo "${DATABASE_OWNER_URL%/*}/$1"; }
empty() { psql "$DATABASE_OWNER_URL" -qc "create database $1"; }
# Every booking, payment and invoice with its amount, as a table. usage: books <database> <file>
books() {
  psql "$(database "$1")" -X -q -v ON_ERROR_STOP=1 --csv -P csv_fieldsep=$'\t' > "$2" <<'SQL'
select 'booking ' || code as name, state || ' ' || total as value from booking
union all select 'payment ' || id, coalesce(decision, 'open') || ' ' || coalesce(amount_arrived, 0) from payment
union all select kind || ' ' || coalesce(number::text, id::text), total::text from sales_document
order by 1
SQL
}

clock "${today}T04:30:00"
wait_for lay "nightly/$today" || { echo "no nightly copy"; tail -20 "$out/app.log"; exit 1; }

# ---- the drills
checks_agree() {
  local what
  for what in hourly-copy nightly-copy tax-archive emails document-files; do
    # The real clock runs here, so the copies of this morning can look late or early. What counts is that nothing differs.
    DATABASE_URL=$DATABASE_URL "$program" check "$what" --out "$out/$what" | tee "$tmp/said" || true
    grep -E "^$what: [1-9][0-9]* compared, 0 wrong" "$tmp/said"
  done
}
hourly_copy_restores() {
  local hour
  hour=$(rclone lsf copies:pickleball/hourly --dirs-only | sort | tail -1)
  rclone copy "copies:pickleball/hourly/$hour" "$tmp/hourly"
  empty from_hourly
  local start=$SECONDS
  bash ops/restore.sh "$tmp/hourly" "$tmp/key" "$(database from_hourly)"
  echo "restored in $((SECONDS - start)) s"
  books booking "$out/books-source.tsv"
  books from_hourly "$out/books-from-hourly.tsv"
  diff "$out/books-source.tsv" "$out/books-from-hourly.tsv"
  [ "$(wc -l < "$out/books-source.tsv")" = 601 ]
}
app_starts_from_it() {
  PORT=8081 PUBLIC_URL=http://localhost:8081 DATABASE_OWNER_URL=$(database from_hourly) \
    APP_DATABASE_URL=${DATABASE_URL%/*}/from_hourly COPY_ENDPOINT=file://$tmp \
    bash ops/test/start-app.sh "$program" "$out/from-hourly"
  curl -sf http://localhost:8081/readyz | grep '^ready'
  kill "$(cat "$out/from-hourly/app.pid")"
}
fetch() { # usage: fetch <folder>: what the computer in the Philippines does every morning
  printf '{"storage":"copies:pickleball","folder":"%s","watcher":"%s/watch/nightly-copy"}' "$1" "$RESEND_URL" > "$tmp/fetch.json"
  mkdir -p "$1" && pwsh -NoProfile -File ops/fetch-nightly.ps1 -Settings "$tmp/fetch.json"
}
night_arrives() {
  fetch "$tmp/manila"
  [ "$(signals nightly-copy true)" = 1 ]
  [ -f "$tmp/manila/tax_archive/$(date -d "${today:0:7}-01 -1 month" +%Y-%m)/about.json" ]
  grep -rq "Ana Cruz" "$tmp/manila" && { echo "readable without the key"; return 1; }
  empty from_nightly
  bash ops/restore.sh "$tmp/manila/nightly/$today" "$tmp/key" "$(database from_nightly)"
  books from_nightly "$out/books-from-nightly.tsv"
  diff "$out/books-source.tsv" "$out/books-from-nightly.tsv"
  # No month had its archive yet when this copy was made, so it holds every invoice file.
  [ "$(psql "$(database from_nightly)" -At -c 'select count(*) from document_file')" = 200 ]
}
night_missing_is_reported() {
  rclone moveto "copies:pickleball/nightly/$today" "copies:pickleball/elsewhere"
  refuses 'NOT DONE' fetch "$tmp/manila-2"
  rclone moveto "copies:pickleball/elsewhere" "copies:pickleball/nightly/$today"
  [ "$(signals nightly-copy false)" = 1 ]
}
changed_archive_is_reported() {
  local file
  file=$(ls -d "$tmp"/manila/tax_archive/*/*.age | tail -1)
  printf 'x' | dd of="$file" bs=1 seek=100 conv=notrunc status=none
  refuses 'NOT DONE' fetch "$tmp/manila"
}
damaged_copy_is_found() {
  local file
  file=$(rclone lsf -R "copies:pickleball/nightly/$today" | grep tables)
  rclone copyto "copies:pickleball/nightly/$today/$file" "$tmp/damaged"
  printf 'x' | dd of="$tmp/damaged" bs=1 seek=5000 conv=notrunc status=none
  rclone copyto "$tmp/damaged" "copies:pickleball/nightly/$today/$file" --ignore-times
  refuses '1 wrong' "$program" check nightly-copy
  rclone copy "copies:pickleball/nightly/$today" "$tmp/broken"
  empty from_broken
  refuses 'is damaged' bash ops/restore.sh "$tmp/broken" "$tmp/key" "$(database from_broken)"
}
no_writing_over() { refuses 'not empty' bash ops/restore.sh "$tmp/hourly" "$tmp/key" "$DATABASE_OWNER_URL"; }
no_copy_no_signal() {
  docker stop storage > /dev/null
  local before
  before=$(signals hourly-copy true)
  clock "${today}T05:30:00"
  sleep 70
  [ "$(signals hourly-copy true)" = "$before" ] && [ "$before" -ge 1 ]
}
login_of_the_app_is_weak() {
  local sql
  for sql in 'drop table booking' 'alter table booking add x int' 'delete from sales_document' 'truncate activity_log' \
    "update activity_log set who = 'x'" 'update sales_document set total = 1' "create table x (y int)" \
    'alter table activity_log disable trigger user' 'create role thief superuser'; do
    refuses 'must be owner|permission denied' psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c "$sql"
  done
}
hard_stop() {
  local postgres
  postgres=$(docker ps -q --filter ancestor=postgres:18)
  node ops/test/hard-stop.mjs "$PUBLIC_URL" "$(cat "$out/app.pid")" "$postgres" "$tmp/codes"
  docker start "$postgres" > /dev/null
  wait_for psql "$DATABASE_OWNER_URL" -qc 'select 1' > /dev/null 2>&1
  [ "$(psql "$DATABASE_OWNER_URL" -At -c 'show fsync' -c 'show synchronous_commit' | xargs)" = "on on" ]
  MIGRATE=no bash ops/test/start-app.sh "$program" "$out"
  psql "$DATABASE_OWNER_URL" -At -c 'select code from booking join booking_line on booking_id = id' | sort > "$tmp/there"
  [ -z "$(sort "$tmp/codes" | comm -23 - "$tmp/there")" ]
}
# As Railway does it: stop, bring the tables up to date, start. usage: change_to <program>
change_to() {
  local old
  old=$(cat "$out/app.pid")
  kill "$old"
  while kill -0 "$old" 2> /dev/null; do sleep 0.2; done
  bash ops/test/start-app.sh "$1" "$out"
  curl -sf "$PUBLIC_URL/readyz" | grep '^ready'
}
# One court hour, taken as a player does; says the private link. usage: book <days from today>
book() {
  curl -sSf "$PUBLIC_URL/api/bookings" -H 'content-type: application/json' -H "origin: $PUBLIC_URL" -H "idempotency-key: $(cat /proc/sys/kernel/random/uuid)" \
    -d "{\"court_id\":1,\"hours\":[\"$(TZ=Asia/Manila date -d "+$1 days" +%F)T10:00:00+08:00\"],\"name\":\"Leo Santos\",
      \"email\":\"leo$1@example.com\",\"mobile\":\"0917 556 00$1\",\"company\":null,\"discount\":null}" | grep -oE '"link":"[^"]+"' | cut -d'"' -f4 | sed 's/.*#//'
}
undone_after_a_table_change() {
  psql "$DATABASE_OWNER_URL" -qv ON_ERROR_STOP=1 <<'SQL'
alter table booking add column later_note text;
update booking set later_note = 'written by the newer version';
insert into _sqlx_migrations (version, description, success, checksum, execution_time) values (9999, 'later', true, '\x00', 0);
SQL
  change_to "$program"
  book 10
}
old_on_new() {
  chmod +x "$before"
  change_to "$before"
  book 11 > "$tmp/by-the-old-one"
}
new_reads_old() {
  change_to "$program"
  curl -sSf "$PUBLIC_URL/api/booking" -H "authorization: Booking $(cat "$tmp/by-the-old-one")" | grep -o '"name":"Leo Santos"'
  book 12
}

check data_derived_reconciles_every_copy_agrees_with_the_database checks_agree
check data_restore_drill_hourly_copy_gives_the_same_books hourly_copy_restores
check data_restore_drill_app_starts_from_the_hourly_copy app_starts_from_it
check data_restore_drill_never_writes_over_a_database no_writing_over
check data_copy_philippines_the_night_arrives_and_can_be_restored night_arrives
check data_copy_philippines_a_night_without_a_copy_is_reported night_missing_is_reported
check nfr_10_a_changed_tax_archive_is_reported_and_kept changed_archive_is_reported
check data_derived_reconciles_a_damaged_copy_is_found damaged_copy_is_found
check threat_database_attack_the_login_of_the_app_cannot_destroy_records login_of_the_app_is_weak
check watch_2_without_an_hourly_copy_there_is_no_signal no_copy_no_signal
check data_durable_ack_nothing_answered_is_lost_in_a_hard_stop hard_stop
if [ -n "$before" ]; then
  check data_migrations_safe_old_version_on_the_new_database old_on_new
  check data_migrations_safe_new_version_reads_old_data new_reads_old
else
  echo "::warning::No program of the version before in the cache, so that drill did not run."
fi
check rollback_keeps_data_an_older_version_runs_on_newer_tables undone_after_a_table_change
kill "$(cat "$out/app.pid")" "$(cat "$out/stand-ins.pid")"
docker rm -f storage > /dev/null
rm -rf "$tmp"
exit $failed
