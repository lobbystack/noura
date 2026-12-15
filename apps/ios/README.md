# Noura for iOS

Native SwiftUI app for Noura on iPhone and iPad. The shell and data layer work offline with a demo workspace today. The Rust kernel (`crates/mobile-ffi`) and the `editor-egui` Metal host plug into interfaces that already exist in this folder.

## Requirements

- Xcode 27 or newer with the iOS 26 simulator runtime
- XcodeGen (`brew install xcodegen`)
- iOS 17 or newer deployment target

## Generate, build, run

```sh
cd apps/ios
xcodegen generate
open Noura.xcodeproj
```

Command line build, install, and launch on the iPhone 17 Pro simulator:

```sh
xcodebuild -project apps/ios/Noura.xcodeproj -scheme Noura \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' \
  -configuration Debug -derivedDataPath apps/ios/.derived build

xcrun simctl boot 'iPhone 17 Pro'
xcrun simctl install booted apps/ios/.derived/Build/Products/Debug-iphonesimulator/Noura.app
xcrun simctl launch booted org.noura.ios
xcrun simctl io booted screenshot apps/ios/.screenshots/inbox.png
```

Run the unit tests:

```sh
xcodebuild -project apps/ios/Noura.xcodeproj -scheme Noura \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' \
  -configuration Debug -derivedDataPath apps/ios/.derived test
```

`project.yml` is the source of truth for the project. `Noura.xcodeproj` and `Config/Info.plist` are generated and checked in so the project opens without running XcodeGen first.

## Layout

```
apps/ios/
  project.yml                 XcodeGen spec: app target, test target, mobile-ffi xcconfig
  Config/MobileFFI.xcconfig   Linker flags and MOBILE_FFI_ENABLED, written by the sync script
  Config/Info.plist           Generated from project.yml
  Generated/MobileFFI/        Placeholder replaced by the UniFFI Swift bindings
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
  Tests/NouraTests/           Demo store, persistence, search, inbox, plugin data tests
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
- Settings covers workspace switching, sync and account entry points, plugins, appearance (System, Light, Dark), About, and resetting demo data. Dark mode uses semantic system colors plus brand tokens.
- `DemoNouraStore` persists edits as JSON in `UserDefaults`, so the workspace survives relaunches.

## Data layer and mobile-ffi

Views and `AppModel` depend on the `NouraStore` protocol in `Noura/Data/NouraStore.swift`. `DemoNouraStore` implements it in memory with `UserDefaults` persistence. `FFINouraStore.swift` is the adapter for `crates/mobile-ffi`, compiled only when `MOBILE_FFI_ENABLED` is set, so it stays dormant until the Rust crate builds for iOS.

The adapter follows the exported Swift API from `crates/mobile-ffi/README.md`:

- `MobileApp.launch(config:platform:)` runs off the main actor on a serial queue with explicit `appDataPath` and `documentsPath` container paths.
- An `AppListener` subscription hops `onChange` wakeups to the main actor and calls `FFINouraStore.onChange`.
- Snapshot and command calls use the blocking API inside `FFIKernelQueue.run`, then map results on the main actor.
- Notes open with `openFile(relativePath:kept:)`, edit through `saveNote(tabId:text:expectedRevision:)`, and keep each tab's revision for conflict reporting (`revision_conflict` maps to `NouraStoreError.conflict`).
- File operations call `newNote`/`createNamedNote`, `createFolder`, `renameItem`, `moveItem`, and `deleteItem`.
- Search calls `quickOpen(query:limit:)` and `search(request:)`; Inbox maps `inbox()`, and workspaces map `snapshot().workspace` and `snapshot().recents`.
- Task, project, calendar, and AI thread screens wait on the Phase 4 plugin view bridge and Orbs projection; the adapter returns empty lists and explains that in error messages until those commands land.

### Sync the Rust build

```sh
scripts/build-ios-ffi.sh sim          # from the repo root, writes target/ios-ffi/sim
apps/ios/scripts/sync-mobile-ffi.sh   # copies lib, headers, modulemap, Swift bindings
xcodebuild -project apps/ios/Noura.xcodeproj -scheme Noura ... build
```

The sync script copies `libmobile_ffi.a`, `include/mobile_ffiFFI`, and `mobile_ffi.swift` into `apps/ios/.build` and `Generated/MobileFFI/MobileFFI.swift`, then rewrites `Config/MobileFFI.xcconfig` with `-force_load`, `SWIFT_INCLUDE_PATHS`, and `MOBILE_FFI_ENABLED`. Add any extra system frameworks the kernel needs to `MOBILE_FFI_LDFLAGS`. Run the script with `--reset` to return to the demo store.

Remaining wiring once the kernel builds on iOS:

1. Launch `FFINouraStore.launch()` from an async bootstrap before building `AppModel`, with a workspace chooser when `snapshot().workspace` is nil. `StoreFactory.make()` still returns `DemoNouraStore` because kernel launch is async.
2. Forward `onChange` into `AppModel.refreshAll()` so kernel wakeups refresh snapshots.
3. Replace the editor save path with `editNote` plus revision-checked `saveNote` if live buffer updates should reach the kernel before the debounce fires.
4. Map plugin view trees and events into `PluginViewRenderer` for Tasks, Projects, and Calendar, and map Orbs threads for AI.
5. Wire `setAppearance` and the other preferences commands to Settings, and `shareFile`/`openFile` to the platform bridge.
6. Handle renames and moves while a note is open: `NouraStore.renameFile` keeps the note ID stable in the demo store, while the kernel adapter currently updates its session map best-effort. Returning the renamed node from the protocol would let the editor follow the new path.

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
