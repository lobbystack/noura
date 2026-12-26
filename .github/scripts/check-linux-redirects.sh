#!/usr/bin/env bash
# Fail unless noura.app sends the addresses of Noura's Linux repositories to
# GitHub, as each rule in apps/website/static/_redirects says. Installed
# packages use those addresses at once, so a release that goes public before
# the website has them makes `apt update` report an error.
#
# Usage: .github/scripts/check-linux-redirects.sh [curl options...]
#
# The options let scripts/test-linux-repositories.sh ask its stand-in.
set -euo pipefail

rules="$(cd "$(dirname "$0")/../.." && pwd)/apps/website/static/_redirects"
# No release has this tag or these files. The rules match any.
fill() { sed -e 's/:splat/check-file/; s/\*/check-file/; s/:tag/v0.0.0/; s/:file/check-file/' <<< "$1"; }

checked=0
failed=0
while read -r source target status; do
  case "$source" in /linux/*) ;; *) continue ;; esac
  address="https://noura.app$(fill "$source")"
  wanted="$status $(fill "$target")"
  found="$(curl -sS -m 20 --retry 3 --retry-all-errors "$@" -o /dev/null \
    -w '%{http_code} %{redirect_url}' "$address")" || true
  checked=$((checked + 1))
  if [ "$found" = "$wanted" ]; then
    echo "ok    $address"
  else
    echo "::error::$address answers '$found' instead of '$wanted'."
    failed=1
  fi
done < "$rules"

if [ "$checked" -eq 0 ]; then
  echo "::error::$rules has no rule for /linux."
  exit 1
fi
if [ "$failed" -ne 0 ]; then
  echo "::error::noura.app doesn't serve the Linux repositories yet. Deploy main in the Cloudflare dashboard, wait until it's live, then rerun this job."
  exit 1
fi
