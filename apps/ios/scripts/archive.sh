#!/usr/bin/env bash
# Archives a Release build, then signs it and exports the .ipa. It uploads
# nothing.
#
# Usage:
#   apps/ios/scripts/archive.sh <build-number> prepare
#   TEAM_ID=<team> apps/ios/scripts/archive.sh <build-number> [internal|external]
#
# "prepare" makes the archive without signing it and never contacts Apple.
# The other two sign that archive, and make it first when there is none.
# "internal" marks the build for your own team only: App Store Connect then
# refuses it to external testers and to the App Store.
#
# The archive isn't signed because that takes a development profile, which
# Apple only gives a team with a registered device. Export signs for the
# store instead, and keeps only the entitlements it finds in a signature, so
# each bundle gets a local one with its entitlements first.
#
# Before it, run from the repository root:
#   scripts/build-ios-ffi.sh device release
#   apps/ios/scripts/sync-mobile-ffi.sh target/ios-ffi/device
#   scripts/build-ios-plugins.sh
set -euo pipefail

build="${1:?build number}"
audience="${2:-internal}"
[[ "$build" =~ ^[0-9]+$ ]] || { echo "the build number is a whole number" >&2; exit 2; }
case "$audience" in
  prepare) only_internal= ;;
  internal) only_internal=true ;;
  external) only_internal=false ;;
  *) echo "the second argument is prepare, internal or external" >&2; exit 2 ;;
esac
[ "$audience" = prepare ] || : "${TEAM_ID:?set TEAM_ID to your Apple Developer team}"

cd "$(dirname "$0")/.."
out=".build/release-$build"
archive="$out/Noura.xcarchive"
group="group.org.noura.shared"

# What must never ship: tests, the demo store, keys and paths of this Mac.
check_contents() {
  local app="$1" bad=0 text
  if find "$app" \( -name '*.xctest' -o -name '*.p8' -o -name '*.p12' -o -name '*.env' -o -name '*.sqlite' \) -print | grep .; then bad=1; fi
  for text in "DemoNouraStore" "DemoSeed" "nouraBrokenWorkspace" "BEGIN PRIVATE KEY" "sk-ant-" "$HOME/"; do
    if grep -rlaF -- "$text" "$app"; then echo "found in the bundle: $text" >&2; bad=1; fi
  done
  ls "$app/KernelPlugins"
  /usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' -c 'Print CFBundleVersion' "$app/Info.plist"
  [ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleVersion' "$app/Info.plist")" = "$build" ] || bad=1
  [ "$bad" = 0 ] || { echo "The build isn't fit to upload." >&2; exit 1; }
}

if [ -n "$(git status --porcelain)" ]; then echo "commit your changes first" >&2; exit 1; fi
commit="$(git rev-parse HEAD)"
if [ -e "$out/commit" ]; then
  [ "$(cat "$out/commit")" = "$commit" ] || { echo "$out is from another commit: move it away" >&2; exit 1; }
else
  if [ -e "$out" ]; then echo "$out is unfinished: move it away" >&2; exit 1; fi
  mkdir -p "$out"
  xcodegen generate
  xcodebuild archive -project Noura.xcodeproj -scheme Noura -configuration Release \
    -destination 'generic/platform=iOS' -archivePath "$archive" \
    -derivedDataPath .derived -jobs "${JOBS:-2}" \
    CODE_SIGNING_ALLOWED=NO CURRENT_PROJECT_VERSION="$build"
  check_contents "$archive/Products/Applications/Noura.app"
  echo "$commit" > "$out/commit"
fi
if [ "$audience" = prepare ]; then echo "Prepared: $archive"; exit 0; fi

app="$archive/Products/Applications/Noura.app"
for name in NouraShareExtension NouraWidgets; do
  codesign --force --sign - --entitlements "Config/$name.entitlements" "$app/PlugIns/$name.appex"
done
codesign --force --sign - --entitlements Config/Noura.entitlements "$app"

rm -rf "$out/export" "$out/check"
cp Config/ExportOptions.plist "$out/ExportOptions.plist"
plutil -insert teamID -string "$TEAM_ID" "$out/ExportOptions.plist"
plutil -insert testFlightInternalTestingOnly -bool "$only_internal" "$out/ExportOptions.plist"
xcodebuild -exportArchive -archivePath "$archive" -exportPath "$out/export" \
  -exportOptionsPlist "$out/ExportOptions.plist" -allowProvisioningUpdates

mkdir "$out/check"
unzip -q "$out"/export/*.ipa -d "$out/check"
app="$out/check/Payload/Noura.app"
check_contents "$app"
codesign --verify --deep --strict "$app"
for bundle in "$app" "$app"/PlugIns/*.appex; do
  rights="$(codesign -d --entitlements - --xml "$bundle" 2>/dev/null)"
  for right in "$group" "$TEAM_ID."; do
    [[ "$rights" == *"$right"* ]] || { echo "$bundle is signed without $right" >&2; exit 1; }
  done
done
rm -rf "$out/check"
echo "Ready: $out/export"
