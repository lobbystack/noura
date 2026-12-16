import Foundation
import UIKit

// Integration seam for crates/mobile-ffi.
//
// `DemoNouraStore` keeps the app fully interactive offline. When the UniFFI
// crate lands in this branch, `scripts/sync-mobile-ffi.sh` copies the static
// library, module map, and generated Swift bindings from
// `target/ios-ffi/sim` (built by `scripts/build-ios-ffi.sh`), then enables
// MOBILE_FFI_ENABLED so the adapter below compiles.
//
// The SwiftUI shell only talks to `NouraStore`, so views stay unchanged. The
// adapter keeps the kernel's blocking calls on a serial background queue and
// maps `AppSnapshot` records into `Noura/Models/Models.swift`.
//
// Still to wire once ios-core + mobile-ffi build for iOS (see the notes on
// each method):
// - launch FFINouraStore asynchronously before AppModel loads, with a chooser
//   when there is no workspace yet
// - plugin pages (Tasks, Projects, Calendar) through the Phase 4 view tree
//   bridge; the kernel exposes plugin rows today, not their full views
// - Orbs threads/messages once app-core exposes them on mobile
// - appearance and settings mirrored with MobileApp.setAppearance / settings()
// - NSFilePresenter rescans and QuickLook sharing through PlatformBridge

#if MOBILE_FFI_ENABLED

// MARK: - Kernel plumbing

/// Platform callbacks the kernel uses for system actions.
final class FFIPlatformBridge: PlatformBridge, @unchecked Sendable {
    func openUrl(url: String) {
        guard let url = URL(string: url), ["http", "https"].contains(url.scheme?.lowercased() ?? "") else {
            return
        }
        DispatchQueue.main.async {
            UIApplication.shared.open(url)
        }
    }

    func openAuthUrl(url: String, callbackScheme: String) {
        guard let target = URL(string: url), ["http", "https"].contains(target.scheme?.lowercased() ?? "") else {
            return
        }
        DispatchQueue.main.async {
            AuthSessionPresenter.shared.open(url: target, callbackScheme: callbackScheme)
        }
    }

    func copyText(text: String) {
        DispatchQueue.main.async {
            UIPasteboard.general.string = text
        }
    }

    func openFile(path: String) {
        // QuickLook presentation belongs to the attachment viewer once the
        // shell hands files to the system handler.
    }

    func shareFile(path: String) {
        // Present UIActivityViewController for the resolved path when wiring
        // the Share button to MobileApp.shareFile(relativePath:).
    }
}

/// Receives coalesced kernel wakeups on a Rust thread and hops to the main actor.
final class FFIChangeListener: AppListener, @unchecked Sendable {
    private let onChange: ([ChangeKind]) -> Void

    init(onChange: @escaping ([ChangeKind]) -> Void) {
        self.onChange = onChange
    }

    func onChange(changes: [ChangeKind]) {
        onChange(changes)
    }
}

/// Serial background queue for every blocking MobileApp call.
enum FFIKernelQueue {
    static let queue = DispatchQueue(label: "org.noura.mobile-ffi", qos: .userInitiated)

    static func run<T>(_ work: @escaping () throws -> T) async throws -> T {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    continuation.resume(returning: try work())
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }
}

/// Holds the generated UniFFI object so closures can capture it across queues.
private final class KernelBox: @unchecked Sendable {
    let app: MobileApp

    init(_ app: MobileApp) {
        self.app = app
    }
}

// MARK: - Store

/// Store backed by the Rust kernel through the generated `MobileApp` object.
///
/// `MobileApp` is created with explicit container paths (Documents for
/// workspaces, Application Support for indexes and recents). All methods are
/// blocking, so each call runs on `FFIKernelQueue` and returns to the main
/// actor before touching `NouraStore` state.
@MainActor
final class FFINouraStore: NouraStore {
    let isDemo = false

    /// Called on the main actor when the kernel reports a change.
    var onChange: (() -> Void)?

    private let box: KernelBox
    private let documentsPath: String
    private let appDataPath: String
    private var snapshot: AppSnapshot?
    private var listenerID: UInt64?

    /// Open note editors keyed by the app's note ID (the workspace-relative path).
    private struct NoteSession {
        var tabId: UInt64
        var relativePath: String
        var revision: String
        var text: String
        var title: String

        init(_ note: NoteSnapshot) {
            self.tabId = note.tabId
            self.relativePath = note.relativePath
            self.revision = note.revision
            self.text = note.text
            self.title = note.name
        }
    }

    private var sessions: [String: NoteSession] = [:]
    /// Text-mode note documents on the collaboration sandbox, by path.
    private var liveDocs: [String: MobileTextDocument] = [:]
    /// Maps a note ID the shell still holds (for example an editor opened
    /// before a rename or move) to the note's current relative path.
    private var aliases: [String: String] = [:]

    private init(app: MobileApp, documentsPath: String, appDataPath: String) {
        self.box = KernelBox(app)
        self.documentsPath = documentsPath
        self.appDataPath = appDataPath
    }

    /// Launches the kernel and waits for the first screen. Call from an async
    /// bootstrap before creating `AppModel`, off the main thread.
    static func launch() async throws -> FFINouraStore {
        let fileManager = FileManager.default
        guard let documents = fileManager.urls(for: .documentDirectory, in: .userDomainMask).first,
              let support = fileManager.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else {
            throw NouraStoreError.notSupported("The app container is unavailable.")
        }
        let appData = support.appendingPathComponent("Noura", isDirectory: true)
        try? fileManager.createDirectory(at: appData, withIntermediateDirectories: true)

        let config = MobileConfig(
            appDataPath: appData.path,
            documentsPath: documents.path,
            platform: .ios,
            locale: Locale.current.identifier,
            timeZone: TimeZone.current.identifier
        )
        let platform = FFIPlatformBridge()
        let app = try await FFIKernelQueue.run {
            try MobileApp.launch(config: config, platform: platform)
        }
        let store = FFINouraStore(app: app, documentsPath: documents.path, appDataPath: appData.path)
        try await store.prepare()
        return store
    }

    private func prepare() async throws {
        _ = try await FFIKernelQueue.run { [box] in
            try box.app.waitForReady(timeoutMs: 15_000)
        }
        snapshot = try await FFIKernelQueue.run { [box] in
            box.app.snapshot()
        }
        let listener = FFIChangeListener { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.onChange?()
            }
        }
        listenerID = try? await FFIKernelQueue.run { [box] in
            box.app.subscribe(listener: listener)
        }
        snapshot = await refreshedSnapshot()

        // First launch has no last workspace. Open or create "Noura" inside the
        // app's Documents container so the app starts in a real local workspace.
        if snapshot?.workspace == nil {
            let folder = URL(fileURLWithPath: documentsPath).appendingPathComponent("Noura", isDirectory: true)
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            if let opened = try? await FFIKernelQueue.run({ [box] in
                try box.app.openWorkspace(folderPath: folder.path)
            }) {
                snapshot = opened
            }
        }
    }

    // MARK: - Helpers

    private func refreshedSnapshot() async -> AppSnapshot? {
        if let next = try? await FFIKernelQueue.run({ [box] in box.app.snapshot() }) {
            snapshot = next
            return next
        }
        return snapshot
    }

    private func mapError(_ error: Error) -> Error {
        if let error = error as? NouraStoreError {
            return error
        }
        guard let ffiError = error as? MobileError else {
            return error
        }
        switch ffiError {
        case .Core(let code, let message):
            if code == "revision_conflict" {
                return NouraStoreError.conflict(message.isEmpty ? "The note changed since you opened it. Reopen it to see the latest text." : message)
            }
            return NouraStoreError.kernel(message)
        case .InvalidInput(let message):
            return message.lowercased().contains("name") ? NouraStoreError.invalidName : NouraStoreError.kernel(message)
        case .NotReady(let message), .Timeout(let message), .Unsupported(let message):
            return NouraStoreError.kernel(message)
        }
    }

    private func displayTitle(_ name: String) -> String {
        if name.lowercased().hasSuffix(".md") {
            return String(name.dropLast(3))
        }
        return name
    }

    private func parentPath(of relativePath: String) -> String? {
        guard let slash = relativePath.lastIndex(of: "/") else { return nil }
        let parent = String(relativePath[..<slash])
        return parent.isEmpty ? nil : parent
    }

    private func fileKind(name: String, entry: EntryKind) -> FileKind {
        if entry == .folder { return .folder }
        let lower = name.lowercased()
        if lower.hasSuffix(".md") || lower.hasSuffix(".markdown") { return .note }
        if [".png", ".jpg", ".jpeg", ".heic", ".gif", ".webp", ".tif", ".tiff"].contains(where: lower.hasSuffix) {
            return .image
        }
        if lower.hasSuffix(".pdf") { return .pdf }
        return .note
    }

    private func mapTree(_ tree: FileTreeSnapshot) -> [FileNode] {
        tree.rows.map { row in
            let kind = fileKind(name: row.name, entry: row.kind)
            return FileNode(
                id: row.relativePath,
                parentID: parentPath(of: row.relativePath),
                title: kind == .note ? displayTitle(row.name) : row.name,
                kind: kind,
                modifiedAt: nil,
                byteSize: nil
            )
        }
    }

    private func resolvedPath(for id: String) -> String {
        aliases[id] ?? id
    }

    private func openSession(for id: String) async throws -> NoteSession {
        let path = resolvedPath(for: id)
        if let session = sessions[path] {
            do {
                if let snapshot = try await FFIKernelQueue.run({ [box] in box.app.note(tabId: session.tabId) }) {
                    let updated = NoteSession(snapshot)
                    sessions[path] = updated
                    return updated
                }
            } catch {
                // Fall through and reopen the file below.
            }
        }
        let result: OpenFileResult
        do {
            result = try await FFIKernelQueue.run { [box] in
                try box.app.openFile(relativePath: path, kept: true)
            }
        } catch {
            throw mapError(error)
        }
        guard let note = result.note else {
            throw NouraStoreError.notFound
        }
        let session = NoteSession(note)
        sessions[path] = session
        return session
    }

    // MARK: - Profile and workspaces

    func profile() async -> UserProfile {
        UserProfile(displayName: "")
    }

    func workspaces() async -> [WorkspaceSummary] {
        let current = await refreshedSnapshot()
        var summaries: [WorkspaceSummary] = []
        if let currentWorkspace = current?.workspace {
            summaries.append(workspaceSummary(currentWorkspace))
        }
        for recent in current?.recents ?? [] where !summaries.contains(where: { $0.id == recent.workspaceId }) {
            summaries.append(
                WorkspaceSummary(
                    id: recent.workspaceId,
                    name: recent.name,
                    detail: recent.path.hasPrefix(documentsPath) ? "On this iPhone" : recent.path,
                    kind: .local
                )
            )
        }
        return summaries
    }

    private func workspaceSummary(_ workspace: WorkspaceSnapshot) -> WorkspaceSummary {
        WorkspaceSummary(
            id: workspace.id,
            name: workspace.name,
            detail: workspace.root.hasPrefix(documentsPath) ? "On this iPhone" : workspace.root,
            kind: .local
        )
    }

    func currentWorkspace() async -> WorkspaceSummary {
        let current = await refreshedSnapshot()
        guard let workspace = current?.workspace else {
            return WorkspaceSummary(id: "", name: "No workspace", detail: "Choose a workspace", kind: .local)
        }
        return workspaceSummary(workspace)
    }

    func selectWorkspace(id: String) async throws {
        let current = await refreshedSnapshot()
        if current?.workspace?.id == id { return }
        do {
            if current?.recents.contains(where: { $0.workspaceId == id }) == true {
                let opened: AppSnapshot = try await FFIKernelQueue.run { [box] in
                    try box.app.openRecent(workspaceId: id)
                }
                snapshot = opened
            } else {
                let opened: AppSnapshot = try await FFIKernelQueue.run { [box] in
                    try box.app.openWorkspace(folderPath: id)
                }
                snapshot = opened
            }
            sessions.removeAll()
        } catch {
            throw mapError(error)
        }
    }

    func createWorkspace(name: String) async throws -> WorkspaceSummary {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        // The shell asks for a name; the kernel takes a folder path. Create the
        // folder inside the app's Documents container. A document picker can
        // replace this when workspaces move outside the sandbox.
        let folderName = trimmed.replacingOccurrences(of: "/", with: "-")
        let folderURL = URL(fileURLWithPath: documentsPath).appendingPathComponent(folderName, isDirectory: true)
        try FileManager.default.createDirectory(at: folderURL, withIntermediateDirectories: true)
        do {
            let opened: AppSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.createWorkspace(folderPath: folderURL.path)
            }
            snapshot = opened
            guard let workspace = opened.workspace else {
                throw NouraStoreError.kernel("The workspace didn't open.")
            }
            return workspaceSummary(workspace)
        } catch {
            throw mapError(error)
        }
    }

    // MARK: - Inbox and files

    func inbox() async -> InboxState {
        guard let inbox = try? await FFIKernelQueue.run({ [box] in box.app.inbox() }) else {
            return InboxState(needsAttention: [], recent: [])
        }
        let attention: [InboxItem] = inbox.needsAttention.enumerated().map { index, item in
            let link = item.links.first { $0.action == .open }
            return InboxItem(
                id: "attention-\(index)",
                kind: .note,
                title: link?.label ?? item.message,
                detail: link == nil ? "" : item.message,
                symbol: link == nil ? "exclamationmark.circle" : "link",
                noteID: link?.relativePath,
                taskID: nil,
                projectName: nil
            )
        }
        let recent: [FileNode] = inbox.recent.map { note in
            FileNode(
                id: note.relativePath,
                parentID: parentPath(of: note.relativePath),
                title: note.title,
                kind: .note,
                modifiedAt: nil,
                byteSize: nil
            )
        }
        return InboxState(needsAttention: attention, recent: recent)
    }

    func fileTree() async -> [FileNode] {
        // The kernel tree lists visible rows and starts with every folder
        // closed. The SwiftUI browser navigates folders itself, so expand all
        // folders once here and map the complete tree.
        guard let tree = try? await FFIKernelQueue.run({ [box] () throws -> FileTreeSnapshot in
            var tree = box.app.fileTree()
            var passes = 0
            while passes < 200,
                  let index = tree.rows.firstIndex(where: { $0.kind == .folder && $0.expanded == false }) {
                _ = try box.app.activateTreeRow(rowIndex: UInt32(index), kept: false)
                tree = box.app.fileTree()
                passes += 1
            }
            return tree
        }) else {
            return []
        }
        return mapTree(tree)
    }

    func fileData(id: String) async -> Data? {
        // Attachments open through the kernel viewer tab today. Reading raw
        // bytes into the SwiftUI viewer waits for a file-bytes command on
        // mobile-ffi; `openFile(relativePath:kept:)` opens the system viewer.
        nil
    }

    func note(id: String) async -> NoteDocument? {
        do {
            let session = try await openSession(for: id)
            return NoteDocument(
                id: session.relativePath,
                title: displayTitle(session.title),
                body: session.text,
                createdAt: Date(),
                modifiedAt: Date(),
                tags: []
            )
        } catch {
            return nil
        }
    }

    func saveNote(id: String, body: String) async throws {
        let path = resolvedPath(for: id)
        let session = try await openSession(for: path)
        do {
            let saved: NoteSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.saveNote(tabId: session.tabId, text: body, expectedRevision: session.revision)
            }
            sessions[path] = NoteSession(saved)
        } catch {
            throw mapError(error)
        }
    }

    /// The kernel refuses a title that already exists in the folder. Match the
    /// demo store by picking "Title 2", "Title 3", and so on.
    private func uniqueTitle(_ base: String, parentID: String?, kind: FileKind) async -> String {
        let siblings = await fileTree().filter { $0.parentID == parentID && $0.kind == kind }
        let taken = Set(siblings.map { $0.title.lowercased() })
        if !taken.contains(base.lowercased()) { return base }
        var suffix = 2
        while taken.contains("\(base.lowercased()) \(suffix)") {
            suffix += 1
        }
        return "\(base) \(suffix)"
    }

    func createNote(parentID: String?, title: String, body: String) async throws -> NoteDocument {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let unique = await uniqueTitle(trimmed, parentID: parentID, kind: .note)
        do {
            let details: NoteDetails = try await FFIKernelQueue.run { [box] in
                try box.app.createNamedNote(folder: parentID ?? "", title: unique, body: body)
            }
            return NoteDocument(
                id: details.relativePath,
                title: details.title,
                body: details.body,
                createdAt: Date(),
                modifiedAt: Date(),
                tags: []
            )
        } catch {
            throw mapError(error)
        }
    }

    func createFolder(parentID: String?, name: String) async throws -> FileNode {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let unique = await uniqueTitle(trimmed, parentID: parentID, kind: .folder)
        let before = await fileTree()
        do {
            let tree: FileTreeSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.createFolder(folder: parentID, name: unique)
            }
            let rows = mapTree(tree)
            let beforeIDs = Set(before.map(\.id))
            let created = rows.first { $0.parentID == parentID && !beforeIDs.contains($0.id) && $0.kind == .folder }
            return created ?? FileNode(
                id: parentID.map { "\($0)/\(unique)" } ?? unique,
                parentID: parentID,
                title: unique,
                kind: .folder,
                modifiedAt: nil,
                byteSize: nil
            )
        } catch {
            throw mapError(error)
        }
    }

    func renameFile(id: String, to newTitle: String) async throws {
        let trimmed = newTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let oldPath = resolvedPath(for: id)
        // Rename selects the row in the kernel tree, so every folder must be
        // open for rows inside folders to be selectable.
        _ = await fileTree()
        do {
            let tree: FileTreeSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.renameItem(relativePath: oldPath, name: trimmed)
            }
            // A renamed tab keeps its tab ID. Move the session to the row the
            // kernel now reports under the same parent with the new name, and
            // keep the old path as an alias for an editor that is still open.
            let oldParent = parentPath(of: oldPath)
            let oldName = oldPath.split(separator: "/").last.map(String.init) ?? oldPath
            let ext = (oldName as NSString).pathExtension
            let newName = ext.isEmpty ? trimmed : "\(trimmed).\(ext)"
            let fallbackPath = oldParent.map { "\($0)/\(newName)" } ?? newName
            let newPath = renamedPath(in: tree, parent: oldParent, title: trimmed, excluding: oldPath) ?? fallbackPath
            if let session = sessions.removeValue(forKey: oldPath) {
                var moved = session
                moved.relativePath = newPath
                moved.title = trimmed
                sessions[newPath] = moved
            }
            if newPath != oldPath {
                aliases[oldPath] = newPath
                aliases[id] = newPath
            }
        } catch {
            throw mapError(error)
        }
    }

    private func renamedPath(in tree: FileTreeSnapshot, parent: String?, title: String, excluding oldPath: String) -> String? {
        let candidates = tree.rows.filter { row in
            row.relativePath != oldPath && parentPath(of: row.relativePath) == parent
        }
        let lower = title.lowercased()
        return candidates.first { row in
            let name = row.name.lowercased()
            return name == lower || name == lower + ".md"
        }?.relativePath
    }

    func moveFile(id: String, toParent parentID: String?) async throws {
        let oldPath = resolvedPath(for: id)
        _ = await fileTree()
        do {
            _ = try await FFIKernelQueue.run { [box] in
                try box.app.moveItem(relativePath: oldPath, folder: parentID ?? "")
            }
            // Moving keeps the file name, and the kernel refuses collisions,
            // so the new path follows from the destination folder.
            let oldName = oldPath.split(separator: "/").last.map(String.init) ?? oldPath
            let newPath = parentID.map { "\($0)/\(oldName)" } ?? oldName
            if let session = sessions.removeValue(forKey: oldPath) {
                var moved = session
                moved.relativePath = newPath
                sessions[newPath] = moved
            }
            if newPath != oldPath {
                aliases[oldPath] = newPath
                aliases[id] = newPath
            }
        } catch {
            throw mapError(error)
        }
    }

    func deleteFile(id: String) async throws {
        let path = resolvedPath(for: id)
        do {
            // The shell already confirmed the delete with the person, so the
            // kernel applies it in one step.
            _ = try await FFIKernelQueue.run { [box] () throws -> DeleteOutcome in
                try box.app.deleteItem(relativePath: path, confirmed: true)
            }
            sessions = sessions.filter { $0.key != path && !$0.key.hasPrefix(path + "/") }
            aliases = aliases.filter { $0.key != id && $0.value != path && !$0.value.hasPrefix(path + "/") }
        } catch {
            throw mapError(error)
        }
    }

    func backlinks(to noteID: String) async -> [FileNode] {
        // Backlinks come from the kernel's link index once mobile-ffi exposes
        // that query; the demo store computes them from note bodies.
        []
    }

    // MARK: - Search

    func search(query: String) async -> [SearchGroup] {
        let raw = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty else { return [] }

        var groups: [SearchGroup] = []
        var quickPaths: Set<String> = []

        // Quick Open ranks file names, matching the kernel's Quick Open.
        if let quick = try? await FFIKernelQueue.run({ [box] in
            try box.app.quickOpen(query: raw, limit: 20)
        }), !quick.isEmpty {
            let results: [SearchResult] = quick.map { match in
                quickPaths.insert(match.relativePath)
                // Quick Open names already drop the .md suffix.
                let lowerPath = match.relativePath.lowercased()
                let isNote = lowerPath.hasSuffix(".md") || lowerPath.hasSuffix(".markdown")
                return SearchResult(
                    id: "quick-\(match.relativePath)",
                    kind: isNote ? .note : .attachment,
                    title: match.name,
                    detail: match.folder.isEmpty ? "Workspace" : match.folder,
                    snippet: nil,
                    targetID: match.relativePath
                )
            }
            groups.append(SearchGroup(id: "quick", title: "Notes", results: results))
        }

        // Full-text search through the kernel's SQLite FTS index.
        let request = SearchRequest(
            text: raw,
            objectType: nil,
            folder: nil,
            tag: nil,
            limit: 40,
            offset: nil
        )
        if let results = try? await FFIKernelQueue.run({ [box] in
            try box.app.search(request: request)
        }) {
            let hits = results.hits.filter { !quickPaths.contains($0.relativePath) }.map { hit in
                let lowerPath = hit.relativePath.lowercased()
                let kind: SearchResultKind
                if hit.objectType == "folder" {
                    kind = .folder
                } else if lowerPath.hasSuffix(".md") || lowerPath.hasSuffix(".markdown") || hit.objectType != nil {
                    kind = .note
                } else {
                    kind = .attachment
                }
                return SearchResult(
                    id: "hit-\(hit.relativePath)",
                    kind: kind,
                    title: hit.title,
                    detail: hit.folder.isEmpty ? "Workspace" : hit.folder,
                    snippet: hit.snippet.isEmpty ? nil : hit.snippet,
                    targetID: hit.relativePath
                )
            }
            if !hits.isEmpty {
                groups.append(SearchGroup(id: "content", title: "In notes", results: hits))
            }
        }
        return groups
    }

    // MARK: - Plugins

    func plugins() async -> [PluginInfo] {
        let catalog: [PluginInfo] = [
            PluginInfo(id: "tasks", name: "Tasks", summary: "Tasks with due dates, projects, and links to notes.", symbol: "checklist", platforms: [.desktop, .mobile], availability: .available, tint: "green"),
            PluginInfo(id: "projects", name: "Projects", summary: "Projects that gather tasks and notes in one place.", symbol: "square.stack.3d.up", platforms: [.desktop, .mobile], availability: .available, tint: "indigo"),
            PluginInfo(id: "calendar", name: "Calendar", summary: "Events beside your daily notes.", symbol: "calendar", platforms: [.desktop, .mobile], availability: .available, tint: "orange"),
            PluginInfo(id: "ai", name: "AI", summary: "Chat with Orbs about your workspace.", symbol: "sparkles", platforms: [.desktop, .mobile], availability: .available, tint: "lavender"),
            PluginInfo(id: "dictation", name: "Dictation", summary: "Voice typing into any app on your Mac.", symbol: "mic", platforms: [.desktop], availability: .desktopOnly, tint: "teal"),
            PluginInfo(id: "transcription", name: "Transcription", summary: "Record meetings into notes, summaries, and tasks.", symbol: "waveform", platforms: [.desktop], availability: .desktopOnly, tint: "amber")
        ]
        let shipped: [ShippedPluginSnapshot]
        if let fetched = try? await FFIKernelQueue.run({ [box] in box.app.shippedPlugins() }) {
            shipped = fetched
        } else {
            shipped = []
        }
        // Platform support and availability come from the shipped manifests and
        // the mobile spec, not from whether a plugin is enabled in this
        // workspace. The shipped list supplies display names and catches plugins
        // not listed in the catalog above.
        var merged = catalog.map { plugin -> PluginInfo in
            var updated = plugin
            if let match = shipped.first(where: { $0.id == plugin.id }) {
                updated.name = match.name
            }
            return updated
        }
        for match in shipped where !merged.contains(where: { $0.id == match.id }) {
            merged.append(
                PluginInfo(
                    id: match.id,
                    name: match.name,
                    summary: "",
                    symbol: "puzzlepiece.extension",
                    platforms: [.mobile],
                    availability: .available,
                    tint: "indigo"
                )
            )
        }
        return merged
    }

    // Plugin pages (Tasks, Projects, Calendar) are driven by plugin views.
    // mobile-ffi exposes plugin rows today; once the Phase 4 view tree bridge
    // lands, these read the tasks/projects/calendar events from the plugin and
    // send actions through MobileApp.actOnPlugin(id:action:).

    func tasks() async -> [TaskItem] {
        []
    }

    func toggleTask(id: String) async throws {
        throw NouraStoreError.notSupported("Tasks connect with the plugin view bridge.")
    }

    func addTask(title: String, due: Date?, projectID: String?) async throws -> TaskItem {
        throw NouraStoreError.notSupported("Tasks connect with the plugin view bridge.")
    }

    func deleteTask(id: String) async throws {
        throw NouraStoreError.notSupported("Tasks connect with the plugin view bridge.")
    }

    func projects() async -> [ProjectItem] {
        []
    }

    func addProject(name: String, summary: String, due: Date?) async throws -> ProjectItem {
        throw NouraStoreError.notSupported("Projects connect with the plugin view bridge.")
    }

    func deleteProject(id: String) async throws {
        throw NouraStoreError.notSupported("Projects connect with the plugin view bridge.")
    }

    func calendarEvents() async -> [CalendarEvent] {
        []
    }

    func addEvent(title: String, start: Date, end: Date) async throws -> CalendarEvent {
        throw NouraStoreError.notSupported("Calendar connects with the plugin view bridge.")
    }

    func deleteEvent(id: String) async throws {
        throw NouraStoreError.notSupported("Calendar connects with the plugin view bridge.")
    }

    // MARK: - AI threads (Orbs)

    private func orbsSnapshot() async -> OrbsSnapshot? {
        try? await FFIKernelQueue.run { [box] in
            box.app.orbs()
        }
    }

    private func parseDate(_ value: String?) -> Date {
        guard let value else { return Date() }
        return ISO8601DateFormatter().date(from: value) ?? Date()
    }

    func threads() async -> [ChatThread] {
        guard let orbs = await orbsSnapshot(), orbs.available else { return [] }
        return orbs.threads.map { thread in
            ChatThread(id: thread.id, title: thread.title, updatedAt: parseDate(thread.updatedAt))
        }
    }

    func messages(threadID: String) async -> [ChatMessage] {
        guard let orbs = await orbsSnapshot(), orbs.available else { return [] }
        return orbs.messages
            .filter { $0.threadId == threadID }
            .map { message in
                ChatMessage(
                    id: message.id,
                    role: message.author.lowercased() == "user" ? .user : .assistant,
                    text: message.text,
                    createdAt: parseDate(message.createdAt)
                )
            }
    }

    func createThread(title: String) async throws -> ChatThread {
        let reason = await orbsSnapshot()?.reason
        throw NouraStoreError.notSupported(reason ?? "Orbs arrive with the mobile AI service.")
    }

    func sendMessage(threadID: String, text: String) async throws -> ChatMessage {
        let reason = await orbsSnapshot()?.reason
        throw NouraStoreError.notSupported(reason ?? "Orbs arrive with the mobile AI service.")
    }

    // MARK: - Sync and maintenance

    func syncStatus() async -> SyncStatus {
        guard let current = await refreshedSnapshot() else { return .localOnly }
        switch current.settings.sync.phase {
        case .on:
            return .synced(parseDate(current.settings.sync.lastSuccess))
        case .paused, .unreachable, .accountLost:
            return .offline
        case .unavailable, .off, .notConnected:
            return .localOnly
        }
    }

    func resetDemo() async {
        // A kernel-backed store has no demo data to reset.
    }

    // MARK: - Account and Sync v2

    func accountState() async -> AccountState {
        guard let snapshot = try? await FFIKernelQueue.run({ [box] in box.app.accountSnapshot() }) else {
            return AccountState()
        }
        let state = Self.mapAccount(snapshot)
        if case .signingIn = state.phase {
        } else {
            AuthSessionPresenter.shared.cancel()
        }
        return state
    }

    func performAccount(_ command: AccountCommand) async {
        let action = Self.ffiAccountAction(command)
        _ = try? await FFIKernelQueue.run { [box] in
            try box.app.accountAction(action: action)
            return ()
        }
    }

    func openAuthPage(server: String) async {
        let trimmed = server.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: trimmed), let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https" else {
            return
        }
        let devicePage = url.appendingPathComponent("device")
        _ = try? await FFIKernelQueue.run { [box] in
            try box.app.openUrl(url: devicePage.absoluteString)
        }
    }

    func syncState() async -> SyncState {
        guard let snapshot = try? await FFIKernelQueue.run({ [box] in box.app.syncSnapshot() }) else {
            return SyncState()
        }
        return Self.mapSync(snapshot)
    }

    func performSync(_ command: SyncCommand) async {
        let action = Self.ffiSyncAction(command)
        _ = try? await FFIKernelQueue.run { [box] in
            try box.app.syncAction(action: action)
            return ()
        }
    }

    func backgroundRefresh() async {
        _ = try? await FFIKernelQueue.run { [box] in
            box.app.backgroundRefresh()
        }
    }

    func flushForBackground() async {
        _ = try? await FFIKernelQueue.run { [box] in
            try box.app.flush()
        }
    }

    // MARK: - Live text collaboration

    func liveNoteLocalEdit(id: String, from old: String, to new: String) async {
        guard old != new else { return }
        let path = resolvedPath(for: id)
        guard let session = try? await openSession(for: path) else { return }
        let doc = liveDocs[path]
        let splice = Self.minimalSplice(from: old, to: new)
        do {
            if let doc, let splice {
                _ = try await FFIKernelQueue.run { [box, doc] in
                    doc.edit(
                        start: UInt32(splice.start),
                        removed: UInt32(splice.removed),
                        inserted: splice.inserted
                    )
                    return try box.app.editNote(tabId: session.tabId, text: new)
                }
            } else {
                _ = try await FFIKernelQueue.run { [box] in
                    try box.app.editNote(tabId: session.tabId, text: new)
                }
            }
            if var updated = sessions[path] {
                updated.text = new
                sessions[path] = updated
            }
        } catch {
            // The debounced save remains the fallback when the live document
            // can't take this edit.
        }
    }

    func liveNotePoll(id: String, shown: String, selection: NSRange?, typing: Bool) async -> LiveNoteUpdate {
        let path = resolvedPath(for: id)
        guard let session = try? await openSession(for: path) else { return LiveNoteUpdate() }
        let tabId = session.tabId
        if liveDocs[path] == nil {
            let opened: MobileTextDocument? = try? await FFIKernelQueue.run { [box] in
                try box.app.takeNoteDocument(tabId: tabId, shown: shown)
            }
            if let opened {
                liveDocs[path] = opened
            }
        }
        guard let doc = liveDocs[path] else { return LiveNoteUpdate() }
        do {
            let outcome: (Bool, [LiveTextSplice], [LiveCursorView], String?) = try await FFIKernelQueue.run { [box, doc] in
                if box.app.takeNoteLeft(tabId: tabId) {
                    return (false, [], [], nil)
                }
                let splices = doc.poll().map {
                    LiveTextSplice(start: Int($0.start), removed: Int($0.removed), inserted: $0.inserted)
                }
                var updatedText: String?
                if !splices.isEmpty {
                    let updated = Self.applySplices(splices, to: shown)
                    updatedText = updated
                    _ = try? box.app.editNote(tabId: tabId, text: updated)
                }
                if let selection {
                    let length = (shown as NSString).length
                    let start = max(0, min(length, selection.location))
                    let end = max(start, min(length, selection.location + selection.length))
                    try? box.app.setNoteSelection(
                        tabId: tabId,
                        anchor: UInt32(start),
                        head: UInt32(end),
                        typing: typing
                    )
                }
                let cursors = (try? box.app.noteCursors(tabId: tabId))?.map { cursor in
                    LiveCursorView(
                        device: cursor.device,
                        color: Int(cursor.color),
                        active: cursor.active,
                        ranges: cursor.selections.map {
                            LiveCursorRange(anchor: Int($0.anchor), head: Int($0.head))
                        }
                    )
                } ?? []
                return (true, splices, cursors, updatedText)
            }
            let (live, splices, cursors, updatedText) = outcome
            if !live {
                liveDocs.removeValue(forKey: path)
                let document = await note(id: path)
                return LiveNoteUpdate(splices: [], isLive: false, left: true, cursors: [], text: document?.body)
            }
            if let updatedText, var updated = sessions[path] {
                updated.text = updatedText
                sessions[path] = updated
            }
            return LiveNoteUpdate(splices: splices, isLive: true, left: false, cursors: cursors, text: updatedText)
        } catch {
            return LiveNoteUpdate()
        }
    }

    func liveNoteClosed(id: String) async {
        let path = resolvedPath(for: id)
        liveDocs.removeValue(forKey: path)
    }

    // MARK: - FFI mapping

    private static func minimalSplice(from old: String, to new: String) -> LiveTextSplice? {
        let a = Array(old.utf16)
        let b = Array(new.utf16)
        var prefix = 0
        while prefix < a.count && prefix < b.count && a[prefix] == b[prefix] {
            prefix += 1
        }
        var suffix = 0
        while suffix < a.count - prefix && suffix < b.count - prefix
            && a[a.count - 1 - suffix] == b[b.count - 1 - suffix] {
            suffix += 1
        }
        let removed = a.count - prefix - suffix
        let insertedUnits = b[prefix..<(b.count - suffix)]
        let inserted = String(decoding: insertedUnits, as: UTF16.self)
        if removed == 0 && inserted.isEmpty { return nil }
        return LiveTextSplice(start: prefix, removed: removed, inserted: inserted)
    }

    private static func applySplices(_ splices: [LiveTextSplice], to text: String) -> String {
        let mutable = NSMutableString(string: text)
        for splice in splices {
            let location = max(0, min(mutable.length, splice.start))
            let length = max(0, min(splice.removed, mutable.length - location))
            mutable.replaceCharacters(in: NSRange(location: location, length: length), with: splice.inserted)
        }
        return mutable as String
    }

    private static func ffiAccountAction(_ command: AccountCommand) -> AccountAction {
        switch command {
        case .setServer(let server): return .setServer(server: server)
        case .signIn: return .signIn
        case .cancelSignIn: return .cancelSignIn
        case .retry: return .retry
        case .confirmCode: return .confirmCode
        case .approve(let index): return .approve(index: UInt32(max(0, index)))
        case .confirmApproval: return .confirmApproval
        case .cancelApproval: return .cancelApproval
        case .remove(let device): return .remove(device: device)
        case .toggleKeep(let device): return .toggleKeep(device: device)
        case .confirmRemove: return .confirmRemove
        case .cancelRemove: return .cancelRemove
        case .endSessions(let device): return .endSessions(device: device)
        case .dismissKit: return .dismissKit
        case .confirmRecovery: return .confirmRecovery
        case .openInvitation(let link): return .openInvitation(link: link)
        case .acceptInvitation: return .acceptInvitation
        case .confirmInvitationCode: return .confirmInvitationCode
        case .cancelInvitation: return .cancelInvitation
        case .download(let workspace, let folder): return .download(workspace: workspace, folder: folder)
        case .downloadInvited(let folder): return .downloadInvited(folder: folder)
        case .cancelDownload: return .cancelDownload
        case .checkChainAgain(let account): return .checkChainAgain(account: account)
        case .startReset: return .startReset
        case .confirmReset(let code): return .confirmReset(code: code)
        case .confirmResetWait(let index): return .confirmResetWait(index: UInt32(max(0, index)))
        case .setUpAfterReset(let index): return .setUpAfterReset(index: UInt32(max(0, index)))
        case .acceptReset(let index): return .acceptReset(index: UInt32(max(0, index)))
        case .confirmAcceptReset: return .confirmAcceptReset
        case .cancelAcceptReset: return .cancelAcceptReset
        case .signOut: return .signOut
        case .confirmSignOut: return .confirmSignOut
        case .cancelSignOut: return .cancelSignOut
        case .upgrade: return .upgrade
        case .manageBilling: return .manageBilling
        case .keepSynced(let workspace): return .keepSynced(workspace: workspace)
        }
    }

    private static func ffiSyncAction(_ command: SyncCommand) -> SyncAction {
        switch command {
        case .turnOn: return .turnOn
        case .downloadHere(let workspace): return .downloadHere(workspace: workspace)
        case .turnOff: return .turnOff
        case .pause: return .pause
        case .resume: return .resume
        case .choose(let rid, let device, let counter):
            return .choose(rid: rid, device: device, counter: counter)
        case .keepLastGood(let rid): return .keepLastGood(rid: rid)
        case .keepHeld(let rid, let choice):
            let mapped: HeldChoiceKind
            switch choice {
            case .keepLive: mapped = .keepLive
            case .keepMine: mapped = .keepMine
            case .keepBoth: mapped = .keepBoth
            }
            return .keepHeld(rid: rid, choice: mapped)
        case .confirmFolder(let folder): return .confirmFolder(folder: folder)
        case .restoreMarker(let domain): return .restoreMarker(domain: domain)
        case .restoreArchived(let index): return .restoreArchived(index: UInt32(max(0, index)))
        case .discardArchived(let index): return .discardArchived(index: UInt32(max(0, index)))
        case .confirmDeletedAway(let path): return .confirmDeletedAway(path: path)
        case .keepDeletedAway(let path): return .keepDeletedAway(path: path)
        case .connect: return .connect
        case .dismissRestore: return .dismissRestore
        case .resetDevices: return .resetDevices
        case .setUpAgain: return .setUpAgain
        }
    }

    private static func mapAccount(_ snapshot: AccountSnapshot) -> AccountState {
        var state = AccountState()
        state.server = snapshot.server
        state.serverProblem = snapshot.serverProblem
        state.busy = snapshot.busy
        state.problem = snapshot.problem
        state.canRetry = snapshot.canRetry
        state.reconnecting = snapshot.reconnecting
        if let invitation = snapshot.invitation {
            state.invitation = AccountInvitationView(
                workspace: invitation.workspace,
                inviter: invitation.inviter,
                role: invitation.role,
                stage: invitation.stage,
                fingerprint: invitation.fingerprint,
                code: invitation.code,
                confirmed: invitation.confirmed,
                downloading: invitation.downloading
            )
        }
        switch snapshot.phase {
        case .signedOut:
            state.phase = .signedOut
        case .signingIn(let userCode):
            state.phase = .signingIn(userCode: userCode)
        case .waitingForApproval(let fingerprint, let code, let confirmed):
            state.phase = .waitingForApproval(fingerprint: fingerprint, code: code, confirmed: confirmed)
        case .recovering(let view):
            state.phase = .recovering(AccountRecoveryView(
                changes: view.changes,
                members: view.members,
                unverified: view.unverified,
                devices: view.devices.map(\.label)
            ))
        case .signedIn(let view):
            state.phase = .signedIn(mapSignedIn(view))
        case .resetCode:
            state.phase = .resetCode
        case .kitLost:
            state.phase = .kitLost
        case .chainStopped:
            state.phase = .chainStopped
        case .removed(let by):
            state.phase = .removed(by: by)
        case .retired(let fingerprint):
            state.phase = .retired(fingerprint: fingerprint)
        }
        return state
    }

    private static func mapSignedIn(_ view: AccountSignedInSnapshot) -> AccountSignedInView {
        AccountSignedInView(
            devices: view.devices.map {
                AccountDeviceView(
                    device: $0.device,
                    fingerprint: $0.fingerprint,
                    title: $0.title,
                    how: $0.how,
                    thisDevice: $0.thisDevice,
                    recovery: $0.recovery,
                    removed: $0.removed
                )
            },
            alerts: view.alerts.map {
                AccountAlertView(text: $0.text, endSessions: $0.endSessions, checkAgain: $0.checkAgain)
            },
            workspaces: view.workspaces.map {
                AccountWorkspaceView(workspace: $0.workspace, name: $0.name, folder: $0.folder)
            },
            requests: view.requests.map {
                AccountRequestView(device: $0.device, label: $0.label, fingerprint: $0.fingerprint)
            },
            approval: view.approval.map {
                AccountApprovalView(
                    device: $0.device,
                    label: $0.label,
                    fingerprint: $0.fingerprint,
                    code: $0.code
                )
            },
            removal: view.removal.map { removal in
                AccountRemovalView(
                    target: removal.target,
                    label: removal.label,
                    withIt: removal.withIt.map {
                        AccountRemovalChoiceView(
                            device: $0.device,
                            label: $0.label,
                            keepable: $0.keepable,
                            keep: $0.keep
                        )
                    }
                )
            },
            signOut: view.signOut.map { AccountSignOutView(lastDevice: $0.lastDevice) },
            kit: view.kit.map { AccountKitView(path: $0.path, secret: $0.secret) },
            offerKit: view.offerKit,
            plan: view.plan.map {
                AccountPlanView(name: $0.name, usage: $0.usage, pastDue: $0.pastDue, paid: $0.paid)
            },
            resetFingerprint: view.resetFingerprint,
            resetWaits: view.resetWaits.map {
                AccountResetWaitView(
                    workspace: $0.workspace,
                    code: $0.code,
                    confirmed: $0.confirmed,
                    setUpAgain: $0.setUpAgain
                )
            },
            resetRequests: view.resetRequests.map {
                AccountRequestView(device: $0.device, label: $0.label, fingerprint: $0.fingerprint)
            },
            resetApproval: view.resetApproval.map {
                AccountApprovalView(
                    device: $0.device,
                    label: $0.label,
                    fingerprint: $0.fingerprint,
                    code: $0.code
                )
            },
            addedMembers: view.addedMembers,
            removedChanges: view.removedChanges
        )
    }

    private static func mapSync(_ snapshot: SyncSnapshot) -> SyncState {
        var state = SyncState()
        switch snapshot.phase {
        case .unavailable: state.phase = .unavailable
        case .off: state.phase = .off
        case .on: state.phase = .on
        case .paused: state.phase = .paused
        case .unreachable: state.phase = .unreachable
        case .notConnected: state.phase = .notConnected
        case .accountLost: state.phase = .accountLost
        }
        state.pending = Int(snapshot.pending)
        state.conflicts = snapshot.conflicts.map { conflict in
            SyncConflictView(
                rid: conflict.rid,
                path: conflict.path,
                branches: conflict.branches.map {
                    SyncConflictBranchView(
                        label: $0.label,
                        device: $0.device,
                        counter: $0.counter
                    )
                }
            )
        }
        state.stoppedNotes = snapshot.stoppedNotes.map {
            SyncStoppedNoteView(rid: $0.rid, path: $0.path, outside: $0.outside)
        }
        state.textReviews = snapshot.textReviews
        state.held = snapshot.held.map { SyncHeldView(rid: $0.rid, path: $0.path) }
        state.heldRoots = snapshot.heldRoots.map {
            SyncHeldRootView(folder: $0.folder, files: $0.files, people: Int($0.people), restore: $0.restore)
        }
        state.archived = snapshot.archived.map {
            SyncArchivedView(index: Int($0.index), path: $0.path)
        }
        state.unreadable = snapshot.unreadable
        state.removalHold = snapshot.removalHold
        state.removalOverLimit = snapshot.removalOverLimit
        state.ended = snapshot.ended
        state.skipped = snapshot.skipped
        state.attention = snapshot.attention
        state.usage = snapshot.usage
        state.overQuota = snapshot.overQuota
        state.overPlan = snapshot.overPlan
        state.waitingForSpace = Int(snapshot.waitingForSpace)
        state.deletedAway = snapshot.deletedAway
        state.restore = snapshot.restore.map {
            SyncRestoreView(
                line: $0.line,
                resetDevices: $0.resetDevices,
                setUpAgain: $0.setUpAgain,
                writtenAgain: $0.writtenAgain,
                toReview: $0.toReview
            )
        }
        state.canSetUpAgain = snapshot.canSetUpAgain
        state.onAccount = snapshot.onAccount.map {
            SyncWorkspaceOptionView(workspace: $0.workspace, name: $0.name)
        }
        state.lastError = snapshot.lastError
        state.lastSuccess = snapshot.lastSuccess
        state.busy = snapshot.busy
        return state
    }

    #if DEBUG
    /// Test hook: attempts a save with a stale revision so tests can verify
    /// that the kernel reports a revision conflict and the adapter maps it.
    func debugAttemptStaleSave(noteID: String, body: String) async throws {
        let session = try await openSession(for: noteID)
        do {
            _ = try await FFIKernelQueue.run { [box] in
                try box.app.saveNote(
                    tabId: session.tabId,
                    text: body,
                    expectedRevision: session.revision + "-stale"
                )
            }
        } catch {
            throw mapError(error)
        }
    }
    #endif
}

#endif

// MARK: - Store selection

enum StoreFactory {
    /// Synchronous store used by previews and tests that do not launch a kernel.
    @MainActor
    static func make() -> any NouraStore {
        DemoNouraStore()
    }

    /// Launches the Rust kernel when the bridge is linked. The demo workspace
    /// is the fallback only when the kernel can't start.
    @MainActor
    static func makeAsync() async -> any NouraStore {
        #if MOBILE_FFI_ENABLED
        do {
            return try await FFINouraStore.launch()
        } catch {
            NSLog("Noura: mobile-ffi launch failed, using the demo workspace: \(error.localizedDescription)")
        }
        #endif
        return DemoNouraStore()
    }
}
