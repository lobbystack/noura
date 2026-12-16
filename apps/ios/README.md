# Noura for iOS

Native SwiftUI app for Noura on iPhone and iPad. It launches the shared Rust kernel through `crates/mobile-ffi` when the bridge is linked and keeps the offline demo workspace as a fallback when kernel launch fails. The embedded `editor-egui` Metal host plugs into the native editor seam once its static library exists.

## Requirements

- Xcode 27 or newer with the iOS 26 simulator runtime
- XcodeGen (`brew install xcodegen`)
- iOS 17 or newer deployment target
- Rust with the `aarch64-apple-ios` and `aarch64-apple-ios-sim` targets, to build the bridge

## Generate, build, run

Build the Rust bridge for the simulator and sync it into the app:

```sh
RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3 scripts/build-ios-ffi.sh sim
apps/ios/scripts/sync-mobile-ffi.sh
```

`scripts/build-ios-ffi.sh sim` writes `target/ios-ffi/sim/` (static library, module map, header, and Swift bindings). The sync script copies them into `apps/ios/.build` and `Generated/MobileFFI/MobileFFI.swift`, and rewrites `Config/MobileFFI.xcconfig` with `MOBILE_FFI_ENABLED` and the linker flags. Without the sync (or after `sync-mobile-ffi.sh --reset`) the app builds with `DemoNouraStore`.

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
  project.yml                 XcodeGen spec: app target, test target, mobile-ffi xcconfig
  Config/MobileFFI.xcconfig   Linker flags and MOBILE_FFI_ENABLED, written by the sync script
  Config/Info.plist           Generated from project.yml
  Generated/MobileFFI/        UniFFI Swift bindings copied by the sync script (placeholder when demo-only)
  scripts/sync-mobile-ffi.sh  Copies target/ios-ffi/<platform> into .build and enables the adapter
  Noura/
    App/                      NouraApp, RootView (TabView on iPhone, NavigationSplitView on iPad), AppModel
    Design/                   Theme tokens, plugin icon tiles, shared components, name entry sheet
    Models/                   Value types shared with the store, date helpers
    Data/                     NouraStore protocol, DemoNouraStore, DemoSeed, FFINouraStore
    Features/
      Inbox/                  Greeting, Needs attention, Recent notes
      Files/                  Workspace switcher, file browser, folder screen, move sheet, CRUD
      Editor/                 Note editor, MarkdownTextView, MarkdownEditorController, properties, link picker
      EditorHost/             editor-egui Metal surface seam and README
      Search/                 Quick field with grouped results (notes, folders, tasks, projects)
      Plugins/                Plugins hub, Tasks (list and board), Projects, Calendar, AI, PluginViewRenderer
      Settings/               Workspaces, Sync and account, Plugins, Appearance, About, reset demo data
      Viewers/                Image zoom viewer and PDFKit viewer
    Resources/Assets.xcassets Brand icon and accent color for light and dark appearance
  Tests/NouraTests/           Demo store tests plus real-kernel FFI tests
  Tests/NouraUITests/         XCUITest flow: create, edit, rename, search, plugins settings
```

## What works in this build

- iPhone bottom tab bar with Inbox, Files, Search, Plugins, Settings. iPad uses a sidebar and detail split view with the same screens.
- Inbox shows a time-of-day greeting, tasks due today with one-tap completion, notes with unresolved Title Links, and recent notes.
- Files lists folders, notes, and attachments with a workspace menu, new note and folder, rename, move, and delete. Swipe actions and context menus both work. Two demo workspaces ship: Noura Démo and Field Notes.
- Note editor uses a native `UITextView` wrapper with selection, undo and redo, IME marked text handling, autosave with a save state indicator, title rename in Properties, backlinks, word count, a share sheet, and a link picker that inserts `[[Title]]`. The keyboard accessory bar has heading styles, bold, italic, checklist, link, attach placeholder, undo, redo, and dismiss.
- Attachments open in an image viewer with pinch zoom or a PDFKit viewer. The demo workspace includes one PNG and one PDF generated on first launch.
- Search groups results into Notes, In notes, Folders, Tasks, and Projects, highlights matches in snippets, and jumps to task and project pages.
- Plugins hub lists Tasks, Projects, Calendar, and AI, with Dictation and Transcription shown as Desktop only. Plugins settings shows Desktop, Mobile, and Web platform icons on every row with accessibility labels.
- Tasks supports list and board layouts, grouping by due date, add, complete, reopen, delete, and opening the linked note. Projects lists progress and opens a detail screen with linked tasks and notes. Calendar shows a week strip, day agenda, event creation, and deletion. AI lists threads with a chat view and local demo replies from the workspace's tasks, events, and notes.
- Settings covers workspace switching, Sync & Account, plugins, appearance (System, Light, Dark), About, and resetting demo data. Dark mode uses semantic system colors plus brand tokens.
- Sync & Account signs in through `ASWebAuthenticationSession` (the `noura` callback scheme is registered in `Info.plist`), shows the device code, supports two-device approval with matching codes on the new iPhone and an existing device, lists devices and alerts, and confirms sign-out. The kernel's `LiveAccount` runs the account and workspace sync; the SwiftUI screen only projects `accountSnapshot()` / `syncSnapshot()` and sends actions back.
- Workspace sync covers turn on/off, pause/resume, pending uploads, last synced time, errors, encrypted attachments, conflict branch choice, held versions, restore notices and review lines. Returning to the foreground reconciles external files and wakes sync; `BGAppRefreshTask` (`org.noura.ios.sync`, registered in `Info.plist`) runs the same refresh when iOS permits it while the device is unlocked.
- Text-mode notes use the Rust collaboration sandbox on Pulley through `MobileTextDocument`: local edits send UTF-16 splices to the document, remote edits and undo arrive through `poll()` and update the native `UITextView` in place. The toolbar shows a live collaboration indicator and the number of remote collaborators. The native editor stays the default; the editor-egui Metal host seam is unchanged.
- `DemoNouraStore` persists edits as JSON in `UserDefaults`, so the workspace survives relaunches.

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
- Plugin pages (Tasks, Projects, Calendar) and AI threads wait on the Phase 4 plugin view bridge and the Orbs projection. The adapter returns empty lists and reports the kernel's reason when an action is attempted.
- Sync & Account maps `mobile_ffi.AccountSnapshot` / `SyncSnapshot` into `AccountState` / `SyncState`. `FFIPlatformBridge.openAuthUrl` presents `ASWebAuthenticationSession` through `AuthSessionPresenter`. Dismissing the sheet leaves the device code visible with Open browser and Copy code buttons while the kernel keeps polling; the sheet cancels itself once the account leaves the signing-in phase. The account backend is `app_core::account::live::LiveAccount` on the same thread model as desktop.
- Live text notes keep a `MobileTextDocument` per open note path. `NoteEditorView` polls it every 100 ms while visible, sends minimal local splices, applies remote splices to the text binding, and skips the revision-checked file save while the note lives in its document. Live cursor presence is reported through `setNoteSelection` and read through `noteCursors`.
- `AppModel.backgroundRefresh()` runs on return to the foreground and from the SwiftUI `.backgroundTask(.appRefresh("org.noura.ios.sync"))` handler. `BackgroundSync` schedules the next `BGAppRefreshTaskRequest`.

Remaining integration work:

1. Replace the settings demo rows with kernel-backed preferences (`setAppearance`, text size, spell check) and section list from `settings()`.
2. Map `PluginSnapshot` rows and the Phase 4 `PluginViewRenderer` view trees into the Tasks, Projects, and Calendar screens, and send events through `MobileApp.actOnPlugin`.
3. Map `orbs()` threads, messages, and `sendOrbMessage` into the AI screen once app-core exposes Orbs on mobile.
4. Expose attachment bytes or a viewer command so images and PDFs open from the kernel workspace, and `shareFile`/`openFile` through the platform bridge.
5. Replace the native note editor with the `editor-egui` host when its static library lands.
6. Add a workspace chooser for opening folders outside `Documents/Noura`.
7. Add UI for recovery kit export/import, member management, invitations and reset acceptance on top of the account actions the bridge already exposes.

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
