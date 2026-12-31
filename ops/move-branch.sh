#!/usr/bin/env bash
# Puts "test-copy" or "live", the branches from which Railway builds, on a version. Only workflows run this.
# GitHub refuses that to a workflow when the version has other files in .github/workflows than main has now, and so for
# nearly every older version. Railway does not need those files. So the branch gets a commit of its own without them,
# and the parent of that commit is the version.
# usage: ops/move-branch.sh <branch> <commit of the version>
set -euo pipefail
branch=$1 version=$2 repo=repos/$GITHUB_REPOSITORY

all=$(gh api "$repo/git/commits/$version" --jq .tree.sha)
files=$(gh api "$repo/git/trees/$all" --jq '{tree: [.tree[] | select(.path != ".github") | {path, mode, type, sha}]}')
tree=$(gh api "$repo/git/trees" --input - --jq .sha <<< "$files")
commit=$(gh api "$repo/git/commits" -f message="Version $version" -f tree="$tree" -f "parents[]=$version" --jq .sha)
gh api -X PATCH "$repo/git/refs/heads/$branch" -f sha="$commit" -F force=true --silent ||
  gh api "$repo/git/refs" -f ref="refs/heads/$branch" -f sha="$commit" --silent
