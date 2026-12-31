import Foundation
import Observation
import UIKit
#if canImport(WidgetKit)
import WidgetKit
#endif

enum AppTab: Hashable {
    case files
    case plugin(String)

    static let tasks = AppTab.plugin(PluginRoute.tasks.rawValue)
    static let calendar = AppTab.plugin(PluginRoute.calendar.rawValue)
    static let chat = AppTab.plugin(PluginRoute.chat.rawValue)
    static let orbs = AppTab.plugin(PluginRoute.orbs.rawValue)
    static let projects = AppTab.plugin(PluginRoute.projects.rawValue)

    var pluginID: String? {
        if case .plugin(let id) = self { return id }
        return nil
    }
}

enum PluginRoute: String, Hashable, CaseIterable, Identifiable {
    case tasks
    case projects
    case calendar
    case chat
    case orbs

    var id: String { rawValue }

    var title: String {
        switch self {
        case .tasks: return L10n.tr("Tasks")
        case .projects: return L10n.tr("Projects")
        case .calendar: return L10n.tr("Calendar")
        case .chat: return L10n.tr("Chat")
        case .orbs: return L10n.tr("Orbs")
        }
    }

    var symbol: String {
        switch self {
        case .tasks: return "checklist"
        case .projects: return "square.stack.3d.up"
        case .calendar: return "calendar"
        case .chat: return "bubble.left"
        case .orbs: return "circle"
        }
    }

    var tint: String {
        switch self {
        case .tasks: return "green"
        case .projects: return "indigo"
        case .calendar: return "orange"
        case .chat: return "lavender"
        case .orbs: return "lavender"
        }
    }
}

enum SidebarDestination: Hashable {
    case files
    case search
    case plugin(PluginRoute)
    case settings
}

/// Routes pushed inside a navigation stack. `AppDestinations` turns them into
/// screens once per stack.
/// A file or folder that went from one path to another.
struct FileMove: Equatable {
    let from: String
    let to: String

    /// Where the file at `id` is after the move, when the move took it.
    func path(of id: String) -> String? {
        if id == from { return to }
        return id.hasPrefix(from + "/") ? to + id.dropFirst(from.count) : nil
    }
}

enum FileRoute: Hashable {
    case note(String)
    case folder(String)
    case attachment(String)
}

struct ChatThreadRoute: Hashable, Identifiable {
    /// The ID that starts a new chat, which exists once you send.
    static let newChat = "new"

    let id: String
}

/// Navigation path for a Files or Search stack. Screens read it from the
/// environment so creating a note inside a pushed folder can open the editor.
@MainActor
@Observable
final class FileStackRouter {
    var path: [FileRoute] = []
}

/// Product state for every screen. It owns the store, caches the latest
/// snapshots, performs mutations, and refreshes from the store afterwards.
@MainActor
@Observable
final class AppModel {
    let store: any NouraStore

    // Cached snapshots
    var profileName: String = ""
    var workspaces: [WorkspaceSummary] = []
    var currentWorkspace: WorkspaceSummary?
    var needsAttention: [InboxItem] = []
    var recentNotes: [FileNode] = []
    var files: [FileNode] = []
    var plugins: [PluginInfo] = []
    var threads: [ChatThread] = []
    var messagesByThread: [String: [ChatMessage]] = [:]
    var syncStatus: SyncStatus = .localOnly
    var account: AccountState = AccountState()
    var sync: SyncState = SyncState()
    var pluginPages: [PluginPageInfo] = []
    var pluginSettingsPages: [PluginSettingsPageInfo] = []
    var pluginInboxSections: [PluginInboxSectionView] = []
    var orbsHome: OrbsHomeView?
    var orbs: [OrbSummaryView] = []
    var waitingToolApprovals: [ToolApprovalView] = []
    var members: MembersView?
    var refreshGeneration = 0
    var isLoaded = false

    static let languageKey = "noura.language"
    static let tabBarPluginsKey = "noura.tabBarPlugins"
    static let maxTabBarPlugins = 3
    private static let canonicalPluginOrder: [String] = ["tasks", "calendar", "chat", "orbs", "projects"]

    // Navigation & locale
    var language: AppLanguage
    var selectedTab: AppTab = .files
    var sidebarSelection: SidebarDestination? = .files
    /// The plugins you chose for the tab bar. Until you choose, the first ones
    /// that are on fill it.
    var pinnedTabPluginIDs: [String]?
    var activeDetailScreens: Set<UUID> = []
    var isShowingDetailScreen: Bool { !activeDetailScreens.isEmpty }
    var showingSearch = false
    var showingSettings = false
    var showingWorkspaceSwitcher = false
    var showingQuickNewTask = false
    var showingQuickNewProject = false
    var showingQuickNewFolder = false
    var presentedPluginRoute: PluginRoute?
    /// Whether the window shows the sidebar, where every plugin has a row.
    var showsSidebar = false
    var pendingNoteID: String?
    var pendingRunID: String?
    var pendingSearchQuery: String?
    var pendingFileRoute: FileRoute?
    var pendingChatThreadID: String?
    var pendingTaskID: String?
    var pendingCalendarEntryID: String?
    var pendingOrbID: String?
    var pendingProjectID: String?
    var pendingSettingsPage: String?

    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private var externalRefreshTask: Task<Void, Never>?
    @ObservationIgnored private var isReconcilingPresentedChanges = false
    @ObservationIgnored private var reportedCaptureFailure = false
    @ObservationIgnored private lazy var filePresenterCoordinator = WorkspaceFilePresenterCoordinator { [weak self] _ in
        await self?.reconcilePresentedChanges()
    }

    /// Called when the open workspace's folder isn't where it was.
    @ObservationIgnored var onFolderLost: (() async -> Void)?

    init(store: any NouraStore, defaults: UserDefaults = .standard) {
        self.store = store
        self.defaults = defaults
        let initialLanguage = Self.savedLanguage(defaults)
        self.language = initialLanguage
        L10n.setCurrent(initialLanguage)
        if let saved = defaults.stringArray(forKey: Self.tabBarPluginsKey) {
            let migrated = saved.map { $0 == "ai" ? "orbs" : $0 }
            self.pinnedTabPluginIDs = Self.deduplicated(migrated)
        } else {
            self.pinnedTabPluginIDs = nil
        }
    }

    /// The language to show before the kernel answers.
    static func savedLanguage(_ defaults: UserDefaults = .standard) -> AppLanguage {
        launchLanguageOverride()
            ?? defaults.string(forKey: languageKey).flatMap(AppLanguage.init(rawValue:))
            ?? .system
    }

    private static func launchLanguageOverride() -> AppLanguage? {
        let args = ProcessInfo.processInfo.arguments
        guard let idx = args.firstIndex(of: "-nouraLanguage"), idx + 1 < args.count else {
            return nil
        }
        return AppLanguage(rawValue: args[idx + 1].lowercased())
    }

    func setLanguage(_ next: AppLanguage) {
        language = next
        defaults.set(next.rawValue, forKey: Self.languageKey)
        L10n.setCurrent(next)
        Task { @MainActor in
            _ = await store.setLanguage(next)
            await refreshAll()
        }
    }

    // MARK: - Problems

    /// The last problem shown for work no screen reports by itself.
    private(set) var problem: String?

    func report(_ message: String) {
        problem = message
        ProblemAlert.show(message)
    }

    /// The text that waits for an answer on the screen. The kernel offers it
    /// again each time Noura leaves the front.
    private var offered: Set<String> = []

    @discardableResult
    func report(_ notice: KernelNotice) -> Bool {
        if let text = notice.copy?.text, !offered.insert(text).inserted { return false }
        problem = notice.reason
        ProblemAlert.show(notice) { [weak self] action in
            self?.noticeResolved(notice, action: action)
        }
        return true
    }

    /// Copying keeps the text here for the next alert or start. Only Discard
    /// removes it.
    func noticeResolved(_ notice: KernelNotice, action: ProblemAlert.Resolution) {
        guard action == .discarded, let text = notice.copy?.text else { return }
        answered(text)
    }

    func answered(_ text: String) {
        offered.remove(text)
        Task { await store.forgetUnsaved(text) }
    }

    private func showNotice() async {
        if let notice = await store.takeNotice() { report(notice) }
    }

    /// Runs work the person started and shows what went wrong.
    private func reporting(_ work: () async throws -> Void) async {
        do {
            try await work()
        } catch is CancellationError {
        } catch {
            report(error.localizedDescription)
        }
    }

    // MARK: - Loading

    func start() async {
        guard !isLoaded else { return }
        store.onChange = { [weak self] in
            self?.handleExternalChange()
        }
        await ingestSharedInboxAndReconcile(triggerRefresh: false)
        if Self.launchLanguageOverride() != nil {
            _ = await store.setLanguage(language)
        } else if defaults.string(forKey: Self.languageKey) != nil {
            _ = await store.setLanguage(language)
        } else {
            let kernelLang = await store.languageChoice()
            language = kernelLang
            L10n.setCurrent(kernelLang)
        }
        await refreshAll()
        updatePresentedDirectories()
        filePresenterCoordinator.resume()
        isLoaded = true
        // Text from before iOS ended Noura waits here.
        await showNotice()
    }

    func suspendFilePresentation() {
        filePresenterCoordinator.suspend()
    }

    func resumeFilePresentation() {
        updatePresentedDirectories()
        filePresenterCoordinator.resume()
    }

    private func updatePresentedDirectories() {
        let workspaceURL = store.activeWorkspaceRootPath.map { URL(fileURLWithPath: $0, isDirectory: true) }
        let sharedInboxURL = NouraAppGroup.sharedInboxDirectoryURL()
        filePresenterCoordinator.updatePresentedDirectories(
            workspaceRoot: workspaceURL,
            sharedInbox: sharedInboxURL
        )
    }

    private func reconcilePresentedChanges() async {
        guard !isReconcilingPresentedChanges else { return }
        isReconcilingPresentedChanges = true
        defer { isReconcilingPresentedChanges = false }
        await ingestSharedInboxAndReconcile(triggerRefresh: true)
    }

    /// Moves any canonical Markdown captures staged by the Share Extension into
    /// the active workspace and runs `local-core` reconciliation when needed.
    func ingestSharedInboxAndReconcile(triggerRefresh: Bool) async {
        // Writing into a folder that moved away would make a new one there.
        guard await store.isWorkspaceFolderThere() else {
            suspendFilePresentation()
            await onFolderLost?()
            return
        }
        var didIngest = false
        if let sharedInbox = NouraAppGroup.sharedInboxDirectoryURL() {
            if let rootPath = store.activeWorkspaceRootPath {
                let workspaceRoot = URL(fileURLWithPath: rootPath, isDirectory: true)
                do {
                    didIngest = try !QuickCaptureInbox.ingest(from: sharedInbox, intoWorkspaceRoot: workspaceRoot).isEmpty
                    reportedCaptureFailure = false
                } catch {
                    // The captures stay staged, and the next return to the app
                    // tries again. Say so once.
                    if !reportedCaptureFailure {
                        reportedCaptureFailure = true
                        report(L10n.tr("Noura couldn't add what you shared yet. It will try again."))
                    }
                }
            }
        }

        if didIngest || triggerRefresh {
            await store.backgroundRefresh()
            if triggerRefresh {
                await refreshContent()
            }
        }
    }

    /// Coalesces kernel wakeups and external file changes into one refresh.
    func handleExternalChange() {
        externalRefreshTask?.cancel()
        externalRefreshTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 150_000_000)
            guard !Task.isCancelled, let self else { return }
            await self.refreshAll()
            await self.showNotice()
        }
    }

    func refreshAll() async {
        let workspaces = await store.workspaces()
        let current = await store.currentWorkspace()
        let profile = await store.profile()
        let inbox = await store.inbox()
        let files = await store.fileTree()
        let plugins = await store.plugins()
        let threads = await store.threads()
        let sync = await store.syncStatus()
        let account = await store.accountState()
        let syncState = await store.syncState()
        let pluginPages = await store.pluginPages()
        let pluginSettingsPages = await store.pluginSettingsPages()
        let pluginInboxSections = await store.pluginInboxSections()
        let orbsHome = await store.orbsHome()
        let orbs = await store.orbsList()
        let members = await store.members()
        var messages: [String: [ChatMessage]] = [:]
        for thread in threads {
            messages[thread.id] = await store.messages(threadID: thread.id)
        }

        self.workspaces = workspaces
        self.currentWorkspace = current
        self.profileName = profile.displayName
        self.needsAttention = inbox.needsAttention
        self.recentNotes = inbox.recent
        self.files = files
        self.plugins = plugins
        self.threads = threads
        self.messagesByThread = messages
        self.syncStatus = sync
        self.account = account
        self.sync = syncState
        self.pluginPages = pluginPages
        self.pluginSettingsPages = pluginSettingsPages
        self.pluginInboxSections = pluginInboxSections
        self.orbsHome = orbsHome
        self.orbs = orbs
        self.members = members
        reconcileSelectedTab()
        refreshGeneration &+= 1
        updatePresentedDirectories()
        publishWidgetSnapshot()
    }

    var diagnosticLogURL: URL? { store.diagnosticLogURL }

    /// Refreshes workspace content without re-reading the workspace list.
    func refreshContent() async {
        let inbox = await store.inbox()
        let files = await store.fileTree()
        let threads = await store.threads()
        let sync = await store.syncStatus()
        let account = await store.accountState()
        let syncState = await store.syncState()
        let plugins = await store.plugins()
        let pluginPages = await store.pluginPages()
        let pluginSettingsPages = await store.pluginSettingsPages()
        let pluginInboxSections = await store.pluginInboxSections()
        let orbsHome = await store.orbsHome()
        let orbs = await store.orbsList()
        let members = await store.members()
        var messages: [String: [ChatMessage]] = [:]
        for thread in threads {
            messages[thread.id] = await store.messages(threadID: thread.id)
        }

        self.needsAttention = inbox.needsAttention
        self.recentNotes = inbox.recent
        self.files = files
        self.threads = threads
        self.messagesByThread = messages
        self.syncStatus = sync
        self.account = account
        self.sync = syncState
        self.plugins = plugins
        self.pluginPages = pluginPages
        self.pluginSettingsPages = pluginSettingsPages
        self.pluginInboxSections = pluginInboxSections
        self.orbsHome = orbsHome
        self.orbs = orbs
        self.members = members
        reconcileSelectedTab()
        refreshGeneration &+= 1
        updatePresentedDirectories()
        publishWidgetSnapshot()
    }

    private func publishWidgetSnapshot() {
        let todaySummaries = collectTodayTaskSummaries()
        let snapshot = WidgetWorkspaceSnapshot(
            workspaceID: currentWorkspace?.id ?? "",
            workspaceName: currentWorkspace?.name ?? "Noura",
            todayTasks: todaySummaries ?? [],
            openTaskCount: todaySummaries?.count ?? 0,
            recentNoteTitle: recentNotes.first?.title,
            recentNoteID: recentNotes.first?.id,
            updatedAt: Date(),
            tasksKnown: todaySummaries != nil
        )
        WidgetSnapshotStore.write(snapshot)
        #if canImport(WidgetKit)
        WidgetCenter.shared.reloadAllTimelines()
        #endif
    }

    /// Today's tasks from the Tasks plugin's Inbox section, or `nil` when it
    /// isn't there to say.
    private func collectTodayTaskSummaries() -> [WidgetTaskSummary]? {
        guard let tasksSection = pluginInboxSections.first(where: { $0.pluginID == "tasks" }),
              case .loaded(let root) = tasksSection.view else {
            return nil
        }

        var items: [WidgetTaskSummary] = []
        collectTaskItems(from: root, into: &items)
        return items
    }

    private func collectTaskItems(from node: PluginViewNode, into output: inout [WidgetTaskSummary]) {
        if case .item(let label, let detail, let checked, let warning, _, _, _, _) = node.kind,
           checked != true {
            output.append(
                WidgetTaskSummary(
                    id: node.id,
                    title: label,
                    dueText: detail,
                    isOverdue: !(warning?.isEmpty ?? true)
                )
            )
        }
        for child in node.children {
            collectTaskItems(from: child, into: &output)
        }
    }

    // MARK: - Tab bar preferences

    private static func deduplicated(_ ids: [String]) -> [String] {
        var seen: Set<String> = []
        var result: [String] = []
        for id in ids where !id.isEmpty && seen.insert(id).inserted {
            result.append(id)
        }
        return result
    }

    private func canonicalRank(_ id: String) -> Int {
        Self.canonicalPluginOrder.firstIndex(of: id) ?? Self.canonicalPluginOrder.count
    }

    /// Mobile-available plugins that are enabled in the current workspace.
    var enabledMobilePlugins: [PluginInfo] {
        plugins
            .filter { $0.availability == .available && $0.enabled }
            .sorted { lhs, rhs in
                let leftRank = canonicalRank(lhs.id)
                let rightRank = canonicalRank(rhs.id)
                if leftRank != rightRank { return leftRank < rightRank }
                return lhs.name.localizedCaseInsensitiveCompare(rhs.name) == .orderedAscending
            }
    }

    /// Enabled plugins shown as tabs after Files, capped so total tabs stay at 5 or fewer.
    var tabBarPlugins: [PluginInfo] {
        let shown = pinnedTabPluginIDs.map { pinned in
            enabledMobilePlugins.filter { pinned.contains($0.id) }
        }
        return Array((shown ?? enabledMobilePlugins).prefix(Self.maxTabBarPlugins))
    }

    /// The plugins that are on without a tab, which the workspace menu opens.
    var pluginsOutsideTabBar: [PluginRoute] {
        let shown = Set(tabBarPlugins.map(\.id))
        return enabledMobilePlugins.filter { !shown.contains($0.id) }.compactMap { PluginRoute(rawValue: $0.id) }
    }

    var canAddMoreTabBarPlugins: Bool {
        tabBarPlugins.count < Self.maxTabBarPlugins
    }

    var hasCustomTabBarPlugins: Bool {
        pinnedTabPluginIDs != nil
    }

    func isPluginInTabBar(_ id: String) -> Bool {
        tabBarPlugins.contains { $0.id == id }
    }

    func setPluginInTabBar(_ id: String, visible: Bool) {
        // A plugin that is off keeps its choice until its place is needed.
        var pinned = pinnedTabPluginIDs ?? tabBarPlugins.map(\.id)
        if visible {
            guard !isPluginInTabBar(id), canAddMoreTabBarPlugins else { return }
            if !pinned.contains(id) { pinned.append(id) }
        } else {
            pinned.removeAll { $0 == id }
        }
        pinnedTabPluginIDs = pinned
        defaults.set(pinned, forKey: Self.tabBarPluginsKey)
        reconcileSelectedTab()
    }

    func resetTabBarPlugins() {
        pinnedTabPluginIDs = nil
        defaults.removeObject(forKey: Self.tabBarPluginsKey)
        reconcileSelectedTab()
    }

    private func reconcileSelectedTab() {
        guard case .plugin(let id) = selectedTab else { return }
        if !tabBarPlugins.contains(where: { $0.id == id }) {
            selectedTab = .files
        }
    }

    func isPluginEnabled(_ id: String) -> Bool {
        enabledMobilePlugins.contains { $0.id == id }
    }

    func createNoteFromNewMenu() {
        selectedTab = .files
        sidebarSelection = .files
        Task { @MainActor in
            await reporting { pendingNoteID = try await createNote(parentID: nil).id }
        }
    }

    func createTaskFromNewMenu(title: String) async throws {
        try await createFromNewMenu(.tasks, button: "new-task", field: "new-task-name", title: title)
    }

    func createProjectFromNewMenu(title: String) async throws {
        try await createFromNewMenu(.projects, button: "new-project", field: "new-project-name", title: title)
    }

    /// Presses a plugin's own New button and names what it adds.
    private func createFromNewMenu(_ route: PluginRoute, button: String, field: String, title: String) async throws {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let place = try pluginPlace(route)
        try await store.sendPluginEvent(place: place, event: .pressed(node: button))
        try await store.sendPluginEvent(place: place, event: .named(node: field, name: trimmed))
        await refreshPluginSurfaces()
        await refreshContent()
        openPlugin(route)
    }

    private func pluginPlace(_ route: PluginRoute) throws -> PluginPlace {
        guard let page = pluginPages.first(where: { $0.pluginID == route.rawValue }) else {
            throw NouraStoreError.kernel(L10n.format("%@ isn't running.", route.title))
        }
        return .page(pageID: page.pageID)
    }

    func createEventFromNewMenu() {
        openPlugin(.calendar)
        Task { @MainActor in
            await reporting {
                try await store.sendPluginEvent(place: pluginPlace(.calendar), event: .pressed(node: "new-event"))
                await refreshPluginSurfaces()
                await refreshContent()
            }
        }
    }

    func openNewChatFromNewMenu() {
        openPlugin(.chat)
        Task { @MainActor in
            pendingChatThreadID = ChatThreadRoute.newChat
        }
    }

    // MARK: - Navigation

    func openPlugin(_ route: PluginRoute) {
        sidebarSelection = .plugin(route)
        if showsSidebar { return }
        if tabBarPlugins.contains(where: { $0.id == route.rawValue }) {
            selectedTab = .plugin(route.rawValue)
        } else {
            presentedPluginRoute = route
        }
    }

    func openPluginsHub() {
        pendingSettingsPage = "plugins"
        showingSettings = true
    }

    func openSyncSettings() {
        pendingSettingsPage = "sync"
        showingSettings = true
    }

    /// Handles `noura://` links used by Quick Capture shortcuts, widgets, and tests.
    /// Supported hosts: capture, workspace, files (and legacy inbox), note/<id>, new, search?q=,
    /// tasks, projects, calendar, ai, plugins[/tasks|projects|calendar|ai], settings[/page].
    @discardableResult
    func handle(url: URL) -> Bool {
        guard url.scheme?.lowercased() == "noura" else { return false }
        let host = url.host?.lowercased() ?? ""
        let parts = url.pathComponents.filter { $0 != "/" }
        let queryItems = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems ?? []

        switch host {
        case "capture":
            let mode = queryItems.first { $0.name == "mode" }?.value?.lowercased()
            if mode == "task" {
                openPlugin(.tasks)
                return true
            }
            let title = queryItems.first { $0.name == "title" }?.value?.trimmingCharacters(in: .whitespacesAndNewlines)
            let body = queryItems.first { $0.name == "body" }?.value ?? ""
            selectedTab = .files
            sidebarSelection = .files
            Task { @MainActor in
                let resolvedTitle = (title?.isEmpty == false) ? title! : L10n.tr("Untitled")
                await reporting {
                    pendingNoteID = try await createNote(parentID: nil, title: resolvedTitle, body: body).id
                }
            }
            return true
        case "workspace":
            selectedTab = .files
            sidebarSelection = .files
            guard let first = parts.first else {
                return true
            }
            let lowerFirst = first.lowercased()
            if lowerFirst == "inbox" {
                selectedTab = .files
                sidebarSelection = .files
                return true
            }
            if lowerFirst == "files" {
                applyWorkspaceSubpath(Array(parts.dropFirst()))
                return true
            }
            let remaining = Array(parts.dropFirst())
            if let match = workspaces.first(where: {
                $0.id == first || $0.name.caseInsensitiveCompare(first) == .orderedSame
            }), match.id != currentWorkspace?.id {
                Task { @MainActor in
                    await reporting {
                        try await selectWorkspace(id: match.id)
                        applyWorkspaceSubpath(remaining)
                    }
                }
            } else {
                applyWorkspaceSubpath(remaining)
            }
            return true
        case "inbox":
            selectedTab = .files
            sidebarSelection = .files
            return true
        case "files":
            selectedTab = .files
            sidebarSelection = .files
            if parts.count >= 2 {
                let id = parts.dropFirst().joined(separator: "/")
                switch parts[0] {
                case "folder": pendingFileRoute = .folder(id)
                case "note": pendingFileRoute = .note(id)
                case "attachment": pendingFileRoute = .attachment(id)
                default: break
                }
            }
            return true
        case "note":
            guard !parts.isEmpty else { return false }
            selectedTab = .files
            sidebarSelection = .files
            pendingNoteID = parts.joined(separator: "/")
            return true
        case "new":
            selectedTab = .files
            sidebarSelection = .files
            Task { @MainActor in
                await reporting { pendingNoteID = try await createNote(parentID: nil).id }
            }
            return true
        case "search":
            let query = queryItems.first { $0.name == "q" }?.value
            pendingSearchQuery = query ?? ""
            showingSearch = true
            return true
        case "tasks", "projects", "calendar", "chat", "orbs":
            if let route = PluginRoute(rawValue: host) {
                openPluginRoute(route, subpath: parts)
                return true
            }
            return false
        case "ai":
            let route: PluginRoute = isPluginEnabled("orbs") ? .orbs : .chat
            openPluginRoute(route, subpath: parts)
            return true
        case "plugins":
            if let first = parts.first, let route = PluginRoute(rawValue: first) {
                openPluginRoute(route, subpath: Array(parts.dropFirst()))
            } else {
                openPluginsHub()
            }
            return true
        case "settings":
            pendingSettingsPage = parts.first
            showingSettings = true
            return true
        default:
            return false
        }
    }

    private func openPluginRoute(_ route: PluginRoute, subpath: [String]) {
        openPlugin(route)
        guard let target = subpath.first else { return }
        switch route {
        case .chat:
            pendingChatThreadID = target
        case .orbs:
            pendingRunID = target
        case .projects:
            pendingProjectID = target
        default:
            break
        }
    }

    private func applyWorkspaceSubpath(_ parts: [String]) {
        guard let head = parts.first?.lowercased() else { return }
        let tail = parts.dropFirst().joined(separator: "/")
        switch head {
        case "note":
            if !tail.isEmpty {
                selectedTab = .files
                sidebarSelection = .files
                pendingNoteID = tail
            }
        case "files":
            selectedTab = .files
            sidebarSelection = .files
            if parts.count >= 3 {
                let targetID = parts.dropFirst(2).joined(separator: "/")
                switch parts[1].lowercased() {
                case "folder": pendingFileRoute = .folder(targetID)
                case "note": pendingFileRoute = .note(targetID)
                case "attachment": pendingFileRoute = .attachment(targetID)
                default: break
                }
            }
        case "folder":
            if !tail.isEmpty {
                selectedTab = .files
                sidebarSelection = .files
                pendingFileRoute = .folder(tail)
            }
        case "attachment":
            if !tail.isEmpty {
                selectedTab = .files
                sidebarSelection = .files
                pendingFileRoute = .attachment(tail)
            }
        default:
            break
        }
    }

    // MARK: - Workspaces

    func selectWorkspace(id: String) async throws {
        try await store.selectWorkspace(id: id)
        await refreshAll()
    }

    @discardableResult
    func openFolder(_ folder: URL) async throws -> WorkspaceSummary {
        let workspace = try await store.openFolder(folder)
        await refreshAll()
        updatePresentedDirectories()
        return workspace
    }

    // MARK: - Files and notes

    func loadNote(id: String) async throws -> NoteDocument {
        try await store.note(id: id)
    }

    func saveNote(id: String, body: String) async throws {
        try await store.saveNote(id: id, body: body)
        await refreshContent()
    }

    /// Saves the last words typed in an editor that has closed. When the note
    /// itself can't take them, they go in a new note beside it.
    func saveClosedNote(id: String, title: String, body: String) async {
        do {
            try await saveNote(id: id, body: body)
        } catch {
            do {
                let copy = try await createNote(parentID: file(id: id)?.parentID, title: title, body: body)
                report(L10n.format("“%@” couldn't save, so your text is in “%@”.", title, copy.title))
            } catch {
                report(L10n.format("“%@” couldn't save: %@", title, error.localizedDescription))
            }
        }
    }

    @discardableResult
    func createNote(parentID: String?, title: String = L10n.tr("Untitled"), body: String = "") async throws -> NoteDocument {
        let document = try await store.createNote(parentID: parentID, title: title, body: body)
        await refreshContent()
        return document
    }

    @discardableResult
    func createFolder(parentID: String?, name: String = L10n.tr("New folder")) async throws -> FileNode {
        let folder = try await store.createFolder(parentID: parentID, name: name)
        await refreshContent()
        return folder
    }

    /// The file that was renamed or moved last, for the screens that show it.
    private(set) var lastMove: FileMove?
    /// Every path a file left. Another file can take one.
    private(set) var leftPaths: Set<String> = []

    private func moved(_ id: String) -> String {
        let path = store.currentPath(of: id)
        if path != id {
            leftPaths.insert(id)
            lastMove = FileMove(from: id, to: path)
        }
        return path
    }

    /// Renames a file and returns its new path.
    @discardableResult
    func renameFile(id: String, to newTitle: String) async throws -> String {
        try await store.renameFile(id: id, to: newTitle)
        let path = moved(id)
        await refreshContent()
        return path
    }

    func moveFile(id: String, toParent parentID: String?) async throws {
        try await store.moveFile(id: id, toParent: parentID)
        _ = moved(id)
        await refreshContent()
    }

    func deleteFile(id: String) async throws {
        try await store.deleteFile(id: id)
        await refreshContent()
    }

    func backlinks(to noteID: String) async -> [FileNode] {
        await store.backlinks(to: noteID)
    }

    func fileData(id: String) async -> Data? {
        await store.fileData(id: id)
    }

    func search(query: String) async -> [SearchGroup] {
        await store.search(query: query)
    }

    func searchRecents(kind: SearchFilter = .all, limit: Int = 60) async -> [SearchResult] {
        await store.searchRecents(kind: kind, limit: limit)
    }

    func searchUnified(query: String, kind: SearchFilter = .all, limit: Int = 60) async -> [SearchResult] {
        await store.searchUnified(query: query, kind: kind, limit: limit)
    }

    func openSearchItem(_ item: SearchResult) {
        switch item.kind {
        case .note:
            selectedTab = .files
            sidebarSelection = .files
            pendingNoteID = item.targetID
        case .folder:
            selectedTab = .files
            sidebarSelection = .files
            pendingFileRoute = .folder(item.targetID)
        case .attachment:
            selectedTab = .files
            sidebarSelection = .files
            pendingFileRoute = .attachment(item.targetID)
        case .task:
            pendingTaskID = item.objectID ?? item.targetID
            openPlugin(.tasks)
        case .event:
            pendingCalendarEntryID = item.objectID ?? item.targetID
            openPlugin(.calendar)
        case .project:
            pendingProjectID = item.objectID ?? item.targetID
            openPlugin(.projects)
        case .chat:
            pendingChatThreadID = item.objectID ?? item.targetID
            openPlugin(.chat)
        case .orb:
            pendingOrbID = item.objectID ?? item.targetID
            openPlugin(.orbs)
        }
    }

    // MARK: - Plugins

    // MARK: - Plugin views, Orbs and Members (Phase 4)

    func refreshPluginSurfaces() async {
        pluginPages = await store.pluginPages()
        pluginSettingsPages = await store.pluginSettingsPages()
        pluginInboxSections = await store.pluginInboxSections()
    }

    func refreshOrbs() async {
        orbsHome = await store.orbsHome()
        orbs = await store.orbsList()
        waitingToolApprovals = await store.waitingToolApprovals()
    }

    func refreshMembers() async {
        members = await store.members()
    }

    func pluginView(place: PluginPlace) async -> PluginViewState {
        await store.pluginView(place: place)
    }

    func pluginRows(pageID: String, nodeID: String, start: Int, count: Int) async -> PluginRowsResult {
        await store.pluginRows(pageID: pageID, nodeID: nodeID, start: start, count: count)
    }

    func sendPluginEvent(place: PluginPlace, event: PluginEvent) async {
        await reporting { try await store.sendPluginEvent(place: place, event: event) }
        await refreshPluginSurfaces()
        await refreshContent()
    }

    func setPluginEnabled(id: String, enabled: Bool) async {
        await reporting { try await store.setPluginEnabled(id: id, enabled: enabled) }
        await refreshAll()
        // A plugin you just added gets a tab while there's room.
        if enabled, pinnedTabPluginIDs != nil, isPluginEnabled(id) { setPluginInTabBar(id, visible: true) }
    }

    func restartPlugin(id: String) async {
        await reporting { try await store.restartPlugin(id: id) }
        await refreshAll()
    }

    func createOrb(title: String, template: OrbTemplateKindView = .blank) async throws -> OrbSummaryView {
        let orb = try await store.createOrb(title: title, template: template)
        await refreshOrbs()
        return orb
    }

    func proposals() async -> [ProposalView] {
        await store.proposals()
    }

    func approveProposal(id: String) async throws {
        _ = try await store.approveProposal(id: id)
        await refreshAll()
    }

    func discardProposal(id: String) async throws {
        try await store.discardProposal(id: id)
        await refreshAll()
    }

    func undoRun(runID: String) async throws {
        try await store.undoRun(runID: runID)
        await refreshOrbs()
    }

    func reviewOrb(orbID: String) async throws {
        try await store.reviewOrb(orbID: orbID)
    }

    func orbReview() async -> OrbReviewView? {
        await store.orbReview()
    }

    func answerOrbReview(orbID: String, approve: Bool) async throws {
        try await store.answerOrbReview(orbID: orbID, approve: approve)
        await refreshOrbs()
    }

    func continueRun(runID: String) async throws {
        try await store.continueRun(runID: runID)
    }

    func stopRun(runID: String) async throws {
        try await store.stopRun(runID: runID)
        await refreshOrbs()
    }

    func answerToolApproval(runID: String, callID: String, decision: ToolApprovalDecisionView) async throws {
        try await store.answerToolApproval(runID: runID, callID: callID, decision: decision)
        await refreshOrbs()
    }

    func orbCapabilities(orbID: String) async -> OrbCapabilitiesView? {
        await store.orbCapabilities(orbID: orbID)
    }

    func chooseAccess(orbID: String, access: AccessLevelView) async {
        await reporting { try await store.chooseAccess(orbID: orbID, access: access) }
    }

    func chooseRunsOn(orbID: String, placeID: String) async {
        await reporting { try await store.chooseRunsOn(orbID: orbID, placeID: placeID) }
    }

    func attachToChat(pluginID: String, to: String, name: String, data: Data) async {
        await reporting {
            try await store.attachToChat(pluginID: pluginID, to: to, name: name, data: data)
        }
    }

    /// The file a `[[link]]` in a chat or a plugin's text names: its path, or
    /// its title.
    func openWikiLink(_ target: String) {
        let name = target.split(separator: "#").first.map(String.init) ?? target
        let wanted = name.lowercased()
        let match = files.first { $0.id.lowercased() == wanted || $0.id.lowercased() == wanted + ".md" }
            ?? files.first { $0.title.lowercased() == wanted }
        guard let match else {
            report(L10n.format("Noura couldn't find “%@”.", name))
            return
        }
        selectedTab = .files
        sidebarSelection = .files
        presentedPluginRoute = nil
        pendingFileRoute = match.kind == .note ? .note(match.id) : .attachment(match.id)
    }

    func aiProviderChoices() async -> [AiProviderChoiceView] {
        await store.aiProviderChoices()
    }

    func connectAiProvider(id: String, key: String) async throws {
        try await store.connectAiProvider(id: id, key: key)
        await refreshOrbs()
    }

    func disconnectAiProvider(_ provider: String) async throws {
        try await store.disconnectAiProvider(provider)
        await refreshOrbs()
    }

    func takeProviderRequest() async -> Bool {
        await store.takeProviderRequest()
    }

    func orbRuns(orbID: String, limit: Int? = 20) async -> [OrbRunSummaryView] {
        await store.orbRuns(orbID: orbID, limit: limit)
    }

    func runView(runID: String) async -> OrbRunViewState? {
        await store.runView(runID: runID)
    }

    func performMembers(_ command: MembersCommand) async {
        await reporting { try await store.performMembers(command) }
        members = await store.members()
    }

    func importAttachment(parentID: String?, name: String, data: Data) async throws -> FileNode {
        let node = try await store.importAttachment(parentID: parentID, name: name, data: data)
        await refreshContent()
        return node
    }

    // MARK: - Sync and account

    func refreshAccountAndSync() async {
        account = await store.accountState()
        sync = await store.syncState()
        syncStatus = await store.syncStatus()
    }

    func performAccount(_ command: AccountCommand) async {
        await reporting { try await store.performAccount(command) }
        await refreshAccountAndSync()
    }

    func deleteAccount() async {
        await reporting { try await store.deleteAccount() }
        await refreshAccountAndSync()
        await refreshContent()
    }

    func openAuthPage() async {
        await reporting { try await store.openAuthPage(server: account.server) }
    }

    func performSync(_ command: SyncCommand) async {
        await reporting { try await store.performSync(command) }
        await refreshAccountAndSync()
        await refreshContent()
    }

    func handleNotificationAction(key: String, action: String?) async {
        await store.notificationActed(key: key, action: action)
        await refreshContent()
    }

    /// Runs on return to the foreground and from `BGAppRefreshTask`: ingest
    /// staged captures, flush notes, reconcile external files, update this
    /// device's OS name, and let sync run a round now.
    func backgroundRefresh() async {
        await ingestSharedInboxAndReconcile(triggerRefresh: false)
        await store.updateDeviceName(UIDevice.current.name)
        await store.backgroundRefresh()
        await refreshAccountAndSync()
        await refreshContent()
    }

    func flushForBackground() async {
        await reporting { try await store.flushForBackground() }
    }

    /// Ask sync to save what you typed in synced notes to disk now.
    func saveTyping() -> TypingSave {
        store.saveTyping()
    }

    /// Flushes open notes and pending writes while the main thread waits, as
    /// iOS ends Noura.
    func flushForTermination() {
        store.flushForTermination()
    }

    // MARK: - Live text collaboration

    func liveNoteLocalEdit(id: String, from old: String, to new: String) async throws {
        try await store.liveNoteLocalEdit(id: id, from: old, to: new)
    }

    func sendLiveNoteEdit(id: String, from old: String, to new: String, failed: @escaping @MainActor () -> Void) {
        store.sendLiveNoteEdit(id: id, from: old, to: new, failed: failed)
    }

    func liveNotePoll(id: String, shown: String, selection: NSRange?, typing: Bool) async -> LiveNoteUpdate {
        await store.liveNotePoll(id: id, shown: shown, selection: selection, typing: typing)
    }

    func liveNoteClosed(id: String) async {
        await store.liveNoteClosed(id: id)
    }

    // MARK: - Tree helpers

    func children(of parentID: String?) -> [FileNode] {
        files
            .filter { $0.parentID == parentID }
            .sorted { lhs, rhs in
                if lhs.kind == .folder, rhs.kind != .folder { return true }
                if lhs.kind != .folder, rhs.kind == .folder { return false }
                return lhs.title.localizedCaseInsensitiveCompare(rhs.title) == .orderedAscending
            }
    }

    func file(id: String) -> FileNode? {
        files.first { $0.id == id }
    }

    func folderPath(for parentID: String?) -> String {
        var names: [String] = []
        var cursor = parentID
        var steps = 0
        while let current = cursor, steps < 64 {
            guard let node = files.first(where: { $0.id == current }) else { break }
            names.insert(node.title, at: 0)
            cursor = node.parentID
            steps += 1
        }
        if names.isEmpty { return currentWorkspace?.name ?? L10n.tr("Workspace") }
        return names.joined(separator: " / ")
    }

    func folderPathNames(for parentID: String?) -> String {
        var names: [String] = []
        var cursor = parentID
        var steps = 0
        while let current = cursor, steps < 64 {
            guard let node = files.first(where: { $0.id == current }) else { break }
            names.insert(node.title, at: 0)
            cursor = node.parentID
            steps += 1
        }
        return names.joined(separator: " / ")
    }

    func descendantIDs(of folderID: String) -> Set<String> {
        var result: Set<String> = [folderID]
        var changed = true
        while changed {
            changed = false
            for file in files where !result.contains(file.id) {
                if let parent = file.parentID, result.contains(parent) {
                    result.insert(file.id)
                    changed = true
                }
            }
        }
        return result
    }

    /// Folders that can receive `movingID`, in tree order. The current parent
    /// is skipped because moving an item to where it already sits changes nothing.
    func moveDestinations(for movingID: String) -> [(id: String?, title: String, depth: Int)] {
        let blocked = descendantIDs(of: movingID)
        let currentParent = file(id: movingID)?.parentID
        var result: [(id: String?, title: String, depth: Int)] = [(nil, L10n.tr("Workspace root"), 0)]

        func appendChildren(of parentID: String?, depth: Int) {
            for node in children(of: parentID) where node.kind == .folder && !blocked.contains(node.id) {
                if node.id == currentParent {
                    appendChildren(of: node.id, depth: depth + 1)
                    continue
                }
                result.append((node.id, node.title, depth))
                appendChildren(of: node.id, depth: depth + 1)
            }
        }

        if currentParent == nil {
            // Root is already listed above; still descend into every folder.
            for node in children(of: nil) where node.kind == .folder && !blocked.contains(node.id) {
                result.append((node.id, node.title, 1))
                appendChildren(of: node.id, depth: 2)
            }
        } else {
            appendChildren(of: nil, depth: 1)
        }
        return result
    }

    func pluginInfo(_ id: String) -> PluginInfo? {
        plugins.first { $0.id == id }
    }
}
