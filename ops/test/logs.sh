#!/usr/bin/env bash
# Looks through the log of a program that browsers have used: every line has time, level and, inside a request, its number;
# and nothing that the database knows about a person stands in it (NFR-27).
# usage: ops/test/logs.sh <log file>     Reads the database at DATABASE_OWNER_URL, or the one of ops/test/settings.sh.
source "$(dirname "$0")/check.sh"
source ops/test/settings.sh
log=$1
found=$(mktemp) marks=$(mktemp)
trap 'rm -f "$found" "$marks"' EXIT

every_line_has_its_parts() {
  [ -s "$log" ]
  node -e '
    const lines = require("fs").readFileSync(process.argv[1], "utf8").trim().split("\n").map((line) => JSON.parse(line))
    const bad = lines.filter((l) => !l.timestamp || !l.level || (l.message === "answered" && !l.span?.number))
    if (bad.length) { console.log(bad.slice(0, 5)); process.exit(1) }
    console.log(`${lines.length} lines`)' "$log"
}
nothing_about_people() {
  # Names count as a whole: "Ben" alone is part of too many words.
  psql "$DATABASE_OWNER_URL" -X -At -v ON_ERROR_STOP=1 > "$marks" <<'SQL'
with said (mark) as (
  select unnest(array[name, email, mobile, mobile_key, company_name, company_tin, discount_id_number, code,
    encode(link_secret, 'hex'), translate(encode(link_secret, 'base64'), '+/=', '-_')]) from booking
  union select unnest(array[reference_number, reference_key, note]) from payment
  union select unnest(array[email, password_hash]) from staff
  union select unnest(array[to_address, data ->> 'link']) from email
  union select unnest(array[buyer_name, buyer_tin, discount_id_number]) from sales_document
)
select mark from said where length(mark) >= 5
SQL
  echo "$(wc -l < "$marks") marks"
  for value in "$SECRET_KEY" "$RESEND_API_KEY" "$RESEND_WEBHOOK_SECRET" "$METRICS_TOKEN"; do echo "$value" >> "$marks"; done
  ! grep -nFf "$marks" "$log" > "$found" || { cut -c1-300 "$found" | head; return 1; }
}

RESULTS=results/logs.txt
check nfr_27_every_log_line_has_time_level_and_request_number every_line_has_its_parts
check nfr_27_nothing_about_people_or_keys_in_the_logs nothing_about_people
exit $failed
