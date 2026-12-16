#!/usr/bin/env bash
# Prepares the operating system credential store for the tests that run
# against the real platform store. macOS creates a throwaway keychain,
# Linux starts a Secret Service on a session bus, and Windows uses
# Credential Manager as is. CI sets NOURA_CREDENTIAL_STORE_TEST=1 on the
# test step after this succeeds.
set -euo pipefail

os="${RUNNER_OS:-$(uname -s)}"
case "$os" in
  macOS|Darwin)
    keychain="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/noura-credential-test.keychain-db"
    password="noura-credential-test"
    security delete-keychain "$keychain" >/dev/null 2>&1 || true
    security create-keychain -p "$password" "$keychain"
    security set-keychain-settings -lut 21600 "$keychain"
    security unlock-keychain -p "$password" "$keychain"
    existing=()
    while IFS= read -r line; do
      line="$(printf '%s' "$line" | tr -d '"' | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')"
      if [ -n "$line" ]; then
        existing+=("$line")
      fi
    done < <(security list-keychains -d user)
    if [ "${#existing[@]}" -gt 0 ]; then
      security list-keychains -d user -s "$keychain" "${existing[@]}"
    else
      security list-keychains -d user -s "$keychain"
    fi
    security default-keychain -d user -s "$keychain"
    security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
    ;;
  Linux)
    scripts/apt-install.sh gnome-keyring dbus-x11
    run_dir="${RUNNER_TEMP:-/tmp}"
    dbus_info="$run_dir/noura-dbus-session"
    rm -f "$dbus_info"
    dbus-daemon --session --fork --print-address=1 --print-pid=1 > "$dbus_info"
    address="$(sed -n '1p' "$dbus_info")"
    sed -n '2p' "$dbus_info" > "$run_dir/noura-dbus-pid"
    export DBUS_SESSION_BUS_ADDRESS="$address"
    mkdir -p "$HOME/.local/share/keyrings"
    password="noura-credential-test"
    printf '%s' "$password" | gnome-keyring-daemon --unlock --components=secrets --daemonize > "$run_dir/noura-keyring-env"
    if [ -f "$GITHUB_ENV" ]; then
      {
        echo "DBUS_SESSION_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS"
        cat "$run_dir/noura-keyring-env"
      } >> "$GITHUB_ENV"
    fi
    ;;
  *)
    echo "Credential Manager needs no setup on $os"
    ;;
esac
