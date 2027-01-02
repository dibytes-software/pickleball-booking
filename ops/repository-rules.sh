#!/usr/bin/env bash
# Sets the rules of this repository on GitHub, and makes the one key that may pass them. Run it again at any time: it puts
# back what is missing. Only an administrator of the repository can. docs/RUNBOOK.md, part 12, says what the rules do.
# usage: ops/repository-rules.sh [new-key]
set -euo pipefail
repo=repos/$(gh repo view --json nameWithOwner --jq .nameWithOwner)
title='Release key: main, test-copy, live'

# Where the key lies. GitHub gives it only to a job that runs from main. For "live" the owner has to agree each time.
environment() { # usage: environment <name> <who has to agree>
  local branches=$repo/environments/$1/deployment-branch-policies
  gh api -X PUT "$repo/environments/$1" --input - --silent <<< "{
    \"reviewers\": [$2], \"deployment_branch_policy\": {\"protected_branches\": false, \"custom_branch_policies\": true}}"
  gh api "$branches" --jq '.branch_policies[].name' | grep -qx main || gh api "$branches" -f name=main -f type=branch --silent
}
environment release ''
environment live "{\"type\": \"User\", \"id\": $(gh api user --jq .id)}"

old=$(gh api "$repo/keys" --jq ".[] | select(.title == \"$title\") | .id")
if [ -z "$old" ] || [ "${1:-}" = new-key ]; then
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  ssh-keygen -q -t ed25519 -N '' -C 'release key' -f "$tmp/key"
  gh api "$repo/keys" -f title="$title" -f key="$(cat "$tmp/key.pub")" -F read_only=false --silent
  for place in release live; do gh secret set RELEASE_KEY --env "$place" < "$tmp/key"; done
  for id in $old; do gh api -X DELETE "$repo/keys/$id"; done
fi

# Nobody passes the rules but that key, administrators neither.
rules() { # usage: rules <name> <branch or tag> <names it is for> <what is refused>
  local id
  id=$(gh api "$repo/rulesets" --jq ".[] | select(.name == \"$1\") | .id")
  gh api -X "$([ -n "$id" ] && echo PUT || echo POST)" "$repo/rulesets${id:+/$id}" --input - --silent <<< "{
    \"name\": \"$1\", \"target\": \"$2\", \"enforcement\": \"active\",
    \"bypass_actors\": [{\"actor_type\": \"DeployKey\", \"bypass_mode\": \"always\"}],
    \"conditions\": {\"ref_name\": {\"include\": [$3], \"exclude\": []}}, \"rules\": [$4]}"
}
fixed='{"type": "deletion"}, {"type": "non_fast_forward"}'
# 15368 is GitHub Actions: nobody else can say that the checks are green.
rules 'main: by pull request, with green checks' branch '"refs/heads/main"' "$fixed,
  {\"type\": \"pull_request\", \"parameters\": {\"required_approving_review_count\": 0, \"allowed_merge_methods\": [\"squash\"],
    \"dismiss_stale_reviews_on_push\": false, \"require_code_owner_review\": false, \"require_last_push_approval\": false,
    \"required_review_thread_resolution\": false}},
  {\"type\": \"required_status_checks\", \"parameters\": {\"strict_required_status_checks_policy\": false,
    \"required_status_checks\": [{\"context\": \"green\", \"integration_id\": 15368}]}}"
rules 'test-copy and live: only by the workflows' branch '"refs/heads/test-copy", "refs/heads/live"' \
  "$fixed, {\"type\": \"creation\"}, {\"type\": \"update\"}"
# A tag with the name "main" would pass for the branch in release.yml.
rules 'versions: only by the release' tag '"~ALL"' "$fixed, {\"type\": \"creation\"}, {\"type\": \"update\"}"

gh api "$repo/rulesets" --jq '.[] | "\(.enforcement): \(.name)"'
