#!/usr/bin/env bash
# The copies outside: fetched and restored with the runbook's own commands, a night without a copy and a damaged one are
# reported, and the app's login cannot destroy anything. With stand-ins for the storage and the watcher.
# Needs docker, node, pwsh, rclone, age 1.3, the tools of PostgreSQL 18, and an empty PostgreSQL 18.
# usage: ops/test/drills.sh <program>
source "$(dirname "$0")/check.sh"
RUSTFS=rustfs/rustfs@sha256:2b7ab5b97481d4670de29826b09999ec809ad94e1825cec39642023477742620 # 1.1.0
source ops/test/drill-kit.sh

# ---- a storage of our own, the owner's key, 200 sales, and the app
COPY_ENDPOINT=http://localhost:9000 COPY_BUCKET=pickleball COPY_KEY_ID=madeup COPY_KEY_SECRET=madeupmadeup
DOWNLOAD_BUCKET=pickleball-downloads DOWNLOAD_KEY_ID=$COPY_KEY_ID DOWNLOAD_KEY_SECRET=$COPY_KEY_SECRET
docker run -d --name storage -p 9000:9000 -e RUSTFS_ACCESS_KEY=$COPY_KEY_ID -e RUSTFS_SECRET_KEY=$COPY_KEY_SECRET $RUSTFS > /dev/null
export RCLONE_CONFIG=/dev/null RCLONE_CONFIG_COPIES_TYPE=s3 RCLONE_CONFIG_COPIES_PROVIDER=Other RCLONE_CONFIG_COPIES_ENDPOINT=$COPY_ENDPOINT
export RCLONE_CONFIG_COPIES_ACCESS_KEY_ID=$COPY_KEY_ID RCLONE_CONFIG_COPIES_SECRET_ACCESS_KEY=$COPY_KEY_SECRET
for _ in $(seq 60); do rclone mkdir copies:pickleball 2> /dev/null && break; sleep 1; done
rclone mkdir "copies:$DOWNLOAD_BUCKET"
age-keygen -pq -o "$tmp/key" 2> /dev/null
COPY_PUBLIC_KEY=$(age-keygen -y "$tmp/key")
export COPY_ENDPOINT COPY_BUCKET COPY_KEY_ID COPY_KEY_SECRET COPY_PUBLIC_KEY DOWNLOAD_BUCKET DOWNLOAD_KEY_ID DOWNLOAD_KEY_SECRET
open_the_venue || exit 1

all_copied() { [ "$(ask "select count(*) from copy_made where (kind, period) in (('nightly', '$today'), ('tax_archive', '$month'))")" = 2 ]; }
# Every booking, payment and invoice with its amount, as a table. usage: books <database> <file>
books() {
  psql "$(database "$1")" -X -q -v ON_ERROR_STOP=1 --csv -P csv_fieldsep=$'\t' > "$2" <<'SQL'
select 'booking ' || code as name, state || ' ' || total as value from booking
union all select 'payment ' || id, coalesce(decision, 'open') || ' ' || coalesce(amount_arrived, 0) from payment
union all select kind || ' ' || coalesce(number::text, id::text), total::text from sales_document
order by 1
SQL
}

# The app makes the copy of the night first, then the archive of last month, and notes each one when it lies there.
clock "${today}T04:30:00"
month=$(date -d "${today:0:7}-01 -1 month" +%Y-%m)
wait_for all_copied || { echo "no nightly copy or no tax archive"; tail -20 "$out/app.log"; exit 1; }

# ---- the drills
checks_agree() {
  local what
  for what in hourly-copy nightly-copy tax-archive emails document-files; do
    # The real clock runs here, so the copies of this morning can look late or early. What counts is that nothing differs.
    DATABASE_URL=$DATABASE_URL "$program" check "$what" --out "$out/$what" | tee "$tmp/said" || true
    grep -E "^$what: [1-9][0-9]* compared, 0 wrong" "$tmp/said"
  done
}
# The owner's browser gets "Download everything" from the storage and not from the app. Broken off there, it goes on.
download_comes_from_the_storage() {
  local session='__Host-session=made-up-for-the-drill' pass answer link
  ask "insert into session (staff_id, token_hash, signed_in_at, last_used_at)
      select id, sha256('made-up-for-the-drill'), t, t from staff, (values (timestamptz '$today 04:30+08')) v(t) where role = 'owner' limit 1
      on conflict (staff_id) do update set token_hash = excluded.token_hash, signed_in_at = excluded.signed_in_at, last_used_at = excluded.last_used_at"
  ask "insert into backup_code (staff_id, code_hash) select staff_id, sha256('MADEUPFORTHELOAD') from session where token_hash = sha256('made-up-for-the-drill')"
  pass=$(curl -sSf -X POST "$PUBLIC_URL/api/staff/downloads/everything" -o /dev/null -D - -H "cookie: $session" -H "origin: $PUBLIC_URL" \
    -H 'second-step: MADEUPFORTHELOAD' | grep -oiE '__Host-everything=[^;]+')
  answer=$(curl -sSf "$PUBLIC_URL/api/staff/downloads/everything.zip" -o /dev/null -w '%{http_code} %{redirect_url}' -H "cookie: $session; $pass")
  link=${answer#303 }
  [[ $link == "$COPY_ENDPOINT/$DOWNLOAD_BUCKET/download/"* ]]
  [ -z "$(rclone lsf "copies:$COPY_BUCKET" | grep download)" ] # there a second key reads everything
  curl -sSf -r 0-9999 "$link" -o "$tmp/everything.zip"
  curl -sSf -C - "$link" -o "$tmp/everything.zip" -D "$tmp/said"
  grep -i '^content-disposition: attachment; filename="everything-' "$tmp/said"
  unzip -tq "$tmp/everything.zip"
  refuses 403 curl -sSf "${link%%\?*}" # without the sign nobody gets it
}
# The commands of "B. From a copy", as the owner types them. usage: as_in_the_runbook <the hour> <empty database>
as_in_the_runbook() {
  local commands
  commands=$(node ops/test/runbook.mjs "B. From a copy" bash copies:pickleball-live copies:pickleball 2027-03-03T1905 "$1" \
    /c/booking "$PWD" '~/copy' "$tmp/typed/copy" /path/to/copies-key.txt "$tmp/key" 'postgresql://…' "$(database "$2")")
  mkdir "$tmp/typed"
  (cd "$tmp/typed" && bash -euo pipefail -c "$commands")
}
hourly_copy_restores() {
  local hour start=$SECONDS
  hour=$(rclone lsf copies:pickleball/hourly --dirs-only | sort | tail -1)
  empty from_hourly
  as_in_the_runbook "${hour%/}" from_hourly
  echo "restored in $((SECONDS - start)) s"
  [ $((SECONDS - start)) -le 14400 ] # 4 hours; of the owner's own time the drill on the test copy tells
  books booking "$out/books-source.tsv"
  books from_hourly "$out/books-from-hourly.tsv"
  diff "$out/books-source.tsv" "$out/books-from-hourly.tsv"
  [ "$(wc -l < "$out/books-source.tsv")" = 601 ]
  # Numbers of invoices that only people still have are skipped, and a number typed too low changes nothing.
  local last command
  for last in 230 150; do
    command=$(node ops/test/runbook.mjs "After every restore" bash pickleball-booking "$program" 1234 "$last")
    DATABASE_URL=${DATABASE_URL%/*}/from_hourly bash -euo pipefail -c "$command" | grep '^Used up to: invoice 230, credit memo 12\.'
    [ "$(psql "$(database from_hourly)" -At -c "select last_number from number_series where kind = 'invoice'")" = 230 ]
  done
}
# A company whose login has another name and is no superuser. It made booking_app itself, so it may give it a password.
another_company() {
  local at
  at=${DATABASE_OWNER_URL/\/\/*@/\/\/elsewhere:madeup@}
  ask "create role elsewhere login createdb createrole password 'madeup'"
  ask "grant booking_app to elsewhere with admin option"
  psql "$at" -qc 'create database from_elsewhere'
  bash ops/restore.sh "$tmp/typed/copy" "$tmp/key" "${at%/*}/from_elsewhere"
  books from_elsewhere "$out/books-from-elsewhere.tsv"
  diff "$out/books-source.tsv" "$out/books-from-elsewhere.tsv"
  DATABASE_OWNER_URL=${at%/*}/from_elsewhere DATABASE_URL=${DATABASE_URL%/*}/from_elsewhere "$program" migrate
  # The app can use what a later version adds.
  psql "${at%/*}/from_elsewhere" -qc 'create table later (x int)'
  psql "${DATABASE_URL%/*}/from_elsewhere" -v ON_ERROR_STOP=1 -c 'insert into later values (1)'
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
  [ -f "$tmp/manila/tax_archive/$month/about.json" ]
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
# Gives one byte of a file another value. A letter written over it would change nothing where that letter already is.
damage() { # usage: damage <file> <place>
  local old
  old=$(od -An -tu1 -j "$2" -N 1 "$1")
  printf "\\x$(printf %02x $((old ^ 1)))" | dd of="$1" bs=1 seek="$2" conv=notrunc status=none
}
changed_archive_is_reported() {
  local file
  file=$(ls -d "$tmp"/manila/tax_archive/*/*.age | tail -1)
  damage "$file" 100
  refuses 'NOT DONE' fetch "$tmp/manila"
}
damaged_copy_is_found() {
  local file
  file=$(rclone lsf -R "copies:pickleball/nightly/$today" | grep tables)
  rclone copyto "copies:pickleball/nightly/$today/$file" "$tmp/damaged"
  damage "$tmp/damaged" 5000
  rclone copyto "$tmp/damaged" "copies:pickleball/nightly/$today/$file" --ignore-times
  refuses '1 wrong' "$program" check nightly-copy
  rclone copy "copies:pickleball/nightly/$today" "$tmp/broken"
  empty from_broken
  refuses 'is damaged' bash ops/restore.sh "$tmp/broken" "$tmp/key" "$(database from_broken)"
}
no_writing_over() { refuses 'not empty' bash ops/restore.sh "$tmp/typed/copy" "$tmp/key" "$DATABASE_OWNER_URL"; }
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

start_again() {
  local old
  old=$(cat "$out/app.pid")
  kill "$old"
  wait_for eval "! kill -0 $old 2> /dev/null"
  bash ops/test/start-app.sh "$program" "$out"
}
# The commands of "C. Restore one venue", as the owner types them. The other venue keeps its books.
one_venue_comes_back_alone() {
  local at=http://north.localhost:$PORT venue its hour commands
  PLACES=2 "$program" migrate
  venue=$(ask "select open_venue('$at')") # as the page "Venues" does it; the running app opens it by itself
  its=$(database "$venue")
  psql "$its" -qc "insert into staff (name, email, email_key, role, created_at) values ('Dana', 'dana@example.com', 'dana@example.com', 'owner', now())"
  copied() { [ "$(psql "$its" -At -c "select count(*) from copy_made where kind = 'hourly'")" -ge 1 ]; }
  wait_for copied
  hour=$(rclone lsf "copies:pickleball/$venue/hourly" --dirs-only | sort | tail -1)
  psql "$its" -qc "update staff set name = 'Lost' where name = 'Dana'"
  books booking "$out/books-before.tsv"
  commands=$(node ops/test/runbook.mjs "C. Restore one venue" bash copies:pickleball-live copies:pickleball 2027-03-03T1905 "$hour" \
    'postgresql://…' "${DATABASE_OWNER_URL%/*}" venue_1a2b3c4d5e "$venue" before_1a2b3c4d5e before_north \
    '~/copy' "$tmp/one-venue" /path/to/copies-key.txt "$tmp/key")
  bash -euo pipefail -c "$commands" > "$tmp/one-venue.txt"
  cat "$tmp/one-venue.txt"
  grep -F "venue: $at" "$tmp/one-venue.txt" # the copy says whose it is
  curl -sf "$PUBLIC_URL/readyz" | grep '^ready'
  start_again
  [ "$(psql "$its" -At -c 'select name from staff')" = Dana ]
  [ "$(ask "select datallowconn from pg_database where datname = 'before_north'")" = f ] # kept, and nobody gets in
  curl -sf -H "host: ${at#http://}" "$PUBLIC_URL/api/venue" > /dev/null
  refuses 'Which venue' "$program" after-restore --last-invoice 0 --last-credit-memo 0
  "$program" after-restore --venue "$at" --last-invoice 0 --last-credit-memo 0 | grep -Fx "$at"
  books booking "$out/books-after.tsv"
  diff "$out/books-before.tsv" "$out/books-after.tsv"
}
# Without PLACES there is room for as many venues as the database has connections for. An update is the tightest moment,
# because two copies of the app run side by side. Here it takes 250, which is enough for 30.
# All of them at the same moment.
serves_all() { ask "select substr(address, 8) from other_venue" | xargs -P 30 -I{} curl -sSf --max-time 5 -o /dev/null -H 'host: {}' "http://localhost:$1/readyz"; }
# What the drill below stumbled over: the connections, and the last troubles of both copies.
why_not() {
  ask "select count(*), usename, state, left(query, 60) from pg_stat_activity group by 2, 3, 4 order by 1 desc limit 15" || true
  grep -hE 'WARN|ERROR' "$out/app.log" "$out/second.log" | tail -12 | cut -c1-300 || true
}
thirty_venues_fit() {
  local n=0 round second now most=0 late=0
  trap '[ $? = 0 ] || why_not' EXIT
  ask "alter system set max_connections = 250"
  docker restart "$(docker ps -q --filter ancestor=postgres:18)" > /dev/null
  wait_for ask "select 1" > /dev/null 2>&1
  for round in 1 2 3 4; do
    env -u PLACES "$program" migrate > /dev/null
    PLACES=30 start_again # a deploy makes the places and starts the app anew
    for _ in $(seq 9); do
      n=$((n + 1))
      ask "select open_venue('http://v$n.localhost:$PORT')" > /dev/null # the last round has one place only
    done
  done
  [ "$(ask 'select count(*) from other_venue')" = 29 ]
  wait_for serves_all "$PORT" 2> /dev/null
  env -u DATABASE_OWNER_URL PORT=$((PORT + 1)) "$program" serve > "$out/second.log" 2>&1 &
  second=$!
  wait_for serves_all $((PORT + 1)) 2> /dev/null
  # Everybody visits every venue once a second, while each venue makes its first copies.
  for _ in $(seq 60); do
    serves_all "$PORT" || late=$((late + 1))
    serves_all $((PORT + 1)) || late=$((late + 1))
    now=$(ask "select count(*) from pg_stat_activity where usename = 'booking_app'")
    [ "$now" -le "$most" ] || most=$now
    sleep 1
  done
  echo "two copies of the app with 30 venues each: $most connections at most, $now at the end, $late times somebody waited too long"
  kill $second
  wait $second || true
  ! grep -hm 3 'too many' "$out/app.log" "$out/second.log" || return 1
  [ "$most" -le 242 ] && [ "$late" = 0 ] # 8 for each venue, and each copy of the app makes one dump at a time
}

check data_derived_reconciles_every_copy_agrees_with_the_database checks_agree
check fr_62_everything_comes_from_the_storage_and_goes_on_when_broken_off download_comes_from_the_storage
check "data_restore_drill_hourly_copy_gives_the_same_books sc_9_a_lost_database_comes_back_from_the_hourly_copy nfr_31_restore_with_the_commands_of_the_runbook" hourly_copy_restores
check data_restore_drill_app_starts_from_the_hourly_copy app_starts_from_it
check data_restore_drill_loads_at_a_company_with_another_login another_company
check data_restore_drill_never_writes_over_a_database no_writing_over
check "data_copy_philippines_the_night_arrives_and_can_be_restored sc_9_the_night_arrives_and_can_be_restored" night_arrives
check "data_copy_philippines_a_night_without_a_copy_is_reported watch_3_a_night_without_a_copy_is_reported sc_9_a_night_without_a_copy_is_reported" night_missing_is_reported
check "nfr_10_a_changed_tax_archive_is_reported_and_kept data_derived_reconciles_a_changed_tax_archive_is_found" changed_archive_is_reported
check data_derived_reconciles_a_damaged_copy_is_found damaged_copy_is_found
check threat_database_attack_the_login_of_the_app_cannot_destroy_records login_of_the_app_is_weak
check "fr_63_one_venue_comes_back_alone nfr_32_one_venue_comes_back_alone" one_venue_comes_back_alone
check fr_64_thirty_venues_fit_while_an_update_runs thirty_venues_fit
check watch_2_without_an_hourly_copy_there_is_no_signal no_copy_no_signal
close_the_venue
docker rm -f storage > /dev/null
exit $failed
