# mobile-ffi

`mobile-ffi` is the UniFFI bridge between the Rust Noura kernel and the native mobile apps. It exposes `app-core`'s one-window `App` view state and commands as owned Swift-friendly records, plus a small `MobileApp` object and two foreign callback traits. Workspace logic, files, indexing, conservative revision-checked saves, search, plugins, preferences and account state all stay in `app-core` and `local-core`. This crate only adapts types and owns the FFI boundary.

The UniFFI namespace is `mobile_ffi`. The generated Swift file is `mobile_ffi.swift`, the C header is `mobile_ffiFFI.h`, and the C module map is `mobile_ffiFFI.modulemap` (module `mobile_ffiFFI`).

## Build and generate bindings

Prerequisites:

- Rust targets `aarch64-apple-ios` (device) and `aarch64-apple-ios-sim` (simulator)
- Xcode with the iOS SDK
- The toolchain pinned in `rust-toolchain.toml`

Generate the static library and Swift bindings with `scripts/build-ios-ffi.sh`:

```sh
scripts/build-ios-ffi.sh sim              # simulator, release, target/ios-ffi/sim
scripts/build-ios-ffi.sh device           # device, release, target/ios-ffi/device
scripts/build-ios-ffi.sh sim debug /tmp/noura-ffi
```

The script defaults to `release` and `target/ios-ffi/$platform`. It builds `mobile-ffi` for the chosen target, builds the host `uniffi-bindgen` binary behind the `cli` feature, then generates bindings in library mode from `libmobile_ffi.a`. Output files:

```
<out-dir>/
  libmobile_ffi.a
  mobile_ffi.swift
  mobile_ffiFFI.h
  mobile_ffiFFI.modulemap
  include/mobile_ffiFFI/module.modulemap
  include/mobile_ffiFFI/mobile_ffiFFI.h
```

The `include/mobile_ffiFFI` directory is ready for Xcode: Clang finds `module.modulemap` in a directory named after the module. Manual generation uses the same commands:

```sh
cargo build -p mobile-ffi --lib --target aarch64-apple-ios-sim --release
cargo build -p mobile-ffi --features cli --bin uniffi-bindgen
target/debug/uniffi-bindgen generate \
  --library target/aarch64-apple-ios-sim/release/libmobile_ffi.a \
  --language swift --out-dir /tmp/noura-ffi
```

The crate uses `uniffi::setup_scaffolding!()` and proc-macro exports. The `uniffi` dependency is `0.33.0`; the CLI feature is only for binding generation and is not part of the app build.

## Link the static library in Xcode

1. Add the generated `mobile_ffi.swift` to the app target.
2. Add `<out-dir>/include` to `SWIFT_INCLUDE_PATHS` (Header Search Paths also works). This makes `import mobile_ffiFFI` resolve through `include/mobile_ffiFFI/module.modulemap`.
3. Add `<out-dir>/libmobile_ffi.a` to **Link Binary With Libraries**, or pass it through `OTHER_LDFLAGS`.
4. Add the system frameworks and libraries the linked kernel crates need (for example Security for Keychain access, and any frameworks the iOS core build reports). The bridge itself adds no framework requirement beyond the Rust static library.

Generated files belong in build output, not in git. Run `scripts/build-ios-ffi.sh` from a build phase or before opening Xcode, and point the output directory at a derived-data or ignored folder.

For simulator builds, `aarch64-apple-ios-sim` matches the Apple silicon Simulator. On Intel Macs add `x86_64-apple-ios` and a corresponding target choice in the script.

## Swift quick start

All `MobileApp` methods are blocking. Call them off the main actor, for example inside `Task.detached`, and apply results on `@MainActor`. The app lock serializes commands; `AppListener.onChange` runs on a Rust wakeup thread without holding that lock, so dispatch UI work asynchronously from the callback.

```swift
final class Platform: PlatformBridge, @unchecked Sendable {
    func openUrl(url: String) { /* UIApplication.shared.open */ }
    func copyText(text: String) { /* UIPasteboard.general.string = text */ }
    func openFile(path: String) { /* QuickLook or share sheet */ }
    func shareFile(path: String) { /* UIActivityViewController */ }
}

final class Listener: AppListener, @unchecked Sendable {
    let onWake: @Sendable ([ChangeKind]) -> Void
    init(onWake: @escaping @Sendable ([ChangeKind]) -> Void) { self.onWake = onWake }
    func onChange(changes: [ChangeKind]) { onWake(changes) }
}

let config = MobileConfig(
    appDataPath: appDataURL.path,
    documentsPath: documentsURL.path,
    platform: .ios,
    locale: Locale.current.identifier,
    timeZone: TimeZone.current.identifier
)
let app = try MobileApp.launch(config: config, platform: Platform())
_ = app.subscribe(listener: Listener { changes in
    Task { @MainActor in await store.refresh(app.snapshot()) }
})
let state = try app.waitForReady(timeoutMs: 15_000)
let snapshot = try app.openWorkspace(folderPath: workspaceURL.path)
let opened = try app.openFile(relativePath: "Plan.md", kept: true)
if let note = opened.note {
    let saved = try app.saveNote(
        tabId: note.tabId,
        text: "Updated body\n",
        expectedRevision: note.revision
    )
    _ = saved.revision
}
```

Path values are explicit sandbox paths from Swift. `appDataPath` holds per-device state such as indexes and the recent list (use the Application Support container folder). `documentsPath` is the Documents container where workspaces live. The kernel creates `appDataPath` when it is missing.

## Swift API contract

### Callback traits

`PlatformBridge` (Swift protocol, `AnyObject & Sendable`):

- `openUrl(url:)`: opens a validated HTTP or HTTPS URL.
- `copyText(text:)`: copies text to the clipboard.
- `openFile(path:)`: opens an absolute file path with the system handler.
- `shareFile(path:)`: presents the share sheet for an absolute file path.

`AppListener` (Swift protocol, `AnyObject & Sendable`):

- `onChange(changes:)`: receives a coalesced list of `ChangeKind` values.

Register with `subscribe(listener:) -> UInt64` and remove with `unsubscribe(id:)`. `snapshot()` and `poll()` also apply pending background work when Swift wants an explicit refresh.

### Types

Records and enums are generated from `crates/mobile-ffi/src/types.rs`. Every field is owned and uses UniFFI-supported primitives, `Option`, `Vec`, records and enums.

- Configuration and identity: `MobileConfig`, `PlatformKind`, `PlatformInfoSnapshot`, `InitialState`, `ScreenKind`, `NoticeSnapshot`, `NoticeKind`, `ChangeKind`.
- Workspaces and files: `RecentWorkspaceSnapshot`, `WorkspaceSnapshot`, `FileTreeSnapshot`, `FileTreeRowSnapshot`, `EntryKind`, `ProblemSnapshot`, `RenameSnapshot`, `ConfirmationPrompt`, `DeleteOutcome`, `TabSnapshot`, `OpenFileResult`, `ErrorInfo`.
- Notes: `NoteSnapshot`, `NoteConflictSnapshot`, `NoteDetails`, `PropertyEntry`, `PropertyUpdate`.
- Search and Inbox: `SearchRequest`, `SearchResults`, `SearchHitSnapshot`, `QuickOpenMatchSnapshot`, `InboxSnapshot`, `AttentionSnapshot`, `FileLinkSnapshot`, `LinkActionKind`, `InboxSectionSnapshot`, `RecentNoteSnapshot`, `WaitingItemSnapshot`, `WaitingKind`.
- Plugins: `PluginSnapshot`, `ShippedPluginSnapshot`, `PluginAction`, `CapabilityLineSnapshot`, `UpdateCheckState`.
- Settings and Orbs: `PreferencesSnapshot`, `Appearance`, `TextSize`, `LineWidth`, `SettingsSnapshot`, `SettingsSectionSnapshot`, `SettingsGroup`, `AccountSummary`, `AccountPhaseKind`, `SyncSummary`, `SyncPhase`, `AboutLinkSnapshot`, `OrbsSnapshot`, `OrbSummary`, `OrbThreadSummary`, `OrbMessageSummary`.
- Full snapshot: `AppSnapshot`.
- Errors: `MobileError` with cases `Core { code, message }`, `InvalidInput { message }`, `NotReady { message }`, `Timeout { message }`, and `Unsupported { message }`.

### `MobileApp` methods

Launch and lifecycle:

- `MobileApp.launch(config:platform:) throws -> MobileApp`
- `subscribe(listener:) -> UInt64`, `unsubscribe(id:)`
- `poll() -> Bool`
- `snapshot() -> AppSnapshot`
- `initialState() -> InitialState`
- `waitForReady(timeoutMs:) throws -> InitialState`
- `flush() throws`: saves open notes and waits for durable writes before backgrounding.

Workspace switching:

- `openWorkspace(folderPath:) throws -> AppSnapshot`: opens an existing workspace or turns a plain folder into one.
- `createWorkspace(folderPath:) throws -> AppSnapshot`: creates a workspace, refusing a folder that already holds one.
- `openRecent(workspaceId:) throws -> AppSnapshot`
- `removeRecent(workspaceId:) -> AppSnapshot`
- `tryAgain() throws -> AppSnapshot`
- `dismissNotice()`

File tree and tabs:

- `fileTree() -> FileTreeSnapshot`
- `tabs() -> [TabSnapshot]`
- `activateTab(tabId:) throws -> [TabSnapshot]`
- `closeTab(tabId:) throws -> [TabSnapshot]`
- `activateTreeRow(rowIndex:kept:) throws -> OpenFileResult?`: toggles a folder or opens a file.
- `openFile(relativePath:kept:) throws -> OpenFileResult`

Notes:

- `note(tabId:) -> NoteSnapshot?`
- `editNote(tabId:text:) throws -> NoteSnapshot`: updates buffer text without waiting for a durable save.
- `saveNote(tabId:text:expectedRevision:) throws -> NoteSnapshot`: revision-checked durable save; stale revisions and conflicting external edits return `revision_conflict`.
- `readNoteDetails(relativePath:) throws -> NoteDetails`
- `updateNoteDetails(id:expectedRevision:title:body:properties:) throws -> NoteDetails`
- `newNote(folder:) throws -> OpenFileResult`: creates an empty managed note and opens it.
- `createNamedNote(folder:title:body:) throws -> NoteDetails`

Folder and file mutations:

- `createFolder(folder:name:) throws -> FileTreeSnapshot`: when `name` is nil or empty the new folder stays in the inline rename state.
- `renameItem(relativePath:name:) throws -> FileTreeSnapshot`
- `moveItem(relativePath:folder:) throws -> FileTreeSnapshot`
- `deleteItem(relativePath:confirmed:) throws -> DeleteOutcome`: a folder returns `needsConfirmation` on the first call; call again with `confirmed: true`.
- `trashQuestion(relativePath:) -> ConfirmationPrompt?`

Search and Inbox:

- `search(request:) throws -> SearchResults`: full-text search through `local-core`'s SQLite FTS index with optional type, folder, tag, offset and limit filters. Text is treated as plain words, not SQLite syntax.
- `searchTypes() throws -> [String]`
- `quickOpen(query:limit:) throws -> [QuickOpenMatchSnapshot]`: ranks files by name as Quick Open does.
- `inbox() -> InboxSnapshot`: greeting, Waiting for you, Needs attention, plugin section metadata and recent notes. Plugin section view trees arrive with the Phase 4 `PluginViewRenderer`; `error` reports a failed section.

Settings, plugins and Orbs:

- `settings() -> SettingsSnapshot`: sections, selected section, query, preferences, account phase, sync phase and About links.
- `openSettings(sectionId:) -> SettingsSnapshot`, `closeSettings()`
- `selectSettingsSection(id:) -> SettingsSnapshot`, `setSettingsQuery(query:) -> SettingsSnapshot`
- `setAppearance(appearance:)`, `setTextSize(textSize:)`, `setLineWidth(lineWidth:)`, `setSpellCheck(on:)`, `zoomIn()`, `zoomOut()`, `actualSize()` each return the updated `PreferencesSnapshot`.
- `plugins() -> [PluginSnapshot]`
- `shippedPlugins() -> [ShippedPluginSnapshot]`
- `setShippedPlugins(folderPath:) -> [ShippedPluginSnapshot]`: points the plugins service at the bundled plugins folder.
- `actOnPlugin(id:action:) throws -> Bool`
- `orbs() -> OrbsSnapshot`: currently returns `available: false` with a reason. `sendOrbMessage(orbId:message:)` throws `Unsupported`. This is the Phase 3/4 seam.

Platform input actions:

- `openUrl(url:) throws`: validates through `app-core`, then calls `PlatformBridge.openUrl`.
- `copyText(text:)`: calls `PlatformBridge.copyText`.
- `shareFile(relativePath:) throws -> String`: resolves the path inside the open workspace (rejecting traversal and symlink escapes), calls `PlatformBridge.shareFile`, and returns the absolute path.
- Folder picker results arrive through `openWorkspace(folderPath:)`, `createWorkspace(folderPath:)`, or `setShippedPlugins(folderPath:)`.

## Errors

`MobileError.Core.code` is either an `app-core` error code or one of the bridge's stable codes:

- `revision_conflict`: the expected revision is stale or an external edit conflicts with the save.
- `open_failed`: a workspace or file failed to open.
- `action_failed`: a tree or note action was refused; `message` carries `app-core`'s text.
- `save_failed`, `note_missing`, `note_unavailable`, `open_link_failed`.
- `app_data_unavailable`, `workspace_unavailable`, `write_failed`.

Errors never carry raw OS, SQLite or provider details. `app-core` keeps those in the local diagnostic log under `<appDataPath>/logs`.

## Scope and next seams

- Workspace files stay canonical and `index.sqlite` remains rebuildable. The bridge never writes workspace files or SQLite directly.
- Orbs: `app-core/src/app/orbs.rs` is compiled only with `test-hooks` on this commit. `orbs()` returns a marked empty projection and `sendOrbMessage` throws until the mobile kernel exposes Orbs for Phase 3/4. Waiting items already appear in `InboxSnapshot.waiting`.
- Plugin pages: `PluginSnapshot` exposes rows and capabilities. Full `View` trees and `PluginViewRenderer` events belong to Phase 4.
- Note editing canvas: the embedded `editor-egui` Metal host is separate from this crate. The bridge exposes note text, revisions and saves for that host and for native text controls.

## Checklists

Host verification:

```sh
cargo fmt --all --check
cargo check -p mobile-ffi
cargo test -p mobile-ffi
cargo clippy -p mobile-ffi --all-targets --no-deps -- -D warnings
target/debug/uniffi-bindgen generate --library target/debug/libmobile_ffi.a --language swift --out-dir /tmp/noura-ffi
```

The tests in `tests/it/workspace.rs` cover launch state, workspace creation, folders and named notes, tree projection, opening and editing a note, revision-checked save and stale-revision refusal, FTS search, Quick Open, Inbox recent notes, note metadata and properties updates, rename, move, delete and folder confirmation, recents persistence across relaunch, wakeup subscription, settings, preferences, plugins and shipped plugins, Orbs projection, and platform callbacks.
