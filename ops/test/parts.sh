#!/usr/bin/env bash
# Checks everything we take from others, and then that each check really stops a bad part.
# Needs cargo-deny, npm and docker. usage: ops/test/parts.sh
source "$(dirname "$0")/check.sh"
GITLEAKS=ghcr.io/gitleaks/gitleaks@sha256:c00b6bd0aeb3071cbcb79009cb16a60dd9e0a7c60e2be9ab65d25e6bc8abbb7f # v8.30.1
root=$PWD
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

rust_parts() { cargo-deny --locked --all-features check; }
page_parts() {
  local lock
  for lock in $(git ls-files '*package-lock.json'); do
    (cd "$(dirname "$lock")" && npm audit --package-lock-only --audit-level=high)
    node ops/npm-licences.mjs "$lock"
  done
}
secrets() { docker run --rm -v "$1:/repo:ro" "$GITLEAKS" "${@:2}" /repo --redact --no-banner --verbose --config /repo/.gitleaks.toml; }
migrations() { node ops/migration-check.mjs migrations; }

# A small Rust project with one part. $1: the line for that part
rust_project() {
  mkdir -p "$tmp/r/src" && : > "$tmp/r/src/lib.rs" && rm -f "$tmp/r/Cargo.lock"
  printf '[package]\nname = "bad"\nversion = "0.0.0"\nedition = "2024"\npublish = false\nlicense = "MIT"\n[dependencies]\n%s\n' "$1" > "$tmp/r/Cargo.toml"
  (cd "$tmp/r" && cargo generate-lockfile --quiet)
}
flaw_in_rust() {
  rust_project 'regex = "=1.5.4"' # high: one short pattern keeps the processor busy for minutes
  refuses 'RUSTSEC-2022-0013' cargo-deny --config "$root/deny.toml" --manifest-path "$tmp/r/Cargo.toml" check advisories
}
licence_in_rust() {
  mkdir -p "$tmp/copyleft/src" && : > "$tmp/copyleft/src/lib.rs"
  printf '[package]\nname = "copyleft"\nversion = "1.0.0"\nedition = "2024"\nlicense = "AGPL-3.0-only"\n' > "$tmp/copyleft/Cargo.toml"
  rust_project 'copyleft = { path = "../copyleft" }'
  refuses 'rejected|not explicitly allowed' cargo-deny --config "$root/deny.toml" --manifest-path "$tmp/r/Cargo.toml" check licenses
}
flaw_in_pages() {
  mkdir -p "$tmp/n" && echo '{"name":"bad","version":"0.0.0","private":true}' > "$tmp/n/package.json"
  cd "$tmp/n" && npm install --package-lock-only --no-audit --silent minimist@0.0.8 # GHSA-xvch-5gv4-984h, critical
  refuses 'critical' npm audit --package-lock-only --audit-level=high
}
licence_in_pages() {
  echo '{"packages":{"":{},"node_modules/copyleft":{"version":"1.0.0","license":"AGPL-3.0-only"}}}' > "$tmp/lock.json"
  refuses 'copyleft' node ops/npm-licences.mjs "$tmp/lock.json"
}
secret_in_code() {
  mkdir -p "$tmp/s" && cp .gitleaks.toml "$tmp/s/"
  secrets "$tmp/s" dir
  echo "RESEND_API_KEY=re_$(openssl rand -hex 4)_$(openssl rand -hex 12)" > "$tmp/s/settings.txt" # made up on the spot
  refuses 'leaks found' secrets "$tmp/s" dir
}
unsafe_migration() {
  mkdir -p "$tmp/m"
  echo 'alter table booking drop column email;' > "$tmp/m/0001_x.sql"
  refuses 'drop-column' node ops/migration-check.mjs "$tmp/m"
  printf -- '-- contract-step: 1.4.0 no longer reads it\nalter table booking drop column email;\n' > "$tmp/m/0001_x.sql"
  node ops/migration-check.mjs "$tmp/m"
}
weaker_workflows() {
  sed 's/^    steps:/&\n      - continue-on-error: true\n        run: exit 1/' .github/workflows/ci.yml > "$tmp/ci.yml"
  refuses 'after a job that failed' node ops/test/workflow.mjs "$tmp/ci.yml"
  sed '/^  schedule:/d' .github/workflows/ci.yml > "$tmp/ci.yml"
  refuses 'once a week' node ops/test/workflow.mjs "$tmp/ci.yml"
  sed 's/^  push:/&\n    branches: [main]/' .github/workflows/ci.yml > "$tmp/ci.yml"
  refuses 'every push' node ops/test/workflow.mjs "$tmp/ci.yml"
  sed "s/event_name != 'schedule'/event_name == 'push'/" .github/workflows/ci.yml > "$tmp/ci.yml"
  refuses 'never reach the test copy' node ops/test/workflow.mjs "$tmp/ci.yml"
  sed 's/^    needs: \[lint, /    needs: [/' .github/workflows/ci.yml > "$tmp/ci.yml"
  refuses 'does not wait for: lint' node ops/test/workflow.mjs "$tmp/ci.yml"
  sed 's/^    if: always()$/    if: success()/' .github/workflows/ci.yml > "$tmp/ci.yml"
  refuses 'also when a job before it has failed' node ops/test/workflow.mjs "$tmp/ci.yml"
}
# $1: how lint ended. $2: whether something of the image has changed. $3: how the image ended
green() {
  NEEDS='{"lint":{"result":"'$1'"},"changes":{"result":"success","outputs":{"image":"'$2'"}},"image":{"result":"'$3'"}}' \
    bash -ec "$(yq .jobs.green.steps[0].run .github/workflows/ci.yml)"
}
one_red_job_is_enough() {
  green success true success
  green success '' skipped
  local ended
  for ended in failure cancelled skipped; do refuses false green "$ended" '' skipped; done
  for ended in failure cancelled skipped; do refuses false green success true "$ended"; done
}
asset_without_a_licence() {
  mkdir -p "$tmp/a/web/public" "$tmp/a/crates/papers"
  cp -r web/assets "$tmp/a/web/"
  cp -r web/public/media "$tmp/a/web/public/"
  cp -r crates/papers/fonts "$tmp/a/crates/papers/"
  node ops/assets.mjs "$tmp/a"
  echo 'from somewhere' > "$tmp/a/web/public/media/found.webp"
  refuses 'found.webp: no creator or licence' node ops/assets.mjs "$tmp/a"
  truncate -s 140000 "$tmp/a/web/public/media/felt.webp"
  refuses 'felt.webp: 140000 bytes' node ops/assets.mjs "$tmp/a"
  rm "$tmp/a/crates/papers/fonts/Newsreader-OFL.txt"
  refuses 'Newsreader-Medium.ttf: its licence is not beside it' node ops/assets.mjs "$tmp/a"
}

check licences_and_credits_every_asset_has_source_creator_and_licence node ops/assets.mjs
check licences_and_credits_an_asset_without_them_stops_the_change asset_without_a_licence
check scan_every_change_rust_parts rust_parts
check scan_every_change_page_parts page_parts
check configuration_no_secret_in_the_code_or_its_history secrets "$root" git --log-opts=HEAD
check data_migrations_safe_nothing_unsafe migrations
check nfr_22_known_flaw_in_a_rust_part_stops_the_change flaw_in_rust
check nfr_22_known_flaw_in_a_page_part_stops_the_change flaw_in_pages
check scan_every_change_wrong_licence_in_a_rust_part_stops_the_change licence_in_rust
check scan_every_change_wrong_licence_in_a_page_part_stops_the_change licence_in_pages
check configuration_secret_in_the_code_stops_the_change secret_in_code
check data_migrations_safe_unsafe_change_is_stopped unsafe_migration
check "nfr_29_nothing_reaches_the_test_copy_unless_every_job_passed scan_every_change_runs_on_every_change_and_every_week" node ops/test/workflow.mjs
check "nfr_29_a_red_step_cannot_be_forgiven scan_every_change_cannot_be_switched_off_unseen" weaker_workflows
check nfr_29_one_red_job_keeps_a_change_out_of_main one_red_job_is_enough
check nfr_23_every_button_that_the_steps_name_is_in_the_app node ops/test/words.mjs
check proof_list_does_not_lie node ops/proof.cjs check
exit $failed
