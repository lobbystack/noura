#!/usr/bin/env bash
# Sets up publishing the @nouraapp packages from GitHub Actions, once.
#
#   npm login && gh auth status && sdk/typescript/scripts/setup-npm.sh
#
# 1. Creates the GitHub environment `npm`, which you approve and only
#    kit-v* tags may use.
# 2. Creates each package on npm by staging an empty version, 0.0.0-setup.
#    npm trusts a workflow only for a package that exists. Nobody can
#    install the staged version; npm shows a placeholder, 0.0.0-stage.
# 3. Lets .github/workflows/typescript-kit.yml stage each package, and
#    nothing else, and refuses every npm token.
#
# npm asks for your second factor at step 3: choose to skip it for the next
# 5 minutes there. The trust expires after 2 days without a first publish,
# so push the tag the same day. It needs npm 11.15 or later, and you can run
# it again if it stops partway.
set -euo pipefail

repo=lobbystack/noura
packages=(plugin-types plugin-cli mock-host create-plugin)

npm whoami > /dev/null
reviewer="$(gh api user --jq .id)"

echo "Creating the GitHub environment npm"
gh api -X PUT "repos/$repo/environments/npm" --input - > /dev/null <<JSON
{
  "reviewers": [{ "type": "User", "id": $reviewer }],
  "deployment_branch_policy": {
    "protected_branches": false,
    "custom_branch_policies": true
  }
}
JSON
rules="repos/$repo/environments/npm/deployment-branch-policies"
if [ -z "$(gh api "$rules" --jq '.branch_policies[] | select(.name == "kit-v*") | .id')" ]; then
  gh api -X POST "$rules" -f name='kit-v*' -f type=tag > /dev/null
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for name in "${packages[@]}"; do
  if npm view "@nouraapp/$name" name > /dev/null 2>&1; then
    echo "@nouraapp/$name exists already"
    continue
  fi
  mkdir "$work/$name"
  cat > "$work/$name/package.json" <<JSON
{
  "name": "@nouraapp/$name",
  "version": "0.0.0-setup",
  "description": "Part of the TypeScript kit for Noura plugins.",
  "license": "MIT",
  "repository": { "type": "git", "url": "git+https://github.com/$repo.git" }
}
JSON
  (cd "$work/$name" && npm stage publish --access public --tag setup)
done

for name in "${packages[@]}"; do
  if npm trust list "@nouraapp/$name" | grep -q typescript-kit.yml; then
    echo "@nouraapp/$name trusts a workflow already"
  else
    npm trust github "@nouraapp/$name" --repo "$repo" \
      --file typescript-kit.yml --env npm --allow-stage-publish --yes
  fi
  npm access set mfa=publish "@nouraapp/$name"
  sleep 2
done

echo "Done. Tag the kit's version on main now, such as kit-v0.1.0."
