#!/usr/bin/env bash
# Makes a working database out of one encrypted copy, and proves that nothing is missing in it.
#
# usage: ops/restore.sh <folder of the copy> <file with your key> <address of an EMPTY PostgreSQL 18 database>
#
#   The folder is one hour or one night as it lies in the storage, such as hourly/2027-03-03T1905 with about.json in it.
#   The address is the login that owns the database: postgres://postgres:…@host:port/name
#
# Needs age 1.3 or newer, and psql and pg_restore 18. On Windows it runs in Git Bash. docs/RUNBOOK.md has every step.
set -euo pipefail
[ $# = 3 ] || { sed -n '2,9p' "$0"; exit 2; }
copy=$1 key=$2 database=$3
here=$(cd "$(dirname "$0")/.." && pwd)
export PGTZ=UTC # moments are compared as text
ask() { psql "$database" -X -q -At -F $'\t' -v ON_ERROR_STOP=1 "$@" | tr -d '\r'; } # Windows adds one to each line
stop() { echo "STOPPED: $*" >&2; exit 1; }

for program in age psql pg_restore sha256sum; do
  command -v "$program" > /dev/null || stop "$program is not installed"
done
[ -f "$copy/about.json" ] || stop "there is no about.json in $copy, so this copy was cut off. Take another one."
[ -f "$key" ] || stop "there is no key file $key"
[ "$(ask -c "select count(*) from pg_class where relnamespace = 'public'::regnamespace")" = 0 ] ||
  stop "the database is not empty. This never writes over anything: make a new, empty one."

about=$(cat "$copy/about.json")
[ "$(ask -v about="$about" <<<"select :'about'::jsonb ->> 'format'")" = 1 ] || stop "this copy has a newer format. Use the restore.sh of the version that made it."

echo "1. Is every file complete and undamaged?"
files=$(ask -v about="$about" <<<"select f ->> 'sha256', f ->> 'name' from jsonb_array_elements(:'about'::jsonb -> 'files') f")
while IFS=$'\t' read -r sum name; do
  [ -f "$copy/$name" ] || stop "$name is missing"
  [ "$(sha256sum < "$copy/$name" | cut -d' ' -f1)" = "$sum" ] || stop "$name is damaged. Take another copy."
  echo "   $name"
done <<<"$files"
file() { cut -f2 <<<"$files" | grep -- "-$1.age\$"; }

echo "2. Loading the tables"
ask -c "do \$\$ begin create role booking_app nologin; exception when duplicate_object then null; end \$\$"
tables() { age --decrypt --identity "$key" "$copy/$(file tables.dump)"; }
# What the app may do with tables of later versions is written down for the login that owned the old database. A company
# with another login refuses that line, so the login of this database says it for itself.
contents=$(mktemp)
trap 'rm -f "$contents"' EXIT
pg_restore --list < <(tables 2> /dev/null) | grep -v ' DEFAULT ACL ' > "$contents" || stop "this key does not open the copy"
tables | pg_restore --no-owner --exit-on-error --use-list "$contents" --dbname "$database"
ask -c "alter default privileges in schema public grant select, insert, update, delete on tables to booking_app" \
  -c "alter default privileges in schema public grant usage, select on sequences to booking_app"
if name=$(file document_file.copy); then
  age --decrypt --identity "$key" "$copy/$name" | ask -c '\copy document_file from pstdin (format binary)'
fi

echo "3. Comparing every table with what was counted when the copy was made"
differs=$(ask -v about="$about" -f - <<SQL
with here (name, rows, digest) as ($(cat "$here/crates/server/src/copies/summary.sql")),
  there as (select key as name, (value ->> 'rows')::bigint as rows, value ->> 'digest' as digest
    from jsonb_each(:'about'::jsonb -> 'tables'))
select there.name, there.rows, here.rows from there left join here using (name)
where (here.rows, here.digest) is distinct from (there.rows, there.digest)
SQL
)
[ -z "$differs" ] || stop "these tables differ (name, rows in the copy, rows here): $differs"
ask -v about="$about" <<'SQL'
select '   venue: ' || (:'about'::jsonb ->> 'venue') where :'about'::jsonb ->> 'venue' is not null;
select '   bookings: ' || count(*) from booking;
select '   payments approved: ' || count(*) || ', together ' || coalesce(sum(amount_arrived), 0) from payment where decision = 'approved';
select '   ' || replace(kind, '_', ' ') || ': ' || count(*) || ', together ' || sum(total) from sales_document group by kind order by kind;
select '   last entry in the log: ' || to_char(max(at) at time zone 'Asia/Manila', 'YYYY-MM-DD HH24:MI') || ' in Manila' from activity_log;
SQL
echo "RESTORED: every table is the same as when the copy was made."
echo "Next: run \"pickleball-booking migrate\" with this database, then start the app. Missing invoice files are made again by themselves."
