#!/usr/bin/env bash
# FR-62 after five years, with files as large as real ones: "Download everything" has to be ready before the program and
# Railway give up after 5 minutes, and every paper is in it once. Writes down how long it takes and how large it is.
# usage, after start.sh, on the same computer: ops/load/everything.sh
source "$(dirname "$0")/../test/check.sh"
db=${DATABASE_OWNER_URL:-$DATABASE_URL}
base=http://localhost:8080
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# A paper has 34 KB (crates/papers draws them), a payment picture is planned with 200 KB. All have the same content, which
# makes nothing smaller: papers are stored as they are, and a picture is longer than what the dump looks back.
fill() {
  psql "$db" -qX -v ON_ERROR_STOP=1 <<'SQL'
set session_replication_role = replica; -- a saved paper cannot be changed otherwise
set synchronous_commit = off;
create temp table filler as select string_agg(sha512(n::text::bytea), ''::bytea order by n) as bytes from generate_series(1, 3200) n;
update document_file set pdf = (select substr(bytes, 1, 34000) from filler);
update screenshot set bytes = (select f.bytes from filler f);
SQL
  psql "$db" -XAt -c "select 'papers ' || (select count(*) from document_file) || ', pictures ' || (select count(*) from screenshot)
    || ', database ' || pg_size_pretty(pg_database_size(current_database()))"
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
  unzip -p "$tmp/everything.zip" database.dump > "$tmp/database.dump"
  echo "$(stat -c %s "$tmp/database.dump") bytes of it are the database"
  pg_restore --list "$tmp/database.dump" > "$tmp/contents"
  grep -q 'TABLE DATA public sales_document ' "$tmp/contents"
  ! grep 'TABLE DATA public document_file ' "$tmp/contents"
}

df -h "$tmp" | tail -1
time fill
sign_in
check fr_62_after_five_years_everything_is_ready_within_five_minutes ready_in_time
check fr_62_after_five_years_every_paper_is_there_once every_paper_once
cp "$tmp/times" results/everything-times.txt
df -h "$tmp" | tail -1
exit $failed
