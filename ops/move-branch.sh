#!/usr/bin/env bash
# Puts "test-copy" or "live", the branches from which Railway builds, on a version. Only workflows run this, in a checkout
# with the release key: GitHub lets nobody else move them (ops/repository-rules.sh).
# The branch gets a commit of its own without .github, or each move would start the checks once more. Railway does not need
# those files. The parent of that commit is the version.
# usage: ops/move-branch.sh <branch> <commit of the version>
set -euo pipefail
branch=$1 version=$2

git fetch -q --depth 1 origin "$version"
tree=$(git ls-tree "$version" | grep -v $'\t\\.github$' | git mktree)
commit=$(git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
  commit-tree "$tree" -p "$version" -m "Version $version")
git push -q --force origin "$commit:refs/heads/$branch"
