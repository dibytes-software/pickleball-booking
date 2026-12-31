#!/usr/bin/env bash
# The test copy, "Put live" and the undo with it, on a small repository of its own. A stand-in for `gh` answers from that
# repository, so nothing reaches GitHub. usage: ops/test/put-live.sh
source "$(dirname "$0")/check.sh"
root=$PWD
script=$root/ops/put-live.sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GITHUB_REPOSITORY=sample/venue GITHUB_STEP_SUMMARY=$tmp/summary GIT_DIR=$tmp/github.git

mkdir "$tmp/bin"
cat > "$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
# Understands only what ops/put-live.sh and ops/move-branch.sh ask. Refuses what GitHub refuses to a workflow.
set -euo pipefail
shopt -s inherit_errexit
path= filter=. method= fields= input=
shift # the word "api"
while [ $# -gt 0 ]; do
  case $1 in
    -X) method=$2; shift ;;
    --jq) filter=$2; shift ;;
    -f | -F) fields+="$2"$'\n'; shift ;;
    --input) input=$(cat); shift ;;
    --silent) filter=empty ;;
    *) path=${1#repos/sample/venue/} ;;
  esac
  shift
done
[ -n "$method" ] || { [ -n "$fields$input" ] && method=POST || method=GET; }
field() { grep -F "$1=" <<< "$fields" | cut -d= -f2-; }
commit() { git rev-parse --verify --quiet "$1^{commit}"; }
may() {
  local flows
  flows=$(git rev-parse --verify --quiet "$1:.github") || return 0
  [ "$flows" = "$(git rev-parse main:.github)" ] || { echo 'Resource not accessible by integration' >&2; exit 1; }
}
answer() {
  local sha range name old
  case "$method $path" in
    'GET commits/'*) sha=$(commit "${path#commits/}"); git log -1 --format='{"sha":"%H","parents":[{"sha":"%P"}]}' "$sha" ;;
    'GET compare/'*) range=${path#compare/}; echo "{\"behind_by\":$(git rev-list --count "${range#*...}..${range%...*}")}" ;;
    'GET actions/workflows/ci.yml/runs?'*)
      echo "{\"total_count\":$(grep -c "$(sed -E 's/.*head_sha=([0-9a-f]+).*/\1/' <<< "$path")" green || true)}" ;;
    'GET git/commits/'*) echo "{\"tree\":{\"sha\":\"$(git rev-parse "${path#git/commits/}^{tree}")\"}}" ;;
    'GET git/trees/'*)
      git ls-tree --format='{"mode":"%(objectmode)","type":"%(objecttype)","sha":"%(objectname)","path":"%(path)"}' "${path#git/trees/}" | jq -s '{tree: .}' ;;
    'POST git/trees') echo "{\"sha\":\"$(jq -r '.tree[] | "\(.mode) \(.type) \(.sha)\t\(.path)"' <<< "$input" | git mktree)\"}" ;;
    'POST git/commits') echo "{\"sha\":\"$(git commit-tree "$(field tree)" -p "$(field 'parents[]')" -m "$(field message)")\"}" ;;
    'PATCH git/refs/heads/'*)
      name=${path#git/} sha=$(field sha)
      old=$(git rev-parse --verify --quiet "$name") # fails when there is no such branch
      may "$sha"
      git update-ref "$name" "$sha" "$old" ;;
    'POST git/refs') sha=$(field sha); may "$sha"; git update-ref "$(field ref)" "$sha" "" ;;
    *) echo "not expected: $method $path" >&2; exit 1 ;;
  esac
}
said=$(answer)
[ -z "$said" ] || jq -r "$filter" <<< "$said"
GH
chmod +x "$tmp/bin/gh"
export PATH=$tmp/bin:$PATH
export GIT_AUTHOR_NAME=Test GIT_AUTHOR_EMAIL=test@example.com GIT_COMMITTER_NAME=Test GIT_COMMITTER_EMAIL=test@example.com
cd "$tmp"
git init -q --bare
# Each version has another program and another workflow.
version() { # usage: version <name> [<the version before>]
  local file files
  file=$(git hash-object -w --stdin <<< "$1")
  files=$(printf '100644 blob %s\tci.yml\n' "$file" | git mktree)
  files=$(printf '040000 tree %s\t.github\n100644 blob %s\tprogram\n' "$files" "$file" | git mktree)
  git tag "$1" "$(git commit-tree "$files" ${2:+-p "$2"} -m "$1")"
  git rev-parse "$1" >> green
}
version v1.0.0
version v1.1.0 v1.0.0
version v1.2.0 v1.1.0
version v1.3.0 v1.2.0
git update-ref refs/heads/main v1.3.0
runs() { [ "$(git show "$1:program")" = "$2" ]; }

test_copy_follows() {
  # When a version is ready, main can be further on already.
  refuses 'not accessible' gh api repos/sample/venue/git/refs -f ref=refs/heads/try -f sha="$(git rev-parse v1.1.0)"
  bash "$root/ops/move-branch.sh" test-copy "$(git rev-parse v1.1.0)"
  runs test-copy v1.1.0
  bash "$root/ops/move-branch.sh" test-copy "$(git rev-parse v1.2.0)"
  runs test-copy v1.2.0
  # ci.yml does it in this way.
  grep -qF 'bash ops/move-branch.sh test-copy "$GITHUB_SHA"' "$root/.github/workflows/ci.yml"
}
there_and_back() {
  # The runbook sends the owner to this button.
  sed -n '/^## 4. Undo/,/^## 5/p' "$root/docs/RUNBOOK.md" | grep -qF "**$(sed -n 's/^name: //p' "$root/.github/workflows/live.yml")**"
  bash "$script" v1.0.0
  runs live v1.0.0
  bash "$script" test-copy
  runs live v1.2.0
  bash "$script" v1.1.0
  runs live v1.1.0
  # What the owner has to type to go back is a version, not the commit without workflows.
  grep -q "Before: \`$(git rev-parse v1.2.0)\`" summary
  bash "$script" "$(git rev-parse v1.2.0)"
  runs live v1.2.0
}
only_what_was_checked() {
  refuses 'never on the test copy' bash "$script" v1.3.0
  refuses 'There is no version v9.9.9' bash "$script" v9.9.9
  sed -i "/$(git rev-parse v1.0.0)/d" green
  refuses 'no green run' bash "$script" v1.0.0
  runs live v1.2.0
}
check nfr_29_the_test_copy_gets_a_version_also_when_main_has_other_workflows test_copy_follows
check "nfr_31_undo_with_put_live_brings_the_version_before_back sc_9_undo_brings_the_version_before_back" there_and_back
check nfr_29_put_live_takes_only_a_version_that_passed_on_the_test_copy only_what_was_checked
exit $failed
