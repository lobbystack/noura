import Foundation

/// What became of asking sync to save what you typed in a synced note.
final class TypingSave {
    private let check: () -> Bool?

    init(_ check: @escaping () -> Bool?) {
        self.check = check
    }

    /// Whether every word typed before the call is on disk, or nil while the
    /// sync thread is at it. A false answer can come while the words are on
    /// disk; it is never shown as an error.
    func onDisk() -> Bool? {
        check()
    }
}

/// The data contract between the SwiftUI shell and the Noura kernel.
///
/// `FFINouraStore` implements it over the UniFFI client, and is the only
/// store the app has. Tests bring their own. Views never read files or
/// databases directly.
@MainActor
protocol NouraStore: AnyObject {
    var activeWorkspaceRootPath: String? { get }
    var diagnosticLogURL: URL? { get }

    /// Called on the main actor when the store changes outside the app's own
    /// calls, such as a kernel wakeup or an external file edit.
    var onChange: (() -> Void)? { get set }

    // Profile and workspaces
    func profile() async -> UserProfile
    func workspaces() async -> [WorkspaceSummary]
    func currentWorkspace() async -> WorkspaceSummary
    func selectWorkspace(id: String) async throws
    /// Opens the workspace in a folder the person chose, or makes one around
    /// the files in it.
    func openFolder(_ folder: URL) async throws -> WorkspaceSummary
    /// Whether the open workspace's folder is still where it was.
    func isWorkspaceFolderThere() async -> Bool

    // Inbox and files
    func inbox() async -> InboxState
    func fileTree() async -> [FileNode]
    func fileData(id: String) async -> Data?
    func note(id: String) async throws -> NoteDocument
    func noteLinks(id: String) async -> (any NoteLinkLookup)?
    func saveNote(id: String, body: String) async throws
    func createNote(parentID: String?, title: String, body: String) async throws -> NoteDocument
    func createFolder(parentID: String?, name: String) async throws -> FileNode
    func renameFile(id: String, to newTitle: String) async throws
    /// Where the file that was at `id` is after a rename or a move.
    func currentPath(of id: String) -> String
    func moveFile(id: String, toParent parentID: String?) async throws
    func deleteFile(id: String) async throws
    func backlinks(to noteID: String) async -> [FileNode]

    // Search
    func search(query: String) async -> [SearchGroup]
    func searchRecents(kind: SearchFilter, limit: Int) async -> [SearchResult]
    func searchUnified(query: String, kind: SearchFilter, limit: Int) async -> [SearchResult]

    // Plugins
    func plugins() async -> [PluginInfo]
    func threads() async -> [ChatThread]
    func messages(threadID: String) async -> [ChatMessage]

    /// A problem the kernel reported outside any call, once. Text it offers
    /// back also waits on this device, until `forgetUnsaved`.
    func takeNotice() async -> KernelNotice?
    /// The person copied or dismissed `text`, which wasn't saved.
    func forgetUnsaved(_ text: String) async

    // Sync and maintenance
    func syncStatus() async -> SyncStatus

    // Encrypted Sync v2 and account
    func accountState() async -> AccountState
    func performAccount(_ command: AccountCommand) async throws
    func deleteAccount() async throws
    func openAuthPage(server: String) async throws
    func syncState() async -> SyncState
    func performSync(_ command: SyncCommand) async throws
    func backgroundRefresh() async
    func updateDeviceName(_ name: String?) async
    func notificationActed(key: String, action: String?) async
    func flushForBackground() async throws
    /// Ask sync to save what you typed in synced notes now, without waiting.
    func saveTyping() -> TypingSave
    /// Flush open notes and pending writes from the main thread, as iOS ends
    /// Noura. It returns once the kernel's queue is empty.
    func flushForTermination()

    // Live text collaboration (§22)
    func liveNoteLocalEdit(id: String, from old: String, to new: String) async throws
    /// Hand one edit to the kernel's queue at once, in the order typed, and
    /// report a refusal on the main actor.
    func sendLiveNoteEdit(id: String, from old: String, to new: String, failed: @escaping @MainActor () -> Void)
    func liveNotePoll(id: String, shown: String, selection: NSRange?, typing: Bool) async -> LiveNoteUpdate
    func liveNoteClosed(id: String) async

    // Plugin views (Phase 4)
    func pluginPages() async -> [PluginPageInfo]
    func pluginSettingsPages() async -> [PluginSettingsPageInfo]
    func pluginInboxSections() async -> [PluginInboxSectionView]
    func pluginView(place: PluginPlace) async -> PluginViewState
    func pluginRows(pageID: String, nodeID: String, start: Int, count: Int) async -> PluginRowsResult
    func sendPluginEvent(place: PluginPlace, event: PluginEvent) async throws
    func setPluginEnabled(id: String, enabled: Bool) async throws
    func restartPlugin(id: String) async throws

    // Orbs home and runs
    func languageChoice() async -> AppLanguage
    func setLanguage(_ choice: AppLanguage) async -> String
    func orbsHome() async -> OrbsHomeView?
    func orbsList() async -> [OrbSummaryView]
    func orbRuns(orbID: String, limit: Int?) async -> [OrbRunSummaryView]
    func runView(runID: String) async -> OrbRunViewState?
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
    func chooseAccess(orbID: String, access: AccessLevelView) async throws
    func chooseRunsOn(orbID: String, placeID: String) async throws

    // Files attached to a message before it's sent
    func composerAttachesTo(pluginID: String, composer: String) async -> String?
    func chatAttachments(pluginID: String, to: String) async -> [ChatAttachmentView]
    func attachToChat(pluginID: String, to: String, name: String, data: Data) async throws
    func removeChatAttachment(pluginID: String, id: String) async
    func aiProviderChoices() async -> [AiProviderChoiceView]
    func connectAiProvider(id: String, key: String) async throws
    /// Stops the answers that use a saved provider and removes it with its key.
    func disconnectAiProvider(_ provider: String) async throws
    /// Whether a plugin asked for the provider screen since the last call.
    func takeProviderRequest() async -> Bool

    // Members
    func members() async -> MembersView?
    func performMembers(_ command: MembersCommand) async throws

    // Attachments from the document picker or photo library
    func importAttachment(parentID: String?, name: String, data: Data) async throws -> FileNode
}

/// Where a link in a note leads.
enum NoteLinkTarget: Equatable {
    case file(String)
    case web(URL)
}

/// Answers where one note's links lead.
protocol NoteLinkLookup: AnyObject {
    func target(of link: String) -> NoteLinkTarget?
}

extension NouraStore {
    var activeWorkspaceRootPath: String? { nil }
    func currentPath(of id: String) -> String { id }
    func noteLinks(id: String) async -> (any NoteLinkLookup)? { nil }

    func takeNotice() async -> KernelNotice? { nil }
    func forgetUnsaved(_ text: String) async {}
    func accountState() async -> AccountState { AccountState() }
    func performAccount(_ command: AccountCommand) async throws {}
    func deleteAccount() async throws {}
    func openAuthPage(server: String) async throws {}
    func syncState() async -> SyncState { SyncState() }
    func performSync(_ command: SyncCommand) async throws {}
    func backgroundRefresh() async {}
    func flushForBackground() async throws {}
    func saveTyping() -> TypingSave { TypingSave { true } }
    func flushForTermination() {}
    func liveNoteLocalEdit(id: String, from old: String, to new: String) async throws {}
    func sendLiveNoteEdit(id: String, from old: String, to new: String, failed: @escaping @MainActor () -> Void) {}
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
    func sendPluginEvent(place: PluginPlace, event: PluginEvent) async throws {}
    func setPluginEnabled(id: String, enabled: Bool) async throws {}
    func restartPlugin(id: String) async throws {}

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
    func chooseAccess(orbID: String, access: AccessLevelView) async throws {}
    func chooseRunsOn(orbID: String, placeID: String) async throws {}
    func composerAttachesTo(pluginID: String, composer: String) async -> String? { nil }
    func chatAttachments(pluginID: String, to: String) async -> [ChatAttachmentView] { [] }
    func attachToChat(pluginID: String, to: String, name: String, data: Data) async throws {}
    func removeChatAttachment(pluginID: String, id: String) async {}
    func aiProviderChoices() async -> [AiProviderChoiceView] { [] }
    func connectAiProvider(id: String, key: String) async throws {
        throw NouraStoreError.notSupported("AI providers are not available in this store.")
    }
    func disconnectAiProvider(_ provider: String) async throws {
        throw NouraStoreError.notSupported("AI providers are not available in this store.")
    }
    func takeProviderRequest() async -> Bool { false }
    func isWorkspaceFolderThere() async -> Bool { true }

    func members() async -> MembersView? { nil }
    func performMembers(_ command: MembersCommand) async throws {}

    func importAttachment(parentID: String?, name: String, data: Data) async throws -> FileNode {
        throw NouraStoreError.notSupported("Attachments are not available in this store.")
    }
}

extension NouraStore {
    var diagnosticLogURL: URL? { nil }
    func updateDeviceName(_ name: String?) async {}
    func notificationActed(key: String, action: String?) async {}
}
