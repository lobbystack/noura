# iOS Keychain and backup audit

This audit covers credentials and files the iOS app stores on a device. The simulator can check the Rust code paths, app integration, and UI flows. It cannot prove hardware-backed key protection or backup behavior after a restore, so those checks stay on the physical-device list.

## What the app stores

- **Sync v2 device secrets**: The Ed25519 signing seed, X-Wing seed, session token, and journal counters live in the Data Protection Keychain under service `org.noura.sync.v2`, through `local-core`'s `DeviceKeychain`.
- **AI provider keys**: Provider keys live in the Data Protection Keychain under service `org.noura.ai`, through `SystemCredentials`. The workspace never holds the key, and app data holds only provider settings that reference it.
- **Keychain attributes**: Each item uses `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`, has synchronization off, and uses a `SecAccessControl` with `AccessibleWhenUnlockedThisDeviceOnly`. The item class stays `ThisDeviceOnly` on update: if iOS refuses an access control in an update query with `errSecParam` or reports `errSecDuplicateItem`, the write deletes the item and writes it again.
- **Workspace files**: Notes, attachments, manifests, and plugin state live as ordinary files in the Documents container under each workspace folder. They stay plain files so other apps, Files, and external edits work. Managed sync encrypts their contents on the client before upload, while local files stay readable to anything with access to the app container.
- **Kit file**: Export writes a recovery kit to the Documents container at the chosen `.noura-kit` path. The kit decrypts the account when paired with its secret, so the UI shows the secret once and offers a share sheet for the file. Import copies the picked file into the temporary directory before Rust reads it.
- **Diagnostics**: The kernel sends errors to local logs without embedding key material. The sync account derives tokens from the keychain and keeps them out of workspace files and app data.

## Backup and restore behavior

`ThisDeviceOnly` items stay out of iCloud Keychain, encrypted iTunes or Finder backups, and device-to-device migration. A restored backup on a new iPhone therefore starts without the old device's sync keys or AI provider keys. The user signs in again for sync and enters AI provider keys again. Local workspace files remain ordinary Documents files, so iOS decides whether to include them in device backups unless the app sets an exclusion resource value. Noura leaves user-visible workspace files in Documents so Files can open them. A user who does not want workspace copies in iCloud or local computer backups disables backups for the app data or moves workspaces out of iCloud-backed storage.

Losing the local `device_keychain` items is recoverable: the device signs in again, waits for approval from an existing device, and downloads its workspaces again. The server only sees ciphertext. If the account also lost its recovery kit and every approved device, the account needs a device reset and member acceptance in each workspace.

## Keychain behavior on iOS

`crates/local-core/src/device_keychain.rs` uses the iOS branch of `platform`: reads, writes, and deletes call `SecItemCopyMatching`, `SecItemAdd`, `SecItemUpdate`, and `SecItemDelete` through `security-framework`. When an item is missing, reads return `None` and deletes succeed. Any status other than `errSecItemNotFound` becomes `sync_credentials_unavailable` or the matching AI credential error. On iOS there is no login-keychain fallback: the failure stays a failure and the UI reports it.

The unit tests in `device_keychain.rs` cover the fallback state machine with in-memory keychains. The mobile-FFI host tests cover account approval and encrypted sync with a real server on a macOS host. Those tests do not exercise the iOS branch at runtime. The iOS simulator build compiles the iOS branch and links `Security`, and the simulator launch path uses the same Data Protection Keychain calls.

## Simulator verification

The simulator confirmed:

- The iOS static library builds and links with `-framework Security`.
- The app launches, installs bundled plugins, opens workspaces, and renders plugin views, Orbs Home, account setup, and attachments.
- Account state starts signed out with the default server, rejects a plain HTTP server away from loopback, and shows the recovery and invitation entry points.
- The iOS build of `mobile-ffi` compiles the `target_os = "ios"` Keychain code paths.
- `xcrun simctl keychain booted reset` clears simulator Keychain items between test runs.

The simulator does not provide these guarantees:

- Its keychain is software-backed and not tied to the Secure Enclave.
- `ThisDeviceOnly` and `WhenUnlocked` protection classes do not prove hardware protection on simulator storage.
- `errSecMissingEntitlement`, keychain access groups, and provisioning-profile behavior differ from a signed device build.
- Simulator backups, migration, and iCloud Keychain behavior do not match iPhone backup and restore.
- Background refresh scheduling differs from a physical device.
- File protection while the device is locked is weaker in the simulator.

## Physical-device checklist

Run these checks on a signed build before calling the iOS credential store audited:

1. Sign in to a test sync account. Confirm the app writes keychain items under `org.noura.sync.v2` with the expected access class and no synchronization flag, using a debug build or an account audit tool.
2. Lock the iPhone. Launch the app and confirm it reports sync credentials unavailable rather than reading keys while locked.
3. Back up the iPhone to a computer or iCloud, restore the backup to a different iPhone, and confirm the restored app is signed out and has no old sync keys or AI provider keys. Workspace files may restore as Documents data; sign in again to re-enroll the restored device.
4. Remove a device from another signed-in device. Confirm the removed iPhone stops syncing and shows the removed account state.
5. Export a recovery kit, write down the secret, delete the app, reinstall, and recover with the kit and secret. Confirm the secret appears only once and that the kit file is stored where the share sheet put it.
6. Add an AI provider key. Confirm the key appears in the Data Protection Keychain under `org.noura.ai`, never in workspace files or app data, and that removing the provider deletes the keychain item.
7. Start an Orb run with a provider, lock the phone during the run, and unlock it. Confirm sync and live editing resume without exposing credentials.
8. Schedule a background refresh, background the app, and confirm `BGAppRefreshTask` runs when iOS permits it and reconciles an external file edit.
