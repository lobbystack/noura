#!/usr/bin/env bash
# Install or mount each package scripts/package-desktop.sh built, launch the
# installed app with --smoke and check what it reports: its first window,
# the bundled license list, the plugins it ships, the plugins it downloads,
# the collaboration sandbox, and whether it updates itself. --smoke itself
# fails when a plugin is missing, or when a plugin or the sandbox doesn't
# start, which runs the code Wasmtime compiles. It gets the plugin files in
# apps/desktop/packaging/plugin-downloads, and fails when one isn't the file
# the app was built to download, or doesn't start. It runs in a temporary
# profile and must not make one for this account. On macOS the app must first be signed
# with the hardened runtime and the entitlements that let that code run
# and let it record, and its Info.plist must hold the recording usage keys.
# On Linux the AppImage must also carry its version, its update information
# and a matching .zsync file, and the .deb must not claim to be an AppImage.
# scripts/check-linux-packages.sh compares the .deb with the .rpm and the Arch
# package, which this doesn't install.
#
# macOS mounts the .dmg and copies the app out, Windows installs the .msi,
# and Linux installs the .deb and runs the AppImage. Linux needs a display:
# run this under xvfb-run.
set -euo pipefail

cd "$(dirname "$0")/.."

# Every directory cargo-packager may have written packages to.
package_dirs=(target/release target/*/release)

find_one() {
  local pattern="$1" matches=()
  for dir in "${package_dirs[@]}"; do
    for file in $dir/$pattern; do
      [ -e "$file" ] && matches+=("$file")
    done
  done
  if [ "${#matches[@]}" -ne 1 ]; then
    echo "Expected one package matching $pattern, found ${#matches[@]}." >&2
    exit 1
  fi
  echo "${matches[0]}"
}

plugin_files="$PWD/apps/desktop/packaging/plugin-downloads"

# macOS has no timeout command.
time_limit=(timeout 180)
command -v timeout > /dev/null || time_limit=(perl -e 'alarm 180; exec @ARGV')

# Windows: the launch has hung past every limit that waits on the process or
# on a pipe it holds, so it runs in the background, writes to a file, and this
# only polls. A hang gets a report and never waits for the process to end.
launch_on_windows() {
  local files
  files="$(cygpath -w "$plugin_files")"
  local output seconds=0
  output="$(mktemp)"
  "$1" --smoke --plugin-files "$files" > "$output" 2>&1 < /dev/null &
  local pid=$!
  while [ "$seconds" -lt 150 ]; do
    if ! kill -0 "$pid" 2> /dev/null; then
      wait "$pid"
      local status=$?
      cat "$output"
      return "$status"
    fi
    sleep 1
    seconds=$((seconds + 1))
  done
  echo "Still running after $seconds seconds."
  cat "$output"
  powershell -NoProfile -Command "
    Get-Process noura -ErrorAction SilentlyContinue | ForEach-Object {
      'Process {0}: responding {1}, window [{2}], {3} threads' -f \$_.Id, \$_.Responding, \$_.MainWindowTitle, \$_.Threads.Count
      \$_.Modules | ForEach-Object { \$_.ModuleName } | Select-Object -Last 15
    }
  " < /dev/null
  taskkill //F //T //IM noura.exe < /dev/null > /dev/null 2>&1 || true
  return 1
}

launch() {
  case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) launch_on_windows "$1" ;;
    *) "${time_limit[@]}" "$@" --smoke --plugin-files "$plugin_files" ;;
  esac
}

# Where Noura keeps this account's state.
case "$(uname -s)" in
  Darwin) app_data="$HOME/Library/Application Support/org.noura.Noura" ;;
  MINGW* | MSYS* | CYGWIN*) app_data="$LOCALAPPDATA/noura" ;;
  *) app_data="${XDG_DATA_HOME:-$HOME/.local/share}/noura" ;;
esac

# Run the app with --smoke and check its report. $2 is "on" or "off".
check() {
  local name="$1" updates="$2"
  shift 2
  local report had_app_data=no
  if [ -e "$app_data" ]; then had_app_data=yes; fi
  echo "Launching $name."
  report="$(RUST_LOG=info launch "$@")" || {
    echo "$name: $report"
    echo "::error::$name failed its smoke run."
    exit 1
  }
  echo "$name: $report"
  if [ "$had_app_data" = no ] && [ -e "$app_data" ]; then
    echo "::error::$name's smoke run made $app_data."
    exit 1
  fi
  grep -q "drew its first window." <<<"$report" || {
    echo "::error::$name didn't draw its first window."
    exit 1
  }
  if grep -q "^Third-party licenses: missing" <<<"$report"; then
    echo "::error::$name doesn't ship THIRD_PARTY_LICENSES.html."
    exit 1
  fi
  grep -q "^Plugins: Calendar, Tasks$" <<<"$report" || {
    echo "::error::$name doesn't ship every plugin that comes with Noura."
    exit 1
  }
  grep -q "^Plugin downloads: Chat, Dictation, Graph, Orbs, Projects, Transcription$" <<<"$report" || {
    echo "::error::$name can't download every plugin Noura offers."
    exit 1
  }
  grep -q "^Collaboration sandbox: runs$" <<<"$report" || {
    echo "::error::$name can't run the collaboration sandbox."
    exit 1
  }
  grep -q "^Updates: $updates" <<<"$report" || {
    echo "::error::$name should have updates $updates."
    exit 1
  }
}

# What AppImage managers read to find and install new versions. $1 is the
# AppImage and $2 the folder it was extracted to. The .deb is installed.
check_appimage_metadata() {
  local appimage="$1" root="$2" name version expected actual
  name="$(basename "$appimage")"
  version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
  expected="X-AppImage-Homepage=https://noura.app
X-AppImage-Version=$version"
  actual="$(grep '^X-AppImage-' "$root/noura.desktop" | sort || true)"
  if [ "$actual" != "$expected" ]; then
    echo "::error::$name's desktop entry should have these AppImage keys:"
    echo "$expected"
    echo "It has:"
    echo "$actual"
    exit 1
  fi
  # apps/desktop/packaging/appimage/noura.desktop replaces the entry
  # cargo-packager writes, which the .deb ships. Nothing else may differ, and
  # the .deb has no AppImage keys. cargo-packager leaves a space after Exec.
  if ! diff <(sed -e 's/ *$//' -e '/^$/d' /usr/share/applications/noura.desktop | sort) \
    <(sed -e 's/ *$//' -e '/^$/d' -e '/^X-AppImage-/d' "$root/noura.desktop" | sort); then
    echo "::error::The desktop entries in $name (>) and the .deb (<) differ in more than the AppImage keys."
    exit 1
  fi
  # Releases have an AppImage for x86_64 alone.
  if [ "$(uname -m)" != x86_64 ]; then return 0; fi
  expected="gh-releases-zsync|lobbystack|noura|latest|Noura-Linux.AppImage.zsync"
  actual="$("$appimage" --appimage-updateinformation)"
  if [ "$actual" != "$expected" ]; then
    echo "::error::$name has the update information '$actual' instead of '$expected'."
    exit 1
  fi
  scripts/check-appimage-zsync.sh "$appimage" "$(dirname "$appimage")/Noura-Linux.AppImage.zsync"
}

work="$(mktemp -d)"
case "$(uname -s)" in
  Darwin)
    dmg="$(find_one '*.dmg')"
    mkdir "$work/mount" "$work/Applications"
    # apps/desktop/Cargo.toml sets no license-file, so the image opens
    # without a license agreement. An image with one would make hdiutil
    # cancel this mount, since nothing answers the agreement.
    hdiutil attach -nobrowse -readonly -mountpoint "$work/mount" "$dmg"
    # Finder lays out the image's window while cargo-packager builds it and
    # keeps the layout in the volume's .DS_Store. When Finder doesn't run,
    # the image opens as a plain window.
    if [ ! -f "$work/mount/.background/dmg-background.tiff" ]; then
      echo "::error::$(basename "$dmg") has no background picture."
      exit 1
    fi
    layout="$work/mount/.DS_Store"
    for key in backgroundImageAlias WindowBounds iconSize Iloc; do
      if [ ! -f "$layout" ] || ! LC_ALL=C grep -aq "$key" "$layout"; then
        echo "::error::$(basename "$dmg") opens as a plain Finder window: its .DS_Store has no $key."
        exit 1
      fi
    done
    cp -R "$work/mount/Noura.app" "$work/Applications/"
    hdiutil detach "$work/mount"
    # macOS 26 draws the layered icon the asset catalog holds.
    contents="$work/Applications/Noura.app/Contents"
    if [ ! -f "$contents/Resources/Assets.car" ] ||
      [ "$(plutil -extract CFBundleIconName raw "$contents/Info.plist")" != AppIcon ]; then
      echo "::error::$(basename "$dmg") doesn't ship the layered app icon."
      exit 1
    fi
    # Without these keys macOS never asks for the microphone or system
    # audio, and every recording is silence.
    for key in NSMicrophoneUsageDescription NSAudioCaptureUsageDescription; do
      if [ -z "$(plutil -extract "$key" raw "$contents/Info.plist" 2> /dev/null)" ]; then
        echo "::error::$(basename "$dmg") holds an app without $key, so it can't record."
        exit 1
      fi
    done
    # macOS kills a hardened app the first time code Wasmtime compiled
    # runs, unless the signature carries allow-unsigned-executable-memory,
    # and gives it only silence from the microphone and system audio
    # without audio-input. A copy signed without the hardened runtime
    # would pass the smoke run and hide both, so each architecture needs
    # the runtime and the entitlements.
    entitlements=(
      com.apple.security.cs.allow-unsigned-executable-memory
      com.apple.security.device.audio-input
    )
    for arch in $(lipo -archs "$contents/MacOS/noura"); do
      signature="$(codesign -dv --arch "$arch" "$work/Applications/Noura.app" 2>&1 || true)"
      if ! grep -q 'flags=0x[0-9a-f]*([^)]*runtime' <<<"$signature"; then
        echo "::error::$(basename "$dmg") holds an app ($arch) not signed with the hardened runtime."
        exit 1
      fi
      codesign -d --arch "$arch" --entitlements - --xml "$work/Applications/Noura.app" \
        > "$work/entitlements-$arch.plist" 2> /dev/null || true
      for entitlement in "${entitlements[@]}"; do
        if [ "$(/usr/libexec/PlistBuddy -c "Print :$entitlement" "$work/entitlements-$arch.plist" 2> /dev/null)" != true ]; then
          echo "::error::$(basename "$dmg") holds an app ($arch) without $entitlement."
          exit 1
        fi
      done
    done
    check "$(basename "$dmg")" on "$work/Applications/Noura.app/Contents/MacOS/noura"
    ;;
  MINGW* | MSYS* | CYGWIN*)
    msi="$(find_one '*.msi')"
    msi_windows="$(cygpath -w "$msi")"
    echo "Installing $(basename "$msi")."
    powershell -NoProfile -Command \
      "\$p = Start-Process msiexec -ArgumentList '/i', '\"$msi_windows\"', '/quiet', '/norestart' -Wait -PassThru; exit \$p.ExitCode"
    check "$(basename "$msi")" on "$(cygpath -u "$PROGRAMFILES")/Noura/noura.exe"
    ;;
  Linux)
    deb="$(find_one '*.deb')"
    sudo apt-get install -y "./$deb"
    check "$(basename "$deb")" off /usr/bin/noura
    # Releases have packages for x86_64 alone.
    if [ "$(uname -m)" = x86_64 ]; then
      scripts/check-linux-packages.sh "$(dirname "$deb")" \
        "$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
    fi
    appimage="$(find_one '*.AppImage')"
    chmod +x "$appimage"
    # The host's graphics drivers need the host's Wayland and xkbcommon, so
    # a copy in the AppImage stops the window opening on newer systems.
    appimage_path="$PWD/$appimage"
    bundled="$(cd "$work" && "$appimage_path" --appimage-extract > /dev/null &&
      find squashfs-root -name 'libwayland-*' -o -name 'libxkbcommon*')"
    if [ -n "$bundled" ]; then
      echo "::error::$(basename "$appimage") bundles libraries it must take from the system: $bundled"
      exit 1
    fi
    check_appimage_metadata "$appimage_path" "$work/squashfs-root"
    check "$(basename "$appimage")" on "./$appimage"
    ;;
  *)
    echo "No packages to check on $(uname -s)." >&2
    exit 1
    ;;
esac
