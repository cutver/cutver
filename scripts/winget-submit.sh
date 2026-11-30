#!/usr/bin/env bash
# The `microsoft/winget-pkgs` submission, run by two callers.
#
# Usage: bash scripts/winget-submit.sh <version> <manifests-dir>
#
# T2 of odd/tasks/winget-manifest-without-a-release.md (S1, S2, S5): the release job and the
# dispatch-only `.github/workflows/winget-resubmit.yml` both run this script, so a manifest repaired
# by hand cannot diverge from the one the next release submits, and repairing a version never needs a
# release of its own.
#
# The manifest lives in a repository this project does not own, so the update is a pull request with
# its own validation pipeline. It is written through the REST API rather than a clone: winget-pkgs is
# large, and the four-clone pin in tests/release_pipeline_contract.rs stays honest.
#
# bash + coreutils + `gh` only (no new dependency).

set -euo pipefail

VERSION="${1:-}"
MANIFESTS="${2:-}"

if [ -z "$VERSION" ] || [ -z "$MANIFESTS" ]; then
  echo "::error::usage: bash scripts/winget-submit.sh <version> <manifests-dir>" >&2
  exit 2
fi

# microsoft/winget-pkgs only accepts a pull request from a fork owned by a user, and a GitHub App
# installation token cannot create one (winget-create#677), so this is a classic PAT — either the
# release secret's name or the `GH_TOKEN` of a hand dispatch.
TOKEN="${WINGET_PKGS_TOKEN:-${GH_TOKEN:-}}"
if [ -z "$TOKEN" ]; then
  echo "::error::secrets.WINGET_PKGS_TOKEN is missing. microsoft/winget-pkgs only accepts a pull request from a fork owned by a user, and a GitHub App installation token cannot create one (winget-create#677): create a classic PAT with the public_repo scope and store it as WINGET_PKGS_TOKEN."
  exit 1
fi

# Every `gh` call below runs as the token's user, which is the account the fork belongs to.
GH_TOKEN="$TOKEN"
export GH_TOKEN

ID="cutver.cutver"
BRANCH="cutver-${VERSION}"
DIR="manifests/c/cutver/cutver/${VERSION}"

OWNER=$(gh api user --jq .login)

# The fork is created once and reused. GitHub answers 202 and the repository only becomes readable
# some seconds later, so the wait is part of the script instead of a fixed sleep.
if ! gh api "repos/${OWNER}/winget-pkgs" >/dev/null 2>&1; then
  gh api -X POST "repos/microsoft/winget-pkgs/forks" -F default_branch_only=true >/dev/null
  for attempt in $(seq 1 30); do
    gh api "repos/${OWNER}/winget-pkgs" >/dev/null 2>&1 && break
    sleep 10
  done
  gh api "repos/${OWNER}/winget-pkgs" >/dev/null
fi

# The open pull request is counted BEFORE the branch is touched: deleting a pull request's head
# branch closes the pull request, so counting afterwards found zero and opened a second pull request
# for a version that already had one. The count is captured on its own line because
# `[ "$(gh pr list …)" != "0" ]` swallows the lookup's own failure, and a rate limit would then read
# as "already open" and exit green having opened nothing.
prs=$(gh pr list --repo microsoft/winget-pkgs --head "${BRANCH}" --state open --json number --jq 'length')

if [ "$prs" = "0" ]; then
  # A version with no pull request yet: recreate its branch, so a re-run of the same release never
  # fails on one left behind by an interrupted attempt.
  gh api -X DELETE "repos/${OWNER}/winget-pkgs/git/refs/heads/${BRANCH}" >/dev/null 2>&1 || true
  HEAD_SHA=$(gh api "repos/${OWNER}/winget-pkgs/git/ref/heads/master" --jq .object.sha)
  gh api -X POST "repos/${OWNER}/winget-pkgs/git/refs" -f ref="refs/heads/${BRANCH}" -f sha="$HEAD_SHA" >/dev/null
fi

for file in "${MANIFESTS}"/*.yaml; do
  # Captured on its own line for the same reason the pull-request count is: a substitution inside a
  # `-f content="$( … )"` argument is swallowed by an otherwise successful call, and a PUT that
  # carried an empty body reports success.
  body=$(base64 -w0 "$file")
  gh api -X PUT "repos/${OWNER}/winget-pkgs/contents/${DIR}/$(basename "$file")" \
    -f message="New version: ${ID} version ${VERSION}" \
    -f content="$body" \
    -f branch="${BRANCH}" >/dev/null
  echo "Committed ${DIR}/$(basename "$file") to ${OWNER}/winget-pkgs:${BRANCH}."
done

if [ "$prs" != "0" ]; then
  echo "A pull request for ${BRANCH} is already open (${prs} open); the manifests were refreshed in place."
  exit 0
fi

gh pr create --repo microsoft/winget-pkgs --base master --head "${OWNER}:${BRANCH}" \
  --title "New version: ${ID} version ${VERSION}" \
  --body "Automated by the release pipeline of https://github.com/cutver/cutver: \`${ID}\` ${VERSION}, the plugin-enabled Windows build, with the SHA-256 taken from the release's own SHA256SUMS."
echo "Opened a microsoft/winget-pkgs pull request for ${ID} ${VERSION}."
