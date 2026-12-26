#!/usr/bin/env bash
# Runs the CI checks that need no build, so a pull request doesn't fail on
# one of them minutes after it opens. Clippy and the tests stay out: see
# CONTRIBUTING.md.
# - secrets: gitleaks scans every commit since the base, as CI's
#   secret-scan does. A secret that a later commit removes still fails;
# - format: cargo fmt;
# - locks: each workspace's Cargo.lock matches its manifests. The crates
#   outside the main workspace have lockfiles of their own, which a new
#   dependency of a crate they use puts out of date;
# - deny: advisories, bans, licenses and sources, for the main workspace
#   and for the collaboration sandbox's guest and fuzz crates;
# - reference: docs/plugins/reference matches the WIT;
# - kit: the TypeScript author kit's packages are ready for npm.
#
#   scripts/check-before-push.sh                    # every check
#   scripts/check-before-push.sh secrets locks      # some of them
#   NOURA_BASE=<commit> scripts/check-before-push.sh   # not origin/main
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1
base="${NOURA_BASE:-origin/main}"
checks=("$@")
if [ "${#checks[@]}" -eq 0 ]; then
  checks=(secrets format locks deny reference kit)
fi

# Fail with how to install the command $1 when it's missing.
need() {
  command -v "$1" >/dev/null && return
  echo "$1 isn't installed. Run: $2" >&2
  return 1
}

secrets() {
  local wanted found
  wanted="$(sed -n 's/^ *GITLEAKS_VERSION: *//p' .github/workflows/ci.yml)"
  need gitleaks "brew install gitleaks, or get $wanted from https://github.com/gitleaks/gitleaks/releases" || return
  found="$(gitleaks version)"
  if [ "$found" != "$wanted" ]; then
    echo "warning: gitleaks $found is installed, and CI runs $wanted" >&2
  fi
  git rev-parse --verify --quiet "$base^{commit}" >/dev/null || {
    echo "There is no commit $base. Fetch it, or set NOURA_BASE." >&2
    return 1
  }
  gitleaks git --config gitleaks.toml --redact --verbose --no-banner \
    --log-opts="--no-merges $base..HEAD" .
}

format() {
  cargo fmt --all --check
}

locks() {
  local lock folder failed=0
  while IFS= read -r lock; do
    folder="$(dirname "$lock")"
    # A vendored crate keeps its author's lockfile, which nothing reads.
    grep -q '^\[workspace\]' "$folder/Cargo.toml" || continue
    if ! cargo metadata --locked --format-version 1 \
      --manifest-path "$folder/Cargo.toml" >/dev/null; then
      echo "$lock is out of date. Run: cargo metadata --format-version 1 --manifest-path $folder/Cargo.toml >/dev/null" >&2
      failed=1
    fi
  done < <(git ls-files '*Cargo.lock')
  return "$failed"
}

deny() {
  need cargo-deny "cargo install cargo-deny --locked" || return
  local failed=0
  cargo deny --log-level error check || failed=1
  scripts/check-collab-sandbox.sh audit || failed=1
  cargo deny --log-level error --config deny.toml \
    --manifest-path crates/finished-app/Cargo.toml check || failed=1
  return "$failed"
}

reference() {
  local before failed=0
  before="$(mktemp -d)"
  cp -R docs/plugins/reference/. "$before"
  scripts/plugin-reference.sh && diff -ru "$before" docs/plugins/reference || failed=1
  rm -rf "$before"
  if [ "$failed" = 1 ]; then
    echo "If docs/plugins/reference changed, commit it." >&2
  fi
  return "$failed"
}

kit() (
  need npm "the Node version that sdk/typescript/package.json names" || return
  cd sdk/typescript || return
  if [ ! node_modules/.package-lock.json -nt package-lock.json ]; then
    npm ci --no-audit --no-fund || return
  fi
  npx --no-install vitest run tests/publish.test.ts
)

for check in "${checks[@]}"; do
  case "$check" in
    secrets | format | locks | deny | reference | kit) ;;
    *)
      echo "error: unknown check $check" >&2
      exit 2
      ;;
  esac
done

failed=()
for check in "${checks[@]}"; do
  echo "== $check"
  "$check" || failed+=("$check")
done

if [ "${#failed[@]}" -gt 0 ]; then
  echo "Failed: ${failed[*]}" >&2
  exit 1
fi
echo "Ready to push: ${checks[*]}"
