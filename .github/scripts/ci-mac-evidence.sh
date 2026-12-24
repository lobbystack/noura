#!/usr/bin/env bash
# Finds a pull request's CI run whose macOS jobs passed on the same tree as a
# commit, and prints its URL. Exits 1 when no such run exists, and with an
# error when GitHub's API fails: the caller then runs the macOS jobs.
#
#   .github/scripts/ci-mac-evidence.sh <commit>
#
# A run counts when all of these hold:
# - Its `CI passed` job recorded the commit's tree as the artifact
#   ci-tree-<tree>. A pull request's run tests the merge commit, and that is
#   the tree it records, so a rebase or squash merge matches when main hasn't
#   moved since.
# - It's a pull_request run of ci.yml from a branch of this repository. A
#   fork can change the workflow in its own run and record any tree, so a
#   fork's run never counts.
# - The run ended with success, and so did both macOS jobs. A skipped job
#   makes the run pass too, but it tested nothing.
#
# Needs a checkout of the commit, GH_TOKEN with `actions: read`, and
# GITHUB_REPOSITORY.
set -euo pipefail

repo="${GITHUB_REPOSITORY:?}"
tree="$(git rev-parse --verify "$1^{tree}")"

# The names of ci.yml's macOS jobs. After a rename, no run counts until both
# names match again.
macos_jobs='["tests (macos-latest) / lint, build and test", "extras (macos-latest)"]'

runs="$(
  gh api -X GET "repos/$repo/actions/artifacts" -f name="ci-tree-$tree" -f per_page=100 \
    --jq '.artifacts[]
      | select(.expired | not)
      | select(.workflow_run.head_repository_id == .workflow_run.repository_id)
      | .workflow_run.id' | sort -u
)"
for run in $runs; do
  url="$(
    gh api "repos/$repo/actions/runs/$run" \
      --jq 'select(.path == ".github/workflows/ci.yml" and .event == "pull_request"
          and .status == "completed" and .conclusion == "success"
          and .repository.id != null and .head_repository.id == .repository.id)
        | .html_url'
  )"
  [ -n "$url" ] || continue
  # Each job's last attempt, also when only some of the jobs ran again.
  passed="$(
    gh api --paginate "repos/$repo/actions/runs/$run/jobs?filter=latest&per_page=100" \
      --jq '.jobs[] | {name, conclusion}' |
      jq -s --argjson names "$macos_jobs" '. as $jobs
        | all($names[]; . as $name
          | [$jobs[] | select(.name == $name) | .conclusion]
          | length > 0 and all(.[]; . == "success"))'
  )"
  if [ "$passed" = true ]; then
    echo "$url"
    exit 0
  fi
done
exit 1
