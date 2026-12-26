#!/usr/bin/env bash
# The rules a release must keep, for .github/workflows/release.yml.
# release-guard-test.sh beside this file tries each one with a stand-in for gh.
#
#   prepare <tag>     Create the draft, or reuse one from an earlier attempt.
#   draft <tag>       Fail unless the release is still a draft.
#   order <tag>       Fail unless the version is newer than every public
#                     release, and unless the release has Linux repositories
#                     once computers expect them.
#   packages <tag>    Wait until the build has uploaded the Linux packages.
#
# Needs GH_TOKEN and GITHUB_REPOSITORY. `packages` also needs GITHUB_RUN_ID,
# GITHUB_RUN_ATTEMPT and `actions: read`.
set -euo pipefail

command="$1"
tag="$2"
version="${tag#v}"
repo="$GITHUB_REPOSITORY"

fail() {
  echo "::error::$1" >&2
  exit 1
}
linux_packages() {
  printf '%s\n' "noura_${version}_amd64.deb" "noura-$version-1.x86_64.rpm" \
    "noura-$version-1-x86_64.pkg.tar.zst"
}
is_draft() { gh release view "$tag" -R "$repo" --json isDraft --jq .isDraft; }
require_draft() {
  local draft
  draft="$(is_draft)"
  [ "$draft" = true ] ||
    fail "$tag is already public, and people may have downloaded its files, so nothing may replace them. Release a new version instead."
}

case "$command" in
  prepare)
    if ! is_draft > /dev/null 2>&1; then
      gh release create "$tag" -R "$repo" --draft --verify-tag \
        --title "noura $version" --generate-notes
      exit 0
    fi
    require_draft
    # The signing job takes these as soon as they're in the draft, so it must
    # not find an earlier attempt's.
    assets="$(gh release view "$tag" -R "$repo" --json assets --jq '.assets[].name')"
    while read -r name; do
      if grep -qxF "$name" <<< "$assets"; then
        gh release delete-asset "$tag" "$name" -R "$repo" --yes
      fi
    done < <(linux_packages)
    ;;

  draft) require_draft ;;

  order)
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "$tag isn't a version such as v1.2.3."
    # Every line is a public release: its tag, then whether it holds an index.
    public="$(gh api --paginate "repos/$repo/releases?per_page=100" --jq '.[]
      | select((.draft or .prerelease) | not)
      | "\(.tag_name) \([.assets[].name] | index("InRelease") != null)"')"
    newest="$(sed -nE 's/^v([0-9]+\.[0-9]+\.[0-9]+) .*/\1/p' <<< "$public" | sort -V | tail -n 1)"
    if [ -n "$newest" ]; then
      [ "$version" != "$newest" ] || fail "$tag is already public."
      [ "$(printf '%s\n' "$newest" "$version" | sort -V | tail -n 1)" = "$version" ] ||
        fail "$tag is older than v$newest, which is public. The latest release holds the update feed and the Linux repositories, so an older one would replace them. Release a version after $newest."
    fi
    key=apps/desktop/packaging/linux/repository.asc
    if [ ! -f "$key" ]; then
      # List the folder instead of asking for the file, so a failed request
      # doesn't look like a missing key.
      on_main="$(gh api "repos/$repo/contents/${key%/*}?ref=main" --jq '.[].name')"
      if grep -q ' true$' <<< "$public" || grep -qx "${key##*/}" <<< "$on_main"; then
        fail "This commit has no $key, but Noura has Linux repositories. A release without their indexes would stop system updates for everyone who has them. Take the file and the release workflow from main."
      fi
    fi
    echo "$tag is newer than every public release${newest:+, and the newest is v$newest}."
    ;;

  packages)
    # The job that runs this has a time limit.
    while true; do
      # One failed request in an hour of them shouldn't end a release.
      uploaded="$(gh release view "$tag" -R "$repo" --json assets \
        --jq '.assets[] | select(.state == "uploaded") | .name')" || uploaded=''
      missing="$(linux_packages | grep -vxF "$uploaded" || true)"
      if [ -z "$missing" ]; then
        echo "The draft holds the Linux packages."
        exit 0
      fi
      ended="$(gh api "repos/$repo/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" \
        --jq '.jobs[] | select(.name | startswith("build (ubuntu"))
          | select(.conclusion != null and .conclusion != "success") | .conclusion')" || ended=''
      [ -z "$ended" ] || fail "The Linux build ended with '$ended', so there's nothing to sign."
      echo "Waiting for ${missing//$'\n'/, }."
      sleep "${NOURA_POLL_SECONDS:-30}"
    done
    ;;

  *) fail "Unknown command: $command" ;;
esac
