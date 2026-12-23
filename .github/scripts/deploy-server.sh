#!/usr/bin/env bash
# Moves sync.noura.app to the server image built from one commit, and puts the
# previous image back when the new one doesn't answer.
#
#   .github/scripts/deploy-server.sh <commit> <tag>
#
# .dokploy/docker-compose.noura-app.yml runs the image tagged `live`. This
# script points `live` at the commit's image, calls Dokploy's deploy webhook
# and waits until GET /version names the commit. docs/releasing.md describes
# the setup.
#
#   SYNC_SERVER_DEPLOY_HOOK          The webhook's URL, a secret. Without it
#                                    the script warns and changes nothing.
#   SYNC_SERVER_MIGRATIONS_APPROVED  The tag whose database migrations may
#                                    run, set after a backup.
#
# Needs a full checkout, and a Docker login that may push the image.
set -euo pipefail

target="${1:?usage: deploy-server.sh <commit> <tag>}"
tag="${2:?usage: deploy-server.sh <commit> <tag>}"
image="${SYNC_SERVER_IMAGE:-ghcr.io/lobbystack/noura-sync-server}"
origin="${SYNC_SERVER_ORIGIN:-https://sync.noura.app}"
poll="${SYNC_SERVER_POLL_SECONDS:-5}"
deadline="${SYNC_SERVER_DEADLINE_SECONDS:-900}"
# Longer than any planned restart: 40 seconds to stop, then the first health
# check.
max_down="${SYNC_SERVER_MAX_DOWN_SECONDS:-180}"

say() {
  echo "$1"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    printf '%s\n' "${1#::*::}" >> "$GITHUB_STEP_SUMMARY"
  fi
}

fail() {
  say "::error::$1"
  exit 1
}

# The commit the live server reports, or nothing. Takes more curl options.
live_commit() {
  curl -fsS -m 10 "$@" "$origin/version" 2> /dev/null | jq -r '.commit // empty' 2> /dev/null || true
}

digest_of() {
  docker buildx imagetools inspect "$1" --format '{{.Manifest.Digest}}'
}

# Copies the manifest as it is. By default, buildx wraps a single-platform
# image in a new index, and `live` would get a digest of its own.
point_live_at() {
  docker buildx imagetools create --prefer-index=false -t "$image:live" "$image@$1" > /dev/null
}

# Asks Dokploy to deploy. It answers 200 once the deploy is queued, and a
# redirect status when it ignores the call. For a service that follows this
# repository, it reads the branch and the changed files from the body, as it
# would from a push. The URL is a secret, so curl's errors stay out of the log.
ask_dokploy() {
  local status
  status="$(curl -sS -m 30 -o /dev/null -w '%{http_code}' -X POST \
    -H 'content-type: application/json' -H 'x-github-event: push' \
    -d "$(jq -n --arg tag "$tag" --arg commit "$1" '{
      ref: "refs/heads/main",
      head_commit: { id: $commit, message: ("Sync server for " + $tag) },
      commits: [{ modified: [".dokploy/docker-compose.noura-app.yml"] }]
    }')" "$SYNC_SERVER_DEPLOY_HOOK" 2> /dev/null)" || true
  if [ "$status" != 200 ]; then
    echo "Dokploy's webhook answered ${status:-nothing} instead of 200."
    return 1
  fi
}

# Waits until the server reports commit $1 and takes writes, five times in a
# row. Gives up at the deadline, or once the server has been down too long.
wait_for() {
  local start=$SECONDS up=$SECONDS good=0
  while [ $((SECONDS - start)) -lt "$deadline" ]; do
    if curl -fsS -m 10 -o /dev/null "$origin/v2/ready" 2> /dev/null; then
      up=$SECONDS
      if [ "$(live_commit)" = "$1" ]; then good=$((good + 1)); else good=0; fi
      if [ "$good" -ge 5 ]; then return 0; fi
    else
      good=0
      if [ $((SECONDS - up)) -ge "$max_down" ]; then
        echo "The server has been down for $((SECONDS - up)) seconds."
        return 1
      fi
    fi
    sleep "$poll"
  done
  echo "The server didn't report $1 within $deadline seconds."
  return 1
}

if [ -z "${SYNC_SERVER_DEPLOY_HOOK:-}" ]; then
  say "::warning::SYNC_SERVER_DEPLOY_HOOK isn't set, so sync.noura.app keeps its current server. docs/releasing.md explains the setup."
  exit 0
fi

running="$(live_commit --retry 5 --retry-delay 2 --retry-all-errors)"
if [ -z "$running" ]; then
  fail "$origin/version names no commit, so nothing could tell whether a deploy worked. Check the server, then rerun this job."
fi
if ! git cat-file -e "$running^{commit}" 2> /dev/null; then
  fail "The live server runs commit $running, which this repository doesn't have."
fi
if git merge-base --is-ancestor "$target" "$running"; then
  say "The live server already runs $running, which includes $tag."
  exit 0
fi

# An older server refuses to start on a database that a newer one migrated, so
# after a migration only a backup brings the old one back.
if ! git diff --quiet "$running" "$target" -- \
  crates/sync-store-sqlite/migrations crates/sync-store-postgres/migrations &&
  [ "${SYNC_SERVER_MIGRATIONS_APPROVED:-}" != "$tag" ]; then
  fail "$tag changes the server's database, and the previous server can't run on the result. Back up the database, set the variable SYNC_SERVER_MIGRATIONS_APPROVED to $tag, then rerun this job."
fi

previous="$(digest_of "$image:live")"
next="$(digest_of "$image:$target")"
labelled="$(docker buildx imagetools inspect "$image@$previous" --format '{{json .Image}}' |
  jq -r '.config.Labels["org.opencontainers.image.revision"] // empty')"
if [ "$labelled" != "$running" ]; then
  fail "The tag live holds the image of '$labelled', but the server runs $running, so there's no known image to go back to. Point live at the running image, then rerun this job."
fi

echo "Moving $origin from $running ($previous) to $target ($next)."
if point_live_at "$next" && ask_dokploy "$target" && wait_for "$target"; then
  say "$origin runs $tag's server, commit $target, image $next."
  exit 0
fi

# What the server reports decides here. If Dokploy refused both calls, the
# previous server never stopped.
echo "Going back to $running ($previous)."
if point_live_at "$previous" && { ask_dokploy "$running" || true; } && wait_for "$running"; then
  fail "$tag's server didn't go live, so $origin runs the previous one again, commit $running. The release stays a draft. Dokploy's deployment log has the cause."
fi
fail "$tag's server didn't go live, and the previous one isn't confirmed to be back. Check $origin now. In Dokploy, deploy $image@$previous."
