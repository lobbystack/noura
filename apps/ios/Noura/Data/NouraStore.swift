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
    var activeWorkspaceRootPath: String? { get }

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
    func searchRecents(kind: SearchFilter, limit: Int) async -> [SearchResult]
    func searchUnified(query: String, kind: SearchFilter, limit: Int) async -> [SearchResult]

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
    func deleteAccount() async
    func openAuthPage(server: String) async
    func syncState() async -> SyncState
    func performSync(_ command: SyncCommand) async
    func backgroundRefresh() async
    func flushForBackground() async

    // Live text collaboration (§22)
    func liveNoteLocalEdit(id: String, from old: String, to new: String) async
    func liveNotePoll(id: String, shown: String, selection: NSRange?, typing: Bool) async -> LiveNoteUpdate
    func liveNoteClosed(id: String) async

    // Plugin views (Phase 4)
    func pluginPages() async -> [PluginPageInfo]
    func pluginSettingsPages() async -> [PluginSettingsPageInfo]
    func pluginInboxSections() async -> [PluginInboxSectionView]
    func pluginView(place: PluginPlace) async -> PluginViewState
    func pluginRows(pageID: String, nodeID: String, start: Int, count: Int) async -> PluginRowsResult
    func sendPluginEvent(place: PluginPlace, event: PluginEvent) async
    func setPluginEnabled(id: String, enabled: Bool) async -> Bool

    // Orbs home and runs
    func languageChoice() async -> AppLanguage
    func setLanguage(_ choice: AppLanguage) async -> String
    func orbsHome() async -> OrbsHomeView?
    func orbsList() async -> [OrbSummaryView]
    func orbRuns(orbID: String, limit: Int?) async -> [OrbRunSummaryView]
    func runView(runID: String) async -> OrbRunViewState?
    func sendOrbMessage(orbID: String, message: String) async throws
    func createOrb(title: String) async throws -> OrbSummaryView
    func createOrb(title: String, template: OrbTemplateKindView) async throws -> OrbSummaryView
    func proposals() async -> [ProposalView]
    func approveProposal(id: String) async throws -> ProposalView
    func discardProposal(id: String) async throws
    func undoRun(runID: String) async throws
    func reviewOrb(orbID: String) async throws
    func orbReview() async -> OrbReviewView?
    func answerOrbReview(orbID: String, approve: Bool) async throws
    func continueRun(runID: String) async throws
    func stopRun(runID: String) async throws
    func waitingToolApprovals() async -> [ToolApprovalView]
    func answerToolApproval(runID: String, callID: String, decision: ToolApprovalDecisionView) async throws
    func orbCapabilities(orbID: String) async -> OrbCapabilitiesView?
    func aiProviderChoices() async -> [AiProviderChoiceView]
    func connectAiProvider(id: String, key: String) async throws

    // Members
    func members() async -> MembersView?
    func performMembers(_ command: MembersCommand) async

    // Attachments from the document picker or photo library
    func importAttachment(parentID: String?, name: String, data: Data) async throws -> FileNode
}

extension NouraStore {
    var activeWorkspaceRootPath: String? { nil }

    func accountState() async -> AccountState { AccountState() }
    func performAccount(_ command: AccountCommand) async {}
    func deleteAccount() async {}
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

    func pluginPages() async -> [PluginPageInfo] { [] }
    func pluginSettingsPages() async -> [PluginSettingsPageInfo] { [] }
    func pluginInboxSections() async -> [PluginInboxSectionView] { [] }
    func pluginView(place: PluginPlace) async -> PluginViewState {
        .failed("Plugin views are not available in this store.")
    }
    func pluginRows(pageID: String, nodeID: String, start: Int, count: Int) async -> PluginRowsResult {
        PluginRowsResult(rows: [], error: nil)
    }
    func sendPluginEvent(place: PluginPlace, event: PluginEvent) async {}
    func setPluginEnabled(id: String, enabled: Bool) async -> Bool { false }

    func orbsHome() async -> OrbsHomeView? { nil }
    func languageChoice() async -> AppLanguage { L10n.current }
    func setLanguage(_ choice: AppLanguage) async -> String { choice.resolvedCode }
    func orbsList() async -> [OrbSummaryView] { [] }
    func searchRecents(kind: SearchFilter, limit: Int) async -> [SearchResult] { [] }
    func searchUnified(query: String, kind: SearchFilter, limit: Int) async -> [SearchResult] {
        let grouped = await search(query: query)
        return grouped.flatMap(\.results).filter { kind.matches($0.kind) }
    }
    func orbRuns(orbID: String, limit: Int?) async -> [OrbRunSummaryView] { [] }
    func runView(runID: String) async -> OrbRunViewState? { nil }
    func sendOrbMessage(orbID: String, message: String) async throws {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func createOrb(title: String) async throws -> OrbSummaryView {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func createOrb(title: String, template: OrbTemplateKindView) async throws -> OrbSummaryView {
        try await createOrb(title: title)
    }
    func proposals() async -> [ProposalView] { [] }
    func approveProposal(id: String) async throws -> ProposalView {
        throw NouraStoreError.notSupported("Proposals are not available in this store.")
    }
    func discardProposal(id: String) async throws {
        throw NouraStoreError.notSupported("Proposals are not available in this store.")
    }
    func undoRun(runID: String) async throws {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func reviewOrb(orbID: String) async throws {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func orbReview() async -> OrbReviewView? { nil }
    func answerOrbReview(orbID: String, approve: Bool) async throws {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func continueRun(runID: String) async throws {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func stopRun(runID: String) async throws {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func waitingToolApprovals() async -> [ToolApprovalView] { [] }
    func answerToolApproval(runID: String, callID: String, decision: ToolApprovalDecisionView) async throws {
        throw NouraStoreError.notSupported("Orbs are not available in this store.")
    }
    func orbCapabilities(orbID: String) async -> OrbCapabilitiesView? { nil }
    func aiProviderChoices() async -> [AiProviderChoiceView] { [] }
    func connectAiProvider(id: String, key: String) async throws {
        throw NouraStoreError.notSupported("AI providers are not available in this store.")
    }

    func members() async -> MembersView? { nil }
    func performMembers(_ command: MembersCommand) async {}

    func importAttachment(parentID: String?, name: String, data: Data) async throws -> FileNode {
        throw NouraStoreError.notSupported("Attachments are not available in this store.")
    }
}
