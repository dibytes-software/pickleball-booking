#!/usr/bin/env bash
# What happens when something stops or is stolen: the mail service, the database, the program, every secret, a bad update.
# With stand-ins for the mail service and the watcher.
# Needs docker, node, openssl, psql 18, and an empty PostgreSQL 18.
# usage: ops/test/outages.sh <program> [the program of the version before]
source "$(dirname "$0")/check.sh"
source ops/test/drill-kit.sh
before=${2:-}
open_the_venue || exit 1
postgres=$(docker ps -q --filter ancestor=postgres:18)
ask "insert into session (staff_id, token_hash, signed_in_at, last_used_at)
  select id, sha256('made-up-for-ben'), now(), now() from staff where name = 'Ben'"

status() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
# The text of the first email to this address that has these words. usage: mail_text <address> <words>
mail_text() {
  curl -sf "$RESEND_URL/outbox?to=$1" | node -e '
    const mail = JSON.parse(require("fs").readFileSync(0, "utf8")).find((m) => `${m.subject} ${m.text}`.includes(process.argv[1]))
    if (!mail) process.exit(1)
    console.log(mail.text)' "$2"
}
in_manila() { TZ=Asia/Manila date -d "$1" +%FT%T; }

list_of_the_day() {
  local day person name
  day=$(ask 'select max(play_day) from booking')
  ask "select b.code, b.name from booking b join court c on c.id = b.court_id where play_day = '$day' order by starts_at, position" > "$tmp/day"
  [ "$(wc -l < "$tmp/day")" -ge 4 ]
  clock "${day}T05:00:00" # the venue opens at 6
  for person in ben mia carla; do
    wait_for mail_text "$person@example.com" "$(sed -n '1s/|.*//p' "$tmp/day")" > "$tmp/list"
    diff <(cut -d'|' -f1 "$tmp/day") <(grep -oE 'DR[0-9]{3}' "$tmp/list" | awk '!seen[$0]++')
    while IFS='|' read -r _ name; do grep -qF "$name" "$tmp/list"; done < "$tmp/day"
  done
}
emails_stop() {
  curl -sf -X POST "$RESEND_URL/down" > /dev/null
  clock "$(in_manila now)"
  node ops/test/people.mjs sale 3 made-up-for-ben > "$tmp/sale"
  [ "$(ask "select state from booking where code = '$(cut -d' ' -f1 "$tmp/sale")'")" = confirmed ]
  if heard emails false; then echo "too early"; return 1; fi
  # The program looks at this every 2 minutes, and when it starts. So it starts again half an hour later.
  TEST_CLOCK=$(in_manila '+32 minutes')+08:00 change_to "$program"
  wait_for heard emails false
}
emails_go_out() {
  curl -sf -X POST "$RESEND_URL/up" > /dev/null
  clock "$(in_manila '+3 hours')"
  wait_for mail_text leo3@example.com "$(cut -d' ' -f1 "$tmp/sale")" > /dev/null
  sleep 5 # a second one would come at once
  curl -sf "$RESEND_URL/outbox?to=leo3@example.com" | node -e '
    const mails = JSON.parse(require("fs").readFileSync(0, "utf8"))
    const subjects = mails.map((m) => m.subject)
    console.log(subjects)
    const door = mails.filter((m) => (m.attachments ?? []).some((a) => a.content_id === "door-code"))
    if (new Set(subjects).size !== subjects.length || door.length !== 1) process.exit(1)'
}
database_away() {
  docker stop "$postgres" > /dev/null
  [ "$(status "$PUBLIC_URL/healthz") $(status "$PUBLIC_URL/readyz")" = "200 503" ]
  docker start "$postgres" > /dev/null
  wait_for curl -sfo /dev/null "$PUBLIC_URL/readyz"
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
owner_comes_back() { # RUNBOOK, part 7. Carla of the test venue has no password and no authenticator, as after step 1.
  local link
  link=$(curl -sf "$PUBLIC_URL/api/staff/first" -H 'content-type: application/json' -H "origin: $PUBLIC_URL" \
    -d "{\"code\":\"$SETUP_CODE\",\"name\":\"Carla\",\"email\":\"carla@example.com\"}" | grep -oE 'https?://[^"]+#[^"]+')
  node ops/test/people.mjs set-up "$link" > "$tmp/authenticator"
  [ "$(node ops/test/people.mjs sign-in "$(cat "$tmp/authenticator")" 200)" = Carla ]
}
# usage: all_works <minutes>: later than the code used last
all_works() {
  change_to "$program"
  [ "$(node ops/test/people.mjs sign-in "$(cat "$tmp/authenticator")" "$1")" = Carla ]
  curl -sf "$PUBLIC_URL/api/booking" -H "authorization: Booking $(cut -d' ' -f2 "$tmp/sale")" | grep -o "\"code\":\"$(cut -d' ' -f1 "$tmp/sale")\""
  [ "$(status "$PUBLIC_URL/metrics" -H "authorization: Bearer $METRICS_TOKEN")" = 200 ]
}
old_secrets_are_refused() {
  refuses 'SECRET_KEY does not open' env SECRET_KEY="$old_key" timeout 20 "$program" serve
  refuses 'password authentication failed' psql "$old_login" -c 'select 1'
  [ "$(status "$PUBLIC_URL/metrics" -H "authorization: Bearer $old_metrics")" = 404 ]
}

hard_stop() {
  node ops/test/hard-stop.mjs "$PUBLIC_URL" "$(cat "$out/app.pid")" "$postgres" "$tmp/codes"
  if curl -s "$PUBLIC_URL/readyz"; then echo "the watcher would not notice"; return 1; fi
  docker start "$postgres" > /dev/null
  wait_for ask 'select 1' > /dev/null 2>&1
  [ "$(psql "$DATABASE_OWNER_URL" -At -c 'show fsync' -c 'show synchronous_commit' | xargs)" = "on on" ]
  MIGRATE=no bash ops/test/start-app.sh "$program" "$out"
  ask 'select code from booking join booking_line on booking_id = id' | sort > "$tmp/there"
  [ -z "$(sort "$tmp/codes" | comm -23 - "$tmp/there")" ]
}
sees() { [ "$(ask "select exists ($1)")" = t ]; }
# Mia presses "Money arrived, approve". Says the status. usage: approve <payment>|<amount> <the press>
approve() {
  status "$PUBLIC_URL/api/staff/payments/${1%|*}/approve" -H 'content-type: application/json' -H "origin: $PUBLIC_URL" \
    -H 'cookie: __Host-session=made-up-for-mia' -H "idempotency-key: $2" \
    -d "{\"amount_arrived\":\"${1#*|}\",\"reuse_reason\":\"Every made-up proof has this picture\"}"
}
# How many approvals, invoices and emails with an invoice this booking has.
made_for() {
  ask "select (select count(*) from payment where booking_id = b.id and decision = 'approved'),
    (select count(*) from sales_document where booking_id = b.id and kind = 'invoice'),
    (select count(*) from email where booking_id = b.id and kind = 'yours') from booking b where code = '$1'"
}
# The program dies in an approval and starts again. Then Mia presses again, twice, and once more on a page loaded anew.
# usage: killed_in_an_approval <days ahead> <made_for after the restart> [what somebody else locks, so that it stops there]
killed_in_an_approval() {
  local code payment press
  code=$(node ops/test/people.mjs proof "$1")
  payment=$(ask "select p.id, amount_due from payment p join booking b on b.id = booking_id where code = '$code'")
  press=$(cat /proc/sys/kernel/random/uuid)
  if [ -n "${3:-}" ]; then
    psql "$DATABASE_OWNER_URL" -X -c "$3; select pg_sleep(60)" > /dev/null 2>&1 &
    wait_for sees "select from pg_stat_activity where wait_event = 'PgSleep'"
  fi
  approve "$payment" "$press" > /dev/null &
  if [ -n "${3:-}" ]; then
    wait_for sees "select from pg_stat_activity where usename = 'booking_app' and wait_event_type = 'Lock'"
  else
    wait_for sees "select from booking where code = '$code' and state = 'confirmed'"
  fi
  kill -9 "$(cat "$out/app.pid")"
  ask "select pg_terminate_backend(pid) from pg_stat_activity where wait_event = 'PgSleep'" > /dev/null
  MIGRATE=no bash ops/test/start-app.sh "$program" "$out"
  [ "$(made_for "$code")" = "$2" ]
  approve "$payment" "$press" > "$tmp/first" &
  [ "$(approve "$payment" "$press")" = 200 ]
  wait $!
  [ "$(cat "$tmp/first")" = 200 ]
  [ "$(approve "$payment" "$(cat /proc/sys/kernel/random/uuid)")" = 409 ]
  [ "$(made_for "$code")" = '1|1|1' ]
}
killed_during_approvals() {
  local n
  ask "update venue set certificate_number = 'AC_000_032027_000001', certificate_date = current_date,
      permit_number = 'PERMIT-2027-0001', permit_date = current_date, invoices_since = now();
    insert into session (staff_id, token_hash, signed_in_at, last_used_at)
      select id, sha256('made-up-for-mia'), now(), now() from staff where name = 'Mia'"
  killed_in_an_approval 21 '0|0|0' 'select from payment where decision is null for update'
  killed_in_an_approval 22 '0|0|0' 'select from number_series for update'
  killed_in_an_approval 23 '0|0|0' "select pg_advisory_xact_lock(hashtext('activity_log'))"
  killed_in_an_approval 24 '1|1|1' # all is saved, and nobody has heard of it
  sees "select 1 from sales_document where kind = 'invoice' having max(number) = count(*)" # no number is lost
  for n in 21 22 23 24; do wait_for mail_text "leo$n@example.com" 'Court 2 is yours' > /dev/null; done
  sleep 5 # a second one would come at once
  for n in 21 22 23 24; do
    curl -sf "$RESEND_URL/outbox?to=leo$n@example.com" | node -e '
      const subjects = JSON.parse(require("fs").readFileSync(0, "utf8")).map((m) => m.subject).join(", ")
      console.log(subjects)
      if (subjects !== "We are checking your payment, Court 2 is yours") process.exit(1)'
  done
}
# One court hour, taken as a player does; says the private link. usage: book <days from today>
book() {
  curl -sSf "$PUBLIC_URL/api/bookings" -H 'content-type: application/json' -H "origin: $PUBLIC_URL" -H "idempotency-key: $(cat /proc/sys/kernel/random/uuid)" \
    -d "{\"court_id\":1,\"hours\":[\"$(TZ=Asia/Manila date -d "+$1 days" +%F)T10:00:00+08:00\"],\"name\":\"Leo Santos\",
      \"email\":\"leo$1@example.com\",\"mobile\":\"0917 556 00$1\",\"company\":null,\"discount\":null}" | grep -oE '"link":"[^"]+"' | cut -d'"' -f4 | sed 's/.*#//'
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
# A newer version changed a table and wrote to it, and the owner puts the one before back. Then SC-1: Leo books and pays, Ben
# approves, and the confirmation arrives. Without a program of the version before, the one of now takes its place.
undone_after_a_table_change() {
  local start=$SECONDS
  psql "$DATABASE_OWNER_URL" -qv ON_ERROR_STOP=1 <<'SQL'
alter table booking add column later_note text;
update booking set later_note = 'written by the newer version';
insert into _sqlx_migrations (version, description, success, checksum, execution_time) values (9999, 'later', true, '\x00', 0);
SQL
  ask 'select id, total, later_note from booking order by id' > "$tmp/newer"
  change_to "${before:-$program}"
  curl -sSf "$PUBLIC_URL/api/booking" -H "authorization: Booking $(cut -d' ' -f2 "$tmp/sale")" | grep -o '"name":"Leo Santos"'
  node ops/test/people.mjs sale 6 made-up-for-ben
  wait_for door_code_for leo6@example.com
  [ $((SECONDS - start)) -le 900 ]
  ask 'select id, total, later_note from booking where later_note is not null order by id' | diff "$tmp/newer" -
}
door_code_for() { curl -sf "$RESEND_URL/outbox?to=$1" | grep -o '"content_id":"door-code"'; }

check sc_9_all_staff_have_the_list_of_the_day_when_everything_is_down list_of_the_day
check "sc_9_bookings_go_on_without_emails_and_the_owner_is_told nfr_24_the_watcher_hears_it_while_the_mail_service_is_off" emails_stop
check sc_9_waiting_emails_go_out_once_when_the_mail_service_is_back emails_go_out
check "watch_1_the_watched_address_says_no_without_the_database nfr_26_without_the_database_alive_answers_and_ready_says_no" database_away
check nfr_21_a_locked_out_owner_comes_back owner_comes_back
old_key=$SECRET_KEY old_login=$DATABASE_URL old_metrics=$METRICS_TOKEN
SECRET_KEY=$(openssl rand -base64 32) METRICS_TOKEN=$(openssl rand -hex 16) DATABASE_URL=postgres://booking_app:$(openssl rand -hex 16)@localhost:5432/booking
export SECRET_KEY_BEFORE=$old_key APP_DATABASE_URL=$DATABASE_URL
check nfr_21_links_and_authenticators_work_with_new_secrets all_works 201
unset SECRET_KEY_BEFORE
check nfr_21_the_new_secrets_are_enough_from_then_on all_works 202
check nfr_21_the_old_secrets_are_refused old_secrets_are_refused
check "data_durable_ack_nothing_answered_is_lost_in_a_hard_stop watch_1_the_watched_address_is_silent_without_the_app" hard_stop
check data_idempotent_retry_app_killed_during_an_approval killed_during_approvals
if [ -n "$before" ]; then
  check data_migrations_safe_old_version_on_the_new_database old_on_new
  check data_migrations_safe_new_version_reads_old_data new_reads_old
else
  echo "::warning::No program of the version before in the cache, so that drill did not run."
fi
check "rollback_keeps_data_the_version_before_does_sc_1_on_newer_data sc_9_after_a_bad_update_the_version_before_runs_again" undone_after_a_table_change
close_the_venue
exit $failed
