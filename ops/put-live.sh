#!/usr/bin/env bash
# Moves the branch "live", from which Railway builds the live site, to a version, or back to the one before.
# Only .github/workflows/live.yml runs it, and only the owner starts that. GitHub sets GITHUB_REPOSITORY and GH_TOKEN.
# usage: ops/put-live.sh <version, such as v1.4.0, or test-copy for what runs there now>
set -euo pipefail
stop() { echo "::error::$*"; exit 1; }
version=$1 repo=repos/$GITHUB_REPOSITORY

# The two branches hold a commit without workflows; its parent is the version (ops/move-branch.sh).
which=.sha
[ "$version" != test-copy ] || which='.parents[0].sha'
sha=$(gh api "$repo/commits/$version" --jq "$which") || stop "There is no version $version"
[ "$(gh api "$repo/compare/$sha...test-copy" --jq .behind_by)" = 0 ] || stop "$version was never on the test copy"
runs=$(gh api "$repo/actions/workflows/ci.yml/runs?head_sha=$sha&branch=main&status=success" --jq .total_count)
[ "$runs" -gt 0 ] || stop "$version has no green run of the checks"

before=$(gh api "$repo/commits/live" --jq '.parents[0].sha' 2> /dev/null) || before="nothing yet"
bash "$(dirname "$0")/move-branch.sh" live "$sha"
echo "Live is now \`$sha\`. Before: \`$before\`. To go back, run this again with the version before." >> "${GITHUB_STEP_SUMMARY:-/dev/stdout}"
