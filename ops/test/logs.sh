#!/usr/bin/env bash
# Looks at a running program that browsers have used, after causing some errors. In its log every line has time, level and, inside a request, its
# number, and nothing that the database knows about a person (NFR-27). In what a browser can load stands no secret.
# usage: ops/test/logs.sh <log file>     The program and the database are those of ops/test/settings.sh.
source "$(dirname "$0")/check.sh"
source ops/test/settings.sh
log=$1
tmp=$(mktemp -d)
found=$tmp/found marks=$tmp/marks
trap 'rm -rf "$tmp"' EXIT
secrets() {
  printf '%s\n' "$SECRET_KEY" "$RESEND_API_KEY" "$RESEND_WEBHOOK_SECRET" "$METRICS_TOKEN" "$COPY_KEY_SECRET" "$DATABASE_URL" \
    "$(sed -E 's|.*:([^@]+)@.*|\1|' <<<"$DATABASE_URL")"
}

every_line_has_its_parts() {
  [ -s "$log" ]
  node -e '
    const lines = require("fs").readFileSync(process.argv[1], "utf8").trim().split("\n").map((line) => JSON.parse(line))
    const bad = lines.filter((l) => !l.timestamp || !l.level || (l.message === "answered" && !l.span?.number))
    if (bad.length) { console.log(bad.slice(0, 5)); process.exit(1) }
    console.log(`${lines.length} lines`)' "$log"
}
nothing_about_people() {
  psql "$DATABASE_OWNER_URL" -X -At -v ON_ERROR_STOP=1 -f ops/test/marks.sql > "$tmp/now"
  # Those that the tests saved while they were there. An empty line would be found in every line of the log.
  cat results/marks "$tmp/now" | grep -E '.{5}' | sort -u > "$marks"
  echo "$(wc -l < "$marks") marks, $(sort -u "$tmp/now" | comm -13 - "$marks" | wc -l) of them no longer in the database"
  secrets >> "$marks"
  ! grep -nFf "$marks" "$log" > "$found" || { cut -c1-300 "$found" | head; return 1; }
}
# Every file of the pages, each found in the ones before, and answers to somebody who is not signed in. With headers.
no_secret_in_what_a_browser_loads() {
  local path wanted='/ /healthz /readyz /metrics /api/venue /api/staff/me /api/staff/settings /api/booking /nothing-here'
  mkdir "$tmp/loaded"
  for _ in 1 2 3 4; do
    for path in $wanted; do
      [ -e "$tmp/loaded/${path//\//_}" ] || curl -si "$PUBLIC_URL$path" > "$tmp/loaded/${path//\//_}"
    done
    wanted=$(grep -rohE '[A-Za-z0-9_.-]+-[A-Za-z0-9_-]{8}\.(js|css)' "$tmp/loaded" | sort -u | sed 's|^|/assets/|')
  done
  echo "$(grep -rlE '^HTTP.* 200' "$tmp/loaded" | wc -l) files and answers"
  [ "$(grep -rlE '^HTTP.* 200' "$tmp/loaded" | wc -l)" -gt 20 ]
  secrets > "$tmp/secrets"
  ! grep -rlFf "$tmp/secrets" "$tmp/loaded"
}

# The rows "logs-without-personal-data" and NFR-27 speak of six scenarios. Each part of the job runs some of them, so there
# is a name for each one that ran here, and ops/proof-rows.json asks for all six.
scenarios() {
  grep -oE ' name="\[[^]]*\]' results/live.xml 2> /dev/null | grep -oE 'SC-[1-6]\b' | sort -u |
    sed -E 's/SC-(.)/logs_without_personal_data_after_sc_\1 nfr_27_after_sc_\1/' | tr '\n' ' '
}

check configuration_no_secret_reaches_the_browser no_secret_in_what_a_browser_loads
check threat_leak_in_logs_errors_repeat_nothing_that_was_typed node ops/test/errors.mjs "$PUBLIC_URL" "$log"
check nfr_27_every_log_line_has_time_level_and_request_number every_line_has_its_parts
check "nfr_27_nothing_about_people_or_keys_in_the_logs $(scenarios)" nothing_about_people
exit $failed
