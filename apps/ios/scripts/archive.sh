#!/usr/bin/env bash
# Archives a signed Release build and exports the .ipa. It uploads nothing.
#
# Usage: TEAM_ID=<team> apps/ios/scripts/archive.sh <build-number> [internal|external]
#
# "internal" marks the build for your own team only: App Store Connect then
# refuses it to external testers and to the App Store.
#
# Before it, run from the repository root:
#   scripts/build-ios-ffi.sh device release
#   apps/ios/scripts/sync-mobile-ffi.sh target/ios-ffi/device
#   scripts/build-ios-plugins.sh
set -euo pipefail

build="${1:?build number}"
audience="${2:-internal}"
: "${TEAM_ID:?set TEAM_ID to your Apple Developer team}"
[[ "$build" =~ ^[0-9]+$ ]] || { echo "the build number is a whole number" >&2; exit 2; }
case "$audience" in
  internal) only_internal=true ;;
  external) only_internal=false ;;
  *) echo "the audience is internal or external" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/.."
out=".build/release-$build"
if [ -e "$out" ]; then echo "$out exists already" >&2; exit 1; fi
mkdir -p "$out"

xcodegen generate
xcodebuild archive -project Noura.xcodeproj -scheme Noura -configuration Release \
  -destination 'generic/platform=iOS' -archivePath "$out/Noura.xcarchive" \
  -derivedDataPath .derived -jobs "${JOBS:-2}" -allowProvisioningUpdates \
  DEVELOPMENT_TEAM="$TEAM_ID" CURRENT_PROJECT_VERSION="$build"

cp Config/ExportOptions.plist "$out/ExportOptions.plist"
plutil -insert teamID -string "$TEAM_ID" "$out/ExportOptions.plist"
plutil -insert testFlightInternalTestingOnly -bool "$only_internal" "$out/ExportOptions.plist"
xcodebuild -exportArchive -archivePath "$out/Noura.xcarchive" -exportPath "$out/export" \
  -exportOptionsPlist "$out/ExportOptions.plist" -allowProvisioningUpdates

# What must never ship: tests, the demo store, keys and paths of this Mac.
rm -rf "$out/check"
mkdir "$out/check"
unzip -q "$out"/export/*.ipa -d "$out/check"
app="$out/check/Payload/Noura.app"
bad=0
if find "$app" \( -name '*.xctest' -o -name '*.p8' -o -name '*.p12' -o -name '*.env' -o -name '*.sqlite' \) -print | grep .; then bad=1; fi
for text in "DemoNouraStore" "DemoSeed" "nouraBrokenWorkspace" "BEGIN PRIVATE KEY" "sk-ant-" "$HOME/"; do
  if grep -rlaF -- "$text" "$app"; then echo "found in the bundle: $text" >&2; bad=1; fi
done
codesign --verify --deep --strict "$app" || bad=1
codesign -d --entitlements - "$app" 2>/dev/null
ls "$app/KernelPlugins"
/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' -c 'Print CFBundleVersion' "$app/Info.plist"
rm -rf "$out/check"
[ "$bad" = 0 ] || { echo "The build isn't fit to upload." >&2; exit 1; }
echo "Ready: $out/export"
