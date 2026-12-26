#!/bin/sh
# Make a test copy of Noura on your own Mac: copy.sh <Noura.app> <folder>
#
# The copy gets a home folder and a keychain of its own, and another bundle
# identifier, so it runs beside your Noura and touches nothing of yours. It's
# signed again on this Mac, so CI also tests the package as people get it.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
app="$1"
mkdir -p "$2"
folder="$(cd "$2" && pwd)"
name="$(basename "$folder")"
copy="$folder/$name.app"
home="$folder/home"
keychain="$home/Library/Keychains/noura.keychain-db"

if [ -e "$home" ] && [ ! -e "$home/.throwaway" ]; then
  echo "$home has no .throwaway file, so this script leaves it alone." >&2
  exit 1
fi
mkdir -p "$home/Library/Keychains" "$home/Library/Preferences" "$home/Documents"
touch "$home/.throwaway"
if [ ! -e "$keychain" ]; then
  HOME="$home" security create-keychain -p test "$keychain"
  HOME="$home" security default-keychain -s "$keychain"
  HOME="$home" security list-keychains -s "$keychain"
  HOME="$home" security set-keychain-settings "$keychain"
fi

rm -rf "$copy"
cp -Rc "$app" "$copy"
plist="$copy/Contents/Info.plist"
plutil -replace CFBundleIdentifier -string "org.noura.test.$name" "$plist"
plutil -replace CFBundleExecutable -string start "$plist"
for key in CFBundleName CFBundleDisplayName; do plutil -replace "$key" -string "$name" "$plist"; done
clang -O1 -DTEST_HOME="\"$home\"" "$here/start.c" -o "$copy/Contents/MacOS/start"
codesign -f -s - --entitlements "$here/entitlements.plist" "$copy/Contents/MacOS/noura"
codesign -f -s - --entitlements "$here/entitlements.plist" "$copy"

cat > "$folder/start.sh" <<END
# Unlocks the copy's own keychain and opens the copy.
HOME="$home" security unlock-keychain -p test "$keychain"
/usr/bin/open -n "\$@" "$copy"
END
echo "$folder is ready."
