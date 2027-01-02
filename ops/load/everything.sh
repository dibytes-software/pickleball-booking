#!/usr/bin/env bash
# After five years, with files as large as real ones: the worker has 10 minutes for a round of copies (NFR-8 to NFR-10),
# "Download everything" (FR-62) has to be ready before the program and Railway give up after 5 minutes, and every paper is
# in it once. Writes down how long each takes and how large it is.
# usage, after REAL_FILES=1 start.sh, on the same computer: ops/load/everything.sh
source "$(dirname "$0")/../test/check.sh"
db=${DATABASE_OWNER_URL:-$DATABASE_URL}
base=http://localhost:8080
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

real_size() {
  psql "$db" -XAt -c "select 'papers ' || (select count(*) from document_file) || ', pictures ' || (select count(*) from screenshot)
    || ', database ' || pg_size_pretty(pg_database_size(current_database()))"
  [ "$(psql "$db" -XAt -c 'select pg_database_size(current_database()) > 3e9')" = t ]
}
# The copy of the hour, the copy of the night and the archive of last month, as the worker makes them one after the other.
# It comes round every minute, so up to a minute of the whole time is waiting.
copies_in_one_round() {
  local due="(kind in ('hourly', 'nightly') or period = (select max(period) from copy_made where kind = 'tax_archive'))" begun=$SECONDS
  local made="select count(*) from copy_made where object_name <> 'made up'"
  psql "$db" -qX -v ON_ERROR_STOP=1 -c "delete from copy_made where $due"
  until [ "$(psql "$db" -XAt -c "$made")" = 3 ]; do
    [ $((SECONDS - begun)) -lt 660 ] || { echo "not made after 11 minutes"; return 1; }
    sleep 1
  done
  { echo "hourly, nightly and tax archive after $((SECONDS - begun)) s"
    psql "$db" -XAt -F ', ' -c "select kind, period, bytes || ' bytes', 'after the one before: ' || coalesce(made_at - lag(made_at) over (order by made_at), '0') from copy_made
      where object_name <> 'made up' order by made_at"; } | tee results/copies-times.txt
}
sign_in() {
  psql "$db" -qX -v ON_ERROR_STOP=1 <<'SQL'
insert into session (staff_id, token_hash, signed_in_at, last_used_at)
  select s.id, sha256('made-up-for-everything'), t.now, t.now from staff s, (select ((select max(play_day) - 30 from booking) + time '17:00') at time zone 'Asia/Manila' as now) t
  where s.role = 'owner' on conflict (staff_id) do update set token_hash = excluded.token_hash;
insert into backup_code (staff_id, code_hash) select id, sha256('MADEUPFORTHELOAD') from staff where role = 'owner';
SQL
}
ready_in_time() {
  local session='__Host-session=made-up-for-everything' pass
  pass=$(curl -sSf -X POST "$base/api/staff/downloads/everything" -o /dev/null -D - -H "cookie: $session" -H "origin: $base" \
    -H 'second-step: MADEUPFORTHELOAD' | grep -oiE '__Host-everything=[^;]+')
  curl -sSf "$base/api/staff/downloads/everything.zip" -o "$tmp/everything.zip" -H "cookie: $session; $pass" \
    -w 'first byte after %{time_starttransfer} s, all after %{time_total} s, %{size_download} bytes\n' | tee "$tmp/times"
  [ "$(grep -oE 'after [0-9]+' "$tmp/times" | sed -n '1s/after //p')" -lt 300 ]
}
every_paper_once() {
  unzip -Z1 "$tmp/everything.zip" | grep '^files/.*\.pdf$' | sort > "$tmp/names"
  echo "$(wc -l < "$tmp/names") papers"
  [ -s "$tmp/names" ]
  [ -z "$(uniq -d "$tmp/names")" ]
  [ "$(wc -l < "$tmp/names")" = "$(psql "$db" -XAt -c 'select count(*) from sales_document')" ]
  # In the copy of the database they are left out, or the file would be twice as large.
  unzip -v "$tmp/everything.zip" database.sql
  unzip -p "$tmp/everything.zip" database.sql | grep -a '^COPY public\.' > "$tmp/contents"
  grep -q '^COPY public\.sales_document ' "$tmp/contents"
  ! grep '^COPY public\.document_file ' "$tmp/contents"
}

df -h "$tmp" | tail -1
check load_after_five_years_the_files_have_their_real_size real_size
check nfr_8_after_five_years_all_copies_are_made_in_one_round copies_in_one_round
sign_in
check fr_62_after_five_years_everything_is_ready_within_five_minutes ready_in_time
check fr_62_after_five_years_every_paper_is_there_once every_paper_once
cp "$tmp/times" results/everything-times.txt
df -h "$tmp" | tail -1
exit $failed
