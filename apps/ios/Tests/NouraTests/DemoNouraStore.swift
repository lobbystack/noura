import Foundation
@testable import Noura

/// In-memory workspace store seeded with a realistic demo workspace and kept
/// on disk as JSON in `UserDefaults` so edits survive relaunches. It mirrors
/// the behavior the Rust kernel will provide: ordinary notes, folders, Title
/// Links, search across notes and plugin objects, and plugin data.
@MainActor
final class DemoNouraStore: NouraStore {
    /// Every plugin event the app sent, in order.
    private(set) var sentEvents: [PluginEvent] = []
    /// Every plugin ID restarted through `restartPlugin(id:)`, in order.
    private(set) var restartedPluginIDs: [String] = []
    /// What the next plugin event fails with.
    var pluginEventFailure: NouraStoreError?
    /// What restarting a plugin fails with.
    var pluginRestartFailure: NouraStoreError?
    /// Optional plugin list override for state-transition tests.
    var pluginsOverride: [PluginInfo]?
    /// Optional registered plugin pages override for loading/failed tests.
    var pluginPagesOverride: [PluginPageInfo]?
    /// What saving a note fails with.
    var saveFailure: NouraStoreError?
    /// The texts the app asked the kernel to forget.
    private(set) var forgottenTexts: [String] = []
    var onChange: (() -> Void)?

    private let defaults: UserDefaults
    private let storageKey: String
    private var state: DemoState

    init(
        defaults: UserDefaults = .standard,
        storageKey: String = DemoSeed.storageKey,
        reset: Bool = false
    ) {
        self.defaults = defaults
        self.storageKey = storageKey
        if !reset,
           let data = defaults.data(forKey: storageKey),
           let decoded = try? JSONDecoder().decode(DemoState.self, from: data),
           !decoded.workspaces.isEmpty,
           decoded.states[decoded.currentWorkspaceID] != nil {
            self.state = decoded
        } else {
            self.state = DemoSeed.make()
            persist()
        }
    }

    func forgetUnsaved(_ text: String) async {
        forgottenTexts.append(text)
    }

    // MARK: - Storage helpers

    private func persist() {
        if let data = try? JSONEncoder().encode(state) {
            defaults.set(data, forKey: storageKey)
        }
    }

    private var ws: WorkspaceState {
        get { state.states[state.currentWorkspaceID] ?? .empty }
        set {
            state.states[state.currentWorkspaceID] = newValue
            persist()
        }
    }

    private func newID(_ prefix: String) -> String {
        "\(prefix)-\(String(UUID().uuidString.prefix(8)).lowercased())"
    }

    private func uniqueTitle(
        _ base: String,
        in files: [FileNode],
        parentID: String?,
        excluding excludedID: String? = nil
    ) -> String {
        let siblings = files.filter { $0.parentID == parentID && $0.id != excludedID }
        let taken = Set(siblings.map { $0.title.lowercased() })
        if !taken.contains(base.lowercased()) { return base }
        var suffix = 2
        while taken.contains("\(base.lowercased()) \(suffix)") {
            suffix += 1
        }
        return "\(base) \(suffix)"
    }

    private func sortedNotesByModified(_ workspace: WorkspaceState) -> [NoteDocument] {
        workspace.notes.sorted { $0.modifiedAt > $1.modifiedAt }
    }

    // MARK: - Profile and workspaces

    func profile() async -> UserProfile {
        state.profile
    }

    func workspaces() async -> [WorkspaceSummary] {
        state.workspaces
    }

    func currentWorkspace() async -> WorkspaceSummary {
        state.workspaces.first { $0.id == state.currentWorkspaceID }
            ?? state.workspaces[0]
    }

    func selectWorkspace(id: String) async throws {
        guard state.workspaces.contains(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        state.currentWorkspaceID = id
        persist()
    }

    func openFolder(_ folder: URL) async throws -> WorkspaceSummary {
        let summary = WorkspaceSummary(
            id: newID("ws"),
            name: folder.lastPathComponent,
            detail: "On this device",
            kind: .local
        )
        state.workspaces.append(summary)
        state.states[summary.id] = .empty
        state.currentWorkspaceID = summary.id
        persist()
        return summary
    }

    // MARK: - Inbox and files

    func inbox() async -> InboxState {
        let workspace = ws
        let calendar = Calendar.current

        var attention: [InboxItem] = []

        let dueToday = workspace.tasks
            .filter { !$0.done && $0.due != nil && calendar.isDateInToday($0.due!) }
            .sorted { ($0.due ?? .distantPast) < ($1.due ?? .distantPast) }
        for task in dueToday {
            let projectName = workspace.projects.first { $0.id == task.projectID }?.name
            attention.append(
                InboxItem(
                    id: "task-\(task.id)",
                    title: task.title,
                    detail: projectName.map { "Due today · \($0)" } ?? "Due today",
                    symbol: "circle",
                    noteID: task.noteID
                )
            )
        }

        let knownTitles = Set(workspace.notes.map { $0.title.lowercased() })
        for note in sortedNotesByModified(workspace) {
            let unresolved = Self.wikiLinks(in: note.body).filter { !knownTitles.contains($0.lowercased()) }
            guard let first = unresolved.first else { continue }
            let detail = unresolved.count == 1
                ? "Link “\(first)” has no note yet"
                : "\(unresolved.count) links have no note yet"
            attention.append(
                InboxItem(
                    id: "link-\(note.id)",
                    title: note.title,
                    detail: detail,
                    symbol: "link",
                    noteID: note.id
                )
            )
        }

        let recent = sortedNotesByModified(workspace).prefix(5).compactMap { note in
            workspace.files.first { $0.id == note.id }
        }

        return InboxState(needsAttention: Array(attention), recent: Array(recent))
    }

    func fileTree() async -> [FileNode] {
        ws.files
    }

    func fileData(id: String) async -> Data? {
        ws.attachments[id]
    }

    func note(id: String) async throws -> NoteDocument {
        guard let note = ws.notes.first(where: { $0.id == id }) else { throw NouraStoreError.notFound }
        return note
    }

    func saveNote(id: String, body: String) async throws {
        if let saveFailure { throw saveFailure }
        var workspace = ws
        guard let index = workspace.notes.firstIndex(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        let now = Date()
        workspace.notes[index].body = body
        workspace.notes[index].modifiedAt = now
        if let fileIndex = workspace.files.firstIndex(where: { $0.id == id }) {
            workspace.files[fileIndex].modifiedAt = now
        }
        ws = workspace
    }

    func createNote(parentID: String?, title: String, body: String) async throws -> NoteDocument {
        var workspace = ws
        if let parentID {
            guard let parent = workspace.files.first(where: { $0.id == parentID }), parent.kind == .folder else {
                throw NouraStoreError.notFound
            }
        }
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let baseTitle = trimmed.isEmpty ? "Untitled" : trimmed
        let title = uniqueTitle(baseTitle, in: workspace.files, parentID: parentID)
        let now = Date()
        let id = newID("n")
        let document = NoteDocument(
            id: id, title: title, body: body,
            createdAt: now, modifiedAt: now, tags: []
        )
        let file = FileNode(id: id, parentID: parentID, title: title, kind: .note, modifiedAt: now, byteSize: nil)
        workspace.notes.append(document)
        workspace.files.append(file)
        ws = workspace
        return document
    }

    func createFolder(parentID: String?, name: String) async throws -> FileNode {
        var workspace = ws
        if let parentID {
            guard let parent = workspace.files.first(where: { $0.id == parentID }), parent.kind == .folder else {
                throw NouraStoreError.notFound
            }
        }
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let baseName = trimmed.isEmpty ? "New folder" : trimmed
        let title = uniqueTitle(baseName, in: workspace.files, parentID: parentID)
        let now = Date()
        let folder = FileNode(id: newID("fld"), parentID: parentID, title: title, kind: .folder, modifiedAt: now, byteSize: nil)
        workspace.files.append(folder)
        ws = workspace
        return folder
    }

    func renameFile(id: String, to newTitle: String) async throws {
        var workspace = ws
        guard let index = workspace.files.firstIndex(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        let trimmed = newTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let node = workspace.files[index]
        let title = uniqueTitle(trimmed, in: workspace.files, parentID: node.parentID, excluding: id)
        let now = Date()
        workspace.files[index].title = title
        workspace.files[index].modifiedAt = now
        if node.kind == .note, let noteIndex = workspace.notes.firstIndex(where: { $0.id == id }) {
            workspace.notes[noteIndex].title = title
            workspace.notes[noteIndex].modifiedAt = now
        }
        ws = workspace
    }

    func moveFile(id: String, toParent parentID: String?) async throws {
        var workspace = ws
        guard let index = workspace.files.firstIndex(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        if let parentID {
            guard id != parentID else {
                throw NouraStoreError.notSupported("A folder can't move into itself.")
            }
            guard let parent = workspace.files.first(where: { $0.id == parentID }), parent.kind == .folder else {
                throw NouraStoreError.notFound
            }
            var cursor: String? = parent.parentID
            var steps = 0
            while let current = cursor, steps < workspace.files.count {
                if current == id {
                    throw NouraStoreError.notSupported("A folder can't move into its own subfolder.")
                }
                cursor = workspace.files.first { $0.id == current }?.parentID
                steps += 1
            }
        }
        let node = workspace.files[index]
        let title = uniqueTitle(node.title, in: workspace.files, parentID: parentID, excluding: id)
        let now = Date()
        workspace.files[index].parentID = parentID
        workspace.files[index].title = title
        workspace.files[index].modifiedAt = now
        if node.kind == .note, let noteIndex = workspace.notes.firstIndex(where: { $0.id == id }) {
            workspace.notes[noteIndex].title = title
            workspace.notes[noteIndex].modifiedAt = now
        }
        ws = workspace
    }

    func deleteFile(id: String) async throws {
        var workspace = ws
        guard workspace.files.contains(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        var removed: Set<String> = [id]
        var changed = true
        while changed {
            changed = false
            for file in workspace.files where !removed.contains(file.id) {
                if let parent = file.parentID, removed.contains(parent) {
                    removed.insert(file.id)
                    changed = true
                }
            }
        }
        let removedNotes = Set(workspace.files.filter { removed.contains($0.id) && $0.kind == .note }.map(\.id))
        workspace.files.removeAll { removed.contains($0.id) }
        workspace.notes.removeAll { removed.contains($0.id) }
        for key in removed {
            workspace.attachments.removeValue(forKey: key)
        }
        for index in workspace.tasks.indices {
            if let noteID = workspace.tasks[index].noteID, removedNotes.contains(noteID) {
                workspace.tasks[index].noteID = nil
            }
        }
        for index in workspace.events.indices {
            if let noteID = workspace.events[index].noteID, removedNotes.contains(noteID) {
                workspace.events[index].noteID = nil
            }
        }
        for index in workspace.projects.indices {
            workspace.projects[index].noteIDs.removeAll { removedNotes.contains($0) }
        }
        ws = workspace
    }

    func backlinks(to noteID: String) async -> [FileNode] {
        let workspace = ws
        guard let note = workspace.notes.first(where: { $0.id == noteID }) else { return [] }
        let target = note.title.lowercased()
        let sources = workspace.notes.filter { other in
            other.id != noteID && Self.wikiLinks(in: other.body).contains { $0.lowercased() == target }
        }
        return sources.compactMap { source in
            workspace.files.first { $0.id == source.id }
        }
    }

    // MARK: - Search

    func search(query: String) async -> [SearchGroup] {
        let workspace = ws
        let raw = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty else { return [] }

        func matches(_ text: String) -> Bool {
            text.range(of: raw, options: [.caseInsensitive, .diacriticInsensitive]) != nil
        }

        func folderPath(for parentID: String?) -> String {
            var names: [String] = []
            var cursor = parentID
            var guardCount = 0
            while let current = cursor, guardCount < 64 {
                guard let node = workspace.files.first(where: { $0.id == current }) else { break }
                names.insert(node.title, at: 0)
                cursor = node.parentID
                guardCount += 1
            }
            return names.isEmpty ? "Workspace" : names.joined(separator: " / ")
        }

        var groups: [SearchGroup] = []

        var titleNotes: [SearchResult] = []
        var contentNotes: [SearchResult] = []
        for note in workspace.notes {
            let titleHit = matches(note.title)
            let bodyHit = matches(note.body)
            guard titleHit || bodyHit else { continue }
            let file = workspace.files.first { $0.id == note.id }
            let path = folderPath(for: file?.parentID)
            if titleHit {
                titleNotes.append(
                    SearchResult(
                        id: "note-\(note.id)", kind: .note, title: note.title,
                        detail: path,
                        snippet: bodyHit ? Self.snippet(in: note.body, matching: raw) : Self.preview(of: note.body),
                        targetID: note.id
                    )
                )
            } else if bodyHit {
                contentNotes.append(
                    SearchResult(
                        id: "note-\(note.id)", kind: .note, title: note.title,
                        detail: path,
                        snippet: Self.snippet(in: note.body, matching: raw),
                        targetID: note.id
                    )
                )
            }
        }
        titleNotes.sort { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
        if !titleNotes.isEmpty {
            groups.append(SearchGroup(id: "notes", title: "Notes", results: titleNotes))
        }

        if !contentNotes.isEmpty {
            groups.append(SearchGroup(id: "content", title: "In notes", results: contentNotes))
        }

        let folders = workspace.files
            .filter { $0.kind == .folder && matches($0.title) }
            .sorted { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
            .map { folder in
                SearchResult(
                    id: "folder-\(folder.id)", kind: .folder, title: folder.title,
                    detail: folderPath(for: folder.parentID),
                    snippet: nil, targetID: folder.id
                )
            }
        if !folders.isEmpty {
            groups.append(SearchGroup(id: "folders", title: "Folders", results: folders))
        }

        let tasks = workspace.tasks.filter { matches($0.title) }.map { task -> SearchResult in
            let projectName = workspace.projects.first { $0.id == task.projectID }?.name
            let due = DateText.dueLabel(task.due)
            let detail = [projectName, due, task.done ? "Done" : nil].compactMap { $0 }.joined(separator: " · ")
            return SearchResult(
                id: "task-\(task.id)", kind: .task, title: task.title,
                detail: detail.isEmpty ? "Task" : detail,
                snippet: nil, targetID: task.id
            )
        }
        if !tasks.isEmpty {
            groups.append(SearchGroup(id: "tasks", title: "Tasks", results: tasks))
        }

        let projects = workspace.projects
            .filter { matches($0.name) || matches($0.summary) }
            .map { project in
                SearchResult(
                    id: "project-\(project.id)", kind: .project, title: project.name,
                    detail: project.summary, snippet: nil, targetID: project.id,
                    objectID: project.id
                )
            }
        if !projects.isEmpty {
            groups.append(SearchGroup(id: "projects", title: "Projects", results: projects))
        }

        return groups
    }

    func searchRecents(kind: SearchFilter, limit: Int) async -> [SearchResult] {
        let workspace = ws
        var items: [SearchResult] = []

        func folderPath(for parentID: String?) -> String {
            var names: [String] = []
            var cursor = parentID
            var guardCount = 0
            while let current = cursor, guardCount < 64 {
                guard let node = workspace.files.first(where: { $0.id == current }) else { break }
                names.insert(node.title, at: 0)
                cursor = node.parentID
                guardCount += 1
            }
            return names.isEmpty ? "Workspace" : names.joined(separator: " / ")
        }

        if kind == .all || kind == .notes {
            for note in workspace.notes {
                let file = workspace.files.first { $0.id == note.id }
                items.append(
                    SearchResult(
                        id: "note:\(note.id)",
                        kind: .note,
                        title: note.title,
                        detail: folderPath(for: file?.parentID),
                        snippet: nil,
                        targetID: note.id,
                        updatedAt: file?.modifiedAt ?? Date()
                    )
                )
            }
        }
        if kind == .all || kind == .tasks {
            for task in workspace.tasks {
                let due = DateText.dueLabel(task.due)
                let detail = [due, task.done ? "Done" : nil].compactMap { $0 }.joined(separator: " · ")
                items.append(
                    SearchResult(
                        id: "task:\(task.id)",
                        kind: .task,
                        title: task.title,
                        detail: detail,
                        snippet: nil,
                        targetID: task.id,
                        objectID: task.id,
                        updatedAt: task.due ?? Date()
                    )
                )
            }
        }
        if kind == .all || kind == .events {
            let fmt = DateFormatter()
            fmt.dateFormat = "MMM d, HH:mm"
            for event in workspace.events {
                items.append(
                    SearchResult(
                        id: "event:\(event.id)",
                        kind: .event,
                        title: event.title,
                        detail: event.isAllDay ? DateText.dueLabel(event.start) ?? "" : fmt.string(from: event.start),
                        snippet: nil,
                        targetID: event.id,
                        objectID: event.id,
                        updatedAt: event.start,
                        color: event.color
                    )
                )
            }
        }
        if kind == .all || kind == .projects {
            for project in workspace.projects {
                items.append(
                    SearchResult(
                        id: "project:\(project.id)",
                        kind: .project,
                        title: project.name,
                        detail: project.status.label,
                        snippet: nil,
                        targetID: project.id,
                        objectID: project.id,
                        updatedAt: project.due ?? Date()
                    )
                )
            }
        }
        if kind == .all || kind == .chats {
            for thread in workspace.threads {
                items.append(
                    SearchResult(
                        id: "chat:\(thread.id)",
                        kind: .chat,
                        title: thread.title,
                        detail: "",
                        snippet: nil,
                        targetID: thread.id,
                        objectID: thread.id,
                        updatedAt: thread.updatedAt
                    )
                )
            }
        }
        items.sort { ($0.updatedAt ?? .distantPast) > ($1.updatedAt ?? .distantPast) }
        return Array(items.prefix(limit))
    }

    func searchUnified(query: String, kind: SearchFilter, limit: Int) async -> [SearchResult] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty {
            return await searchRecents(kind: kind, limit: limit)
        }
        func matches(_ text: String) -> Bool {
            text.range(of: trimmed, options: [.caseInsensitive, .diacriticInsensitive]) != nil
        }
        let recents = await searchRecents(kind: kind, limit: 200)
        var results = recents.filter { matches($0.title) || matches($0.detail) }
        let existing = Set(results.map(\.id))
        if kind == .all || kind == .notes {
            let extra = await search(query: trimmed).flatMap(\.results).filter {
                ($0.kind == .note || $0.kind == .folder || $0.kind == .attachment)
                    && !existing.contains("\($0.kind.rawValue):\($0.targetID)")
            }
            results.append(contentsOf: extra)
        }
        return Array(results.prefix(limit))
    }

    // MARK: - Plugins

    func plugins() async -> [PluginInfo] {
        if let pluginsOverride { return pluginsOverride }
        return [
            PluginInfo(id: "tasks", name: "Tasks", summary: "Tasks with due dates, projects, and links to notes.", symbol: "checklist", platforms: [.desktop, .mobile], availability: .available, tint: "green", installed: true, enabled: true, running: true),
            PluginInfo(id: "projects", name: "Projects", summary: "Projects that gather tasks and notes in one place.", symbol: "square.stack.3d.up", platforms: [.desktop, .mobile], availability: .available, tint: "indigo", installed: true, enabled: true, running: true),
            PluginInfo(id: "calendar", name: "Calendar", summary: "Events beside your daily notes.", symbol: "calendar", platforms: [.desktop, .mobile], availability: .available, tint: "orange", installed: true, enabled: true, running: true),
            PluginInfo(id: "chat", name: "Chat", summary: "Chat with your AI provider across your workspace.", symbol: "bubble.left", platforms: [.desktop, .mobile], availability: .available, tint: "lavender", installed: true, enabled: false, running: false),
            PluginInfo(id: "orbs", name: "Orbs", summary: "Personal agents that run on a paired computer.", symbol: "circle", platforms: [.desktop, .mobile], availability: .available, tint: "lavender", installed: true, enabled: false, running: false),
            PluginInfo(id: "dictation", name: "Dictation", summary: "Voice typing into any app on your Mac.", symbol: "mic", platforms: [.desktop], availability: .desktopOnly, tint: "teal"),
            PluginInfo(id: "transcription", name: "Transcription", summary: "Record meetings into notes, summaries, and tasks.", symbol: "waveform", platforms: [.desktop], availability: .desktopOnly, tint: "amber")
        ]
    }

    // MARK: - Tasks

    func tasks() async -> [TaskItem] {
        ws.tasks
    }

    func toggleTask(id: String) async throws {
        var workspace = ws
        guard let index = workspace.tasks.firstIndex(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        workspace.tasks[index].done.toggle()
        ws = workspace
    }

    func addTask(title: String, due: Date?, projectID: String?) async throws -> TaskItem {
        var workspace = ws
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let task = TaskItem(
            id: newID("t"), title: trimmed, done: false, due: due,
            projectID: projectID, noteID: nil, createdAt: Date()
        )
        workspace.tasks.append(task)
        ws = workspace
        return task
    }

    func deleteTask(id: String) async throws {
        var workspace = ws
        guard workspace.tasks.contains(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        workspace.tasks.removeAll { $0.id == id }
        ws = workspace
    }

    // MARK: - Projects

    func projects() async -> [ProjectItem] {
        ws.projects
    }

    func addProject(name: String, summary: String, due: Date?) async throws -> ProjectItem {
        var workspace = ws
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let tints = ["indigo", "orange", "green", "teal", "lavender"]
        let project = ProjectItem(
            id: newID("p"), name: trimmed,
            summary: summary.trimmingCharacters(in: .whitespacesAndNewlines),
            status: .active, due: due, noteIDs: [],
            tint: tints[workspace.projects.count % tints.count]
        )
        workspace.projects.append(project)
        ws = workspace
        return project
    }

    func deleteProject(id: String) async throws {
        var workspace = ws
        guard workspace.projects.contains(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        workspace.projects.removeAll { $0.id == id }
        for index in workspace.tasks.indices where workspace.tasks[index].projectID == id {
            workspace.tasks[index].projectID = nil
        }
        ws = workspace
    }

    // MARK: - Calendar

    func calendarEvents() async -> [CalendarEvent] {
        ws.events.sorted { $0.start < $1.start }
    }

    func addEvent(title: String, start: Date, end: Date) async throws -> CalendarEvent {
        var workspace = ws
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }
        let palette = ["indigo", "green", "orange", "lavender", "teal"]
        let resolvedEnd = end > start ? end : start.addingTimeInterval(30 * 60)
        let event = CalendarEvent(
            id: newID("e"), title: trimmed, start: start, end: resolvedEnd,
            isAllDay: false, location: nil, noteID: nil,
            color: palette[workspace.events.count % palette.count]
        )
        workspace.events.append(event)
        ws = workspace
        return event
    }

    func deleteEvent(id: String) async throws {
        var workspace = ws
        guard workspace.events.contains(where: { $0.id == id }) else {
            throw NouraStoreError.notFound
        }
        workspace.events.removeAll { $0.id == id }
        ws = workspace
    }

    // MARK: - AI threads

    func threads() async -> [ChatThread] {
        ws.threads.sorted { $0.updatedAt > $1.updatedAt }
    }

    func messages(threadID: String) async -> [ChatMessage] {
        ws.messages[threadID] ?? []
    }

    func createThread(title: String) async throws -> ChatThread {
        var workspace = ws
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let thread = ChatThread(id: newID("th"), title: trimmed.isEmpty ? "New thread" : trimmed, updatedAt: Date())
        workspace.threads.append(thread)
        workspace.messages[thread.id] = []
        ws = workspace
        return thread
    }

    func sendMessage(threadID: String, text: String) async throws -> ChatMessage {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw NouraStoreError.invalidName }

        var workspace = ws
        guard let threadIndex = workspace.threads.firstIndex(where: { $0.id == threadID }) else {
            throw NouraStoreError.notFound
        }
        let now = Date()
        let userMessage = ChatMessage(id: newID("m"), role: .user, text: trimmed, createdAt: now)
        workspace.messages[threadID, default: []].append(userMessage)
        workspace.threads[threadIndex].updatedAt = now
        ws = workspace

        try? await Task.sleep(nanoseconds: 220_000_000)

        workspace = ws
        guard let index = workspace.threads.firstIndex(where: { $0.id == threadID }) else {
            throw NouraStoreError.notFound
        }
        let replyDate = Date()
        let replyText = Self.demoReply(to: trimmed, workspace: workspace, now: replyDate)
        let reply = ChatMessage(id: newID("m"), role: .assistant, text: replyText, createdAt: replyDate)
        workspace.messages[threadID, default: []].append(reply)
        workspace.threads[index].updatedAt = replyDate
        ws = workspace
        return reply
    }

    // MARK: - Sync and maintenance

    func syncStatus() async -> SyncStatus {
        .localOnly
    }

    // MARK: - Plugin pages

    func pluginPages() async -> [PluginPageInfo] {
        if let pluginPagesOverride { return pluginPagesOverride }
        return ["tasks", "projects", "calendar"].map {
            PluginPageInfo(pageID: "\($0):main", title: $0.capitalized, pluginID: $0)
        }
    }

    func sendPluginEvent(place: PluginPlace, event: PluginEvent) async throws {
        if let pluginEventFailure { throw pluginEventFailure }
        sentEvents.append(event)
    }

    func restartPlugin(id: String) async throws {
        if let pluginRestartFailure { throw pluginRestartFailure }
        restartedPluginIDs.append(id)
        if var override = pluginsOverride, let index = override.firstIndex(where: { $0.id == id }) {
            override[index].failed = false
            override[index].running = true
            override[index].problem = nil
            pluginsOverride = override
        }
    }

    // MARK: - Text helpers

    static func wikiLinks(in text: String) -> [String] {
        var results: [String] = []
        var remainder = text[...]
        while let open = remainder.range(of: "[["),
              let close = remainder[open.upperBound...].range(of: "]]") {
            let inner = remainder[open.upperBound..<close.lowerBound]
                .trimmingCharacters(in: .whitespacesAndNewlines)
            if !inner.isEmpty, !inner.contains("["), !inner.contains("]") {
                results.append(inner)
            }
            remainder = remainder[close.upperBound...]
        }
        return results
    }

    private static func plainText(_ body: String) -> String {
        var text = body
        for marker in ["### ", "## ", "# ", "- [ ] ", "- [x] ", "- ", "* ", "> "] {
            text = text.replacingOccurrences(of: marker, with: "")
        }
        text = text.replacingOccurrences(of: "[[", with: "").replacingOccurrences(of: "]]", with: "")
        text = text.replacingOccurrences(of: "**", with: "").replacingOccurrences(of: "`", with: "")
        return text
            .components(separatedBy: .whitespacesAndNewlines)
            .filter { !$0.isEmpty }
            .joined(separator: " ")
    }

    private static func preview(of body: String, limit: Int = 110) -> String? {
        let plain = plainText(body)
        guard !plain.isEmpty else { return nil }
        guard plain.count > limit else { return plain }
        var cut = String(plain.prefix(limit))
        if let space = cut.lastIndex(of: " ") {
            cut = String(cut[..<space])
        }
        cut = cut
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: ".,;:"))
        return cut + "…"
    }

    private static func snippet(in body: String, matching query: String, radius: Int = 40) -> String? {
        let plain = plainText(body)
        guard let range = plain.range(of: query, options: [.caseInsensitive, .diacriticInsensitive]) else {
            return preview(of: body)
        }
        var start = plain.index(range.lowerBound, offsetBy: -radius, limitedBy: plain.startIndex) ?? plain.startIndex
        var end = plain.index(range.upperBound, offsetBy: radius + 30, limitedBy: plain.endIndex) ?? plain.endIndex
        let leadingEllipsis = start > plain.startIndex
        let trailingEllipsis = end < plain.endIndex
        if leadingEllipsis, let space = plain[start..<range.lowerBound].firstIndex(of: " ") {
            start = plain.index(after: space)
        }
        if trailingEllipsis, let space = plain[range.upperBound..<end].lastIndex(of: " ") {
            end = space
        }
        var result = ""
        if start < end {
            result = String(plain[start..<end])
                .trimmingCharacters(in: .whitespacesAndNewlines)
                .trimmingCharacters(in: CharacterSet(charactersIn: ".,;: "))
        }
        if result.isEmpty {
            result = String(plain[range])
        }
        if leadingEllipsis { result = "…" + result }
        if trailingEllipsis { result += "…" }
        return result
    }

    private static func demoReply(to text: String, workspace: WorkspaceState, now: Date) -> String {
        let lower = text.lowercased()
        let calendar = Calendar.current

        if lower.contains("task") || lower.contains("todo") || lower.contains("to-do") || lower.contains("due") {
            let open = workspace.tasks.filter { !$0.done }
            if open.isEmpty { return "No open tasks right now." }
            let parts = open.prefix(4).map { task -> String in
                if let due = task.due, let label = DateText.dueLabel(due, now: now) {
                    return "\(task.title) (\(label.lowercased()))"
                }
                return task.title
            }
            let more = open.count > 4 ? " and \(open.count - 4) more" : ""
            return "\(open.count) open task\(open.count == 1 ? "" : "s"): " + parts.joined(separator: ", ") + more + "."
        }

        if lower.contains("today") || lower.contains("schedule") || lower.contains("calendar")
            || lower.contains("plan") || lower.contains("day") {
            let events = workspace.events
                .filter { calendar.isDate($0.start, inSameDayAs: now) }
                .sorted { $0.start < $1.start }
            let dueToday = workspace.tasks.filter {
                !$0.done && $0.due != nil && calendar.isDateInToday($0.due!)
            }
            var sentences: [String] = []
            if events.isEmpty {
                sentences.append("No events today")
            } else {
                let list = events.map { "\($0.title) at \(DateText.time($0.start))" }.joined(separator: ", ")
                sentences.append("Today: \(list)")
            }
            if !dueToday.isEmpty {
                let titles = dueToday.prefix(3).map(\.title).joined(separator: " and ")
                sentences.append("\(dueToday.count) task\(dueToday.count == 1 ? "" : "s") due today: \(titles)")
            }
            return sentences.joined(separator: ". ") + "."
        }

        if lower.contains("note") || lower.contains("find") || lower.contains("search") {
            let recent = workspace.notes.sorted { $0.modifiedAt > $1.modifiedAt }.prefix(3).map(\.title)
            if recent.isEmpty { return "This workspace has no notes yet." }
            return "Recent notes: " + recent.joined(separator: ", ") + "."
        }

        return "This demo answers from your tasks, calendar, and notes. Connect an AI provider to chat with an Orb."
    }
}
