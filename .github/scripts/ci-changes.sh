#!/usr/bin/env bash
# Decides which CI jobs run, and writes `rust`, `server`, `packages`, `website`,
# `warm` and `macos` to $GITHUB_OUTPUT as true or false. CONTRIBUTING.md
# describes the rules.
#
# - A pull request runs only the scopes whose files it touches (`rust`,
#   `server`, `packages`, `website`). Server-only paths skip the 3-OS desktop
#   matrix (`rust`), test-only and server-only PRs skip `packages`, and
#   `.dokploy/docker-compose.noura-app.yml` skips all four. When any scope is
#   skipped and its base has no passing CI run, every scope runs so a change
#   never turns a failing main green.
# - A push to main skips `rust`, `packages` and `website` when a CI run already
#   passed on the same tree, which a pull request's run does when main hasn't
#   moved since. `warm` refills caches only if Rust files changed, and
#   `server` runs only if server files changed.
# - `macos` is false only on such a push to main, when the macOS jobs of a pull
#   request's run passed on the same tree (ci-mac-evidence.sh). The macOS jobs
#   then don't run, not even to refill caches: hosted macOS runners have run
#   short since November 2026, and a job that gets none turns main red. When
#   anything is unclear, `macos` stays true and the other outputs decide.
# - Any other event runs everything.
#
# Needs a checkout of HEAD and its parent, and GH_TOKEN with `actions: read`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
rust=false
server=false
packages=false
website=false
warm=false
macos=true

# Whether a changed file can change what the desktop/shared Rust jobs check.
# Rust code reads the format spec, its fixtures, the plugin guides and the
# notices. Server-only paths and `.dokploy/docker-compose.noura-app.yml` skip
# the 3-OS desktop matrix.
affects_rust() {
  case "$1" in
    # The AI kernel and the prompt-injection corpus, whose fixtures are
    # YAML: a change to either runs the corpus with the Rust tests.
    crates/app-core/src/ai/* | crates/app-core/src/ai.rs | crates/app-core/src/approvals.rs) return 0 ;;
    crates/local-core/src/ai/* | crates/local-core/src/ai.rs) return 0 ;;
    crates/app-core/tests/it/injection/*) return 0 ;;
    docs/workspace-format/* | docs/plugins/* | THIRD_PARTY_NOTICES.md) return 0 ;;
    crates/sync-server/* | crates/account-web/*) return 1 ;;
    .dokploy/docker-compose.sync-v2.yml | .dokploy/docker-compose.noura-app.yml) return 1 ;;
    scripts/check-server-image.sh | scripts/build-account-web.sh) return 1 ;;
    apps/website/* | docs/* | .agents/* | .claude/* | .opencode/*) return 1 ;;
    package.json | bun.lock | prettier.config.js | .prettierignore) return 1 ;;
    */*) return 0 ;;
    *.md) return 1 ;;
    *) return 0 ;;
  esac
}

affects_server() {
  case "$1" in
    crates/sync-server/* | crates/account-web/* | crates/sync-store/* | \
    crates/sync-store-sqlite/* | crates/sync-store-postgres/* | \
    crates/sync-protocol/* | crates/sync-key-envelope/*) return 0 ;;
    .dokploy/docker-compose.sync-v2.yml | Dockerfile*) return 0 ;;
    scripts/check-server-image.sh | scripts/build-account-web.sh | scripts/sqlx-prepare.sh) return 0 ;;
    Cargo.toml | Cargo.lock | rust-toolchain.toml | deny.toml | .github/* | THIRD_PARTY_NOTICES.md) return 0 ;;
    *) return 1 ;;
  esac
}

affects_packages() {
  case "$1" in
    apps/desktop/* | crates/app-ui/* | crates/app-core/src/* | crates/local-core/src/*) return 0 ;;
    crates/editor-* | crates/plugin-* | crates/plugins/* | crates/speech/*) return 0 ;;
    crates/orb-runtime/* | crates/collab-sandbox/* | assets/*) return 0 ;;
    scripts/package-desktop.sh | scripts/check-desktop-packages.sh) return 0 ;;
    scripts/check-macos-target.py | scripts/macos-imports.txt) return 0 ;;
    scripts/check-appimage-zsync.sh | scripts/build-shipped-plugins.sh | scripts/plugin-files.py) return 0 ;;
    scripts/package-linux.sh | scripts/check-linux-*.sh) return 0 ;;
    scripts/*linux-repository*.sh | scripts/pacman-database.py) return 0 ;;
    Cargo.toml | Cargo.lock | rust-toolchain.toml | .github/* | THIRD_PARTY_NOTICES.md) return 0 ;;
    *) return 1 ;;
  esac
}

affects_website() {
  case "$1" in
    apps/website/* | package.json | bun.lock | prettier.config.js | .prettierignore) return 0 ;;
    # The install commands name this key's fingerprint.
    apps/desktop/packaging/linux/repository.asc) return 0 ;;
    .github/*) return 0 ;;
    *) return 1 ;;
  esac
}

case "${GITHUB_EVENT_NAME:?}" in
  pull_request)
    # HEAD is the merge commit GitHub tests; its first parent is main.
    base="$(git rev-parse HEAD^1)"
    while IFS= read -r file; do
      [ -n "$file" ] || continue
      if affects_rust "$file"; then rust=true; fi
      if affects_server "$file"; then server=true; fi
      if affects_packages "$file"; then packages=true; fi
      if affects_website "$file"; then website=true; fi
    done < <(git diff --name-only HEAD^1 HEAD)
    if [ "$rust" = false ] || [ "$server" = false ] || [ "$packages" = false ] || [ "$website" = false ]; then
      if evidence="$("$here/ci-evidence.sh" "$base")"; then
        echo "The base $base passed CI: $evidence"
      else
        echo "The base $base has no passing CI run, so every job runs."
        rust=true
        server=true
        packages=true
        website=true
      fi
    fi
    ;;
  push)
    rust_changed=false
    server_changed=false
    if git rev-parse --verify HEAD^1 > /dev/null 2>&1; then
      while IFS= read -r file; do
        [ -n "$file" ] || continue
        if affects_rust "$file"; then rust_changed=true; fi
        if affects_server "$file"; then server_changed=true; fi
      done < <(git diff --name-only HEAD^1 HEAD)
    else
      rust_changed=true
      server_changed=true
    fi
    if evidence="$("$here/ci-evidence.sh" "$(git rev-parse HEAD)")"; then
      echo "CI already passed on this tree: $evidence"
      warm="$rust_changed"
      server="$server_changed"
      if [ "${GITHUB_REF:-}" = refs/heads/main ]; then
        if mac_evidence="$("$here/ci-mac-evidence.sh" HEAD)"; then
          echo "The macOS jobs already passed on this tree: $mac_evidence"
          macos=false
        else
          echo "No pull request's macOS jobs are known to have passed on this tree."
        fi
      fi
    else
      rust=true
      server=true
      packages=true
      website=true
    fi
    ;;
  *)
    rust=true
    server=true
    packages=true
    website=true
    ;;
esac

echo "rust=$rust server=$server packages=$packages website=$website warm=$warm macos=$macos"
{
  echo "rust=$rust"
  echo "server=$server"
  echo "packages=$packages"
  echo "website=$website"
  echo "warm=$warm"
  echo "macos=$macos"
} >> "${GITHUB_OUTPUT:?}"
