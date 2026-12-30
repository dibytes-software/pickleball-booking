#!/usr/bin/env bash
# Waits for the CI run of the last pushed commit and prints only what failed. usage: ops/ci-wait.sh [workflow file]
set -uo pipefail
sha=$(git rev-parse HEAD); wf=${1:-ci.yml}
[ "$sha" = "$(git rev-parse '@{u}' 2>/dev/null)" ] || { echo "HEAD is not pushed yet"; exit 2; }
for _ in $(seq 20); do id=$(gh run list --workflow "$wf" --commit "$sha" --limit 1 --json databaseId --jq '.[0].databaseId'); [ -n "$id" ] && break; sleep 5; done
[ -n "${id:-}" ] || { echo "no run for $sha"; exit 2; }
until [ "$(gh run view "$id" --json status --jq .status)" = completed ]; do sleep 15; done
gh run view "$id" --json conclusion,url,jobs --jq '"run '"$id"': \(.conclusion)  \(.url)", (.jobs[] | "  \(.name): \(.conclusion), \(((.completedAt|fromdate)-(.startedAt|fromdate))) s")'
[ "$(gh run view "$id" --json conclusion --jq .conclusion)" = success ] && exit 0
# errors first; without any, the end of the log
log=$(gh run view "$id" --log-failed | sed -E 's/^[^\t]*\t[^\t]*\t[0-9TZ:.-]+ //')
hits=$(grep -nE '^(error|warning: unused)|^ +--> |panicked at|^test .* FAILED|assertion|Error:|✘|^ +FAIL |expected|received|^ *[0-9]+ \| ' -A 6 <<<"$log" | cut -c1-220 | head -${LINES_MAX:-160})
[ -n "$hits" ] && echo "$hits" || tail -60 <<<"$log" | cut -c1-220
exit 1
