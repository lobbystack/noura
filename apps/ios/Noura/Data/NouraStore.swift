import Foundation

/// The data contract between the SwiftUI shell and the Noura kernel.
///
/// The app ships with `DemoNouraStore` so it runs offline before the Rust
/// kernel is linked. Once `crates/mobile-ffi` is ready, `FFINouraStore`
/// implements this protocol over the UniFFI client and `AppModel` keeps the
/// same call sites. Views never read files or databases directly.
@MainActor
protocol NouraStore: AnyObject {
    var isDemo: Bool { get }

    /// Called on the main actor when the store changes outside the app's own
    /// calls, such as a kernel wakeup or an external file edit.
    var onChange: (() -> Void)? { get set }

    // Profile and workspaces
    func profile() async -> UserProfile
    func workspaces() async -> [WorkspaceSummary]
    func currentWorkspace() async -> WorkspaceSummary
    func selectWorkspace(id: String) async throws
    func createWorkspace(name: String) async throws -> WorkspaceSummary

    // Inbox and files
    func inbox() async -> InboxState
    func fileTree() async -> [FileNode]
    func fileData(id: String) async -> Data?
    func note(id: String) async -> NoteDocument?
    func saveNote(id: String, body: String) async throws
    func createNote(parentID: String?, title: String, body: String) async throws -> NoteDocument
    func createFolder(parentID: String?, name: String) async throws -> FileNode
    func renameFile(id: String, to newTitle: String) async throws
    func moveFile(id: String, toParent parentID: String?) async throws
    func deleteFile(id: String) async throws
    func backlinks(to noteID: String) async -> [FileNode]

    // Search
    func search(query: String) async -> [SearchGroup]

    // Plugins
    func plugins() async -> [PluginInfo]
    func tasks() async -> [TaskItem]
    func toggleTask(id: String) async throws
    func addTask(title: String, due: Date?, projectID: String?) async throws -> TaskItem
    func deleteTask(id: String) async throws
    func projects() async -> [ProjectItem]
    func addProject(name: String, summary: String, due: Date?) async throws -> ProjectItem
    func deleteProject(id: String) async throws
    func calendarEvents() async -> [CalendarEvent]
    func addEvent(title: String, start: Date, end: Date) async throws -> CalendarEvent
    func deleteEvent(id: String) async throws
    func threads() async -> [ChatThread]
    func messages(threadID: String) async -> [ChatMessage]
    func createThread(title: String) async throws -> ChatThread
    func sendMessage(threadID: String, text: String) async throws -> ChatMessage

    // Sync and maintenance
    func syncStatus() async -> SyncStatus
    func resetDemo() async

    // Encrypted Sync v2 and account
    func accountState() async -> AccountState
    func performAccount(_ command: AccountCommand) async
    func openAuthPage(server: String) async
    func syncState() async -> SyncState
    func performSync(_ command: SyncCommand) async
    func backgroundRefresh() async
    func flushForBackground() async

    // Live text collaboration (§22)
    func liveNoteLocalEdit(id: String, from old: String, to new: String) async
    func liveNotePoll(id: String, shown: String, selection: NSRange?, typing: Bool) async -> LiveNoteUpdate
    func liveNoteClosed(id: String) async
}

extension NouraStore {
    func accountState() async -> AccountState { AccountState() }
    func performAccount(_ command: AccountCommand) async {}
    func openAuthPage(server: String) async {}
    func syncState() async -> SyncState { SyncState() }
    func performSync(_ command: SyncCommand) async {}
    func backgroundRefresh() async {}
    func flushForBackground() async {}
    func liveNoteLocalEdit(id: String, from old: String, to new: String) async {}
    func liveNotePoll(id: String, shown: String, selection: NSRange?, typing: Bool) async -> LiveNoteUpdate {
        LiveNoteUpdate()
    }
    func liveNoteClosed(id: String) async {}
}
