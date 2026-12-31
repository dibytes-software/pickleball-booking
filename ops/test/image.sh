#!/usr/bin/env bash
# Checks the finished image, the same one that Railway builds: what is in it, what it needs, how it starts and stops.
# Needs docker and PostgreSQL 18 at DATABASE_URL (its owner's login). usage: ops/test/image.sh <image>
source "$(dirname "$0")/check.sh"
image=$1
GITLEAKS=$(grep -oE 'ghcr.io/gitleaks/gitleaks@sha256:[0-9a-f]+' ops/test/parts.sh)
tmp=$(mktemp -d)
away() { docker rm -f booking-under-test > /dev/null 2>&1; }
trap 'away; rm -rf "$tmp"' EXIT

# Made up for this test. No value here opens anything.
declare -A settings=(
  [DATABASE_URL]=postgres://booking_app:madeupmadeupmadeup@localhost:5432/booking
  [PUBLIC_URL]=http://localhost:8080
  [SECRET_KEY]=bWFkZS11cC1tYWRlLXVwLW1hZGUtdXAtbWFkZS11cCE=
  [RESEND_API_KEY]=made-up
  [RESEND_WEBHOOK_SECRET]=whsec_bWFkZS11cC1mb3ItdGVzdHM=
  [MAIL_FROM]=courts@example.com
  [METRICS_TOKEN]=made-up
  [COPY_ENDPOINT]=file:///tmp
  [COPY_BUCKET]=made-up
  [COPY_KEY_ID]=made-up
  [COPY_KEY_SECRET]=made-up
  [COPY_PUBLIC_KEY]=$(cat ops/test/copy-key.pub)
  [WATCH_HOURLY_COPY_URL]=http://localhost:9/hourly-copy
  [WATCH_NIGHTLY_CHECK_URL]=http://localhost:9/nightly-check
  [WATCH_EMAILS_URL]=http://localhost:9/emails
)
without= # the name of a setting to leave out
# serve [docker options]: the app with all settings. Nothing outside is reached: Resend is an address where nobody listens.
serve() {
  local options=(--network host -e RESEND_URL=http://localhost:9) name
  for name in "${!settings[@]}"; do
    [ "$name" = "$without" ] || options+=(-e "$name=${settings[$name]}")
  done
  timeout 60 docker run "${options[@]}" "$@" "$image"
}
app() { docker run --rm "$image" "$@"; }

names_each_missing_setting() {
  for without in "${!settings[@]}"; do refuses "<$without>" serve --rm; done
}
test_copy_needs_the_owners_address() { refuses '<MAIL_ONLY_TO>' serve --rm -e TEST_COPY=true; }
example_explains_every_setting() {
  { app pickleball-booking serve --help; app pickleball-booking migrate --help; } |
    grep -oE '\[env: [A-Z_]+' | sed 's/.* //' | sort -u > "$tmp/asked"
  grep -oE '^(# )?[A-Z_]+=' .env.example | tr -d '# =' | sort -u > "$tmp/explained"
  diff "$tmp/asked" "$tmp/explained"
}
no_secret_inside() {
  mkdir "$tmp/look"
  app cat /usr/local/bin/pickleball-booking | strings -n 12 > "$tmp/look/program.txt"
  docker history --no-trunc "$image" > "$tmp/look/history.txt"
  docker inspect "$image" > "$tmp/look/settings.txt"
  docker run --rm -v "$tmp/look:/look:ro" -v "$PWD/.gitleaks.toml:/rules.toml:ro" "$GITLEAKS" \
    dir /look --config /rules.toml --redact --no-banner --verbose
}
not_root_and_without_tools() {
  [ "$(app id -u)" = 10001 ]
  refuses '^$' app sh -c 'command -v cargo || command -v node || command -v gcc || command -v postgres'
}
can_make_a_copy() {
  app pg_dump --version | grep ' 18\.'
  app pg_restore --version | grep ' 18\.'
}
starts_answers_and_stops() {
  docker run --rm --network host -e DATABASE_OWNER_URL="$DATABASE_URL" -e DATABASE_URL="${settings[DATABASE_URL]}" \
    "$image" pickleball-booking migrate
  serve -d --name booking-under-test
  for _ in $(seq 40); do curl -sf localhost:8080/healthz && break; sleep 0.5; done
  curl -sf localhost:8080/healthz | grep alive
  # Railway sends SIGTERM and waits 30 seconds.
  local before=$SECONDS
  docker stop --timeout 30 booking-under-test
  [ $((SECONDS - before)) -lt 15 ]
  [ "$(docker inspect booking-under-test --format '{{.State.ExitCode}}')" = 0 ]
  docker logs booking-under-test 2>&1 | tail -1 | grep stopped
}
knows_itself_alive() {
  serve -d --name booking-under-test --health-interval 1s --health-start-period 0s
  for _ in $(seq 20); do
    [ "$(docker inspect booking-under-test --format '{{.State.Health.Status}}')" = healthy ] && return 0
    sleep 1
  done
  docker inspect booking-under-test --format '{{json .State.Health}}'
  return 1
}
# Compiling the packages of others takes 20 minutes, and the test copy has to have a change after 15. A release changes
# only the number in both files, so nothing may be compiled for it.
a_new_version_compiles_no_packages() {
  sed -i 's/^version = ".*"$/version = "9.9.9"/' Cargo.toml
  sed -i -E '/^name = "(papers|pictures|rules|server)"$/{n;s/.*/version = "9.9.9"/}' Cargo.lock
  timeout 120 docker buildx build --target packages .
  git checkout Cargo.toml Cargo.lock
}
# In the program for tests the same request moves the clock. Here nobody knows the address.
no_clock_for_tests() {
  [ "$(curl -s -o /dev/null -w '%{http_code}' localhost:8080/healthz)" = 200 ]
  [ "$(curl -s -o /dev/null -w '%{http_code}' localhost:8080/test/clock -H 'content-type: application/json' \
    -H 'origin: http://localhost:8080' -d '{"at":"2027-03-03T19:00:00+08:00","runs":true}')" = 405 ]
}

check configuration_does_not_start_without_a_required_setting names_each_missing_setting
check configuration_test_copy_needs_the_owners_address test_copy_needs_the_owners_address
check configuration_example_explains_every_setting example_explains_every_setting
check configuration_no_secret_in_the_built_app no_secret_inside
check image_is_not_root_and_has_no_tools not_root_and_without_tools
check image_can_make_a_copy can_make_a_copy
check image_starts_answers_and_stops starts_answers_and_stops
away
check image_knows_itself_alive knows_itself_alive
check image_has_no_clock_for_tests no_clock_for_tests
check nfr_29_a_new_version_compiles_no_packages a_new_version_compiles_no_packages
exit $failed
