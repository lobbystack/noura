# Noura for iOS

Native SwiftUI app for Noura on iPhone and iPad. It launches the shared Rust kernel through `crates/mobile-ffi` when the bridge is linked and keeps the offline demo workspace as a fallback when kernel launch fails. The embedded `editor-egui` Metal host plugs into the native editor seam once its static library exists.

## Requirements

- Xcode 27 or newer with the iOS 26 simulator runtime
- XcodeGen (`brew install xcodegen`)
- iOS 17 or newer deployment target
- Rust with the `aarch64-apple-ios`, `aarch64-apple-ios-sim`, and `wasm32-wasip2` targets, to build the bridge and bundled plugins

## Generate, build, run

Build the Rust bridge for the simulator and sync it into the app:

```sh
RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3 scripts/build-ios-ffi.sh sim
apps/ios/scripts/sync-mobile-ffi.sh
scripts/build-ios-plugins.sh
```

`scripts/build-ios-ffi.sh sim` writes `target/ios-ffi/sim/` (static library, module map, header, and Swift bindings). The sync script copies them into `apps/ios/.build` and `Generated/MobileFFI/MobileFFI.swift`, and rewrites `Config/MobileFFI.xcconfig` with `MOBILE_FFI_ENABLED` and the linker flags. Without the sync (or after `sync-mobile-ffi.sh --reset`) the app builds with `DemoNouraStore`.

`scripts/build-ios-plugins.sh` builds the mobile-compatible first-party plugins (AI, Calendar, Projects, Tasks) as release WebAssembly components into `apps/ios/Noura/Resources/KernelPlugins`. The folder reference copies them into the app bundle as `Plugins/`. Run it before `xcodegen generate` so Xcode includes the generated plugin folders; without it the app still builds and runs with the demo or kernel workspace and no bundled plugins.

Generate the project, then build, install, and launch on the iPhone 17 Pro simulator:

```sh
cd apps/ios
xcodegen generate
cd ../..

xcodebuild -project apps/ios/Noura.xcodeproj -scheme Noura \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' \
  -configuration Debug -derivedDataPath apps/ios/.derived build

xcrun simctl boot 'iPhone 17 Pro'
xcrun simctl install booted apps/ios/.derived/Build/Products/Debug-iphonesimulator/Noura.app
xcrun simctl launch booted org.noura.ios
xcrun simctl io booted screenshot apps/ios/.screenshots/inbox.png
```

Run the tests (unit tests plus the XCUITest kernel flow):

```sh
xcodebuild -project apps/ios/Noura.xcodeproj -scheme Noura \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' \
  -configuration Debug -derivedDataPath apps/ios/.derived test
```

`project.yml` is the source of truth for the project. `Noura.xcodeproj` and `Config/Info.plist` are generated and checked in so the project opens without running XcodeGen first. After adding source files, run `xcodegen generate` again.

## Layout

```
apps/ios/
  project.yml                 XcodeGen spec: app, extensions, test targets, mobile-ffi xcconfig
  Config/MobileFFI.xcconfig   Linker flags and MOBILE_FFI_ENABLED, written by the sync script
  Config/Info.plist           Generated from project.yml (version 0.6.1, export compliance, launch color)
  Config/PrivacyInfo.xcprivacy Privacy manifest bundled into the app and both extensions
  Generated/MobileFFI/        UniFFI Swift bindings copied by the sync script (placeholder when demo-only)
  scripts/sync-mobile-ffi.sh  Copies target/ios-ffi/<platform> into .build and enables the adapter
  Noura/
    App/                      NouraApp, RootView (TabView on iPhone, NavigationSplitView on iPad), RootChrome, AppModel
    Design/                   Theme tokens, plugin icon tiles, shared components, name entry sheet
    Models/                   Value types shared with the store, date helpers
    Data/                     NouraStore protocol, DemoNouraStore, DemoSeed, FFINouraStore
    Features/
      Inbox/                  Greeting, Needs attention, Recent notes (legacy/deep-link surface)
      Files/                  Workspace switcher, file browser, folder screen, move sheet, CRUD
      Editor/                 Note editor, MarkdownTextView, MarkdownEditorController, properties, link picker
      EditorHost/             editor-egui Metal surface seam and README
      Search/                 Sheet search with grouped results (notes, folders, tasks, projects)
      Plugins/                Tasks (Reminders-style hub), Projects, Calendar (Month/Week/Day), Orbs Home, native details sheets, PluginViewRenderer
      Settings/               Workspaces, Interface (tab bar customization), Sync and account, Plugins, Appearance, About, Open-source licenses
      Viewers/                Image zoom viewer and PDFKit viewer
    Resources/Assets.xcassets AppIcon (opaque RGB), AppIconPreview, LaunchBackground, AccentColor, OrbIcon assets
  Tests/NouraTests/           Demo store tests plus real-kernel FFI tests
  Tests/NouraUITests/         XCUITest flow: create, edit, rename, search, plugin views, sync and account
```

## What works in this build

- iPhone uses an icon-only bottom tab bar with Files plus customizable enabled plugins (Tasks, Calendar, and AI by default, capped at four plugin tabs alongside Files). Every root tab shares the same top bar: a circular workspace menu button on the left (Switch workspace, Settings) and a Search icon on the right, plus a native large title and a floating New button at the bottom right (Note, Task, Event, Chat, and Folder on Files). iPad uses a balanced `NavigationSplitView` with the same workspace menu, a toolbar New menu, and Search.
- Files lists folders, notes, and attachments with swipe actions, context menus, rename, move, delete, and a workspace switcher. Two demo workspaces ship when running without the kernel: Noura Démo and Field Notes.
- Note editor wraps `UITextView` with selection, undo and redo, IME marked text handling, autosave with save status, title rename in Properties, backlinks, word count, a share sheet, and a link picker that inserts `[[Title]]`. The keyboard accessory bar provides heading styles, bold, italic, checklist, link, photo and file attachment insertion, undo, redo, and dismiss.
- Attachments open in an image viewer with pinch zoom or a PDFKit viewer through `readAttachment`. Photo library and Files picker imports call `createAttachment` and insert a Markdown link to the workspace file.
- Search opens as a sheet from every tab, groups results into Notes, In notes, Folders, Tasks, and Projects, highlights matches in snippets, and jumps directly to results.
- With the kernel linked, bundled first-party plugins (`ai`, `calendar`, `projects`, `tasks`) run inside Wasmtime's Pulley interpreter with no JIT. Tasks presents a Reminders-style overview (Today, Next 7 days, All, Completed, and My lists) pushing into list detail screens. Calendar renders a full-bleed continuous-scroll Month view, a Day-in-Week strip view, and a Week/Day switcher in the top-right toolbar menu, with native Apple-style Details sheets on direct event and task taps. Projects adds a `+` button in the top-right toolbar pill.
- Settings includes Interface (choose which enabled plugins appear in the bottom tab bar), Workspaces, Sync & Account, Plugins, Appearance (System, Light, Dark), About (with bundled `THIRD_PARTY_NOTICES.md`, Privacy Policy, Terms of Service, and Website links), and resetting demo data. Dark mode uses semantic system colors plus an adaptive `LaunchBackground` colorset (`#FFFFFF` light, `#0B0B0D` dark) to avoid white launch flashes.
- Sync & Account signs in through `ASWebAuthenticationSession` (the `noura` callback scheme is registered in `Info.plist`), shows the device code, supports two-device approval with matching codes, lists devices and alerts, handles device removal, workspace downloads, read-only plan status (no external billing or checkout links on iOS), recovery kit export to a backup-excluded temporary folder with share-sheet cleanup, kit recovery with import error alerts, invitations, reset waits, and member management. The kernel's `LiveAccount` runs account and workspace sync; SwiftUI projects `accountSnapshot()`, `membersSnapshot()`, and `syncSnapshot()`.
- Orbs Home projects `orbsHome()`, lists Orbs (with `+ New Orb` in the `Your Orbs` header), schedules, suggestions, and runs, opens a run view with plan, steps, files, sources, Stop, Undo, and Continue, and exposes approval cards, Orb review sheets, Orb capability sheets, and key-based AI provider setup. Mobile builds do not execute Orb runs or fire scheduled/event triggers locally; desktop execution and synced remote control land separately.
- Workspace sync covers turning sync on or off, pause and resume, pending uploads, last synced time, errors, encrypted attachments, conflict branch choice, held versions, restore notices, and review lines. Returning to the foreground reconciles external files and wakes sync; `BGAppRefreshTask` (`org.noura.ios.sync`) runs the same refresh when iOS permits it while unlocked.
- Text-mode notes use the Rust collaboration sandbox on Pulley through `MobileTextDocument`: local edits send UTF-16 splices, remote edits and undo arrive through `poll()` and update the native `UITextView` in place, and live collaborator count and cursor presence update over the encrypted realtime presence channel.
- `DemoNouraStore` persists edits as JSON in `UserDefaults`, so the fallback workspace survives relaunches.

## Data layer and mobile-ffi

Views and `AppModel` depend on the `NouraStore` protocol in `Noura/Data/NouraStore.swift`. `NouraApp` shows a launch screen while `StoreFactory.makeAsync()` runs. When `MOBILE_FFI_ENABLED` is set, the factory starts `FFINouraStore.launch()` and falls back to `DemoNouraStore` only if kernel launch throws. `DemoNouraStore` remains the store for previews and the offline fallback, with JSON persistence in `UserDefaults`.

The kernel adapter follows the exported Swift API from `crates/mobile-ffi/README.md`:

- `MobileApp.launch(config:platform:)` runs on a serial background queue with explicit paths: Application Support for kernel state and indexes, Documents for workspaces. `waitForReady` waits for the first screen.
- On first launch, when no workspace is open, the adapter opens or creates `Documents/Noura` through `openWorkspace(folderPath:)`, so the app starts inside a real workspace in its container.
- An `AppListener` subscription hops `onChange` wakeups to the main actor. `FFINouraStore.onChange` feeds `AppModel.handleExternalChange()`, which coalesces wakeups into `refreshAll()`.
- Snapshot and command calls use the blocking `MobileApp` API inside `FFIKernelQueue.run`, then map results on the main actor.
- Notes open with `openFile(relativePath:kept:)` and save through `saveNote(tabId:text:expectedRevision:)`, keeping each tab's revision. A stale revision maps `revision_conflict` to `NouraStoreError.conflict`. Renames and moves keep an alias from the old note ID to the new relative path so an open editor keeps saving.
- The kernel file tree starts with folders closed, so `fileTree()` expands folders through `activateTreeRow(rowIndex:kept:)` once and maps the complete visible tree. Kernel rows don't carry modification times, so the UI omits relative times when the store reports none.
- File operations call `createNamedNote` (picking a unique title like the demo store), `createFolder`, `renameItem`, `moveItem`, and `deleteItem(confirmed: true)`.
- Search calls `quickOpen(query:limit:)` and `search(request:)`; Inbox maps `inbox()`, workspaces map `snapshot().workspace` and `snapshot().recents`, plugins map the shipped plugin list onto the catalog, and sync status maps `settings().sync.phase`.
- The adapter installs the bundled `KernelPlugins/` folder with `setShippedPlugins` after opening the workspace and waits briefly for the enabled plugins' first pages. Plugin pages, settings sections, Inbox sections, view trees, rows, and events pass through typed UniFFI records; `FFINouraStore` maps them into Swift models, and `PluginViewHost` reloads the checked tree after events and kernel wakeups.
- Orbs map from `orbsHome()`, `orbsList()`, `orbRuns`, `readRunView`, and `orbCapabilities`, and provider setup uses `aiProviderChoices()` and `connectAiProvider()` with keys stored by `local-core` in the Keychain.
- Sync & Account maps `mobile_ffi.AccountSnapshot` / `MembersSnapshot` / `SyncSnapshot` into `AccountState` / `MembersView` / `SyncState`. `FFIPlatformBridge.openAuthUrl` presents `ASWebAuthenticationSession` through `AuthSessionPresenter`. Dismissing the sheet leaves the device code visible with Open browser and Copy code buttons while the kernel keeps polling; the sheet cancels itself once the account leaves the signing-in phase. The account backend is `app_core::account::live::LiveAccount` on the same thread model as desktop.
- Live text notes keep a `MobileTextDocument` per open note path. `NoteEditorView` polls it every 100 ms while visible, sends minimal local splices, applies remote splices to the text binding, and skips the revision-checked file save while the note lives in its document. Live cursor presence is reported through `setNoteSelection` and read through `noteCursors`; `TextBridge::serve` updates cursors for every open text note, so a device sees collaborators even before it reports a selection of its own.
- `AppModel.backgroundRefresh()` runs on return to the foreground and from the SwiftUI `.backgroundTask(.appRefresh("org.noura.ios.sync"))` handler. `BackgroundSync` schedules the next `BGAppRefreshTaskRequest`.

Remaining release and integration work:

1. Build and archive a signed device binary for TestFlight (`scripts/build-ios-ffi.sh device release`, `apps/ios/scripts/sync-mobile-ffi.sh target/ios-ffi/device`, `scripts/build-ios-plugins.sh`, `DEVELOPMENT_TEAM` set in Xcode), then confirm `group.org.noura.shared` is enabled on all three provisioning profiles.
2. Complete the in-app account deletion backend (`DELETE /v2/account`) and UI before App Store submission (Guideline 5.1.1(v)).
3. Add synced remote control for Orbs so messages, approvals, and stops flow from iPhone to a paired desktop runner over Sync v2.
4. Run the physical-device checklist in `docs/security/ios-keychain-audit.md` for Keychain protection, backup restore, Share Extension ingestion, Files.app edits, and background refresh.
5. Wire remaining settings rows to kernel preferences, add a workspace folder picker outside `Documents/Noura`, and replace the native note editor with the `editor-egui` host once a standalone C ABI library exists.
6. Keep third-party `.wasm` plugin installation disabled on iOS v1 (Guideline 4.7) and keep unused microphone/speech usage strings absent until mobile speech lands.

## Editor host seam

`NoteEditorView` draws the navigation bar, save status, Properties, Share, autosave, and sheets, then hosts the editing surface through `EditorHostView`. The native `MarkdownTextView` is the default. `Noura/Features/EditorHost/` contains the `EditorHostRegistry`, the `CAMetalLayer` plus `CADisplayLink` surface view, an `EditorEnguiEngine` protocol, and a README that describes the Rust C ABI and `UITextInput` contract from the mobile spec §4.5. When the editor-egui bridge registers a factory, the same screen switches to the Metal editor; otherwise the native editor stays in use.

## Development routes

The app handles `noura://` links for Quick Capture and checks:

- `noura://inbox`, `noura://files`, `noura://files/folder/<id>`, `noura://files/attachment/<id>`
- `noura://note/<id>`, `noura://new`
- `noura://search?q=<text>`
- `noura://plugins`, `noura://plugins/tasks`, `noura://plugins/projects`, `noura://plugins/projects/<id>`, `noura://plugins/calendar`, `noura://plugins/ai`, `noura://plugins/ai/<thread-id>`
- `noura://settings`, `noura://settings/plugins`, `noura://settings/about`, `noura://settings/sync`, `noura://settings/workspaces`

For simulator screenshots and quick checks, pass the same route after the host:

```sh
xcrun simctl launch booted org.noura.ios -nouraRoute "plugins/tasks"
xcrun simctl launch booted org.noura.ios -nouraRoute "new"
```
