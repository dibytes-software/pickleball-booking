#!/usr/bin/env bash
# "Put live" and the undo with it, on a small repository of its own. A stand-in for `gh` answers from that repository, so
# nothing reaches GitHub. usage: ops/test/put-live.sh
source "$(dirname "$0")/check.sh"
root=$PWD
script=$root/ops/put-live.sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GITHUB_REPOSITORY=sample/venue GITHUB_STEP_SUMMARY=$tmp/summary GIT_DIR=$tmp/github.git

mkdir "$tmp/bin"
cat > "$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
# Understands only what ops/put-live.sh asks.
set -euo pipefail
all=" $* " sha=
[[ $all =~ \ sha=([0-9a-f]{40})\  ]] && sha=${BASH_REMATCH[1]}
case "$all" in
  *" repos/sample/venue/commits/"*) git rev-parse --verify --quiet "${2##*/}^{commit}" ;;
  *"/compare/"*) range=${2##*/}; git rev-list --count "${range#*...}..${range%...*}" ;;
  *"/actions/workflows/ci.yml/runs?"*) grep -c "$(sed -E 's/.*head_sha=([0-9a-f]+).*/\1/' <<<"$2")" green || true ;;
  *" repos/sample/venue/git/ref/heads/live "*) git rev-parse --verify --quiet refs/heads/live ;;
  *" -X PATCH repos/sample/venue/git/refs/heads/live "*" force=true "*) git update-ref refs/heads/live "$sha" "$(git rev-parse refs/heads/live)" ;;
  *" repos/sample/venue/git/refs "*" ref=refs/heads/live "*) git update-ref refs/heads/live "$sha" "" ;;
  *) echo "not expected: $*" >&2; exit 1 ;;
esac
GH
chmod +x "$tmp/bin/gh"
export PATH=$tmp/bin:$PATH
cd "$tmp"
git init -q --bare
version() { # usage: version <name> [<the version before>]
  git tag "$1" "$(git -c user.name=Test -c user.email=test@example.com commit-tree "$(git mktree < /dev/null)" ${2:+-p "$2"} -m "$1")"
  git rev-parse "$1" >> green
}
version v1.0.0
version v1.1.0 v1.0.0
version v1.2.0 v1.1.0
version v1.3.0 v1.2.0
git update-ref refs/heads/test-copy v1.2.0
live() { [ "$(git rev-parse live)" = "$(git rev-parse "$1")" ]; }

there_and_back() {
  # The runbook sends the owner to this button.
  sed -n '/^## 4. Undo/,/^## 5/p' "$root/docs/RUNBOOK.md" | grep -qF "**$(sed -n 's/^name: //p' "$root/.github/workflows/live.yml")**"
  bash "$script" v1.0.0
  live v1.0.0
  bash "$script" test-copy
  live v1.2.0
  bash "$script" v1.1.0
  live v1.1.0
  grep -q "Before: \`$(git rev-parse v1.2.0)\`" summary
}
only_what_was_checked() {
  refuses 'never on the test copy' bash "$script" v1.3.0
  refuses 'There is no version v9.9.9' bash "$script" v9.9.9
  sed -i "/$(git rev-parse v1.0.0)/d" green
  refuses 'no green run' bash "$script" v1.0.0
  live v1.1.0
}
check nfr_31_undo_with_put_live_brings_the_version_before_back there_and_back
check nfr_29_put_live_takes_only_a_version_that_passed_on_the_test_copy only_what_was_checked
exit $failed
