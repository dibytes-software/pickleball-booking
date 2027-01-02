# Sourced by start-app.sh and drills.sh, from the root of the repository: every setting the program needs, made up.
# No value here opens anything anywhere. A value set outside wins.
set -a
: "${DATABASE_OWNER_URL:=postgres://postgres:ci-only@localhost:5432/booking}"
# In CI DATABASE_URL is the login of the owner of the tables, for sqlx. The app must never run with that one.
DATABASE_URL=${APP_DATABASE_URL:-postgres://booking_app:madeupmadeupmadeup@localhost:5432/booking}
: "${PORT:=8080}"
: "${PUBLIC_URL:=http://localhost:$PORT}"
: "${SECRET_KEY:=bWFkZS11cC1tYWRlLXVwLW1hZGUtdXAtbWFkZS11cCE=}"
: "${STAND_INS_PORT:=8025}"
: "${RESEND_URL:=http://localhost:$STAND_INS_PORT}"
: "${RESEND_API_KEY:=made-up-mail-key}"
: "${RESEND_WEBHOOK_SECRET:=whsec_bWFkZS11cC1mb3ItdGVzdHM=}"
: "${MAIL_FROM:=Test Courts <courts@example.com>}"
: "${METRICS_TOKEN:=made-up-metrics-token}"
: "${SETUP_CODE:=made-up-setup-code}"
: "${PLACES:=1}" # no room for more venues, because every place is a database more to make
: "${LIMIT_FACTOR:=100}"
: "${COPY_ENDPOINT:=file://$PWD/results/outside}" # a folder in place of the storage outside
: "${COPY_BUCKET:=pickleball}"
: "${COPY_KEY_ID:=madeup}"
: "${COPY_KEY_SECRET:=madeupmadeup}"
: "${COPY_PUBLIC_KEY:=$(cat ops/test/copy-key.pub)}"
: "${WATCH_HOURLY_COPY_URL:=$RESEND_URL/watch/hourly-copy}"
: "${WATCH_NIGHTLY_CHECK_URL:=$RESEND_URL/watch/nightly-check}"
: "${WATCH_EMAILS_URL:=$RESEND_URL/watch/emails}"
set +a
