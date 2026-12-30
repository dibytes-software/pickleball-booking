#!/usr/bin/env bash
# Puts pg_dump, pg_restore and psql 18 on a GitHub runner. The ones it brings are older and refuse PostgreSQL 18.
set -euo pipefail
sudo /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y > /dev/null
sudo apt-get install -y -qq --no-install-recommends postgresql-client-18 > /dev/null
echo /usr/lib/postgresql/18/bin >> "$GITHUB_PATH"
/usr/lib/postgresql/18/bin/pg_dump --version
