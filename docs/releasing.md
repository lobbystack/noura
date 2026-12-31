# How do I publish a Noura release?

Push a version tag from `main`. The release workflow checks that CI passed on that commit's tree, waits for a maintainer to approve signing, and builds signed packages with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager): a `.dmg` for macOS, an `.msi` for Windows, and an AppImage for Linux. [nfpm](https://nfpm.goreleaser.com) makes the `.deb`, the `.rpm` and the Arch package from the same files. Installed copies of Noura then find the new version and update themselves, or update with the rest of the system on Linux. This guide covers the one-time setup, each release, local builds, and how anyone can verify a download.

## Set up the release environment once

The workflow's `build` and `sign-linux` jobs run in a GitHub environment named `release`, and only that environment should hold the signing keys. Set it up in the repository settings:

1. Open **Settings** > **Environments** and create an environment named `release`.
2. Under **Deployment protection rules**, turn on **Required reviewers** and add the maintainers who approve releases. If you're the only maintainer, leave **Prevent self-review** off so you can approve your own release.
3. Under **Deployment branches and tags**, choose **Selected branches and tags** and add the tag rule `v*`.
4. Add the updater key, the [Linux repository key](#create-the-linux-repository-key) and, for macOS, the Apple secrets described below.

If a workflow references an environment that doesn't exist, GitHub creates it with no protection rules. Until you finish these steps, a release signs without approval.

### Add the updater key

The updater installs only bundles signed with Noura's updater key, a [minisign](https://jedisct1.github.io/minisign/) key pair. Its public key is `RELEASE_PUBLIC_KEY` in `apps/desktop/src/updates.rs`. The private key has no password, so keep it outside the repository and back it up somewhere safe. If you lose it, installed copies can't accept future updates, and people must reinstall by hand.

Store the private key in the `release` environment:

```bash
gh secret set NOURA_UPDATER_PRIVATE_KEY --env release < ~/.noura/updater.key
```

If you protect the key with a password instead, also store it with `gh secret set NOURA_UPDATER_PRIVATE_KEY_PASSWORD --env release`, run in a terminal so it can prompt you. The `build` job signs a test file before it compiles anything, so a wrong key or password stops the release within seconds.

To replace the key, run `cargo packager signer generate --path ~/.noura/updater.key --password ""`, put the contents of `updater.key.pub` in `RELEASE_PUBLIC_KEY`, and store the new private key as above. Copies that shipped with the old public key won't install updates signed with the new one.

### Sign the macOS app with a Developer ID

To sign and notarize the macOS app with an Apple Developer ID, add these secrets to the `release` environment: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, and `APPLE_TEAM_ID`. cargo-packager imports the certificate, signs the app with the hardened runtime, and notarizes and staples it. The workflow then notarizes and staples the `.dmg`, and `scripts/check-notarization.sh` fails the build unless both carry a ticket and Gatekeeper accepts them.

Without these secrets, the workflow signs the app ad hoc, and macOS asks each person to approve it in **System Settings** > **Privacy & Security** on first launch. If you set some of the six secrets but not all, the build stops and names the missing ones.

Every macOS package gets the hardened runtime and the entitlements in `apps/desktop/packaging/Entitlements.plist`: a Developer ID release, an ad hoc release, and the ad hoc package `scripts/package-desktop.sh` builds on your computer.

Plugins and the collaboration sandbox run code that Wasmtime compiles while Noura runs, and macOS kills the app the first time that code runs unless the signature carries `com.apple.security.cs.allow-unsigned-executable-memory`. `com.apple.security.cs.allow-jit` alone doesn't work, because Wasmtime doesn't map its code with `MAP_JIT`. The notary service accepts hardened runtime exceptions such as this one.

Dictation and Transcription record the microphone, and Transcription records system audio through a Core Audio process tap. The hardened runtime blocks both unless the signature carries `com.apple.security.device.audio-input`, and macOS asks for access only when `apps/desktop/packaging/Info.plist` holds `NSMicrophoneUsageDescription` and `NSAudioCaptureUsageDescription`. Without them, macOS never asks and every recording is silence.

### Sign the Windows installer

The updater key signs update bundles, not installers. Windows shows a SmartScreen warning for `Noura-Windows.msi` until you sign it with an Authenticode code signing certificate. cargo-packager's `windows` settings accept a certificate thumbprint or a signing command.

### Create the Linux repository key

One OpenPGP key signs Noura's apt, dnf, zypper and pacman repositories, the `.rpm` and the Arch package. Until its public half is in this repository, a release has no Linux repositories. The `sign-linux` job says so in a notice, the release holds the usual files, and the `.deb` and the `.rpm` add no repository. The website doesn't build without the public key either, because its install commands name the key's fingerprint.

1. Create the key in a new folder outside the repository. It needs `gpg`, which `brew install gnupg` installs:

   ```bash
   scripts/create-linux-repository-key.sh ~/.noura/linux-repository
   ```

   The script prints the key's fingerprint and writes `repository.asc`, `private.asc`, `passphrase` and `revocation.asc`.

2. Back up the whole folder somewhere safe, such as a password manager, before you use the key. GitHub never shows a secret again, so this is the only copy you can restore.
3. Store the private key and its passphrase in the `release` environment:

   ```bash
   cd ~/.noura/linux-repository
   gh secret set NOURA_LINUX_REPO_PRIVATE_KEY --env release -R lobbystack/noura < private.asc
   gh secret set NOURA_LINUX_REPO_PASSPHRASE --env release -R lobbystack/noura < passphrase
   ```

4. Commit the public key, and merge it before you tag the release:

   ```bash
   cp ~/.noura/linux-repository/repository.asc apps/desktop/packaging/linux/repository.asc
   ```

   The website build reads the fingerprint from this file, so there's nothing to copy into the docs. After the site deploys, compare the fingerprint in the [quickstart](https://noura.app/docs/getting-started/quickstart/) with the one the script printed.

That commit turns the repositories on for good. From then on, the `sign-linux` job signs a scratch file with the secrets in its first minutes, and a missing or wrong secret stops the release before it's public. Don't remove `repository.asc` to get a release out: computers that already have the repository would find no index in it, and their update command would report an error.

The key is RSA 4096, which each supported apt, rpm and pacman accepts, and it never expires. An expiry date would lock out every installed copy on that day, because a replacement key arrives through the updates the old key signs.

- **If you replace the key**: append the new public key to `repository.asc`, keep signing with the old one, and release at least one version that way. Computers that install it accept both, and dnf and zypper ask people to approve the new one when it's first used. Then store the new private key and passphrase. pacman reads no key from the package, so people on Arch add the new one with the quickstart's first two commands. While `repository.asc` holds both keys, the quickstart gives both fingerprints. Remove the old key from it once you've stopped supporting copies that only know that one.
- **If you lose the private key**: restore it from the backup. Without a backup, create a new key, replace `repository.asc` and the secrets, and release. Computers refuse that release's repositories, so tell people to download the new `.deb` or `.rpm` once and install it over the old one, which replaces the key. People on Arch add the new key.
- **If someone else gets the private key**: create a new key and follow the steps for a lost one, without the overlap. Publish `revocation.asc` with the announcement, because package managers don't look for revocations on their own.
- **If you set an expiry date on the key anyway**: the check at the start of the `sign-linux` job fails once it passes. Extend the date with `gpg --quick-set-expire`, export the public key again and release it before that day. After it, treat the key as lost.

### Rebuild the website after each release

noura.app shows the latest release's version and date, and it reads them from GitHub when it builds. The version bump merges into `main` before the release exists, so the site needs one more build once the release is public. To have the workflow start that build:

1. In the Cloudflare dashboard, open the `noura-website` Pages project, then **Settings** > **Builds** > **Deploy hooks**, and add a hook for the `main` branch.
2. Store its URL as a repository secret:

   ```bash
   gh secret set WEBSITE_DEPLOY_HOOK
   ```

Without the secret, the workflow skips the build, and the site shows the previous version until its next deploy. If the build can't start, the release is still public and the run's page shows an error. Start a deploy of `main` in the Cloudflare dashboard then.

### Let a release update sync.noura.app

Each release moves Noura's own sync server, sync.noura.app, to the server built from the release's commit before the app becomes public. The server runs the image tagged `live`, and `deploy-server` moves that tag. Set it up once, in this order:

1. Before you merge this workflow, point `live` at the image the server runs now, because the Compose file on `main` names that tag from then on. Sign in to `ghcr.io` with a token that has `write:packages`:

   ```bash
   image=ghcr.io/lobbystack/noura-sync-server
   docker buildx imagetools create --prefer-index=false -t $image:live $image@sha256:your_running_digest_here
   ```

2. Merge, and wait for CI on `main` to publish that commit's image. Then point `live` at it, with the full commit hash:

   ```bash
   docker buildx imagetools create --prefer-index=false -t $image:live $image:your_commit_hash_here
   ```

3. In Dokploy, open the sync server's Compose service and make sure it uses `.dokploy/docker-compose.noura-app.yml` from `main`. If the file was pasted in, paste the new version. Deploy, then check that `https://sync.noura.app/version` names your commit.
4. Turn on **Auto Deploy** for the service, because Dokploy refuses its webhook without it. If the service follows this repository, set its watch path to `.dokploy/docker-compose.noura-app.yml`, so other pushes to `main` don't redeploy it.
5. In the repository settings, create an environment named `sync-server` with the tag rule `v*` and no required reviewers. Copy the webhook URL from the service's **Deployments** tab and store it there:

   ```bash
   gh secret set SYNC_SERVER_DEPLOY_HOOK --env sync-server
   ```

The webhook can only redeploy this one service, so the workflow never holds a Dokploy API key. Without the secret, the job shows a warning, leaves the server alone and lets the release go on.

#### When a release changes the database

An older server refuses to start on a database that a newer one migrated, so the workflow couldn't go back on its own. If the release adds a migration, `deploy-server` stops before it touches the server. [Back up the database, the secret and the blobs](self-hosting.md#back-up-and-restore), then approve that one tag and rerun the job:

```bash
gh variable set SYNC_SERVER_MIGRATIONS_APPROVED --env sync-server --body v0.8.0
```

If that server then fails to start, restore the backup by hand.

## Publish a version

1. Set the new version in `[workspace.package]` in `Cargo.toml`.
2. Merge the change into `main`.
3. [Walk through the app](#walk-through-the-app) on the merged commit, and fix what the walk finds.
4. [Test the finished app](finished-app-tests.md#test-a-commit-before-you-tag-it) on the merged commit. The release workflow doesn't check that you did.
5. Tag that commit on `main` and push the tag:

   ```bash
   git tag v0.3.0 && git push origin v0.3.0
   ```

6. Approve the `release` deployment when GitHub asks. The workflow run page shows a **Review deployments** button.

The workflow in `.github/workflows/release.yml` runs these jobs in order:

- **verify**: fails unless the tag equals `v` plus the workspace version, is newer than every public release, keeps the [Linux repositories](#linux-repositories) once they exist, finds their addresses on noura.app, and points to a commit on `main`, or on `release/<version>` for a release cut from an earlier commit of `main`. It then looks for a CI run that passed on the commit's tree, with `.github/scripts/ci-evidence.sh`. The pull request's run counts when the squash merge reproduced the tree it tested, so a tag pushed right after the merge passes at once. Otherwise **verify** waits up to 60 minutes for CI on `main` and fails unless it passes. A later push to `main` cancels that run, and **verify** then fails too: once CI on `main` is idle, run the cancelled run again with `gh run rerun`, then rerun **verify**.
- **create-release**: creates a draft release for the tag, or reuses the draft of an earlier attempt. It stops if the release is already public, so **Re-run all jobs** can't replace files people downloaded.
- **plugins**: builds Noura’s plugins once, with `scripts/build-shipped-plugins.sh`, so every platform’s app holds the same bytes and the same hashes.
- **build**: waits for approval, then runs `scripts/package-desktop.sh --built-plugins` on each platform with the signing keys and uploads the packages, their updater signatures, the AppImage's `.zsync` file, and the license list to the draft.
- **sign-linux**: waits for the same approval as **build**, then for the Linux packages. It compares them with the hashes the build listed, signs them and the indexes of the [Linux repositories](#linux-repositories) and uploads the result. [How the Linux key is kept apart](#how-the-linux-key-is-kept-apart) explains why it's a job of its own.
- **deploy-server**: runs `.github/scripts/deploy-server.sh`, which [moves sync.noura.app to this commit's server](#let-a-release-update-syncnouraapp) and waits until `GET /version` names the commit. It builds the image first if CI didn't publish one. If the new server doesn't answer, the script puts the previous one back and fails. The release then stays a draft until you fix the cause and rerun the job.
- **publish**: refuses a release that's already public, checks the Linux repositories against the packages, writes the update feed `latest.json` with `scripts/write-update-feed.sh`, records build provenance for every file, adds the stable file names below and the [plugin files](#plugins-people-download), checks each plugin file against its hash, asks noura.app for the Linux repositories' addresses once more, publishes the release, and starts a website build so noura.app shows the new version.
- **store-package**: builds the [Microsoft Store package](#publish-to-the-microsoft-store) once you've set the Store variables, and skips otherwise.

| File                         | Platform                       |
| ---------------------------- | ------------------------------ |
| `Noura-macOS.dmg`            | macOS, Apple silicon and Intel |
| `Noura-Windows.msi`          | Windows 10 and 11              |
| `Noura-Linux.AppImage`       | Linux x86_64                   |
| `Noura-Linux.AppImage.zsync` | AppImage managers, on Linux    |
| `Noura-Linux.deb`            | Debian, Ubuntu and Linux Mint  |
| `Noura-Linux.rpm`            | Fedora and openSUSE            |

The website links to `releases/latest/download/<file>`, so its buttons serve the newest release without a site change.

## Walk through the app

Before you tag a version, open the finished app and look at everything a person can reach. Tests check what someone thought of. A walk finds the rest, such as an error beside a note, or a button that leads to the wrong page.

Do the walk on a build of the commit you'll tag, in temporary workspaces:

1. Open the app twice: once with an empty profile, as a new user, and once with a workspace full of notes, tasks, events, projects, chats and Orbs. Have two people do this, or two agents, one for each.
2. In both, go through this list and take a picture of each screen:

   - every page, and every page with nothing in it
   - one file of every type, with the plugins on and off
   - every button that leads somewhere
   - a narrow window
   - light and dark mode
   - French

3. Have someone who didn't do the walk look through all the pictures, not only the list of what was found.
4. Fix what's wrong. If you want to leave something visible for a later version, show it to the person who decides on the release first.
5. After the fixes, build the app again and look at each changed screen once more. Tag the version only after that.

`cargo test -p app-ui --test it every_file_and_page::` opens every type of file and every empty page, with Noura's plugins on, off and not installed. It fails when an error shows. It can't tell whether a screen looks right, so it doesn't replace the walk.

## Publish to the Microsoft Store

The Store signs the package it distributes, so Windows shows no SmartScreen warning for a copy installed from there. The Store package holds the same `noura.exe`, plugins and license list as the `.msi`, plus the Visual C++ runtime. Projects, Graph, Dictation, Transcription, Chat and Orbs download from the GitHub release there too. This section covers the one-time setup, each upload, and the test to run before the first one.

### Turn on the Store package once

The release workflow builds no Store package until you finish these steps, and every other file publishes as usual. The run shows a notice that says the Store variables aren't set.

1. In [Partner Center](https://partner.microsoft.com/dashboard), reserve the name Noura as an MSIX or PWA app.
2. Open the app's **Product identity** page and copy these three values:

   | Value in Partner Center | Repository variable |
   | --- | --- |
   | `Package/Identity/Name` | `STORE_IDENTITY_NAME` |
   | `Package/Identity/Publisher`, which starts with `CN=` | `STORE_PUBLISHER` |
   | `Package/Properties/PublisherDisplayName` | `STORE_PUBLISHER_DISPLAY_NAME` |

3. Store each value as a repository variable, not in a file:

   ```bash
   gh variable set STORE_IDENTITY_NAME --body 'your_identity_name'
   gh variable set STORE_PUBLISHER --body 'your_publisher'
   gh variable set STORE_PUBLISHER_DISPLAY_NAME --body 'your_publisher_display_name'
   ```

The values aren't secret: every installed copy of the package shows them. If you set some of them but not all, or leave a placeholder, the `store-package` job stops and names the value to fix. The release itself still succeeds.

### Upload a release

The `store-package` job starts after `publish`, so it can't delay a release or fail one. It downloads the release's `Noura-Windows.msi`, repackages its files with `scripts/package-msix.sh`, and attaches the result to the workflow run.

1. Open the release's workflow run and download the `microsoft-store-package` artifact.
2. In Partner Center, start an update of the app and upload the `.msix` from the artifact. It's unsigned, and the Store signs it after certification.
3. Fill in **What's new in this version** for each language, then submit.

If the job fails, the release is still complete. Fix the cause and rerun the job.

### Version numbers in the Store

The Store refuses a version that starts with 0 and reserves the fourth number. `scripts/package-msix.sh` adds one to the first number and ends with 0, so Noura 0.7.0 is 1.7.0.0 in the Store and Noura 1.0.0 will be 2.0.0.0. Keep this rule after 1.0, because the Store never accepts a lower version than the last one.

### What differs in a Store copy

One `noura.exe` serves both downloads. It asks Windows at launch whether it runs from a package, and changes these things when it does:

- **Updates**: the Store installs them, and Noura's own updater stays off.
- **App data**: it goes in `%LOCALAPPDATA%\Packages\<package family name>\LocalCache\Noura`, which Windows deletes with the package. On its first launch, a Store copy copies the `.msi`'s folder, `%LOCALAPPDATA%\noura\Noura\data`, and keeps its settings and sign-in. The `.msi` keeps its own settings but asks for sign-in again if you go back to it, because two copies can't share one sync device.
- **Orbs' sandbox**: Windows makes a packaged app's sandbox a child of its package, so commands could read and write everything in the package's folder. `crates/orb-runtime/src/policy.rs` denies that folder and grants only the run's own folders inside it.
- **MCP**: AI tools start Noura through its `noura.exe` alias, because the package's folder changes with each version.
- **Open at login**: Noura uses the startup task `NouraAtLogin` in `apps/desktop/packaging/windows/AppxManifest.xml`.

### Test the package

Run the `Windows Store test` workflow by hand before the first submission, and after a change to the manifest, the sandbox or the app data folder:

```bash
gh workflow run windows-store-test.yml --ref <branch>
```

Nothing else starts this workflow: no push, pull request or release runs it. It takes about an hour. It builds the package, signs it with a throwaway certificate, and installs it on Windows 11 for ARM and on Windows Server. It then opens a workspace, runs an Orb's commands in the sandbox, opens a page in an Orb's browser, and starts the MCP server. It also installs the `.msi`, moves to the Store copy, runs both, and removes each in turn. The run's summary lists each check, and its artifacts hold Noura's logs. Only the Windows 11 runner has to pass the sandbox checks, because Windows Server has no sandbox.

The `screenshots` artifact holds the Store listing's pictures in English, French and Spanish, taken from the installed package on a made-up workspace. To take them again without a build, give the workflow an earlier run's number, from its address:

```bash
gh workflow run windows-store-test.yml -f package_run=1234567890123
```

The pictures show the app and the made-up workspace as that run built them, so a change to either needs a full run first. GitHub keeps the package for 7 days.

After you change the brand icon, run `scripts/generate-icons.sh`. It redraws the package's images along with every other copy of the icon. It needs ImageMagick, potrace and Python 3, and Xcode for the macOS icon.

## Publish the toolchain manifest

Orbs run Chrome for Testing, Python, uv and Node, which Noura downloads on first use from the addresses in a signed toolchain manifest. The manifest publishes on its own, without an app release, to the `toolchain-manifest` release on GitHub. The [Orb runtime architecture](architecture/orb-runtime.md#toolchains) describes what it pins and how devices use it.

### Create the manifest key once

The manifest has a minisign key of its own, separate from the updater key. Devices accept only manifests that verify under the public key compiled into the app, so a lost private key means shipping an app with a new public key.

1. Create the key pair, without a password, with the repository's own tool:

   ```bash
   cargo run -p orb-runtime --features manifest-tool --bin noura-toolchains -- keygen ~/.noura/toolchains
   ```

   It prints the public key and writes `manifest.key` and `manifest.pub` into `~/.noura/toolchains`. Use this tool rather than the `minisign` command: minisign 2.0 writes public keys in a newer format the app doesn't read.

2. Put the printed public key, which starts with `RW`, in `MANIFEST_PUBLIC_KEY` in `crates/orb-runtime/src/toolchains.rs`, as `Some("RW…")`, and merge that change.
3. Store the private key in the `release` environment:

   ```bash
   gh secret set NOURA_TOOLCHAIN_MANIFEST_KEY --env release < ~/.noura/toolchains/manifest.key
   ```

4. In **Settings** > **Environments** > **release**, add the tag rule `toolchains-*` under **Deployment branches and tags**, next to `v*`.
5. Back up `manifest.key` somewhere safe, outside the repository.

### Publish a new manifest

1. Change `toolchains/source.json`: each part's address, its `sha256` when the publisher states one, the tool's `version` and its `executable`, and `min_chrome` when Chrome's release fixes a security bug. Raise `version` by one.
2. Open a pull request. The `Toolchains` workflow builds the manifest and, on macOS, Ubuntu x64 and ARM64, Windows Server and Windows 11 on ARM, installs each toolchain from it and starts it. Merge once it passes.
3. Tag the merged commit on `main` with `toolchains-` plus the new version, and push the tag:

   ```bash
   git tag toolchains-2 && git push origin toolchains-2
   ```

4. Approve the `release` deployment when GitHub asks.

For a tag, the workflow checks that the tag matches the source's `version` and points to a commit on `main`, then builds and tries the manifest as for a pull request. The `sign` job then waits for approval, signs the manifest, checks the signature under the app's public key, and uploads `manifest.json` and `manifest.json.minisig` to the `toolchain-manifest` release, replacing the previous ones, with copies named after the version. Devices fetch it within a day.

### Chrome updates

Chrome for Testing has no updater, so the `Chrome updates` workflow checks its Stable channel every 6 hours. When Stable moves, it updates `toolchains/source.json` with the new builds and download addresses, raises `version`, and opens one pull request from `toolchain-chrome-update`. While that pull request is open, a second move adds a commit to the same branch and pull request. If you close it without merging, the next check opens a new one. When Google's release notes mark the release as a security fix, the same pull request sets `min_chrome` to the new build. The `Toolchains` workflow builds and checks the manifest in that pull request.

The workflow can open pull requests only while **Settings** > **Actions** > **General** > **Allow GitHub Actions to create and approve pull requests** is on. When it's off, the run fails after it pushes the branch, and you can open the pull request from `toolchain-chrome-update` by hand.

For each update, a maintainer does the following:

1. Review the pull request and select **Approve workflows to run**. GitHub holds `CI` and `Toolchains` until then, and again after each commit the workflow adds.
2. Wait for both to pass, then merge. Only `CI passed` is a required check, so look at `Toolchains` yourself.
3. Tag the merge with `toolchains-<version>` as above and push the tag.
4. Approve the `sign` job.

Stable moves about once a week, and nearly every release is a security fix. The target is 2 working days from Google's release to a signed manifest.

When no signed manifest follows a Stable security release within 2 working days, the workflow opens an issue titled "Chrome `<version>` security release has no signed toolchain manifest". Check the workflow's pull request, merge and tag it, and approve `sign`. If the release needs a code change, such as a new platform archive layout, update `toolchains/source.json` and `noura-toolchains build` by hand.

On devices, a new Orb browser starts on the newest build in the manifest, and an Orb's browser restarts on it when its next run starts. A running browser older than `min_chrome` exports its sign-ins and tabs, restarts on the new build at the run's next step boundary, and imports them, so the run goes on. A runner image (ticket 33) rebuilds when the `toolchain-manifest` release changes, so its cache holds the new build.

You can run any step by hand with `cargo run -p orb-runtime --features manifest-tool --bin noura-toolchains`: `build`, `sign`, `verify`, `keygen` for a throwaway key pair, and `prefetch`, which installs one platform's toolchains into an app data folder.

## Publish the TypeScript kit on npm

The [plugin guide](plugins/README.md) starts with `npx @nouraapp/create-plugin`, so the kit's four packages live on npm under the `nouraapp` organization. A `kit-v` tag makes `.github/workflows/typescript-kit.yml` stage them with [trusted publishing](https://docs.npmjs.com/trusted-publishers) and provenance. No npm token exists. You then approve each package on npmjs.com, which is npm's [staged publishing](https://docs.npmjs.com/staged-publishing).

The kit's version is the plugin interface's version. The workflow refuses a tag unless the newest release of Noura runs that interface, so publish the kit after the release that brings a new one.

### Set up npm once

npm trusts a workflow only for a package that exists. `setup-npm.sh` creates the four packages by staging an empty version of each, lets the workflow stage them, refuses npm tokens, and creates the GitHub environment `npm` with you as its reviewer. You need npm 11.15 or later, and an npm account with two-factor authentication that can publish to `nouraapp`:

```bash
npm login
sdk/typescript/scripts/setup-npm.sh
```

When npm asks for your second factor, choose to skip it for the next 5 minutes. Publish the first version within 2 days, before npm's trust in the workflow expires. Then run `npm logout`.

### Publish a version of the kit

1. Check that the four `package.json` files and the template name the interface's version. `tests/publish.test.ts` fails when they don't.
2. Tag the commit on `main` with `kit-v` plus the version, and push the tag:

   ```bash
   git tag kit-v0.1.0 && git push origin kit-v0.1.0
   ```

3. Approve the `npm` deployment when GitHub asks.
4. On npmjs.com, open **Staged Packages** and approve `plugin-types`, `plugin-cli`, `mock-host`, then `create-plugin`. The guide's command starts working, or starts writing the new version, with the last one.
5. Follow the guide against npm itself:

   ```bash
   cd sdk/typescript && NOURA_KIT_REGISTRY=https://registry.npmjs.org npm run check:published
   ```

If the workflow stops partway, reject the versions it staged on npmjs.com, then rerun the job. npm never takes the same version twice once it's public.

### When Noura and the kit differ

- **New kit, older Noura**: a project from the new kit asks for an interface the older Noura doesn't run, so Noura refuses to install it. Update Noura, or start the project with the older kit, as in `npx @nouraapp/create-plugin@0.1.0 word-count`.
- **Older kit, new Noura**: the plugin runs as before, since Noura keeps running earlier interfaces.
- **Existing project, new kit packages**: the plugin still builds for the interface its `plugin.toml` names.

## Release 0.5.0 checklist

Release 0.5.0 waits for each of these to be merged, signed off and green:

- [x] The Rule of Two for every untrusted source (ticket 38): commands, the browser and every other untrusted source ask before a tainted run sends data out, with the injection corpus and sheet tests green on macOS, Windows and Linux (merged in #130).

## Update the website's screenshots

When a change alters how the interface looks, run `scripts/website-screens.sh` and commit the images it writes. The script renders the Files, Tasks, Calendar and AI screens from the app itself into `apps/website/static/screens/`, crops the feature cards' pieces of the interface into `apps/website/static/parts/`, and builds the social card `apps/website/static/og.png` from the Files screen. It needs a GPU, `cwebp` and ImageMagick, which you can install with `brew install webp imagemagick`.

## Build the packages on your computer

Install the packaging tools once:

```bash
cargo install cargo-packager --version 0.11.8 --locked
cargo install cargo-about --version 0.9.2 --locked
```

Builds for Intel and AMD processors, including the Intel half of `--universal`, also need [NASM](https://nasm.us) 2.14 or newer on your `PATH`. rav1d, which decodes AVIF images, assembles its x86 code with it. Install it with `brew install nasm`, `sudo apt-get install nasm` or `choco install nasm`.

On Linux x86_64, install these too, with `sudo apt-get install zsync libarchive-tools rpm createrepo-c apt-utils`. zsync writes the AppImage's `.zsync` file, and the others make and check the `.rpm`, the Arch package and the repositories. `scripts/package-linux.sh` downloads nfpm and checks it against a pinned checksum.

The packages also need the WebAssembly target for the plugins:

```bash
rustup target add wasm32-wasip2
```

Then run `scripts/package-desktop.sh` from the repository root. It writes the license list, builds the app and all of Noura’s plugins in release mode, and packages them for your operating system. The packages land in `target/release`. On macOS, `--universal` builds one app for Apple silicon and Intel instead, which needs the `aarch64-apple-darwin` and `x86_64-apple-darwin` Rust targets.

To check the result, run `scripts/check-desktop-packages.sh`. It installs or mounts each package and launches the installed app with `--smoke`, which starts each plugin inside the app, each plugin file and the collaboration sandbox once, opens the first window, prints a short report, and quits. If a plugin is missing, isn’t the file the app expects, or can’t compile or start, `--smoke` names the plugin and exits with an error before it opens a window. On macOS the script first checks that the app's signature uses the hardened runtime and carries both entitlements above, and that its `Info.plist` holds both usage keys. On Linux, run it under `xvfb-run` when you have no display.

### Keep the macOS app starting on older systems

The macOS app is built for macOS 12.0 on both processors, which `macos_target` in `scripts/package-desktop.sh` sets for the Rust, C, C++ and Objective-C code. macOS refuses to start an app that names a library or symbol the system lacks, unless the app marks it as optional. Noura 0.3.0 to 0.7.2 named one from macOS 15, so they never opened on macOS 14 with Apple silicon.

`scripts/package-desktop.sh` therefore runs `scripts/check-macos-target.py` on the native libraries and on the finished app. It stops when either is built for the wrong macOS, or when the app can't start without something that isn’t in `scripts/macos-imports.txt`. That file lists libraries and symbols that the macOS 12.0 SDK has.

A new dependency can add an import that isn’t in the list. To add the ones macOS 12.0 has:

1. Download Xcode 13.1 from [Apple’s developer downloads](https://developer.apple.com/download/all) and unpack it. Its macOS SDK is version 12.0.
2. Run the script with that SDK and the app it stopped on:

   ```bash
   sdk=Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
   scripts/check-macos-target.py add 12.0 "$sdk" target/release/Noura.app
   ```

If the script still names a symbol, macOS 12.0 lacks it. Look it up when the code runs, as `crates/orb-runtime/src/audit_token.rs` does, or leave out the dependency that needs it. Raising `macos_target` instead stops the app from opening for everyone on the older system, and the updater can’t warn them: it doesn’t check the macOS version.

Set `CARGO_PACKAGER_SIGN_PRIVATE_KEY` to a key file or key, and `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD` to its password, to sign each package for the updater. cargo-packager then writes a `.sig` file beside each package.

## Verify a download

Each published file has a signed build provenance attestation that links it to the workflow run and commit that built it. Check a file with the GitHub CLI:

```bash
gh attestation verify Noura-macOS.dmg -R lobbystack/noura
```

## Third-party licenses in the app

Every package ships `THIRD_PARTY_LICENSES.html`, which lists the crates the desktop binary links and their license texts. `scripts/package-desktop.sh` writes it with [cargo-about](https://github.com/EmbarkStudios/cargo-about) for the platform it builds, from `apps/desktop/packaging/about.toml` and the template `about.hbs`. cargo-about leaves out build and test dependencies, and it fails when a crate needs a license that `about.toml` doesn't accept. Keep that list in step with `deny.toml`.

cargo-packager puts the file in each package's resources: `Noura.app/Contents/Resources` on macOS, the install folder on Windows, and `/usr/lib/noura` in the Linux packages and the AppImage. The release also attaches it as `third-party-licenses-<platform>.html`.

The **Third-party licenses** link in **Settings** > **About Noura** opens this file. A build that cargo-packager didn't package has no copy, so the link opens `THIRD_PARTY_NOTICES.md` on GitHub instead.

## Plugins in the app

Every package holds Tasks and Calendar. `scripts/build-shipped-plugins.sh` builds them for `wasm32-wasip2` into `apps/desktop/packaging/plugins`, with a folder for each plugin that holds its `plugin.toml` and its component. cargo-packager copies that folder into the same resources folder as the license list, as `plugins`. At launch, Noura installs each of them that this computer lacks, with every capability it declares approved, and updates the installed ones to the package's builds.

To put another plugin inside the app, add it to that script, to `SHIPPED_PLUGINS` in `crates/app-core/src/plugins.rs` and to the report line `scripts/check-desktop-packages.sh` expects.

## Plugins people download

Projects, Graph, Dictation, Transcription, Chat and Orbs download from the GitHub release of the running version when someone adds them. The same script writes them to `apps/desktop/packaging/plugin-downloads`: one `<id>.noura-plugin.zip` for each, and `plugin-files.txt` with the ID, size and SHA-256 of each file. The archives are reproducible, so the same components always make the same bytes.

`scripts/package-desktop.sh` compiles `plugin-files.txt` into the app through `NOURA_PLUGIN_FILES`. The app takes no other file, whatever a release holds later, so never replace a plugin file on a published release: every copy of that version would refuse it. Don't delete old releases either, because people on those versions still add plugins from them.

The release fails before it goes public when one of the six files is missing or differs from its hash, and `noura --smoke` fails in a release build that has no list.

To test the downloads before a release exists, set `NOURA_PLUGIN_DOWNLOADS` to another GitHub address when you build. A finished build has no setting for it. A debug build with no list reads the files from `apps/desktop/packaging/plugin-downloads`.

To add a seventh, add it to the script, to `scripts/plugin-files.py`, to `DOWNLOADED_PLUGINS` in `crates/app-core/src/plugins/downloads.rs` and to the report line `scripts/check-desktop-packages.sh` expects.

### Flathub

Flathub builds Noura from source and offline, so that build can't make files that match the release. Its manifest has to compile in the release's own `plugin-files.txt`. The comment in `apps/desktop/packaging/flathub/app.noura.Noura.yml` holds the lines to use from 0.8.0 on.

### Microsoft Store listing

Store policy 10.1.5 lets an app offer extensions "with user consent and after initial download of the primary product". Policy 10.2.2 says it "must not attempt to fundamentally change or extend its described functionality" through code it adds later. The listing therefore has to describe all eight plugins and say that six of them download when you add them. Check both against the [current policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) before each submission.

The plugins link one crate the desktop binary doesn't, `wit-bindgen` 0.63. `apps/desktop/packaging/about.hbs` names it in the license list.

## How the app updates

Noura checks `latest.json` on the latest GitHub release 5 seconds after launch and every 6 hours. **Settings** > **Updates** also has a **Check for updates** button. When Noura finds a newer version, it downloads the bundle and verifies its signature in the background, then offers a **Restart** button. Noura installs nothing until you choose it. It also downloads the new version's files for the plugins you've added, so they're ready after the restart. If that fails, the plugins you have keep running and the new files arrive after the restart.

Before installing, Noura saves changes it holds back, such as typing that waits for a pause. It then waits for every pending write to reach disk, including a workspace you're still opening or creating. If a save or a write fails, Noura keeps running the current version and says why, naming the file when it knows it.

The install can take a while, for example while macOS asks for an administrator password, and you can keep working while it runs. After the install, Noura saves and waits again before it restarts. If that second round fails, Noura keeps running, and the new version starts the next time you open Noura.

When you quit Noura, it waits up to 30 seconds after its windows close for writes still running. A restart for an update quits the same way, and every open window comes back in the new version.

On macOS the update replaces the app bundle. On Windows the `.msi` installer ends the running app as soon as it starts, so Noura keeps the update until its windows have closed and its writes have finished. Noura then starts the installer, which opens the new version when it's done.

On Linux, only the AppImage updates itself. The `.deb`, the `.rpm` and the Arch package run without the updater and get new versions from the [Linux repositories](#linux-repositories). **Settings** > **Updates** says "Noura updates with your system" only when the package holds the repository key and the system has Noura's repository turned on. Otherwise it sends people to noura.app. The Microsoft Store updates the copies it installed. Development builds never update themselves.

### AppImage managers

The AppImage also tells managers such as [AppManager](https://github.com/kem-a/AppManager) and [AppImageUpdate](https://github.com/AppImageCommunity/AppImageUpdate) where to find new versions. Noura's updater works the same with or without one, and both install the same bytes. `scripts/package-desktop.sh` adds three things:

- **Desktop entry keys**: `X-AppImage-Version`, from the version in `Cargo.toml`, and `X-AppImage-Homepage`. The homepage comes from `apps/desktop/packaging/appimage/noura.desktop`, which replaces cargo-packager's entry in the AppImage and leaves the `.deb` as it was. AppManager reads the version again after Noura updates itself, so it doesn't offer the same update twice.
- **Update information**: `gh-releases-zsync|lobbystack|noura|latest|Noura-Linux.AppImage.zsync`, in the AppImage's `.upd_info` section. The updater signature covers it, so never change an AppImage after cargo-packager signs it.
- **`Noura-Linux.AppImage.zsync`**: the checksums a manager needs to download only the parts that changed.

The update information names `Noura-Linux.AppImage` because AppImageUpdate saves an update under the name in the `.zsync` file. A copy downloaded from noura.app therefore keeps its path, and so do its launchers and MCP settings. Don't rename that file or drop it from a release: installed copies look for this exact name.

`X-AppImage-Name`, `X-AppImage-Arch` and `X-AppImage-UpdateURL` are left out. No manager checked in December 2026 reads the first two, and AppManager replaces the third with the update information.

## Linux repositories

A `.deb`, a `.rpm` or an Arch package updates with the rest of the system, from repositories that are part of each GitHub release. This section covers who gets one, where its files are, what each package changes on a computer, and how to test it.

| Distribution                      | Update command                         |
| --------------------------------- | -------------------------------------- |
| Ubuntu 22.04 and later, Linux Mint 21 and later, Debian 12 and later | `sudo apt update && sudo apt upgrade` |
| Fedora                            | `sudo dnf upgrade`                     |
| openSUSE Tumbleweed               | `sudo zypper dup`                      |
| Arch Linux                        | `sudo pacman -Syu`                     |

They're for x86_64 only. Ubuntu 22.04 builds the binary, so it needs glibc 2.35 or later.

### How the packages add the repository

The first time someone installs the `.deb` or the `.rpm`, its install script adds Noura's repository, so people download one file and get updates from then on:

- The `.deb` writes `/etc/apt/sources.list.d/noura.sources`. Its `Signed-By` line limits the key to this repository, and nothing goes into apt's trusted keyrings.
- The `.rpm` writes `noura.repo` in `/etc/zypp/repos.d` when that folder exists, and otherwise in `/etc/yum.repos.d`. Its `gpgkey` line names the key. dnf and zypper show the key's fingerprint and ask before they first use it, then keep it in the RPM database. Until someone approves the key, an unattended `zypper dup` stops at Noura's repository and updates nothing. The quickstart therefore has people on openSUSE run `rpm --import` before they install.

Both keep the key in `/usr/lib/noura/repository.asc`, so an upgrade can bring a new one. They also leave a marker file, `/var/lib/noura/repository-added`, and an install script that finds it changes nothing. An entry someone disabled, edited or deleted therefore stays that way.

Neither package adds an entry when any other one already names `noura.app/linux`, even one that's turned off. apt stops working entirely when two entries give one repository different keys. The marker names the entry the script wrote and is empty when it wrote none. Removing the package deletes the key, the marker, and the entry the marker names, unless someone has replaced that entry with their own. The next install starts over. A package can't change the RPM database while it's being removed, so dnf's and zypper's copy of the key stays there until someone removes it with `rpm -e`.

pacman has no accepted way for a package to add a repository, so people on Arch add it once with the commands in the [quickstart](https://noura.app/docs/getting-started/quickstart/). The commands trust the key by its fingerprint. Every key Noura makes carries the same address, so after a key change `hello@noura.app` would pick the old one. The test runs the commands from the quickstart itself.

### Where the repository files are

`scripts/linux-repository.sh` writes the indexes and signatures, and the release holds them beside the packages. A computer asks noura.app, and `apps/website/static/_redirects` sends it to GitHub:

| Address under `noura.app/linux`                | File on GitHub                       |
| ---------------------------------------------- | ------------------------------------ |
| `deb/InRelease`, `rpm/repodata/repomd.xml` and the other indexes | The latest release's |
| `deb/v1.2.3/<file>` and `rpm/v1.2.3/<file>`    | The release `v1.2.3`'s               |
| `arch/<file>`                                  | The latest release's                 |

Each release's index lists one version. apt and dnf can keep an index for hours, so the indexes name each package under its own release, and an older index still finds its package after the next release. pacman allows no folder in a package's name, but `pacman -Syu` fetches the index each time.

Follow these rules, because installed copies depend on them:

- Let the website deploy `main` before you push the tag. `.github/scripts/check-linux-redirects.sh` asks noura.app for one address of each rule and fails until all of them lead to GitHub.
- Keep the addresses on the left side of `_redirects`. The right side can change if the files move.
- Don't delete the latest release, or mark an earlier one as the latest. The toolchain manifest is a prerelease, which GitHub never picks as the latest.
- Cut a hotfix from a commit that has both `repository.asc` and the current `.github/workflows/release.yml`, with its scripts. A tag runs the workflow of its own commit, so an older commit skips the checks below and publishes a release without indexes. Everyone's system update then reports an error. If the fix belongs on an older version, bring those files over from `main` first, or don't approve the deployment.
- Don't re-run the workflow of an old release, and don't approve one that asks. It runs the rules of its own commit. A release made before the checks below replaces its public files and becomes the latest again, without indexes. Re-running only its **publish** job doesn't even ask for approval.
- Give a hotfix a version above the latest one. The workflow refuses to publish an older version, because the latest release also holds `latest.json` for the copies that update themselves.
- Name assets with letters, digits, `.`, `_` and `-` only. GitHub renames others, and `scripts/check-linux-repository.sh` fails on them.

### Test the repositories

Run the test by hand after a change to the packages, the repositories or `_redirects`. It needs Docker and compiles nothing:

```bash
scripts/test-linux-repositories.sh
```

It relabels the latest release's `.deb` as two versions and signs them with a throwaway key and the tools a release uses. Then it installs the first in a clean container of each distribution, publishes the second on an imitation of noura.app and GitHub, and runs the system's update command. It also checks that a changed index, a changed package and another key's signature are refused, that a disabled or deleted entry stays that way, that an entry someone wrote survives installing and removing the package, that Arch accepts a new key, and that removal cleans up. On Debian, Ubuntu and Fedora it also updates Noura while it's open. Noura has to stay open with its own plugins, and use the new ones from the next launch. To test one distribution, add its name, such as `debian-13`.

`.github/scripts/release-guard-test.sh` tries the rules for versions, public releases and missing indexes without GitHub. CI runs it.

### How the Linux key is kept apart

The `build` job runs build scripts from every crate, several actions and tools it downloads. Any of them could leave a process behind or replace `gpg`, so that job never receives the Linux key. The `sign-linux` job gets a computer of its own, where nothing compiles and no cache is restored. It checks out seven files and runs `scripts/linux-repository.sh` in a container without a network. `scripts/linux-signing.Dockerfile` fixes the version of each tool in it.

The job starts together with **build** and waits, because GitHub asks for approval each time a job in the `release` environment becomes ready. Starting both at once keeps that to one approval. If **sign-linux** fails, fix the cause and choose **Re-run failed jobs**. If you run a Linux build again on its own, **publish** refuses the draft, because the new `.rpm` isn't signed. Choose **Re-run all jobs** then.

The signature proves that a package came from this workflow. It can't show that the build itself was clean.

To move to newer tools, change the image's digest and the date in `scripts/linux-signing.Dockerfile`, and run `scripts/test-linux-repositories.sh`.

### Known limits of the repositories

- **An old index still counts as valid.** The indexes carry no expiry date. Someone who controls the network or noura.app can serve an earlier release's signed files. Ordinary updates with apt, dnf and pacman then keep the installed version, but `zypper dup`, `dnf distro-sync` and `pacman -Syuu` go back to the older one. The same person can also keep serving the current files so that a computer never hears of an update, and nothing warns about it. Changing a package or an index still fails the signature check.
- **Expiry dates would need a renewal job.** The indexes would have to be signed again on a schedule, which means using the key without anyone's approval, and every computer would report an error if that job stopped. Noura doesn't do that.
- **Some update commands fail while noura.app or GitHub is down.** `sudo zypper dup` and `sudo pacman -Syu` stop with an error that names Noura's repository, and update nothing on the computer until it's back or the person turns that repository off. `sudo apt update` reports a warning or an error, and `sudo apt upgrade` still installs other updates. dnf skips Noura's repository, because its entry sets `skip_if_unavailable`.

## Release checks in CI

The `packages` job in `.github/workflows/ci.yml` runs on every pull request that changes more than the website or prose, and on `main` when CI hasn't passed on that tree yet. On macOS, Windows, and Ubuntu 22.04, it builds each package, signs it with a throwaway updater key, and runs `scripts/check-desktop-packages.sh`. The check fails unless each installed app draws its first window, finds its license list, starts every plugin inside the app and every plugin file, and runs the collaboration sandbox. It also checks that the `.dmg`, the `.msi` and the AppImage update themselves and the `.deb` doesn't. On Linux it fails when the AppImage's desktop entry, update information or `.zsync` file is missing or wrong, and the **publish** job compares the `.zsync` file with the AppImage once more before a release goes public. The Linux job opens the `.deb` in clean Debian and Ubuntu containers with `scripts/test-clean-deb.sh`: once as `apt install` sets it up, and once with only the packages it requires and a graphics driver. It also checks that the `.deb`, the `.rpm` and the Arch package hold the same files, and builds and checks their repositories with a throwaway key. The macOS app in CI has the ad hoc signature and entitlements of a release without Apple secrets, so a signature that stops plugins from running fails CI before a release does.

The desktop crate's tests run the real updater against a feed served on a local port. They check that it accepts a bundle signed with the expected key and rejects a changed bundle or another key's signature.

## Known limitation: signing runs in the build job

The `build` job compiles the app in the same step that holds the updater key. The key reaches only that step, but a dependency's build script that runs during it could read the key. A stricter setup would build with a throwaway key in one job, then sign the update bundles and write `latest.json` in a separate job that compiles nothing. Until then, the required reviewer on the `release` environment and the `--locked` builds limit the exposure.
