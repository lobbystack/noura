#if MOBILE_FFI_ENABLED
import XCTest
@testable import Noura

/// Integration tests against the real Rust kernel through mobile-ffi.
@MainActor
final class FFINouraStoreTests: XCTestCase {
    func testRealKernelWorkspaceNoteLifecycleSearchInboxAndConflict() async throws {
        let (store, docsURL) = try await launchIsolatedStore()
        XCTAssertFalse(store.isDemo)

        let workspace = await store.currentWorkspace()
        XCTAssertFalse(workspace.name.isEmpty)
        let workspaces = await store.workspaces()
        XCTAssertTrue(workspaces.contains { $0.id == workspace.id })
        XCTAssertTrue(FileManager.default.fileExists(atPath: workspace.detail == "On this iPhone" ? docsURL.path : workspace.detail))

        let suffix = String(UUID().uuidString.prefix(4))
        let title = "Kernel test \(suffix)"
        let created = try await store.createNote(parentID: nil, title: title, body: "First line from Rust kernel")
        XCTAssertEqual(created.title, title)

        var tree = await store.fileTree()
        XCTAssertTrue(tree.contains { $0.id == created.id && $0.kind == .note })

        let opened = await store.note(id: created.id)
        XCTAssertEqual(opened?.body, "First line from Rust kernel")

        try await store.saveNote(id: created.id, body: "Updated body with [[Link Target]]")
        let saved = await store.note(id: created.id)
        XCTAssertEqual(saved?.body, "Updated body with [[Link Target]]")

        // A stale revision must surface as a conflict and leave the saved text alone.
        do {
            try await store.debugAttemptStaleSave(noteID: created.id, body: "Should not save")
            XCTFail("Expected a revision conflict")
        } catch let error as NouraStoreError {
            guard case .conflict = error else {
                XCTFail("Expected .conflict, got \(error)")
                return
            }
        }
        let afterConflict = await store.note(id: created.id)
        XCTAssertEqual(afterConflict?.body, "Updated body with [[Link Target]]")

        // Folder create and move.
        let folderName = "Kernel folder \(suffix)"
        let folder = try await store.createFolder(parentID: nil, name: folderName)
        try await store.moveFile(id: created.id, toParent: folder.id)
        tree = await store.fileTree()
        let movedFolder = tree.first { $0.kind == .folder && $0.title == folderName }
        XCTAssertNotNil(movedFolder)
        let movedNote = tree.first { $0.kind == .note && $0.title.hasPrefix(title) }
        XCTAssertEqual(movedNote?.parentID, movedFolder?.id)
        guard let movedID = movedNote?.id else {
            XCTFail("Moved note is missing from the tree")
            return
        }

        // Search through the kernel's index finds the note.
        let groups = await store.search(query: "Kernel test \(suffix)")
        XCTAssertTrue(groups.contains { group in
            group.results.contains { $0.kind == .note && $0.title.hasPrefix(title) }
        })

        // Rename while an editor still holds the old ID: saves keep working through the alias.
        try await store.renameFile(id: movedID, to: "Renamed kernel note \(suffix)")
        try await store.saveNote(id: movedID, body: "Saved through alias")
        let afterRename = await store.note(id: movedID)
        XCTAssertEqual(afterRename?.title, "Renamed kernel note \(suffix)")
        XCTAssertEqual(afterRename?.body, "Saved through alias")

        // Inbox maps the kernel projection without crashing.
        let inbox = await store.inbox()
        XCTAssertLessThanOrEqual(inbox.recent.count, 5)

        // Settings/sync, plugins, and the empty Phase 4 surfaces.
        let syncState = await store.syncState()
        XCTAssertFalse(syncState.canDeleteRemote)
        XCTAssertFalse(syncState.deleted)
        XCTAssertFalse(syncState.deletingSyncedCopy)
        let plugins = await store.plugins()
        let tasksPlugin = try XCTUnwrap(plugins.first { $0.id == "tasks" })
        XCTAssertEqual(tasksPlugin.availability, .available)
        XCTAssertEqual(tasksPlugin.platforms, [.desktop, .mobile])
        let dictationPlugin = try XCTUnwrap(plugins.first { $0.id == "dictation" })
        XCTAssertEqual(dictationPlugin.availability, .desktopOnly)
        XCTAssertEqual(dictationPlugin.platforms, [.desktop])
        let transcriptionPlugin = try XCTUnwrap(plugins.first { $0.id == "transcription" })
        XCTAssertEqual(transcriptionPlugin.availability, .desktopOnly)
        XCTAssertEqual(transcriptionPlugin.platforms, [.desktop])
        let tasks = await store.tasks()
        XCTAssertTrue(tasks.isEmpty)
        let threads = await store.threads()
        XCTAssertTrue(threads.isEmpty)

        // Clean up the folder and note created by this test.
        try await store.deleteFile(id: movedFolder?.id ?? folder.id)
        let afterDelete = await store.fileTree()
        XCTAssertFalse(afterDelete.contains { $0.id == movedFolder?.id })
    }


    func testAccountAndSyncStateAroundRealKernel() async throws {
        let (store, _) = try await launchIsolatedStore()
        XCTAssertFalse(store.isDemo)

        let initial = await store.accountState()
        XCTAssertFalse(initial.server.isEmpty)
        let sync = await store.syncState()
        XCTAssertFalse(sync.summaryLabel.isEmpty)

        // A plain HTTP server away from loopback is refused with a readable
        // problem while the typed address stays in the field.
        await store.performAccount(.setServer("http://sync.example.com"))
        let deadline = Date().addingTimeInterval(10)
        var account = await store.accountState()
        while account.serverProblem == nil && Date() < deadline {
            try await Task.sleep(nanoseconds: 50_000_000)
            account = await store.accountState()
        }
        XCTAssertEqual(account.server, "http://sync.example.com")
        XCTAssertTrue(account.serverProblem?.contains("https://") == true, "\(account.serverProblem ?? "nil")")

        // Restore a valid default server and refresh opportunistically.
        await store.performAccount(.setServer("https://sync.noura.app"))
        let refreshedDeadline = Date().addingTimeInterval(10)
        var restored = await store.accountState()
        while restored.server != "https://sync.noura.app" && Date() < refreshedDeadline {
            try await Task.sleep(nanoseconds: 50_000_000)
            restored = await store.accountState()
        }
        XCTAssertEqual(restored.server, "https://sync.noura.app")
        XCTAssertNil(restored.serverProblem)

        await store.performSync(.deleteSyncedCopy)
        let afterDeleteSyncedCopy = await store.syncState()
        XCTAssertFalse(afterDeleteSyncedCopy.canDeleteRemote)
        XCTAssertFalse(afterDeleteSyncedCopy.summaryLabel.isEmpty)

        await store.backgroundRefresh()
        await store.flushForBackground()
        let after = await store.accountState()
        XCTAssertFalse(after.server.isEmpty)

        // Leaving a live note that never entered collaboration is harmless,
        // and the local edit fallback keeps saving normally.
        let suffix = String(UUID().uuidString.prefix(4))
        let note = try await store.createNote(parentID: nil, title: "Live fallback \(suffix)", body: "Offline body")
        await store.liveNoteLocalEdit(id: note.id, from: "Offline body", to: "Edited body")
        let update = await store.liveNotePoll(id: note.id, shown: "Edited body", selection: nil, typing: false)
        XCTAssertFalse(update.left)
        await store.liveNoteClosed(id: note.id)
        try await store.deleteFile(id: note.id)
    }

    func testPluginViewBridgeAttachmentsAndOrbs() async throws {
        let (store, _) = try await launchIsolatedStore()
        XCTAssertFalse(store.isDemo)
        let suffix = String(UUID().uuidString.prefix(4))

        // Bundled mobile plugins install and draw real pages.
        var pages = await store.pluginPages()
        for _ in 0..<40 where !pages.contains(where: { $0.pluginID == "tasks" }) {
            try await Task.sleep(nanoseconds: 100_000_000)
            await store.performSync(.deleteSyncedCopy)
        let afterDeleteSyncedCopy = await store.syncState()
        XCTAssertFalse(afterDeleteSyncedCopy.canDeleteRemote)
        XCTAssertFalse(afterDeleteSyncedCopy.summaryLabel.isEmpty)

        await store.backgroundRefresh()
            pages = await store.pluginPages()
        }
        let tasksPage = try XCTUnwrap(pages.first(where: { $0.pluginID == "tasks" }))
        XCTAssertEqual(tasksPage.title, "Tasks")

        let view = await store.pluginView(place: .page(pageID: tasksPage.pageID))
        guard case .loaded(let root) = view else {
            XCTFail("tasks page didn't draw: \(view)")
            return
        }
        XCTAssertEqual(root.kind.kindName, "panel")
        XCTAssertTrue(root.children.contains { $0.kind.kindName == "heading" })

        // Calendar contributes an Inbox section view through the bridge.
        var sections = await store.pluginInboxSections()
        for _ in 0..<30 where !sections.contains(where: { $0.pluginID == "calendar" }) {
            try await Task.sleep(nanoseconds: 100_000_000)
            await store.performSync(.deleteSyncedCopy)
        let afterDeleteSyncedCopy = await store.syncState()
        XCTAssertFalse(afterDeleteSyncedCopy.canDeleteRemote)
        XCTAssertFalse(afterDeleteSyncedCopy.summaryLabel.isEmpty)

        await store.backgroundRefresh()
            sections = await store.pluginInboxSections()
        }
        let inbox = try XCTUnwrap(sections.first(where: { $0.pluginID == "calendar" }))
        if case .failed(let message) = inbox.view {
            XCTFail("calendar inbox section didn't draw: \(message)")
        }

        // Enabling Chat and Orbs adds their real pages.
        let chatEnabled = await store.setPluginEnabled(id: "chat", enabled: true)
        let orbsEnabled = await store.setPluginEnabled(id: "orbs", enabled: true)
        XCTAssertTrue(chatEnabled)
        XCTAssertTrue(orbsEnabled)
        await store.performSync(.deleteSyncedCopy)
        let afterDeleteSyncedCopy = await store.syncState()
        XCTAssertFalse(afterDeleteSyncedCopy.canDeleteRemote)
        XCTAssertFalse(afterDeleteSyncedCopy.summaryLabel.isEmpty)
        for _ in 0..<40 {
            await store.backgroundRefresh()
            let next = await store.pluginPages()
            if next.contains(where: { $0.pluginID == "chat" }) && next.contains(where: { $0.pluginID == "orbs" }) {
                break
            }
            try await Task.sleep(nanoseconds: 100_000_000)
        }
        pages = await store.pluginPages()
        XCTAssertTrue(pages.contains { $0.pluginID == "chat" })
        XCTAssertTrue(pages.contains { $0.pluginID == "orbs" })

        // Orbs project real workspace data (without the legacy Default Orb) and provider choices.
        let homeValue = await store.orbsHome()
        let home = try XCTUnwrap(homeValue)
        XCTAssertFalse(home.composerPlace.name.isEmpty)
        let choices = await store.aiProviderChoices()
        XCTAssertFalse(choices.isEmpty)
        let orb = try await store.createOrb(title: "Bridge Orb \(suffix)")
        XCTAssertEqual(orb.title, "Bridge Orb \(suffix)")
        let orbs = await store.orbsList()
        XCTAssertTrue(orbs.contains { $0.id == orb.id })
        XCTAssertFalse(orbs.contains { $0.id == "orb_00000000000000000000000000" })
        let runs = await store.orbRuns(orbID: orb.id, limit: 5)
        XCTAssertTrue(runs.isEmpty)

        // Attachments write through the workspace engine and read back.
        let data = Data([0x89, 0x50, 0x4E, 0x47, 1, 2, 3, 4])
        let name = "bridge-\(suffix).png"
        let node = try await store.importAttachment(parentID: nil, name: name, data: data)
        let loaded = await store.fileData(id: node.id)
        XCTAssertEqual(loaded, data)
        let tree = await store.fileTree()
        XCTAssertTrue(tree.contains { $0.id == node.id && $0.kind == .image })
        try await store.deleteFile(id: node.id)

        // Members screen reachable; unavailable without a synced workspace.
        let members = await store.members()
        XCTAssertNotNil(members)
    }

    private func launchIsolatedStore() async throws -> (FFINouraStore, URL) {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("noura-ffi-test-\(UUID().uuidString)", isDirectory: true)
        let docs = root.appendingPathComponent("Documents", isDirectory: true)
        let appData = root.appendingPathComponent("AppData", isDirectory: true)
        try FileManager.default.createDirectory(at: docs, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: appData, withIntermediateDirectories: true)
        addTeardownBlock {
            try? FileManager.default.removeItem(at: root)
        }
        let store = try await FFINouraStore.launch(documentsURL: docs, appDataURL: appData)
        return (store, docs)
    }
}
#endif
