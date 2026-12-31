#!/usr/bin/env bash
# Waits for the CI run of the last pushed commit and prints only what failed. usage: ops/ci-wait.sh [workflow file]
set -uo pipefail
# GitHub answers 5000 questions an hour, for everybody who works here together. So ask rarely, and when it refuses, wait.
ask() { for _ in $(seq 60); do gh "$@" 2> /dev/null && return; sleep 60; done; echo "GitHub does not answer: gh $*" >&2; return 1; }
sha=$(git rev-parse HEAD); wf=${1:-ci.yml}; branch=$(git rev-parse --abbrev-ref '@{u}' 2>/dev/null)
[ "$sha" = "$(git rev-parse '@{u}' 2>/dev/null)" ] || { echo "HEAD is not pushed yet"; exit 2; }
for _ in $(seq 10); do id=$(ask run list --workflow "$wf" --commit "$sha" --branch "${branch#origin/}" --limit 1 --json databaseId --jq '.[0].databaseId'); [ -n "$id" ] && break; sleep 10; done
[ -n "${id:-}" ] || { echo "no run for $sha"; exit 2; }
until [ "$(ask api "repos/{owner}/{repo}/actions/runs/$id" --jq .status)" = completed ]; do sleep 40; done
result=$(ask run view "$id" --json conclusion,url,jobs --jq '"run '"$id"': \(.conclusion)  \(.url)", (.jobs[] | "  \(.name): \(.conclusion), \(((.completedAt|fromdate)-(.startedAt|fromdate))) s")')
echo "$result"
grep -q "^run $id: success " <<<"$result" && exit 0
# errors first; without any, the end of the log
log=$(ask run view "$id" --log-failed | sed -E 's/^[^\t]*\t[^\t]*\t[0-9TZ:.-]+ //')
hits=$(grep -nE '^(error|warning: unused)|^ +--> |panicked at|^test .* FAILED|assertion|Error:|✘|^ +FAIL |expected|received|^ *[0-9]+ \| ' -A 6 <<<"$log" | cut -c1-220 | head -${LINES_MAX:-160})
[ -n "$hits" ] && echo "$hits" || tail -60 <<<"$log" | cut -c1-220
exit 1
