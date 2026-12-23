#!/usr/bin/env bash
# Try release-guard.sh against a stand-in for gh, which reads GitHub's answers
# from files and writes down what it was asked to change. Needs jq.
set -euo pipefail

cd "$(dirname "$0")"
guard="$PWD/release-guard.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/bin" "$work/checkout"
cat > "$work/bin/gh" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
query=.
arguments=("$@")
for index in "${!arguments[@]}"; do
  if [ "${arguments[$index]}" = --jq ]; then query="${arguments[$((index + 1))]}"; fi
done
case "$*" in
  "release view"*) [ -f "$STATE/release" ] && jq -r "$query" "$STATE/release" ;;
  "api"*/releases\?*) jq -r "$query" "$STATE/releases" ;;
  "api"*/contents/*) jq -r "$query" "$STATE/main" ;;
  "api"*/jobs\?*) jq -r "$query" "$STATE/jobs" ;;
  *) echo "$*" >> "$STATE/changes" ;;
esac
EOF
chmod +x "$work/bin/gh"
export PATH="$work/bin:$PATH" STATE="$work" GITHUB_REPOSITORY=lobbystack/noura \
  GITHUB_RUN_ID=1 GITHUB_RUN_ATTEMPT=1 NOURA_POLL_SECONDS=0
cd "$work/checkout"

failed=0
# expect <pass|text of the error> <name> <arguments...>
expect() {
  local wanted="$1" name="$2" output status=0
  shift 2
  output="$("$guard" "$@" 2>&1)" || status=$?
  if { [ "$wanted" = pass ] && [ "$status" -eq 0 ]; } ||
    { [ "$wanted" != pass ] && [ "$status" -ne 0 ] && grep -qF "$wanted" <<< "$output"; }; then
    echo "ok    $name"
  else
    echo "WRONG $name: status $status, $output"
    failed=1
  fi
}
changes() {
  local found
  found="$(cat "$work/changes" 2> /dev/null || true)"
  if [ "$found" = "$1" ]; then echo "ok    $2"; else echo "WRONG $2: $found"; failed=1; fi
  rm -f "$work/changes"
}
release() { echo "{\"isDraft\":$1,\"assets\":[$2]}" > "$work/release"; }
# public <tag> <asset>, then more pairs
public() {
  local all=()
  while [ "$#" -gt 0 ]; do
    all+=("{\"tag_name\":\"$1\",\"draft\":false,\"prerelease\":false,\"assets\":[{\"name\":\"$2\"}]}")
    shift 2
  done
  all+=('{"tag_name":"v9.9.9","draft":true,"prerelease":false,"assets":[]}'
    '{"tag_name":"toolchain-manifest","draft":false,"prerelease":true,"assets":[]}')
  (IFS=,; echo "[${all[*]}]") > "$work/releases"
}
key=apps/desktop/packaging/linux/repository.asc
mkdir -p "${key%/*}"

rm -f "$work/release"
expect pass 'a new release gets a draft' prepare v0.8.0
changes 'release create v0.8.0 -R lobbystack/noura --draft --verify-tag --title noura 0.8.0 --generate-notes' 'the draft is created'
release true '{"name":"noura_0.8.0_amd64.deb"},{"name":"Noura-macOS.dmg"}'
expect pass 'a draft from an earlier attempt is reused' prepare v0.8.0
changes 'release delete-asset v0.8.0 noura_0.8.0_amd64.deb -R lobbystack/noura --yes' "an earlier attempt's Linux package goes"
expect pass 'a draft accepts files' draft v0.8.0
release false '{"name":"noura_0.8.0_amd64.deb"}'
expect 'already public' '"Re-run all jobs" stops at a public release' prepare v0.8.0
expect 'already public' 'a public release accepts no files' draft v0.8.0
changes '' 'and nothing in it changes'

echo '[{"name":"nfpm.yaml"}]' > "$work/main"
public v0.7.1 latest.json v0.10.0 latest.json
expect pass 'a newer version, before the key exists' order v0.10.1
expect 'older than v0.10.0' 'an older version' order v0.9.9
expect 'already public' 'the same version' order v0.10.0
public v0.10.0 InRelease
expect 'no apps/desktop' 'no key in the commit, and the latest release has indexes' order v0.10.1
public v0.9.0 InRelease v0.10.0 latest.json
expect 'no apps/desktop' 'no key in the commit, and an earlier release has indexes' order v0.10.1
public v0.10.0 latest.json
echo '[{"name":"nfpm.yaml"},{"name":"repository.asc"}]' > "$work/main"
expect 'no apps/desktop' 'no key in the commit, and main has one' order v0.10.1
echo 'not JSON' > "$work/main"
expect 'parse error' 'no answer about main' order v0.10.1
touch "$key"
public v0.10.0 InRelease
expect pass 'a newer version with the key' order v0.10.1
echo 'not JSON' > "$work/releases"
expect 'parse error' 'no answer about the releases' order v0.10.1

packages='{"name":"noura_0.8.0_amd64.deb","state":"uploaded"},{"name":"noura-0.8.0-1.x86_64.rpm","state":"uploaded"}'
arch='"name":"noura-0.8.0-1-x86_64.pkg.tar.zst"'
echo '{"jobs":[{"name":"build (ubuntu-22.04, linux)","conclusion":null},{"name":"build (macos-latest)","conclusion":"failure"}]}' > "$work/jobs"
release true "$packages,{$arch,\"state\":\"uploaded\"}"
expect pass 'the packages are there' packages v0.8.0
release true "$packages,{$arch,\"state\":\"starter\"}"
(sleep 2; release true "$packages,{$arch,\"state\":\"uploaded\"}") &
expect pass 'the last package finishes uploading, though macOS failed' packages v0.8.0
wait
release true "$packages"
echo '{"jobs":[{"name":"build (ubuntu-22.04, linux)","conclusion":"failure"}]}' > "$work/jobs"
expect "ended with 'failure'" 'the Linux build fails' packages v0.8.0

exit "$failed"
