#!/usr/bin/env bash
# Puts the tables in place, so that sqlx can check every query against them while it compiles.
set -euo pipefail
shopt -s nullglob
for f in migrations/*.sql; do psql "$DATABASE_URL" -qv ON_ERROR_STOP=1 -f "$f"; done
