import XCTest
@testable import Noura

@MainActor
final class DemoNouraStoreTests: XCTestCase {
    private func makeStorage() -> (defaults: UserDefaults, suite: String) {
        let suite = "NouraTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        return (defaults, suite)
    }

    func testSeedIncludesDemoWorkspace() async {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let workspaces = await store.workspaces()
        XCTAssertEqual(workspaces.map(\.name), ["Noura Démo", "Field Notes"])
        let current = await store.currentWorkspace()
        XCTAssertEqual(current.name, "Noura Démo")

        let tree = await store.fileTree()
        XCTAssertTrue(tree.contains { $0.title == "Welcome to Noura" && $0.kind == .note })
        XCTAssertTrue(tree.contains { $0.kind == .image })
        XCTAssertTrue(tree.contains { $0.kind == .pdf })

        let tasks = await store.tasks()
        XCTAssertFalse(tasks.isEmpty)
        let events = await store.calendarEvents()
        XCTAssertFalse(events.isEmpty)
    }

    func testCreateRenameMoveAndDeleteNote() async throws {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let note = try await store.createNote(parentID: nil, title: "Field log", body: "First line")
        XCTAssertEqual(note.title, "Field log")

        try await store.renameFile(id: note.id, to: "Field log updated")
        let renamed = try await store.note(id: note.id)
        XCTAssertEqual(renamed.title, "Field log updated")

        let folder = try await store.createFolder(parentID: nil, name: "Trips")
        try await store.moveFile(id: note.id, toParent: folder.id)
        let moved = await store.fileTree().first { $0.id == note.id }
        XCTAssertEqual(moved?.parentID, folder.id)

        try await store.deleteFile(id: folder.id)
        let afterDelete = await store.fileTree()
        XCTAssertFalse(afterDelete.contains { $0.id == note.id })
        XCTAssertFalse(afterDelete.contains { $0.id == folder.id })
        do {
            _ = try await store.note(id: note.id)
            XCTFail("The deleted note still opens")
        } catch {
            XCTAssertEqual(error as? NouraStoreError, .notFound)
        }
    }

    func testDuplicateTitlesGetASuffix() async throws {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let first = try await store.createNote(parentID: nil, title: "Untitled", body: "")
        let second = try await store.createNote(parentID: nil, title: "Untitled", body: "")
        XCTAssertEqual(first.title, "Untitled")
        XCTAssertEqual(second.title, "Untitled 2")
    }

    func testSaveNotePersistsAcrossInstances() async throws {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let document = try await store.createNote(parentID: nil, title: "Draft", body: "Old body")
        try await store.saveNote(id: document.id, body: "New body with [[Weekly review]]")

        let reloaded = DemoNouraStore(defaults: defaults, storageKey: "state", reset: false)
        let persisted = try await reloaded.note(id: document.id)
        XCTAssertEqual(persisted.body, "New body with [[Weekly review]]")

        let links = await reloaded.backlinks(to: "f-weekly")
        XCTAssertTrue(links.contains { $0.id == document.id })
    }

    func testBacklinksFindLinkingNotes() async {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let backlinks = await store.backlinks(to: "f-roadmap")
        let titles = Set(backlinks.map(\.title))
        XCTAssertTrue(titles.contains("Weekly review"))
        XCTAssertTrue(titles.contains("Meeting notes — Design sync"))
        XCTAssertTrue(titles.contains("Offsite planning"))
    }

    func testInboxNeedsAttentionReactsToTaskCompletion() async throws {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let before = await store.inbox()
        XCTAssertTrue(before.needsAttention.contains { $0.id == "task-t1" })
        XCTAssertTrue(before.needsAttention.contains { $0.noteID == "f-design-sync" })
        XCTAssertLessThanOrEqual(before.recent.count, 5)

        try await store.toggleTask(id: "t1")
        let after = await store.inbox()
        XCTAssertFalse(after.needsAttention.contains { $0.id == "task-t1" })
    }

    func testSearchGroupsAndMatches() async {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let empty = await store.search(query: "   ")
        XCTAssertTrue(empty.isEmpty)

        let weekly = await store.search(query: "weekly")
        let weeklyTitles = weekly.map(\.title)
        XCTAssertTrue(weeklyTitles.contains("Notes"))
        XCTAssertTrue(weeklyTitles.contains("Tasks"))
        let noteGroup = weekly.first { $0.title == "Notes" }
        XCTAssertTrue(noteGroup?.results.contains { $0.targetID == "f-weekly" } == true)
        let taskGroup = weekly.first { $0.title == "Tasks" }
        XCTAssertTrue(taskGroup?.results.contains { $0.kind == .task && $0.targetID == "t1" } == true)

        let roadmap = await store.search(query: "roadmap")
        XCTAssertTrue(roadmap.contains { group in
            group.results.contains { $0.kind == .note && $0.targetID == "f-roadmap" }
        })

        let launch = await store.search(query: "launch")
        XCTAssertTrue(launch.contains { group in
            group.results.contains { $0.kind == .task && $0.title == "Draft launch checklist" }
        })
        XCTAssertTrue(launch.first { $0.title == "Notes" }?.results.contains { $0.targetID == "f-launch" } == true)

        let none = await store.search(query: "zzzz-no-match")
        XCTAssertTrue(none.isEmpty)
    }

    func testMoveFolderIntoItsOwnSubfolderFails() async throws {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let folder = try await store.createFolder(parentID: nil, name: "Parent")
        let child = try await store.createFolder(parentID: folder.id, name: "Child")

        do {
            try await store.moveFile(id: folder.id, toParent: child.id)
            XCTFail("Expected moving a folder into its child to fail")
        } catch let error as NouraStoreError {
            XCTAssertEqual(error, .notSupported("A folder can't move into its own subfolder."))
        }
    }

    func testPluginsTasksProjectsEventsAndChat() async throws {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        let plugins = await store.plugins()
        XCTAssertEqual(plugins.filter { $0.availability == .available }.map(\.name), ["Tasks", "Projects", "Calendar", "Chat", "Orbs"])
        XCTAssertEqual(plugins.filter { $0.availability == .desktopOnly }.map(\.name), ["Dictation", "Transcription"])
        XCTAssertTrue(plugins.first { $0.id == "dictation" }?.platforms == [.desktop])

        let project = try await store.addProject(name: "Garden", summary: "Spring planting", due: nil)
        let task = try await store.addTask(title: "Order seeds", due: Date(), projectID: project.id)
        XCTAssertEqual(task.projectID, project.id)
        try await store.toggleTask(id: task.id)
        let toggled = await store.tasks().first { $0.id == task.id }
        XCTAssertEqual(toggled?.done, true)

        try await store.deleteProject(id: project.id)
        let orphaned = await store.tasks().first { $0.id == task.id }
        XCTAssertNil(orphaned?.projectID)

        let event = try await store.addEvent(title: "Walk", start: Date(), end: Date().addingTimeInterval(1800))
        let eventsAfterAdd = await store.calendarEvents()
        XCTAssertTrue(eventsAfterAdd.contains { $0.id == event.id })
        try await store.deleteEvent(id: event.id)
        let eventsAfterDelete = await store.calendarEvents()
        XCTAssertFalse(eventsAfterDelete.contains { $0.id == event.id })

        let thread = try await store.createThread(title: "Check")
        let reply = try await store.sendMessage(threadID: thread.id, text: "What is on today?")
        XCTAssertEqual(reply.role, .assistant)
        XCTAssertFalse(reply.text.isEmpty)
        let messages = await store.messages(threadID: thread.id)
        XCTAssertEqual(messages.map(\.role), [.user, .assistant])
    }

    func testSwitchingAndCreatingWorkspaces() async throws {
        let (defaults, suite) = makeStorage()
        defer { defaults.removePersistentDomain(forName: suite) }
        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)

        try await store.selectWorkspace(id: "ws-field")
        let current = await store.currentWorkspace()
        XCTAssertEqual(current.name, "Field Notes")
        let fieldTasks = await store.tasks()
        XCTAssertTrue(fieldTasks.contains { $0.title == "Sort market photos" })

        let created = try await store.openFolder(URL(fileURLWithPath: "/Scratch"))
        XCTAssertEqual(created.name, "Scratch")
        let currentAfterCreate = await store.currentWorkspace()
        XCTAssertEqual(currentAfterCreate.id, created.id)
        let tree = await store.fileTree()
        XCTAssertTrue(tree.isEmpty)
    }

    func testWikiLinkParsing() {
        let links = DemoNouraStore.wikiLinks(in: "See [[Weekly review]] and [[  Product roadmap  ]]. Ignore [[]].")
        XCTAssertEqual(links, ["Weekly review", "Product roadmap"])
    }

    func testUnifiedSearchRecentsAndFiltering() async {
        let suite = "org.noura.tests.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        let recents = await store.searchRecents(kind: .all, limit: 50)
        let kinds = Set(recents.map(\.kind))
        XCTAssertTrue(kinds.contains(.note))
        XCTAssertTrue(kinds.contains(.task))
        XCTAssertTrue(kinds.contains(.event))
        XCTAssertTrue(kinds.contains(.project))
        XCTAssertTrue(kinds.contains(.chat))

        let onlyTasks = await store.searchRecents(kind: .tasks, limit: 50)
        XCTAssertFalse(onlyTasks.isEmpty)
        XCTAssertTrue(onlyTasks.allSatisfy { $0.kind == .task })

        let onlyEvents = await store.searchRecents(kind: .events, limit: 50)
        XCTAssertFalse(onlyEvents.isEmpty)
        XCTAssertTrue(onlyEvents.allSatisfy { $0.kind == .event })

        let queryHits = await store.searchUnified(query: "a", kind: .projects, limit: 20)
        XCTAssertFalse(queryHits.isEmpty)
        XCTAssertTrue(queryHits.allSatisfy { $0.kind == .project })
    }

    func testLocalizationCatalogAndLanguageResolution() {
        XCTAssertEqual(AppLanguage.resolveSystemCode(from: ["fr-CA", "en-CA"]), "fr")
        XCTAssertEqual(AppLanguage.resolveSystemCode(from: ["es-MX"]), "es")
        XCTAssertEqual(AppLanguage.resolveSystemCode(from: ["de-DE", "ja-JP"]), "en")

        XCTAssertEqual(L10n.tr("Settings", lang: .en), "Settings")
        XCTAssertEqual(L10n.tr("Settings", lang: .fr), "Réglages")
        XCTAssertEqual(L10n.tr("Settings", lang: .es), "Ajustes")

        XCTAssertEqual(L10n.tr("Search", lang: .fr), "Rechercher")
        XCTAssertEqual(L10n.tr("Search", lang: .es), "Buscar")

        XCTAssertEqual(L10n.tr("Daily briefing", lang: .fr), "Bref du matin")
        XCTAssertEqual(L10n.tr("Daily briefing", lang: .es), "Resumen diario")

        XCTAssertEqual(L10n.tr("Delete account", lang: .fr), "Supprimer le compte")
        XCTAssertEqual(L10n.tr("Delete account", lang: .es), "Eliminar cuenta")

        XCTAssertEqual(L10n.tr("Save to Noura", lang: .fr), "Enregistrer dans Noura")
        XCTAssertEqual(L10n.tr("Save to Noura", lang: .es), "Guardar en Noura")
    }

    /// The desktop 0.8.2 wording for turning sync off, starting over and
    /// leaving a workspace is on the phone in all three languages.
    func testSyncDialogTextsMatchDesktopWording() {
        XCTAssertEqual(L10n.tr("Turn off sync?", lang: .en), "Turn off sync?")
        XCTAssertEqual(L10n.tr("Turn off sync?", lang: .fr), "Désactiver la synchronisation ?")
        XCTAssertEqual(L10n.tr("Turn off sync?", lang: .es), "¿Desactivar la sincronización?")
        XCTAssertEqual(L10n.tr("This computer only", lang: .fr), "Cet ordinateur uniquement")
        XCTAssertEqual(L10n.tr("This computer only", lang: .es), "Solo este equipo")
        XCTAssertEqual(
            L10n.tr("Stops syncing here. The server copy stays.", lang: .fr),
            "Arrête la synchronisation ici. La copie sur le serveur reste."
        )
        XCTAssertEqual(
            L10n.tr("Stops syncing on every device. Your files stay. This can't be undone.", lang: .es),
            "Detiene la sincronización en todos los dispositivos. Tus archivos se conservan. No se puede deshacer."
        )
        XCTAssertEqual(L10n.tr("Start over?", lang: .fr), "Repartir de zéro ?")
        XCTAssertEqual(L10n.tr("Start over", lang: .es), "Empezar de nuevo")
        XCTAssertEqual(
            L10n.tr("Your devices stop syncing this workspace.", lang: .fr),
            "Vos appareils arrêtent de synchroniser cet espace de travail."
        )
        XCTAssertEqual(L10n.tr("Other versions", lang: .es), "Otras versiones")
        XCTAssertEqual(L10n.tr("Folders waiting for you", lang: .fr), "Dossiers en attente")
        XCTAssertEqual(
            L10n.tr("%d changes wait for space", lang: .fr),
            "%d modifications attendent qu'il y ait de l'espace"
        )
        XCTAssertEqual(
            L10n.tr("%d change waits for space", lang: .es),
            "%d cambio espera a que haya espacio"
        )
        XCTAssertEqual(
            AccessLevelView.full.detail,
            "Acts without asking, outside the workspace too. Payments still ask."
        )
        var sync = SyncState()
        sync.phase = .on
        sync.standingLabel = "Up to date"
        XCTAssertEqual(sync.summaryLabel, "Up to date")
        sync.phase = .off
        XCTAssertEqual(sync.summaryLabel, L10n.tr("Not synced"))
    }
}
