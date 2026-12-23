# Noura for iOS

Noura for iPhone and iPad is a SwiftUI app over the same Rust kernel as the desktop app, which it reaches through `crates/mobile-ffi`. This page covers how to build and test it, how it is laid out, and what differs from the desktop.

## Requirements

You need the following tools:

- Xcode 27 or newer with an iOS 26 simulator
- XcodeGen (`brew install xcodegen`)
- Rust with the `aarch64-apple-ios`, `aarch64-apple-ios-sim` and `wasm32-wasip2` targets

The app runs on iOS 17 and newer.

## Build and run in the simulator

Build the Rust bridge and the plugins, copy the bridge into the app, then generate the Xcode project:

```sh
scripts/build-ios-ffi.sh sim
apps/ios/scripts/sync-mobile-ffi.sh
scripts/build-ios-plugins.sh
(cd apps/ios && xcodegen generate)
```

`build-ios-ffi.sh` writes the static library, header and Swift bindings to `target/ios-ffi/sim/`. `sync-mobile-ffi.sh` copies them into `apps/ios` and turns on `MOBILE_FFI_ENABLED` in `Config/MobileFFI.xcconfig`. `build-ios-plugins.sh` puts Calendar, Chat, Orbs, Projects and Tasks in `Noura/Resources/KernelPlugins`.

Then build, install and start the app:

```sh
xcodebuild -project apps/ios/Noura.xcodeproj -scheme Noura \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' \
  -derivedDataPath apps/ios/.derived build
xcrun simctl boot 'iPhone 17 Pro'
xcrun simctl install booted \
  apps/ios/.derived/Build/Products/Debug-iphonesimulator/Noura.app
xcrun simctl launch booted org.noura.ios
```

`project.yml` is the source for `Noura.xcodeproj` and the `Info.plist` files. Run `xcodegen generate` again after you add, remove or rename a file. The version is one value, `MARKETING_VERSION` in `project.yml`, which the app, the Share Extension and the widgets share.

### Builds without the bridge

A Debug build without the bridge compiles, so you can work on the interface, and starts on the error screen. A Release build stops with an error when the bridge or the bundled plugins are missing.

## Test

Run the unit and UI tests with the same project:

```sh
xcodebuild -project apps/ios/Noura.xcodeproj -scheme Noura \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' \
  -derivedDataPath apps/ios/.derived test
```

The unit tests use the real kernel in a temporary folder where they can. `DemoNouraStore`, a store with sample data, exists only in `Tests/NouraTests` and never ships.

## Code layout

The app keeps screens, state and the kernel adapter apart:

- **`Noura/App`**: startup (`Launcher`, `StartupFailureView`), the root views and `AppModel`, which holds the state every screen reads
- **`Noura/Data`**: the `NouraStore` protocol and `FFINouraStore`, which calls `mobile-ffi` on a background queue and maps its records to Swift values
- **`Noura/Features`**: one folder for each area, such as Files, Editor, Plugins and Settings
- **`Noura/Design`**: colors, shared views and `MarkdownText`
- **`Shared`**: code and translations the app shares with its extensions
- **`NouraShareExtension`** and **`NouraWidgets`**: the Share Extension and the Home Screen widgets

## What happens when Noura can’t start

`Launcher` starts the kernel and opens the last workspace. If either step fails, the app says what failed and waits for you. You can try again, share the diagnostic log, open another workspace on the device or create one. The app never opens, creates, moves or deletes a workspace by itself after a failure.

Start a Debug build with `-nouraBrokenWorkspace` to see that screen. It sets up a workspace that is missing, in a temporary folder.

Work that fails after startup shows an alert through `AppModel.report`. If a note can’t save as you close it, its text goes to a new note beside it.

## Plugins

iOS runs the plugins that come with the app and no others, because Apple doesn’t allow downloaded code. They run in Wasmtime’s Pulley interpreter, without a just-in-time compiler. A new workspace starts with Tasks and Calendar on, and you turn on the others in **Settings > Plugins**.

A synced workspace can use plugins this device can’t run: the ones that need a computer, and the ones someone installed from GitHub or built with Chat. Settings lists them without a switch, and the app leaves them in the workspace as they are.

`PluginViewRenderer` has a SwiftUI version of every node in a plugin’s view. A node it doesn’t know shows a line that says to open it on a computer. Chat and an Orb’s conversation are the plugin’s own page, drawn by `PluginThreadScreen` and `PluginConversationView`, so the steps, sources, model list and effort levels change with the plugin. Noura draws and answers the access menu, approvals and attachments itself.

## The editor

Notes open in the desktop’s editor, `editor-egui`, drawn with Metal. [The editor host README](Noura/Features/EditorHost/README.md) explains how UIKit and the Rust editor work together.

## Differences from the desktop app

The iPhone and iPad app doesn’t have these parts of the desktop app:

- Orbs don’t run on the device, and schedules don’t start them there
- Dictation, Transcription and Graph need a computer
- You can’t install a plugin from a folder or GitHub, or build one with Chat
- Chat can’t run commands or use the browser
- Workspaces live in the app’s Documents folder, which the Files app shows

## Open a screen from the command line

The app handles `noura://` links, and `-nouraRoute` takes the same routes at launch:

```sh
xcrun simctl launch booted org.noura.ios -nouraRoute "plugins/tasks"
xcrun simctl launch booted org.noura.ios -nouraRoute "settings/plugins"
```

The routes are `files`, `note/<path>`, `new`, `search?q=<text>`, `tasks`, `calendar`, `projects`, `chat/<id>`, `orbs/<run id>` and `settings/<page>`. `-nouraLanguage fr` starts the app in French.

## Before the first release

These steps remain before the app can go to TestFlight and the App Store:

1. Set `DEVELOPMENT_TEAM`, enable the `group.org.noura.shared` App Group for the app and both extensions, and archive a signed build
2. Run the physical-device checks in the [Keychain audit](../../docs/security/ios-keychain-audit.md)
3. Complete the [App Store checklist](../../docs/security/ios-app-store-checklist.md)
