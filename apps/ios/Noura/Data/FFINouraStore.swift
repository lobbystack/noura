import Foundation
import UIKit

// The adapter over crates/mobile-ffi: it keeps the kernel's blocking calls on
// a serial background queue and maps its snapshots into `Models.swift`.
// `scripts/build-ios-ffi.sh` and `scripts/sync-mobile-ffi.sh` build the kernel
// and set MOBILE_FFI_ENABLED.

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
        let url = URL(fileURLWithPath: path)
        DispatchQueue.main.async {
            DocumentPresenter.shared.open(url: url)
        }
    }

    func shareFile(path: String) {
        let url = URL(fileURLWithPath: path)
        DispatchQueue.main.async {
            DocumentPresenter.shared.share(url: url)
        }
    }
}

@MainActor
private final class DocumentPresenter: NSObject, UIDocumentInteractionControllerDelegate {
    static let shared = DocumentPresenter()
    private var controller: UIDocumentInteractionController?

    func open(url: URL) {
        guard FileManager.default.fileExists(atPath: url.path),
              let top = topViewController() else {
            return
        }
        let interaction = UIDocumentInteractionController(url: url)
        interaction.delegate = self
        self.controller = interaction
        if !interaction.presentPreview(animated: true) {
            if let popover = interaction.presentOpenInMenu(from: top.view.bounds, in: top.view, animated: true) ? nil : url {
                share(url: popover)
            }
        }
    }

    func share(url: URL) {
        guard FileManager.default.fileExists(atPath: url.path),
              let top = topViewController() else {
            return
        }
        let activity = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        if let popover = activity.popoverPresentationController {
            popover.sourceView = top.view
            popover.sourceRect = CGRect(x: top.view.bounds.midX, y: top.view.bounds.midY, width: 0, height: 0)
            popover.permittedArrowDirections = []
        }
        top.present(activity, animated: true)
    }

    nonisolated func documentInteractionControllerViewControllerForPreview(_ controller: UIDocumentInteractionController) -> UIViewController {
        MainActor.assumeIsolated {
            topViewController() ?? UIViewController()
        }
    }

    nonisolated func documentInteractionControllerDidEndPreview(_ controller: UIDocumentInteractionController) {
        MainActor.assumeIsolated {
            self.controller = nil
        }
    }

    private func topViewController() -> UIViewController? {
        let scene = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .first(where: { $0.activationState == .foregroundActive })
            ?? UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first
        var root = scene?.windows.first(where: \.isKeyWindow)?.rootViewController
            ?? scene?.windows.first?.rootViewController
        while let presented = root?.presentedViewController {
            root = presented
        }
        return root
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

    /// It runs where its caller does, so calls reach the queue in the order
    /// they were made.
    static func run<T>(isolation: isolated (any Actor)? = #isolation, _ work: @escaping () throws -> T) async throws -> T {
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
    var activeWorkspaceRootPath: String? {
        snapshot?.workspace?.root
    }

    var diagnosticLogURL: URL? {
        let url = URL(fileURLWithPath: appDataPath)
            .appendingPathComponent("logs", isDirectory: true)
            .appendingPathComponent("noura.log")
        return FileManager.default.fileExists(atPath: url.path) ? url : nil
    }

    /// Called on the main actor when the kernel reports a change.
    var onChange: (() -> Void)?

    private let box: KernelBox
    private let documentsPath: String
    private let appDataPath: String
    private let folders: WorkspaceFolders
    private var snapshot: AppSnapshot?
    private var listenerID: UInt64?

    /// Open note editors keyed by the app's note ID (the workspace-relative path).
    private struct NoteSession {
        var tabId: UInt64
        var relativePath: String
        var revision: String
        var text: String
        var title: String
        var saveProblem: String?

        init(_ note: NoteSnapshot) {
            self.tabId = note.tabId
            self.relativePath = note.relativePath
            self.revision = note.revision
            self.text = note.text
            self.title = note.name
            self.saveProblem = note.saveProblem
        }
    }

    private var sessions: [String: NoteSession] = [:]
    /// Text-mode note documents on the collaboration sandbox, by tab, which a
    /// rename or a move keeps.
    private var liveDocs: [UInt64: MobileTextDocument] = [:]
    /// Maps a note ID the shell still holds (for example an editor opened
    /// before a rename or move) to the note's current relative path.
    private var aliases: [String: String] = [:]

    private init(app: MobileApp, documentsPath: String, appDataPath: String) {
        self.box = KernelBox(app)
        self.documentsPath = documentsPath
        self.appDataPath = appDataPath
        self.folders = WorkspaceFolders(
            documents: URL(fileURLWithPath: documentsPath, isDirectory: true),
            appData: URL(fileURLWithPath: appDataPath, isDirectory: true)
        )
    }

    /// Launches the kernel, opens the first workspace and starts the plugins.
    static func launch(documentsURL: URL, appDataURL: URL) async throws -> FFINouraStore {
        let store = try await boot(documentsURL: documentsURL, appDataURL: appDataURL)
        try await store.prepare()
        return store
    }

    /// Launches the kernel. The last workspace starts reopening in the
    /// background; `prepare` waits for it.
    static func boot(documentsURL: URL, appDataURL: URL) async throws -> FFINouraStore {
        try FileManager.default.createDirectory(at: appDataURL, withIntermediateDirectories: true)
        let (tablet, deviceName) = await MainActor.run {
            (UIDevice.current.userInterfaceIdiom == .pad, UIDevice.current.name)
        }
        let config = MobileConfig(
            appDataPath: appDataURL.path,
            documentsPath: documentsURL.path,
            platform: .ios,
            locale: Locale.current.identifier,
            timeZone: TimeZone.current.identifier,
            tablet: tablet,
            deviceName: deviceName
        )
        let platform = FFIPlatformBridge()
        let notifications = FFINotificationBridge()
        let folders = WorkspaceFolders(documents: documentsURL, appData: appDataURL)
        let app = try await FFIKernelQueue.run {
            Self.follow(folders.open(), appDataPath: appDataURL.path)
            relocateWorkspaces(appDataPath: appDataURL.path, documentsPath: documentsURL.path)
            let launched = try MobileApp.launch(config: config, platform: platform)
            launched.setNotificationBridge(bridge: notifications)
            return launched
        }
        return FFINouraStore(app: app, documentsPath: documentsURL.path, appDataPath: appDataURL.path)
    }

    nonisolated private static func follow(_ moves: [WorkspaceFolders.Move], appDataPath: String) {
        guard !moves.isEmpty else { return }
        moveWorkspaces(appDataPath: appDataPath, moved: moves.map { MovedFolder(from: $0.from, to: $0.to) })
    }

    /// Whether the open workspace's folder is still where it was. Without one
    /// open, there is nothing to miss.
    func isWorkspaceFolderThere() async -> Bool {
        await read("workspace-folder") { [box] in box.app.isWorkspaceThere() } ?? true
    }

    /// Follows the folder of the open workspace to its new place, or throws a
    /// `StartupFailure` when nobody knows where it is.
    private func findWorkspaceFolder() async throws {
        guard await !isWorkspaceFolderThere(), let lost = snapshot?.workspace else { return }
        let (folders, appDataPath) = (folders, appDataPath)
        let place = await read("folders") {
            let moves = folders.open()
            Self.follow(moves, appDataPath: appDataPath)
            return moves.first { $0.from == lost.root }?.to
        }
        guard let place = place ?? nil else { throw await startupFailure() }
        do {
            snapshot = try await FFIKernelQueue.run { [box] in try box.app.openWorkspace(folderPath: place) }
            forgetNotes()
        } catch {
            throw await startupFailure()
        }
    }

    /// Waits for the last workspace, or makes the first one when this device
    /// never had any, then starts the plugins. Throws a `StartupFailure` when
    /// there is no workspace to show. `retrying` opens the last workspace
    /// again after a failure.
    func prepare(retrying: Bool = false) async throws {
        if snapshot?.workspace != nil {
            try await findWorkspaceFolder()
            return try await startPlugins()
        }
        let (folders, appDataPath) = (folders, appDataPath)
        do {
            snapshot = try await FFIKernelQueue.run { [box] in
                if retrying { Self.follow(folders.open(), appDataPath: appDataPath) }
                _ = try box.app.waitForReady(timeoutMs: 30_000)
                let first = box.app.snapshot()
                guard retrying, first.workspace == nil, !first.recents.isEmpty else { return first }
                return try box.app.tryAgain()
            }
        } catch {
            snapshot = await read("startup") { [box] in box.app.snapshot() }
            throw await startupFailure(tooSlow: true)
        }
        if snapshot?.workspace == nil {
            guard snapshot?.recents.isEmpty != false else {
                throw await startupFailure()
            }
            try await openFirstWorkspace()
        }
        try await startPlugins()
    }

    /// No workspace was ever opened here, or the recent list is gone. Opens
    /// the one workspace in Documents, or makes "Noura" when there is none.
    private func openFirstWorkspace() async throws {
        let documentsPath = documentsPath
        let found = await read("documents") { try workspacesInDocuments(documentsPath: documentsPath) }
        guard let found, found.count < 2 else {
            throw await startupFailure()
        }
        let folder = URL(fileURLWithPath: documentsPath).appendingPathComponent(found.first ?? "Noura", isDirectory: true)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            snapshot = try await FFIKernelQueue.run { [box] in
                try box.app.openWorkspace(folderPath: folder.path)
            }
        } catch {
            throw StartupFailure(
                message: L10n.format("Noura couldn't open “%@”.", folder.lastPathComponent),
                choices: await startupChoices(),
                canCreate: true
            )
        }
    }

    private func startupFailure(tooSlow: Bool = false) async -> StartupFailure {
        let choices = await startupChoices()
        guard let last = snapshot?.recents.first else {
            return StartupFailure(
                message: choices.isEmpty
                    ? L10n.tr("Noura couldn't read its folder on this device.")
                    : L10n.tr("Noura doesn't know which workspace you used last."),
                choices: choices,
                canCreate: !choices.isEmpty
            )
        }
        let message: String
        let isGone = !FileManager.default.fileExists(atPath: last.path)
        if tooSlow {
            message = L10n.format("“%@” took too long to open.", last.name)
        } else if isGone {
            message = L10n.format("Noura couldn't find “%@” on this device.", last.name)
        } else {
            message = L10n.format("Noura couldn't open “%@”.", last.name)
        }
        return StartupFailure(
            message: message,
            choices: choices.filter { $0.id != last.workspaceId },
            canCreate: true,
            canChooseAgain: isGone || folders.isChosen(last.path)
        )
    }

    /// Every other workspace this device knows: the recent ones, then the
    /// ones in Documents that aren't in that list, such as a renamed folder.
    private func startupChoices() async -> [StartupChoice] {
        let documentsPath = documentsPath
        let recents = snapshot?.recents ?? []
        let listed = Set(recents.map { URL(fileURLWithPath: $0.path).standardizedFileURL.path })
        let found = await read("documents") { try workspacesInDocuments(documentsPath: documentsPath) } ?? []
        return recents
            .filter { FileManager.default.fileExists(atPath: $0.path) }
            .map { StartupChoice(id: $0.workspaceId, name: $0.name) }
            + found.compactMap { name in
                let path = URL(fileURLWithPath: documentsPath).appendingPathComponent(name).standardizedFileURL.path
                return listed.contains(path) ? nil : StartupChoice(id: path, name: name)
            }
    }

    /// Installs the plugins bundled with the app, approving their declared
    /// capabilities, and listens for the kernel's changes. The kernel starts
    /// the ones this workspace enables.
    private func startPlugins() async throws {
        if listenerID == nil {
            let listener = FFIChangeListener { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.onChange?()
                }
            }
            listenerID = try await FFIKernelQueue.run { [box] in
                box.app.subscribe(listener: listener)
            }
        }
        if let plugins = Bundle.main.url(forResource: "KernelPlugins", withExtension: nil) {
            _ = await read("shipped-plugins") { [box] in
                box.app.setShippedPlugins(folderPath: plugins.path)
            }
            // The enabled plugins draw their first pages on their workers.
            for _ in 0..<30 {
                let pages = await read("plugin-pages") { [box] in box.app.pluginPages() }
                if let pages, !pages.isEmpty { break }
                try? await Task.sleep(nanoseconds: 50_000_000)
            }
        } else {
            logAppProblem(code: "bundled-plugins-missing")
        }
        _ = await refreshedSnapshot()
    }

    /// The problems already in the diagnostic log, so a screen that polls
    /// doesn't fill it.
    private var loggedReads: Set<String> = []

    /// Reads from the kernel. A read that fails goes to the diagnostic log
    /// under `code` and answers `nil`.
    private func read<T>(_ code: String, _ work: @escaping () throws -> T?) async -> T? {
        do {
            return try await FFIKernelQueue.run(work)
        } catch {
            if loggedReads.insert(code).inserted {
                logAppProblem(code: "read-\(code)")
            }
            return nil
        }
    }

    /// Runs an action whose failure the person must see.
    private func act<T>(_ work: @escaping () throws -> T) async throws -> T {
        do {
            return try await FFIKernelQueue.run(work)
        } catch {
            throw mapError(error)
        }
    }

    /// The last message shown for a call that failed, so the notice the
    /// kernel leaves for the same failure isn't shown again.
    private var lastErrorMessage: String?

    func takeNotice() async -> KernelNotice? {
        guard let notice = snapshot?.notice, notice.kind == .problem else { return nil }
        snapshot?.notice = nil
        _ = await read("notice") { [box] in
            // iOS may end the app before the person answers.
            if notice.copy != nil { box.app.keepNoticeText() }
            box.app.dismissNotice()
        }
        let message = readable(notice.message)
        defer { lastErrorMessage = nil }
        let copy = notice.copy.map { KernelNotice.Copy(label: $0.label, text: $0.text) }
        // Text you typed always comes back, whatever was shown before.
        if copy == nil, message == lastErrorMessage { return nil }
        return KernelNotice(title: readable(notice.title), message: message, copy: copy)
    }

    func forgetUnsaved(_ text: String) async {
        _ = await read("unsaved-text") { [box] in box.app.forgetUnsaved(text: text) }
    }

    /// A kernel message without the app container's path, which says nothing
    /// to the person holding the phone.
    private func readable(_ message: String) -> String {
        Self.words(message.replacingOccurrences(of: documentsPath + "/", with: ""))
    }

    /// Text the kernel wrote, in the person's language and about this device.
    private static func words(_ text: String) -> String {
        messageHere(text: text, language: L10n.current.resolvedCode)
    }

    // MARK: - Helpers

    private func refreshedSnapshot() async -> AppSnapshot? {
        if let next = await read("refreshed-snapshot", { [box] in box.app.snapshot() }) {
            snapshot = next
            return next
        }
        return snapshot
    }

    private func mapError(_ error: Error) -> Error {
        let mapped = mappedError(error)
        lastErrorMessage = mapped.localizedDescription
        return mapped
    }

    private func mappedError(_ error: Error) -> Error {
        guard let ffiError = error as? MobileError else {
            return error
        }
        switch ffiError {
        case .Core(let code, let message):
            if code == "revision_conflict" {
                return NouraStoreError.conflict(L10n.tr("This note changed somewhere else since you opened it."))
            }
            return NouraStoreError.kernel(readable(message))
        case .InvalidInput(let message):
            return message.lowercased().contains("name") ? NouraStoreError.invalidName : NouraStoreError.kernel(readable(message))
        case .NotReady(let message), .Timeout(let message), .Unsupported(let message):
            return NouraStoreError.kernel(readable(message))
        }
    }

    private func displayTitle(_ name: String) -> String {
        if name.lowercased().hasSuffix(".md") {
            return String(name.dropLast(3))
        }
        return name
    }

    private func fileTitle(_ relativePath: String) -> String {
        let name = (relativePath as NSString).lastPathComponent
        return name.lowercased().hasSuffix(".md") ? String(name.dropLast(3)) : name
    }

    /// `message` with each file by its name instead of its path.
    private func named(_ paths: [String], in message: String) -> String {
        paths.sorted { $0.count > $1.count }.reduce(message) { text, path in
            text.replacingOccurrences(of: " and " + path, with: " \(L10n.tr("and")) " + path)
                .replacingOccurrences(of: path, with: attentionName(path))
        }
    }

    /// A chat or an Orb goes by its folder's name, and any other file by its own.
    private func attentionName(_ path: String) -> String {
        let name = fileTitle(path)
        guard ["chat", "orb"].contains(name.lowercased()), let folder = parentPath(of: path) else { return name }
        return (folder as NSString).lastPathComponent
    }

    private func attentionFolder(_ path: String) -> String? {
        let folder = parentPath(of: path)
        guard let folder, ["chat", "orb"].contains(fileTitle(path).lowercased()) else { return folder }
        return parentPath(of: folder)
    }

    private func parentPath(of relativePath: String) -> String? {
        guard let slash = relativePath.lastIndex(of: "/") else { return nil }
        let parent = String(relativePath[..<slash])
        return parent.isEmpty ? nil : parent
    }

    private func fileKind(path: String, entry: EntryKind) -> FileKind {
        if entry == .folder { return .folder }
        let lower = path.lowercased()
        if lower.hasSuffix(".md") || lower.hasSuffix(".markdown") { return .note }
        if [".png", ".jpg", ".jpeg", ".heic", ".gif", ".webp", ".tif", ".tiff"].contains(where: lower.hasSuffix) {
            return .image
        }
        if lower.hasSuffix(".pdf") { return .pdf }
        return box.app.isPlainText(relativePath: path) ? .text : .other
    }

    private func mapTree(_ tree: FileTreeSnapshot) -> [FileNode] {
        // A path that a renamed file left names the file that took it since.
        for row in tree.rows { aliases[row.relativePath] = nil }
        return tree.rows.map { row in
            let kind = fileKind(path: row.relativePath, entry: row.kind)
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

    func currentPath(of id: String) -> String { resolvedPath(for: id) }

    private func resolvedPath(for id: String) -> String {
        aliases[id] ?? id
    }

    /// The session of the note at `id`. A rename can finish while the kernel
    /// answers, so a session counts only for the path the kernel gives it:
    /// another note can already have the old one.
    private func openSession(for id: String) async throws -> NoteSession {
        let path = resolvedPath(for: id)
        var moved: NoteSession?
        if let session = sessions[path] {
            let snapshot = try? await FFIKernelQueue.run { [box] in box.app.note(tabId: session.tabId) }
            if let snapshot {
                let updated = remember(snapshot)
                if updated.relativePath == path || updated.relativePath == aliases[path] { return updated }
                moved = updated
            }
            if sessions[path]?.tabId == session.tabId { sessions[path] = nil }
        }
        do {
            let result = try await FFIKernelQueue.run { [box] in
                try box.app.openFile(relativePath: path, kept: true)
            }
            guard let note = result.note else { throw NouraStoreError.notFound }
            return remember(note)
        } catch {
            // Nothing has the old path, so `id` still means the moved note.
            if let moved { return moved }
            throw mapError(error)
        }
    }

    /// Keeps a note's session under the path it has now.
    @discardableResult
    private func remember(_ note: NoteSnapshot) -> NoteSession {
        let session = NoteSession(note)
        sessions[session.relativePath] = session
        return session
    }

    /// Notes the text an open note holds, wherever it is by now.
    private func remember(text: String, tabId: UInt64) {
        guard let path = sessions.first(where: { $0.value.tabId == tabId })?.key else { return }
        sessions[path]?.text = text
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
                    detail: recent.path.hasPrefix(documentsPath) ? "On this device" : recent.path,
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
            detail: workspace.root.hasPrefix(documentsPath) ? "On this device" : workspace.root,
            kind: .local
        )
    }

    func currentWorkspace() async -> WorkspaceSummary {
        let current = await refreshedSnapshot()
        guard let workspace = current?.workspace else {
            return WorkspaceSummary(id: "", name: L10n.tr("No workspace"), detail: L10n.tr("Choose a workspace"), kind: .local)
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
            forgetNotes()
        } catch {
            throw mapError(error)
        }
    }

    private func forgetNotes() {
        sessions.removeAll()
        liveDocs.removeAll()
        aliases.removeAll()
    }

    func openFolder(_ folder: URL) async throws -> WorkspaceSummary {
        guard folders.isOnThisDevice(folder) else {
            let isPad = UIDevice.current.userInterfaceIdiom == .pad
            throw NouraStoreError.kernel(L10n.tr(isPad ? "Choose a folder on this iPad." : "Choose a folder on this iPhone."))
        }
        let isNew = !folders.isChosen(folder.path)
        do {
            try folders.keep(folder)
            let opened: AppSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.openChosenFolder(folderPath: folder.path)
            }
            snapshot = opened
            forgetNotes()
            guard let workspace = opened.workspace else {
                throw NouraStoreError.kernel(L10n.tr("The workspace didn't open."))
            }
            return workspaceSummary(workspace)
        } catch {
            if isNew { folders.forget(folder) }
            throw mapError(error)
        }
    }

    // MARK: - Inbox and files

    func inbox() async -> InboxState {
        guard let inbox = await read("inbox", { [box] in box.app.inbox() }) else {
            return InboxState(needsAttention: [], recent: [])
        }
        let attention: [InboxItem] = inbox.needsAttention.enumerated().map { index, item in
            let link = item.links.first { $0.action == .open }
            let paths = item.links.map(\.relativePath).filter { !$0.isEmpty }
            let folders = paths.compactMap { attentionFolder($0) }
            return InboxItem(
                id: "attention-\(index)",
                title: named(paths, in: readable(item.message)),
                detail: folders.enumerated().filter { folders.firstIndex(of: $1) == $0 }.map(\.element).joined(separator: ", "),
                symbol: link == nil ? "exclamationmark.circle" : "link",
                noteID: link?.relativePath,
                opensSyncSettings: item.links.contains { $0.action == .syncSettings }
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
        guard let tree = await read("file-tree", { [box] in box.app.wholeFileTree() }) else {
            return []
        }
        return mapTree(tree)
    }

    func fileData(id: String) async -> Data? {
        let path = resolvedPath(for: id)
        return await read("file-data") { [box] in
            try box.app.readAttachment(relativePath: path)
        }
    }

    func importAttachment(parentID: String?, name: String, data: Data) async throws -> FileNode {
        do {
            let tree: FileTreeSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.createAttachment(folder: parentID ?? "", name: name, data: data)
            }
            _ = await refreshedSnapshot()
            let relative = parentID.map { "\($0)/\(name)" } ?? name
            if let node = mapTree(tree).first(where: { $0.id == relative }) {
                return node
            }
            let lower = name.lowercased()
            let kind: FileKind
            if [".png", ".jpg", ".jpeg", ".heic", ".gif", ".webp", ".tif", ".tiff"].contains(where: lower.hasSuffix) {
                kind = .image
            } else if lower.hasSuffix(".pdf") {
                kind = .pdf
            } else {
                kind = .note
            }
            return FileNode(
                id: relative,
                parentID: parentID,
                title: name,
                kind: kind,
                modifiedAt: nil,
                byteSize: data.count
            )
        } catch {
            throw mapError(error)
        }
    }

    func noteLinks(id: String) async -> (any NoteLinkLookup)? {
        await read("note-links") { [box] in box.app.noteLinks(relativePath: id) } ?? nil
    }

    func note(id: String) async throws -> NoteDocument {
        let session = try await openSession(for: id)
        return NoteDocument(
            id: session.relativePath,
            title: displayTitle(session.title),
            body: session.text,
            createdAt: Date(),
            modifiedAt: Date(),
            tags: []
        )
    }

    func saveNote(id: String, body: String) async throws {
        let path = resolvedPath(for: id)
        let session = try await openSession(for: path)
        do {
            let saved: NoteSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.saveNote(tabId: session.tabId, text: body, expectedRevision: session.revision)
            }
            remember(saved)
        } catch {
            throw mapError(error)
        }
    }

    /// The kernel refuses a title that already exists in the folder, so pick
    /// "Title 2", "Title 3", and so on.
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
            aliases[details.relativePath] = nil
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
        // The kernel's link index has no mobile-ffi query yet.
        []
    }

    // MARK: - Search

    func search(query: String) async -> [SearchGroup] {
        let raw = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty else { return [] }

        var groups: [SearchGroup] = []
        var quickPaths: Set<String> = []

        // Quick Open ranks file names, matching the kernel's Quick Open.
        if let quick = await read("search", { [box] in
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
                    detail: match.folder.isEmpty ? L10n.tr("Workspace") : match.folder,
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
        if let results = await read("search", { [box] in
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
                    detail: hit.folder.isEmpty ? L10n.tr("Workspace") : hit.folder,
                    snippet: hit.snippet.isEmpty ? nil : hit.snippet,
                    targetID: hit.relativePath
                )
            }
            if !hits.isEmpty {
                groups.append(SearchGroup(id: "content", title: L10n.tr("In notes"), results: hits))
            }
        }
        return groups
    }

    func searchRecents(kind: SearchFilter, limit: Int) async -> [SearchResult] {
        let items: [UnifiedSearchItemSnapshot] = (await read("search-recents") { [box] in
            try box.app.searchRecents(limit: UInt32(max(1, limit)), kind: kind.ffiKind)
        }) ?? []
        return items.map(Self.mapUnifiedSearchItem)
    }

    func searchUnified(query: String, kind: SearchFilter, limit: Int) async -> [SearchResult] {
        let raw = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if raw.isEmpty {
            return await searchRecents(kind: kind, limit: limit)
        }
        let items: [UnifiedSearchItemSnapshot] = (await read("search-unified") { [box] in
            try box.app.searchUnified(query: raw, kind: kind.ffiKind, limit: UInt32(max(1, limit)))
        }) ?? []
        return items.map(Self.mapUnifiedSearchItem)
    }

    private static func mapUnifiedSearchItem(_ item: UnifiedSearchItemSnapshot) -> SearchResult {
        let kind = SearchResultKind(rawValue: item.kind) ?? .note
        return SearchResult(
            id: item.id,
            kind: kind,
            title: item.title,
            detail: item.detail,
            snippet: item.snippet,
            targetID: item.relativePath.isEmpty ? (item.objectId ?? item.id) : item.relativePath,
            objectID: item.objectId,
            updatedAt: parseISODate(item.updatedAt),
            color: item.color
        )
    }

    private static func parseISODate(_ value: String?) -> Date? {
        guard let value, !value.isEmpty else { return nil }
        let fractional = ISO8601DateFormatter()
        fractional.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let date = fractional.date(from: value) { return date }
        return ISO8601DateFormatter().date(from: value)
    }

    // MARK: - Plugins

    func plugins() async -> [PluginInfo] {
        let catalog: [PluginInfo] = [
            PluginInfo(id: "tasks", name: "Tasks", summary: "", symbol: "checklist", platforms: [.desktop, .mobile], availability: .available, tint: "green"),
            PluginInfo(id: "projects", name: "Projects", summary: "", symbol: "square.stack.3d.up", platforms: [.desktop, .mobile], availability: .available, tint: "indigo"),
            PluginInfo(id: "calendar", name: "Calendar", summary: "", symbol: "calendar", platforms: [.desktop, .mobile], availability: .available, tint: "orange"),
            PluginInfo(id: "chat", name: "Chat", summary: "", symbol: "bubble.left", platforms: [.desktop, .mobile], availability: .available, tint: "lavender"),
            PluginInfo(id: "orbs", name: "Orbs", summary: "", symbol: "circle", platforms: [.desktop, .mobile], availability: .available, tint: "lavender"),
            PluginInfo(id: "dictation", name: "Dictation", summary: "", symbol: "mic", platforms: [.desktop], availability: .desktopOnly, tint: "teal"),
            PluginInfo(id: "graph", name: "Graph", summary: "", symbol: "point.3.connected.trianglepath.dotted", platforms: [.desktop], availability: .desktopOnly, tint: "indigo"),
            PluginInfo(id: "transcription", name: "Transcription", summary: "", symbol: "waveform", platforms: [.desktop], availability: .desktopOnly, tint: "amber")
        ]
        let shipped: [ShippedPluginSnapshot] = (await read("plugins", { [box] in
            box.app.shippedPlugins()
        })) ?? []
        let rows: [PluginSnapshot] = (await read("plugins", { [box] in
            box.app.plugins()
        })) ?? []
        // Platform support and availability come from the shipped manifests and
        // the mobile spec, not from whether a plugin is enabled in this
        // workspace. The shipped and row lists supply display names, install
        // state and problems, and catch plugins not listed in the catalog above.
        var merged = catalog.map { plugin -> PluginInfo in
            var updated = plugin
            if let match = shipped.first(where: { $0.id == plugin.id }) {
                let platforms = Self.mapPlatforms(match.platforms)
                if !platforms.isEmpty {
                    updated.platforms = platforms
                    updated.availability = platforms.contains(.mobile) ? .available : .desktopOnly
                }
                updated.name = match.name
                updated.summary = match.line
                updated.installed = match.installed
                updated.enabled = match.enabled
                updated.running = match.running
            }
            if let row = rows.first(where: { $0.id == plugin.id }) {
                let platforms = Self.mapPlatforms(row.platforms)
                if !platforms.isEmpty {
                    updated.platforms = platforms
                    updated.availability = platforms.contains(.mobile) ? .available : .desktopOnly
                }
                updated.installed = row.installed
                updated.enabled = row.enabled
                updated.running = row.running
                updated.failed = row.failed
                updated.problem = row.problem.map(readable)
            }
            return updated
        }
        for match in shipped where !merged.contains(where: { $0.id == match.id }) {
            let row = rows.first(where: { $0.id == match.id })
            let platforms = Self.mapPlatforms(row?.platforms ?? match.platforms)
            let availability: PluginAvailability = (platforms.isEmpty || platforms.contains(.mobile)) ? .available : .desktopOnly
            merged.append(
                PluginInfo(
                    id: match.id,
                    name: match.name,
                    summary: match.line,
                    symbol: "puzzlepiece.extension",
                    platforms: platforms,
                    availability: availability,
                    tint: "indigo",
                    installed: row?.installed ?? match.installed,
                    enabled: row?.enabled ?? match.enabled,
                    running: row?.running ?? match.running,
                    failed: row?.failed ?? false,
                    canRetry: row?.canRetry ?? true,
                    problem: row?.problem.map(readable)
                )
            )
        }
        for row in rows where !merged.contains(where: { $0.id == row.id }) {
            let platforms = Self.mapPlatforms(row.platforms)
            // The app bundles every plugin it can run, so any other one is here
            // because a synced workspace uses it. It's listed and left alone.
            merged.append(
                PluginInfo(
                    id: row.id,
                    name: row.name,
                    summary: "",
                    symbol: "puzzlepiece.extension",
                    platforms: platforms,
                    availability: row.shipped ? .available : .otherDevice,
                    tint: "indigo",
                    installed: row.installed,
                    enabled: row.enabled,
                    running: row.running,
                    failed: row.failed,
                    canRetry: row.canRetry,
                    problem: row.problem.map(readable)
                )
            )
        }
        return merged
    }

    private static func mapPlatforms(_ platforms: [PluginPlatformSnapshot]) -> [PluginPlatform] {
        platforms.map { platform in
            switch platform {
            case .desktop: return .desktop
            case .mobile: return .mobile
            case .web: return .web
            }
        }
    }

    // MARK: - Language

    func languageChoice() async -> AppLanguage {
        let choice: LanguageChoice = (await read("language-choice") { [box] in
            box.app.languageChoice()
        }) ?? .system
        switch choice {
        case .system: return .system
        case .en: return .en
        case .fr: return .fr
        case .es: return .es
        }
    }

    func setLanguage(_ choice: AppLanguage) async -> String {
        let ffi: LanguageChoice
        switch choice {
        case .system: ffi = .system
        case .en: ffi = .en
        case .fr: ffi = .fr
        case .es: ffi = .es
        }
        return (await read("set-language") { [box] in
            box.app.setLanguage(choice: ffi)
        }) ?? choice.resolvedCode
    }

    // MARK: - AI threads (Orbs)

    private func orbsSnapshot() async -> OrbsSnapshot? {
        await read("orbs-snapshot") { [box] in
            box.app.orbs()
        }
    }

    private func parseDate(_ value: String?) -> Date {
        guard let value else { return Date() }
        return ISO8601DateFormatter().date(from: value) ?? Date()
    }

    // MARK: - AI Chat (live BYOK plain chats)

    func threads() async -> [ChatThread] {
        let rows: [ChatThreadSnapshot] = (await read("threads") { [box] in
            try box.app.chatThreads()
        }) ?? []
        return rows.map { row in
            ChatThread(id: row.id, title: row.title, updatedAt: parseDate(row.updatedAt))
        }
    }

    func messages(threadID: String) async -> [ChatMessage] {
        let rows: [ChatMessageSnapshot] = (await read("messages") { [box] in
            try box.app.chatMessages(chatId: threadID)
        }) ?? []
        return rows.map { row in
            ChatMessage(
                id: row.id,
                role: row.role == "user" ? .user : .assistant,
                text: row.text,
                createdAt: parseDate(row.createdAt)
            )
        }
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

    // MARK: - Account and Sync v2

    func accountState() async -> AccountState {
        guard let snapshot = await read("account-state", { [box] in box.app.accountSnapshot() }) else {
            return AccountState()
        }
        let state = Self.mapAccount(snapshot)
        if case .signingIn = state.phase {
        } else {
            AuthSessionPresenter.shared.cancel()
        }
        return state
    }

    func performAccount(_ command: AccountCommand) async throws {
        let action = Self.ffiAccountAction(command)
        try await act { [box] in try box.app.accountAction(action: action) }
    }

    func deleteAccount() async throws {
        try await act { [box] in box.app.deleteAccount() }
    }

    func openAuthPage(server: String) async throws {
        let trimmed = server.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: trimmed), let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https" else {
            return
        }
        let devicePage = url.appendingPathComponent("device")
        try await act { [box] in try box.app.openUrl(url: devicePage.absoluteString) }
    }

    func syncState() async -> SyncState {
        guard let snapshot = await read("sync-state", { [box] in box.app.syncSnapshot() }) else {
            return SyncState()
        }
        return Self.mapSync(snapshot)
    }

    func performSync(_ command: SyncCommand) async throws {
        let action = Self.ffiSyncAction(command)
        try await act { [box] in try box.app.syncAction(action: action) }
    }

    func backgroundRefresh() async {
        _ = await read("background-refresh") { [box] in
            box.app.backgroundRefresh()
        }
    }

    func updateDeviceName(_ name: String?) async {
        _ = await read("update-device-name") { [box] in
            box.app.updateDeviceName(name: name)
        }
    }

    func notificationActed(key: String, action: String?) async {
        _ = await read("notification-acted") { [box] in
            box.app.notificationActed(key: key, action: action)
        }
    }

    func flushForBackground() async throws {
        try await act { [box] in try box.app.flush() }
    }

    func saveTyping() -> TypingSave {
        let save = box.app.saveTyping()
        return TypingSave { save.onDisk() }
    }

    /// Runs on the main thread as iOS ends Noura; it waits for work already on
    /// the kernel's queue, so the last edits are in before the save is asked.
    func flushForTermination() {
        let box = box
        FFIKernelQueue.queue.sync {
            _ = try? box.app.flush()
        }
    }

    // MARK: - Live text collaboration

    func liveNoteLocalEdit(id: String, from old: String, to new: String) async throws {
        guard old != new else { return }
        let path = resolvedPath(for: id)
        let splice = Self.minimalSplice(from: old, to: new)
        if let session = sessions[path] {
            let tabId = session.tabId
            let doc = liveDocs[tabId]
            try await act { [box] in
                if let doc, let splice {
                    doc.edit(
                        start: UInt32(splice.start),
                        removed: UInt32(splice.removed),
                        inserted: splice.inserted
                    )
                }
                _ = try box.app.editNote(tabId: tabId, text: new)
            }
            remember(text: new, tabId: tabId)
            return
        }
        let session = try await openSession(for: path)
        let doc = liveDocs[session.tabId]
        try await act { [box] in
            if let doc, let splice {
                doc.edit(
                    start: UInt32(splice.start),
                    removed: UInt32(splice.removed),
                    inserted: splice.inserted
                )
            }
            _ = try box.app.editNote(tabId: session.tabId, text: new)
        }
        remember(text: new, tabId: session.tabId)
    }

    /// Put one edit on the kernel's queue at once, without waiting for the
    /// main actor, so a save asked for right after a letter can't overtake it.
    func sendLiveNoteEdit(id: String, from old: String, to new: String, failed: @escaping @MainActor () -> Void) {
        guard old != new else { return }
        let path = resolvedPath(for: id)
        let splice = Self.minimalSplice(from: old, to: new)
        let box = box
        if let session = sessions[path] {
            let tabId = session.tabId
            let doc = liveDocs[tabId]
            FFIKernelQueue.queue.async {
                var refused = false
                if let doc, let splice {
                    doc.edit(
                        start: UInt32(splice.start),
                        removed: UInt32(splice.removed),
                        inserted: splice.inserted
                    )
                }
                do {
                    _ = try box.app.editNote(tabId: tabId, text: new)
                } catch {
                    refused = true
                }
                Task { @MainActor in
                    if refused {
                        failed()
                    } else {
                        self.remember(text: new, tabId: tabId)
                    }
                }
            }
            return
        }
        // The note's session isn't known yet: open it and send the edit in
        // one step, so the queue keeps the typed order.
        FFIKernelQueue.queue.async {
            var opened: NoteSnapshot?
            var refused = false
            do {
                let result = try box.app.openFile(relativePath: path, kept: true)
                guard let note = result.note else { throw NouraStoreError.notFound }
                opened = note
                _ = try box.app.editNote(tabId: note.tabId, text: new)
            } catch {
                refused = true
            }
            Task { @MainActor in
                if let opened {
                    self.remember(opened)
                }
                if refused {
                    failed()
                }
            }
        }
    }

    func liveNotePoll(id: String, shown: String, selection: NSRange?, typing: Bool) async -> LiveNoteUpdate {
        let path = resolvedPath(for: id)
        guard let session = try? await openSession(for: path) else { return LiveNoteUpdate() }
        let tabId = session.tabId
        if liveDocs[tabId] == nil {
            let opened: MobileTextDocument? = await read("live-note-poll") { [box] in
                try box.app.takeNoteDocument(tabId: tabId, shown: shown)
            }
            if let opened {
                liveDocs[tabId] = opened
            }
        }
        guard let doc = liveDocs[tabId] else { return LiveNoteUpdate() }
        do {
            let outcome: (Bool, [LiveTextSplice], [LiveCursorView], String?) = try await FFIKernelQueue.run { [box, doc] in
                if box.app.takeNoteLeft(tabId: tabId, document: doc, shown: shown) {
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
                liveDocs.removeValue(forKey: tabId)
                let document = try await note(id: path)
                return LiveNoteUpdate(splices: [], isLive: false, left: true, cursors: [], text: document.body)
            }
            if let updatedText { remember(text: updatedText, tabId: tabId) }
            return LiveNoteUpdate(splices: splices, isLive: true, left: false, cursors: cursors, text: updatedText, saveProblem: session.saveProblem)
        } catch {
            return LiveNoteUpdate()
        }
    }

    func liveNoteClosed(id: String) async {
        guard let session = sessions[resolvedPath(for: id)] else { return }
        liveDocs.removeValue(forKey: session.tabId)
    }

    // MARK: - Plugin views (Phase 4)

    func pluginPages() async -> [PluginPageInfo] {
        let pages: [PluginPageSnapshot] = (await read("plugin-pages") { [box] in
            box.app.pluginPages()
        }) ?? []
        return pages.map {
            PluginPageInfo(pageID: $0.pageId, title: $0.title, pluginID: $0.pluginId)
        }
    }

    func pluginSettingsPages() async -> [PluginSettingsPageInfo] {
        let pages: [PluginSettingsPageSnapshot] = (await read("plugin-settings-pages") { [box] in
            box.app.pluginSettingsPages()
        }) ?? []
        return pages.map {
            PluginSettingsPageInfo(sectionID: $0.sectionId, title: $0.title, pluginID: $0.pluginId)
        }
    }

    func pluginInboxSections() async -> [PluginInboxSectionView] {
        let sections: [PluginInboxSectionSnapshot] = (await read("plugin-inbox-sections") { [box] in
            box.app.pluginInboxSections()
        }) ?? []
        return sections.map {
            PluginInboxSectionView(
                pluginID: $0.pluginId,
                sectionID: $0.sectionId,
                title: $0.title,
                view: Self.mapPluginView($0.view)
            )
        }
    }

    func pluginView(place: PluginPlace) async -> PluginViewState {
        let snapshot: PluginViewSnapshot? = await read("plugin-view") { [box] in
            switch place {
            case .page(let pageID):
                return box.app.pluginPageView(pageId: pageID)
            case .sidebar(let pageID):
                return box.app.pluginSidebarView(pageId: pageID)
            case .settings(let sectionID):
                return box.app.pluginSettingsView(sectionId: sectionID)
            case .inbox(let pluginID, let sectionID):
                return box.app.pluginInboxSectionView(pluginId: pluginID, sectionId: sectionID)
            case .panel(let tabID):
                return box.app.pluginPanelView(tabId: tabID)
            }
        }
        guard let snapshot else {
            return .failed(L10n.tr("This plugin view isn't available."))
        }
        return Self.mapPluginView(snapshot)
    }

    func pluginRows(pageID: String, nodeID: String, start: Int, count: Int) async -> PluginRowsResult {
        guard let snapshot: PluginRowsSnapshot = await read("plugin-rows", { [box] in
            box.app.pluginRows(
                pageId: pageID,
                nodeId: nodeID,
                start: UInt32(max(0, start)),
                count: UInt32(max(0, count))
            )
        }) else {
            return PluginRowsResult(rows: [], error: L10n.tr("The rows couldn't load."))
        }
        return PluginRowsResult(
            rows: snapshot.rows.map { row in row.map(Self.mapPluginRow) },
            error: snapshot.error
        )
    }

    func sendPluginEvent(place: PluginPlace, event: PluginEvent) async throws {
        let mappedPlace = Self.ffiPluginPlace(place)
        let mappedEvent = Self.ffiPluginEvent(event)
        try await act { [box] in
            try box.app.sendPluginEvent(place: mappedPlace, event: mappedEvent, over: event.over)
        }
    }

    func setPluginEnabled(id: String, enabled: Bool) async throws {
        let done = try await act { [box] in
            try box.app.actOnPlugin(id: id, action: .setEnabled(enabled: enabled))
        }
        _ = await refreshedSnapshot()
        if !done {
            let reason = await takeNotice()
            throw NouraStoreError.kernel(reason?.reason ?? L10n.tr("Noura couldn't change this plugin."))
        }
    }

    func restartPlugin(id: String) async throws {
        let done = try await act { [box] in
            try box.app.actOnPlugin(id: id, action: .restart)
        }
        _ = await refreshedSnapshot()
        if !done {
            let reason = await takeNotice()
            throw NouraStoreError.kernel(reason?.reason ?? L10n.tr("Noura couldn't restart this plugin."))
        }
    }

    // MARK: - Orbs (Phase 4)

    func orbsHome() async -> OrbsHomeView? {
        guard let home: OrbsHomeSnapshot = await read("orbs-home", { [box] in
            try box.app.orbsHome()
        }) else {
            return nil
        }
        return OrbsHomeView(
            firstRun: home.firstRun,
            needsProvider: home.needsProvider,
            waiting: Int(home.waiting),
            places: home.places.map(Self.mapOrbPlace),
            running: home.running.map(Self.mapRunRow),
            done: home.done.map(Self.mapRunRow),
            scheduled: home.scheduled.map {
                OrbScheduleView(
                    orb: $0.orb,
                    words: $0.words,
                    next: $0.next,
                    nextDay: $0.nextDay,
                    paused: $0.paused,
                    trigger: $0.trigger
                )
            },
            suggested: home.suggested.map {
                OrbSuggestionView(id: $0.id, title: $0.title, reason: $0.reason)
            },
            suggestedMore: home.suggestedMore,
            suggestionProblem: home.suggestionProblem.map(Self.words),
            composerPlace: Self.mapOrbPlace(home.composerPlace)
        )
    }

    func orbsList() async -> [OrbSummaryView] {
        let orbs: [OrbSummarySnapshot] = (await read("orbs-list") { [box] in
            try box.app.orbsList()
        }) ?? []
        return orbs.map { orb in
            OrbSummaryView(
                id: orb.id,
                title: orb.title,
                revision: orb.revision,
                avatar: orb.avatar,
                color: orb.color,
                provider: orb.provider,
                model: orb.model,
                effort: orb.effort,
                state: orb.state,
                thread: orb.thread,
                tools: orb.tools,
                triggers: orb.triggers,
                problem: orb.problem.map(Self.words),
                lastMessagePreview: orb.lastMessagePreview,
                lastActivityAt: orb.lastActivityAt,
                activeRunStatus: orb.activeRunStatus,
                hasPendingApproval: orb.hasPendingApproval
            )
        }
    }

    func orbRuns(orbID: String, limit: Int?) async -> [OrbRunSummaryView] {
        let runs: [OrbRunSnapshot] = (await read("orb-runs") { [box] in
            try box.app.orbRuns(orbId: orbID, limit: limit.map { UInt32(max(0, $0)) })
        }) ?? []
        return runs.map { run in
            OrbRunSummaryView(
                id: run.id,
                orb: run.orb,
                thread: run.thread,
                title: run.title,
                startedBy: run.startedBy,
                trigger: run.trigger,
                status: run.status,
                statusLabel: run.statusLabel,
                started: run.started,
                finished: run.finished,
                duration: run.duration,
                place: run.place.map(Self.mapOrbPlace),
                changedFiles: Int(run.changedFiles),
                sources: Int(run.sources),
                toolCalls: Int(run.toolCalls),
                errorCode: run.errorCode,
                quiet: run.quiet
            )
        }
    }

    func runView(runID: String) async -> OrbRunViewState? {
        guard let view: RunViewSnapshot = await read("run-view", { [box] in
            try box.app.readRunView(runId: runID)
        }) else {
            return nil
        }
        return OrbRunViewState(
            row: Self.mapRunRow(view.row),
            thread: view.thread.map { item in
                switch item {
                case .message(let message):
                    return .message(Self.mapRunMessage(message))
                case .step(let step):
                    return .step(RunStepView(
                        id: step.id,
                        words: step.words,
                        icon: step.icon,
                        state: step.state,
                        input: step.input,
                        output: step.output,
                        note: step.note,
                        web: step.web
                    ))
                case .line(let text):
                    return .line(text)
                case .runCard(let row):
                    return .runCard(Self.mapRunRow(row))
                }
            },
            canStop: view.canStop,
            canContinue: view.canContinue,
            plan: view.plan.map { RunPlanItemView(text: $0.text, state: $0.state) },
            planPath: view.planPath,
            hasBrowser: view.hasBrowser,
            files: view.files.map {
                RunFileChangeView(object: $0.object, path: $0.path, kind: $0.kind)
            },
            sources: view.sources.map {
                RunSourceView(title: $0.title, url: $0.url, host: $0.host)
            },
            canUndo: view.canUndo,
            undone: view.undone,
            kept: view.kept
        )
    }

    func createOrb(title: String) async throws -> OrbSummaryView {
        try await createOrb(title: title, template: .blank)
    }

    func createOrb(title: String, template: OrbTemplateKindView) async throws -> OrbSummaryView {
        let ffiTemplate: OrbTemplateKind = template == .dailyBriefing ? .dailyBriefing : .blank
        do {
            let orb: OrbSummarySnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.createOrbWithTemplate(title: title, template: ffiTemplate)
            }
            return OrbSummaryView(
                id: orb.id,
                title: orb.title,
                revision: orb.revision,
                avatar: orb.avatar,
                color: orb.color,
                provider: orb.provider,
                model: orb.model,
                effort: orb.effort,
                state: orb.state,
                thread: orb.thread,
                tools: orb.tools,
                triggers: orb.triggers,
                problem: orb.problem.map(Self.words),
                lastMessagePreview: orb.lastMessagePreview,
                lastActivityAt: orb.lastActivityAt,
                activeRunStatus: orb.activeRunStatus,
                hasPendingApproval: orb.hasPendingApproval
            )
        } catch {
            throw mapError(error)
        }
    }

    func proposals() async -> [ProposalView] {
        let items: [ProposalSnapshot] = (await read("proposals") { [box] in
            box.app.proposals()
        }) ?? []
        return items.map {
            ProposalView(
                id: $0.id,
                runID: $0.runId,
                chatID: $0.chatId,
                path: $0.path,
                kind: $0.kind,
                diff: $0.diff,
                since: $0.since
            )
        }
    }

    func approveProposal(id: String) async throws -> ProposalView {
        do {
            let item: ProposalSnapshot = try await FFIKernelQueue.run { [box] in
                try box.app.approveProposal(id: id)
            }
            return ProposalView(
                id: item.id,
                runID: item.runId,
                chatID: item.chatId,
                path: item.path,
                kind: item.kind,
                diff: item.diff,
                since: item.since
            )
        } catch {
            throw mapError(error)
        }
    }

    func discardProposal(id: String) async throws {
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.discardProposal(id: id)
            }
        } catch {
            throw mapError(error)
        }
    }

    func undoRun(runID: String) async throws {
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.undoAiRun(runId: runID)
            }
        } catch {
            throw mapError(error)
        }
    }

    func reviewOrb(orbID: String) async throws {
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.reviewOrb(orbId: orbID)
            }
        } catch {
            throw mapError(error)
        }
    }

    func orbReview() async -> OrbReviewView? {
        guard let review: OrbReviewSnapshot = await read("orb-review", { [box] in
            box.app.orbReview()
        }) else {
            return nil
        }
        return OrbReviewView(
            orbID: review.orbId,
            title: review.title,
            avatar: review.avatar,
            color: review.color,
            because: review.because,
            changes: review.changes.map {
                OrbReviewChangeView(added: $0.added, words: $0.words)
            }
        )
    }

    func answerOrbReview(orbID: String, approve: Bool) async throws {
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.answerOrbReview(orbId: orbID, approve: approve)
            }
        } catch {
            throw mapError(error)
        }
    }

    func continueRun(runID: String) async throws {
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.continueAiRun(runId: runID)
            }
        } catch {
            throw mapError(error)
        }
    }

    func stopRun(runID: String) async throws {
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.stopAiRun(runId: runID)
            }
        } catch {
            throw mapError(error)
        }
    }

    func waitingToolApprovals() async -> [ToolApprovalView] {
        let items: [ToolApprovalSnapshot] = (await read("waiting-tool-approvals") { [box] in
            box.app.waitingToolApprovals()
        }) ?? []
        return items.map {
            ToolApprovalView(
                runID: $0.runId,
                chatID: $0.chatId,
                callID: $0.callId,
                title: $0.title,
                heading: $0.heading,
                orb: $0.orb,
                runTitle: $0.runTitle,
                pluginName: $0.pluginName,
                detailLines: $0.detailLines
            )
        }
    }

    func answerToolApproval(runID: String, callID: String, decision: ToolApprovalDecisionView) async throws {
        let ffiDecision: ToolApprovalDecision
        switch decision {
        case .once: ffiDecision = .once
        case .run: ffiDecision = .run
        case .deny: ffiDecision = .deny
        }
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.answerToolApproval(runId: runID, callId: callID, decision: ffiDecision)
            }
        } catch {
            throw mapError(error)
        }
    }

    func orbCapabilities(orbID: String) async -> OrbCapabilitiesView? {
        guard let caps: OrbCapabilitiesSnapshot = await read("orb-capabilities", { [box] in
            try box.app.orbCapabilities(orbId: orbID)
        }) else {
            return nil
        }
        return OrbCapabilitiesView(
            orbID: caps.orbId,
            isDefault: caps.default,
            runsOn: caps.runsOn.map {
                OrbCapabilityPlaceView(id: $0.id, name: $0.name, current: $0.current)
            },
            askBeforeChanges: caps.askBeforeChanges,
            fullAccess: caps.fullAccess,
            access: {
                switch caps.access {
                case .ask: return .ask
                case .auto: return .auto
                case .full: return .full
                }
            }()
        )
    }

    func chooseAccess(orbID: String, access: AccessLevelView) async throws {
        let level: AccessLevelSnapshot
        switch access {
        case .ask: level = .ask
        case .auto: level = .auto
        case .full: level = .full
        }
        try await act { [box] in try box.app.chooseAccess(orbId: orbID, access: level) }
    }

    func chooseRunsOn(orbID: String, placeID: String) async throws {
        try await act { [box] in try box.app.chooseRunsOn(orbId: orbID, placeId: placeID) }
    }

    func composerAttachesTo(pluginID: String, composer: String) async -> String? {
        await read("composer-attaches-to") { [box] in
            box.app.composerAttachesTo(pluginId: pluginID, composer: composer)
        }
    }

    func chatAttachments(pluginID: String, to: String) async -> [ChatAttachmentView] {
        let files: [ChatAttachmentSnapshot] = (await read("chat-attachments") { [box] in
            box.app.chatAttachments(pluginId: pluginID, to: to)
        }) ?? []
        return files.map { ChatAttachmentView(id: $0.id, name: $0.name, isImage: $0.isImage) }
    }

    func attachToChat(pluginID: String, to: String, name: String, data: Data) async throws {
        try await act { [box] in
            _ = try box.app.attachToChat(pluginId: pluginID, to: to, name: name, data: data)
        }
    }

    func removeChatAttachment(pluginID: String, id: String) async {
        _ = await read("remove-chat-attachment") { [box] in
            box.app.removeChatAttachment(pluginId: pluginID, id: id)
        }
    }

    func aiProviderChoices() async -> [AiProviderChoiceView] {
        let choices: [AiProviderChoiceSnapshot] = (await read("ai-provider-choices") { [box] in
            box.app.aiProviderChoices()
        }) ?? []
        return choices.map {
            AiProviderChoiceView(
                id: $0.id,
                name: $0.name,
                kind: $0.kind,
                defaultModel: $0.defaultModel,
                endpoint: $0.endpoint,
                featured: $0.featured,
                provider: $0.provider,
                connected: $0.connected,
                searchesItself: $0.searchesItself
            )
        }
    }

    func connectAiProvider(id: String, key: String) async throws {
        do {
            _ = try await FFIKernelQueue.run { [box] in
                try box.app.connectAiProvider(providerId: id, key: key)
            }
        } catch {
            throw mapError(error)
        }
    }

    func disconnectAiProvider(_ provider: String) async throws {
        do {
            try await FFIKernelQueue.run { [box] in
                try box.app.disconnectAiProvider(provider: provider)
            }
        } catch {
            throw mapError(error)
        }
    }

    func takeProviderRequest() async -> Bool {
        await read("take-provider-request") { [box] in box.app.takeProviderRequest() } ?? false
    }

    // MARK: - Members (Phase 4)

    func members() async -> MembersView? {
        guard let screen: MembersSnapshot = await read("members", { [box] in
            box.app.membersSnapshot()
        }) else {
            return nil
        }
        return MembersView(
            unavailable: screen.unavailable.map(Self.words),
            you: screen.you,
            members: screen.members.map {
                MemberSummaryView(
                    account: $0.account,
                    label: $0.label,
                    role: $0.role,
                    you: $0.you,
                    roles: $0.roles,
                    removable: $0.removable,
                    transferable: $0.transferable
                )
            },
            invitations: screen.invitations.map {
                MemberInvitationView(
                    invitation: $0.invitation,
                    label: $0.label,
                    role: $0.role,
                    status: $0.status,
                    sentHere: $0.sentHere,
                    returning: $0.returning
                )
            },
            requests: screen.requests.map {
                MemberRequestView(
                    commit: $0.commit,
                    label: $0.label,
                    fingerprint: $0.fingerprint,
                    returning: $0.returning
                )
            },
            approval: screen.approval.map {
                MemberApprovalView(
                    fingerprint: $0.fingerprint,
                    code: $0.code,
                    returning: $0.returning
                )
            },
            inviteRoles: screen.inviteRoles,
            mayLeave: screen.mayLeave,
            mayRestrict: screen.mayRestrict,
            folders: screen.folders.map {
                MemberFolderView(
                    domain: $0.domain,
                    label: $0.label,
                    grants: $0.grants.map {
                        MemberFolderGrantView(
                            account: $0.account,
                            label: $0.label,
                            removable: $0.removable,
                            mayHandOff: $0.mayHandOff
                        )
                    },
                    candidates: $0.candidates.map {
                        MemberFolderCandidateView(
                            account: $0.account,
                            label: $0.label,
                            returning: $0.returning
                        )
                    },
                    deletable: $0.deletable
                )
            },
            moves: screen.moves.map { MemberMoveView(rid: $0.rid, label: $0.label, shown: $0.shown) },
            held: screen.held.map { MemberHeldView(folder: $0.folder, label: $0.label, shown: $0.shown) },
            movedIn: screen.movedIn,
            copyLink: screen.copyLink,
            notice: screen.notice.map(Self.words),
            problem: screen.problem.map(Self.words),
            busy: screen.busy
        )
    }

    func performMembers(_ command: MembersCommand) async throws {
        let action = Self.ffiMembersAction(command)
        try await act { [box] in try box.app.membersAction(action: action) }
    }

    // MARK: - FFI mapping

    private static func mapPluginView(_ snapshot: PluginViewSnapshot) -> PluginViewState {
        if let root = snapshot.root {
            return .loaded(mapPluginNode(root))
        }
        return .failed(snapshot.error ?? L10n.tr("Can't show this plugin view"))
    }

    private static func mapPluginNode(_ node: PluginNodeSnapshot) -> PluginViewNode {
        let chip = node.chip.map {
            PluginChipView(icon: $0.icon, detail: $0.detail, marks: $0.marks)
        }
        return PluginViewNode(
            id: node.id,
            kind: mapPluginKind(node.kind),
            children: node.children.map(mapPluginNode),
            icon: node.icon,
            itemIcon: node.itemIcon,
            chip: chip,
            attachedPopover: node.attachedPopover,
            isAttachedPanel: node.isAttachedPanel,
            isPillStrip: node.isPillStrip
        )
    }

    private static func mapPluginKind(_ kind: PluginNodeKindSnapshot) -> PluginViewKind {
        switch kind {
        case .unsupported:
            return .unsupported
        case .panel(let label):
            return .panel(label: label)
        case .text(let text):
            return .text(text)
        case .markdown(let markdown):
            return .markdown(markdown)
        case .button(let label):
            return .button(label: label)
        case .list(let label, let reorder, let selected, let opensOnClick):
            return .list(label: label, reorder: reorder, selected: selected, opensOnClick: opensOnClick)
        case .item(let label, let detail, let checked, let warning, let color, let avatar, let statusLabel, let statusColor):
            return .item(
                label: label,
                detail: detail,
                checked: checked,
                warning: warning,
                color: color,
                avatar: avatar.map(mapPluginAvatar),
                statusLabel: statusLabel,
                statusColor: statusColor
            )
        case .virtualList(let label, let rows):
            return .virtualList(label: label, rows: Int(rows))
        case .table(let label, let columns):
            return .table(
                label: label,
                columns: columns.map {
                    PluginTableColumnView(id: $0.id, title: $0.title, sorted: $0.sorted)
                }
            )
        case .row(let cells):
            return .row(cells: cells)
        case .form(let label, let submit, let required):
            return .form(label: label, submit: submit, required: required)
        case .input(let label, let value, let choices):
            return .input(
                label: label,
                value: mapPluginInput(value),
                choices: choices.map { PluginChoiceView(id: $0.id, label: $0.label) }
            )
        case .nameField(let label, let value):
            return .nameField(label: label, value: value)
        case .menu(let label):
            return .menu(label: label)
        case .menuItem(let label, let enabled):
            return .menuItem(label: label, enabled: enabled)
        case .separator:
            return .separator
        case .board(let label):
            return .board(label: label)
        case .boardColumn(let label):
            return .boardColumn(label: label)
        case .card(let label, let detail):
            return .card(label: label, detail: detail)
        case .calendar(let label, let mode, let date):
            return .calendar(label: label, mode: mode, date: date)
        case .entry(let title, let start, let end, let color):
            return .entry(title: title, start: start, end: end, color: color)
        case .heading(let text, let level, let detail, let icon):
            return .heading(text: text, level: level, detail: detail, icon: icon)
        case .empty(let title, let detail, let icon):
            return .empty(title: title, detail: detail, icon: icon)
        case .split(let firstWidth):
            return .split(firstWidth: Int(firstWidth))
        case .sidePanel(let label, let width):
            return .sidePanel(label: label, width: Int(width))
        case .avatar(let avatar):
            return .avatar(mapPluginAvatar(avatar))
        case .pill(let label, let avatar, let open):
            return .pill(label: label, avatar: avatar.map(mapPluginAvatar), open: open)
        case .editable(let label, let value, let style, let focus, let icon):
            return .editable(label: label, value: value, style: style, focus: focus, icon: icon)
        case .datePicker(let label, let value):
            return .datePicker(label: label, value: value)
        case .picker(let label, let options, let chosen):
            return .picker(
                label: label,
                options: options.map {
                    PluginPickerOptionView(id: $0.id, label: $0.label, color: $0.color)
                },
                chosen: chosen
            )
        case .groupedPicker(let label, let search, let sections, let chosen):
            return .groupedPicker(
                label: label,
                search: search,
                sections: sections.map { section in
                    PluginGroupedPickerSectionView(
                        heading: section.heading,
                        options: section.options.map {
                            PluginGroupedPickerOptionView(id: $0.id, label: $0.label, detail: $0.detail)
                        }
                    )
                },
                chosen: chosen
            )
        case .conversation(let label):
            return .conversation(label: label)
        case .message(let author, let label, let text, let detail, let warning):
            return .message(author: author, label: label, text: text, detail: detail, warning: warning)
        case .activity(let title, let state):
            return .activity(title: title, state: state)
        case .composer(let label, let value, let send, let stop):
            return .composer(label: label, value: value, send: send, stop: stop)
        case .popover(let label, let anchor):
            return .popover(label: label, anchor: anchor)
        case .column(let width):
            return .column(width: Int(width))
        case .section(let title, let count, let open):
            return .section(title: title, count: count.map { Int($0) }, open: open)
        case .linkRow(let title, let subtitle, let state, let chip, let detail):
            return .linkRow(title: title, subtitle: subtitle, state: state, chip: chip, detail: detail)
        case .host(let kind):
            switch kind {
            case .waiting:
                return .host(.waiting)
            case .orbCapabilities(let orbId):
                return .host(.orbCapabilities(orbID: orbId))
            case .browserPane(let runId):
                return .host(.browserPane(runID: runId))
            case .runLocation(let runId):
                return .host(.runLocation(runID: runId))
            case .composerLocation:
                return .host(.composerLocation)
            }
        }
    }

    private static func mapPluginAvatar(_ avatar: PluginAvatarSnapshot) -> PluginAvatarView {
        PluginAvatarView(text: avatar.text, color: avatar.color)
    }

    private static func mapPluginInput(_ value: PluginInputValueSnapshot) -> PluginInputValueView {
        PluginInputValueView(
            kind: value.kind,
            text: value.text,
            flag: value.flag,
            choice: value.choice,
            date: value.date
        )
    }

    private static func ffiPluginInput(_ value: PluginInputValueView) -> PluginInputValueSnapshot {
        PluginInputValueSnapshot(
            kind: value.kind,
            text: value.text,
            flag: value.flag,
            choice: value.choice,
            date: value.date
        )
    }

    private static func mapPluginRow(_ row: PluginRowSnapshot) -> PluginRowItem {
        PluginRowItem(
            id: row.id,
            label: row.label,
            detail: row.detail,
            checked: row.checked,
            warning: row.warning,
            color: row.color,
            avatar: row.avatar.map(mapPluginAvatar),
            statusLabel: row.statusLabel,
            statusColor: row.statusColor
        )
    }

    private static func ffiPluginPlace(_ place: PluginPlace) -> PluginPlaceSnapshot {
        switch place {
        case .page(let pageID):
            return .page(pageId: pageID)
        case .sidebar(let pageID):
            return .sidebar(pageId: pageID)
        case .settings(let sectionID):
            return .settings(sectionId: sectionID)
        case .inbox(let pluginID, let sectionID):
            return .inbox(pluginId: pluginID, sectionId: sectionID)
        case .panel(let tabID):
            return .panel(tabId: tabID)
        }
    }

    private static func ffiPluginEvent(_ event: PluginEvent) -> PluginEventSnapshot {
        switch event {
        case .pressed(let node):
            return .pressed(node: node)
        case .selected(let node, let item):
            return .selected(node: node, item: item)
        case .activated(let node, let item):
            return .activated(node: node, item: item)
        case .sorted(let node, let column):
            return .sorted(node: node, column: column)
        case .changed(let node, let value, _):
            return .changed(node: node, value: ffiPluginInput(value))
        case .submitted(let node, let fields):
            return .submitted(
                node: node,
                fields: fields.map {
                    PluginFieldSnapshot(node: $0.node, value: ffiPluginInput($0.value))
                }
            )
        case .chosen(let node):
            return .chosen(node: node)
        case .checked(let node, let item, let checked):
            return .checked(node: node, item: item, checked: checked)
        case .named(let node, let name, _):
            return .named(node: node, name: name)
        case .cancelled(let node):
            return .cancelled(node: node)
        }
    }

    private static func mapOrbPlace(_ place: OrbPlaceSnapshot) -> OrbPlaceView {
        OrbPlaceView(id: place.id, name: place.name)
    }

    private static func mapRunRow(_ row: OrbRunRowSnapshot) -> OrbRunRowView {
        OrbRunRowView(
            id: row.id,
            orb: row.orb,
            thread: row.thread,
            title: row.title,
            status: row.status,
            statusLabel: row.statusLabel,
            step: row.step,
            place: row.place.map(mapOrbPlace),
            started: row.started,
            finished: row.finished,
            changedFiles: Int(row.changedFiles),
            sources: Int(row.sources),
            duration: row.duration,
            undone: row.undone
        )
    }

    private static func mapRunMessage(_ message: RunMessageSnapshot) -> RunMessageView {
        RunMessageView(
            id: message.id,
            author: message.author,
            text: message.text,
            detail: message.detail,
            warning: message.warning
        )
    }

    private static func ffiMembersAction(_ command: MembersCommand) -> MembersAction {
        switch command {
        case .refresh: return .refresh
        case .invite(let role, let yourName):
            return .invite(role: role, yourName: yourName)
        case .copyLink(let invitation): return .copyLink(invitation: invitation)
        case .copied: return .copied
        case .revoke(let invitation): return .revoke(invitation: invitation)
        case .setRole(let account, let role):
            return .setRole(account: account, role: role)
        case .remove(let account): return .remove(account: account)
        case .transferOwner(let account): return .transferOwner(account: account)
        case .leave: return .leave
        case .approve(let commit): return .approve(commit: commit)
        case .confirmApproval: return .confirmApproval
        case .cancelApproval: return .cancelApproval
        case .restrict(let path): return .restrict(path: path)
        case .grant(let domain, let account, let level):
            return .grant(domain: domain, account: account, level: level)
        case .takeOff(let domain, let account):
            return .takeOff(domain: domain, account: account)
        case .handOff(let domain, let account):
            return .handOff(domain: domain, account: account)
        case .deleteFolder(let domain): return .deleteFolder(domain: domain)
        case .confirmMove(let rid, let shown): return .confirmMove(rid: rid, shown: shown)
        case .confirmHeld(let folder, let shown): return .confirmHeld(folder: folder, shown: shown)
        case .dismissMovedIn: return .dismissMovedIn
        }
    }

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
        case .renameDevice(let name): return .renameDevice(name: name)
        case .exportKit(let path): return .exportKit(path: path)
        case .confirmExportKit: return .confirmExportKit
        case .cancelExportKit: return .cancelExportKit
        case .dismissKit: return .dismissKit
        case .recover(let path, let secret): return .recover(path: path, secret: secret)
        case .confirmRecovery: return .confirmRecovery
        case .folderNotEmpty: return .folderNotEmpty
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
        case .deleteAccount: return .deleteAccount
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
        case .keepHeld(let rid, let choice, let shown):
            let mapped: HeldChoiceKind
            switch choice {
            case .keepLive: mapped = .keepLive
            case .keepMine: mapped = .keepMine
            case .keepBoth: mapped = .keepBoth
            }
            return .keepHeld(rid: rid, choice: mapped, shown: shown)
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
        case .deleteSyncedCopy: return .deleteSyncedCopy
        }
    }

    private static func mapAccount(_ snapshot: AccountSnapshot) -> AccountState {
        var state = AccountState()
        state.server = snapshot.server
        state.serverProblem = snapshot.serverProblem.map(words)
        state.busy = snapshot.busy
        state.problem = snapshot.problem.map(words)
        state.canRetry = snapshot.canRetry
        state.reconnecting = snapshot.reconnecting
        state.offline = snapshot.offline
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
        case .signingIn(let userCode, let verificationUri):
            state.phase = .signingIn(userCode: userCode, verificationUri: verificationUri)
        case .waitingForApproval(let fingerprint, let code, let confirmed):
            state.phase = .waitingForApproval(fingerprint: fingerprint, code: code, confirmed: confirmed)
        case .recovering(let view):
            state.phase = .recovering(AccountRecoveryView(
                changes: view.changes,
                members: view.members,
                unverified: view.unverified,
                devices: view.devices.map {
                    AccountLabeledDeviceView(device: $0.device, label: $0.label, keep: $0.keep)
                }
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
                    subtitle: $0.subtitle,
                    thisDevice: $0.thisDevice,
                    recovery: $0.recovery,
                    removed: $0.removed
                )
            },
            alerts: view.alerts.map {
                AccountAlertView(text: words($0.text), endSessions: $0.endSessions, checkAgain: $0.checkAgain)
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
            kitReplacement: view.kitReplacement.map { replacement in
                AccountKitReplacementView(
                    path: replacement.path,
                    devices: replacement.devices.map {
                        AccountKitReplacementDeviceView(
                            device: $0.device,
                            label: $0.label,
                            keep: $0.keep
                        )
                    }
                )
            },
            downloading: view.downloading,
            offerKit: view.offerKit,
            plan: view.plan.map {
                AccountPlanView(name: $0.name, usage: words($0.usage), pastDue: $0.pastDue, paid: $0.paid)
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
                        label: words($0.label),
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
        state.heldTitle = snapshot.heldTitle
        state.held = snapshot.held.map { held in
            SyncHeldView(
                rid: held.rid,
                path: held.path,
                copy: held.copy,
                line: held.line,
                choices: held.choices.map {
                    SyncHeldChoiceView(label: $0.label, choice: HeldChoiceOption($0.choice))
                },
                shown: held.shown
            )
        }
        state.heldRoots = snapshot.heldRoots.map {
            SyncHeldRootView(
                folder: $0.folder,
                shownFolder: $0.shownFolder,
                files: $0.files,
                people: Int($0.people),
                restore: $0.restore,
                line: $0.line,
                syncLabel: $0.syncLabel,
                restoreLabel: $0.restoreLabel
            )
        }
        state.archived = snapshot.archived.map {
            SyncArchivedView(index: Int($0.index), path: $0.path)
        }
        state.unreadable = snapshot.unreadable.map(words)
        state.removalHold = snapshot.removalHold
        state.removalOverLimit = snapshot.removalOverLimit
        state.ended = snapshot.ended.map(words)
        state.skipped = snapshot.skipped.map(words)
        state.attention = snapshot.attention.map(words)
        state.usage = snapshot.usage.map(words)
        state.overQuota = snapshot.overQuota
        state.overPlan = snapshot.overPlan.map(words)
        state.waitingForSpace = Int(snapshot.waitingForSpace)
        state.deletedAway = snapshot.deletedAway
        state.restore = snapshot.restore.map {
            SyncRestoreView(
                line: words($0.line),
                resetDevices: $0.resetDevices,
                setUpAgain: $0.setUpAgain,
                writtenAgain: $0.writtenAgain,
                toReview: $0.toReview
            )
        }
        state.canSetUpAgain = snapshot.canSetUpAgain
        state.canDeleteRemote = snapshot.canDeleteRemote
        state.deleted = snapshot.deleted
        state.deletingSyncedCopy = snapshot.deletingSyncedCopy
        state.onAccount = snapshot.onAccount.map {
            SyncWorkspaceOptionView(workspace: $0.workspace, name: $0.name)
        }
        state.lastError = snapshot.lastError.map(words)
        state.lastSuccess = snapshot.lastSuccess
        state.standingLabel = snapshot.standingLabel
        state.lastSynced = snapshot.lastSynced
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


extension MobileNoteLinks: NoteLinkLookup {
    func target(of link: String) -> NoteLinkTarget? {
        switch destination(target: link) {
        case .file(let relativePath)?: return .file(relativePath)
        case .web(let url)?: return URL(string: url).map(NoteLinkTarget.web)
        case nil: return nil
        }
    }
}
#endif

extension HeldChoiceOption {
    init(_ kind: HeldChoiceKind) {
        switch kind {
        case .keepLive: self = .keepLive
        case .keepMine: self = .keepMine
        case .keepBoth: self = .keepBoth
        }
    }
}
