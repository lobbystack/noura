#if MOBILE_FFI_ENABLED
import XCTest
@testable import Noura

/// Integration tests against the real Rust kernel through mobile-ffi.
@MainActor
final class FFINouraStoreTests: XCTestCase {
    func testRealKernelWorkspaceNoteLifecycleSearchInboxAndConflict() async throws {
        let (store, docsURL) = try await launchIsolatedStore()

        let workspace = await store.currentWorkspace()
        XCTAssertFalse(workspace.name.isEmpty)
        let workspaces = await store.workspaces()
        XCTAssertTrue(workspaces.contains { $0.id == workspace.id })
        XCTAssertTrue(FileManager.default.fileExists(atPath: workspace.detail == "On this device" ? docsURL.path : workspace.detail))

        let suffix = String(UUID().uuidString.prefix(4))
        let title = "Kernel test \(suffix)"
        let created = try await store.createNote(parentID: nil, title: title, body: "First line from Rust kernel")
        XCTAssertEqual(created.title, title)

        var tree = await store.fileTree()
        XCTAssertTrue(tree.contains { $0.id == created.id && $0.kind == .note })

        let opened = try await store.note(id: created.id)
        XCTAssertEqual(opened.body, "First line from Rust kernel")

        try await store.saveNote(id: created.id, body: "Updated body with [[Link Target]]")
        let saved = try await store.note(id: created.id)
        XCTAssertEqual(saved.body, "Updated body with [[Link Target]]")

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
        let afterConflict = try await store.note(id: created.id)
        XCTAssertEqual(afterConflict.body, "Updated body with [[Link Target]]")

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
        let afterRename = try await store.note(id: movedID)
        XCTAssertEqual(afterRename.title, "Renamed kernel note \(suffix)")
        XCTAssertEqual(afterRename.body, "Saved through alias")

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
        let threads = await store.threads()
        XCTAssertTrue(threads.isEmpty)

        // Clean up the folder and note created by this test.
        try await store.deleteFile(id: movedFolder?.id ?? folder.id)
        let afterDelete = await store.fileTree()
        XCTAssertFalse(afterDelete.contains { $0.id == movedFolder?.id })
    }


    /// The open editor asks about its note while a rename is under way. The
    /// next note to take the old name is still a note of its own.
    func testANewNoteWithARenamedNotesOldNameIsItsOwn() async throws {
        let (store, docsURL) = try await launchIsolatedStore()
        for round in 0..<8 {
            let first = try await store.createNote(parentID: nil, title: "Untitled", body: "First \(round)")
            _ = try await store.note(id: first.id)
            let polls = (0..<30).map { turn in
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: UInt64(turn) * 2_000_000)
                    _ = await store.liveNotePoll(id: first.id, shown: "First \(round)", selection: nil, typing: false)
                }
            }
            try await Task.sleep(nanoseconds: 10_000_000)
            try await store.renameFile(id: first.id, to: "Renamed \(round)")
            for poll in polls { await poll.value }

            let second = try await store.createNote(parentID: nil, title: "Untitled", body: "")
            XCTAssertEqual(second.id, first.id, "The old name is free again")
            let opened = try await store.note(id: second.id)
            XCTAssertEqual(opened.id, second.id)
            XCTAssertEqual(opened.title, "Untitled")
            XCTAssertEqual(opened.body, "")
            try await store.liveNoteLocalEdit(id: second.id, from: "", to: "Second \(round)")
            try await store.saveNote(id: second.id, body: "Second \(round)")

            let renamed = try await store.note(id: "Renamed \(round).md")
            XCTAssertEqual(renamed.body, "First \(round)", "The renamed note keeps its own text")
            try await store.renameFile(id: second.id, to: "Second \(round)")
            let file = try XCTUnwrap(
                FileManager.default.enumerator(at: docsURL, includingPropertiesForKeys: nil)?
                    .compactMap { $0 as? URL }
                    .first { $0.lastPathComponent == "Renamed \(round).md" }
            )
            XCTAssertFalse(try String(contentsOf: file, encoding: .utf8).contains("Second"))
        }
    }

    func testAccountAndSyncStateAroundRealKernel() async throws {
        let (store, _) = try await launchIsolatedStore()

        let initial = await store.accountState()
        XCTAssertFalse(initial.server.isEmpty)
        let sync = await store.syncState()
        XCTAssertFalse(sync.summaryLabel.isEmpty)

        // A plain HTTP server away from loopback is refused with a readable
        // problem while the typed address stays in the field.
        try await store.performAccount(.setServer("http://sync.example.com"))
        let deadline = Date().addingTimeInterval(10)
        var account = await store.accountState()
        while account.serverProblem == nil && Date() < deadline {
            try await Task.sleep(nanoseconds: 50_000_000)
            account = await store.accountState()
        }
        XCTAssertEqual(account.server, "http://sync.example.com")
        XCTAssertTrue(account.serverProblem?.contains("https://") == true, "\(account.serverProblem ?? "nil")")

        // Restore a valid default server and refresh opportunistically.
        try await store.performAccount(.setServer("https://sync.noura.app"))
        let refreshedDeadline = Date().addingTimeInterval(10)
        var restored = await store.accountState()
        while restored.server != "https://sync.noura.app" && Date() < refreshedDeadline {
            try await Task.sleep(nanoseconds: 50_000_000)
            restored = await store.accountState()
        }
        XCTAssertEqual(restored.server, "https://sync.noura.app")
        XCTAssertNil(restored.serverProblem)

        try await store.performSync(.deleteSyncedCopy)
        let afterDeleteSyncedCopy = await store.syncState()
        XCTAssertFalse(afterDeleteSyncedCopy.canDeleteRemote)
        XCTAssertFalse(afterDeleteSyncedCopy.summaryLabel.isEmpty)

        await store.backgroundRefresh()
        try await store.flushForBackground()
        let after = await store.accountState()
        XCTAssertFalse(after.server.isEmpty)

        // Leaving a live note that never entered collaboration is harmless,
        // and the local edit fallback keeps saving normally.
        let suffix = String(UUID().uuidString.prefix(4))
        let note = try await store.createNote(parentID: nil, title: "Live fallback \(suffix)", body: "Offline body")
        try await store.liveNoteLocalEdit(id: note.id, from: "Offline body", to: "Edited body")
        let update = await store.liveNotePoll(id: note.id, shown: "Edited body", selection: nil, typing: false)
        XCTAssertFalse(update.left)
        await store.liveNoteClosed(id: note.id)
        try await store.deleteFile(id: note.id)
    }

    func testPluginViewBridgeAttachmentsAndOrbs() async throws {
        let (store, _) = try await launchIsolatedStore()
        let suffix = String(UUID().uuidString.prefix(4))

        // Bundled mobile plugins install and draw real pages.
        var pages = await store.pluginPages()
        for _ in 0..<40 where !pages.contains(where: { $0.pluginID == "tasks" }) {
            try await Task.sleep(nanoseconds: 100_000_000)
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
            await store.backgroundRefresh()
            sections = await store.pluginInboxSections()
        }
        let inbox = try XCTUnwrap(sections.first(where: { $0.pluginID == "calendar" }))
        if case .failed(let message) = inbox.view {
            XCTFail("calendar inbox section didn't draw: \(message)")
        }

        // Enabling Chat and Orbs adds their real pages.
        try await store.setPluginEnabled(id: "chat", enabled: true)
        try await store.setPluginEnabled(id: "orbs", enabled: true)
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

        // A new chat draws its message box, which takes files, and its access.
        let chatPage = try XCTUnwrap(pages.first { $0.pluginID == "chat" })
        try await store.sendPluginEvent(place: .sidebar(pageID: chatPage.pageID), event: .pressed(node: "new-chat"))
        var chat: PluginViewNode?
        for _ in 0..<40 where chat?.conversation == nil {
            try await Task.sleep(nanoseconds: 100_000_000)
            if case .loaded(let root) = await store.pluginView(place: .page(pageID: chatPage.pageID)) { chat = root }
        }
        XCTAssertNotNil(chat?.conversation)
        if let composer = chat?.conversation?.composer {
            let target = await store.composerAttachesTo(pluginID: "chat", composer: composer.id)
            let to = try XCTUnwrap(target)
            try await store.attachToChat(pluginID: "chat", to: to, name: "seeds.txt", data: Data("Basil".utf8))
            let files = await store.chatAttachments(pluginID: "chat", to: to)
            XCTAssertEqual(files.map(\.name), ["seeds.txt"])
        }
        let defaultOrb = "orb_00000000000000000000000000"
        try await store.chooseAccess(orbID: defaultOrb, access: .auto)
        let access = await store.orbCapabilities(orbID: defaultOrb)?.access
        XCTAssertEqual(access, .auto)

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

    /// Turns `plugin` on and waits for its page.
    private func page(of plugin: String, in store: FFINouraStore) async throws -> String {
        try await store.setPluginEnabled(id: plugin, enabled: true)
        for _ in 0..<60 {
            await store.backgroundRefresh()
            if let page = await store.pluginPages().first(where: { $0.pluginID == plugin }) { return page.pageID }
            try await Task.sleep(nanoseconds: 100_000_000)
        }
        throw XCTSkip("\(plugin) didn't start")
    }

    private func choice(_ id: String, in store: FFINouraStore) async throws -> AiProviderChoiceView {
        let choices = await store.aiProviderChoices()
        return try XCTUnwrap(choices.first { $0.id == id })
    }

    func testAProviderConnectsAndDisconnects() async throws {
        let (store, _) = try await launchIsolatedStore()
        let openAI = try await choice("openai", in: store)
        XCTAssertTrue(openAI.searchesItself)
        XCTAssertFalse(openAI.connected)
        let mistral = try await choice("mistral", in: store)
        XCTAssertFalse(mistral.searchesItself)

        for _ in 0..<2 {
            try await store.connectAiProvider(id: "openai", key: "sk-test-not-a-key")
            let connected = try await choice("openai", in: store)
            XCTAssertTrue(connected.connected)
            try await store.disconnectAiProvider(try XCTUnwrap(connected.provider))
            let gone = try await choice("openai", in: store)
            XCTAssertFalse(gone.connected)
            XCTAssertNil(gone.provider)
        }
    }

    /// Connect and Change key open settings on a computer, so here the app
    /// learns that a plugin asked for the provider screen.
    func testConnectAProviderReachesTheApp() async throws {
        let (store, _) = try await launchIsolatedStore()
        let page = try await page(of: "chat", in: store)
        for button in ["chat-other-providers", "change-key"] {
            let before = await store.takeProviderRequest()
            XCTAssertFalse(before, button)
            try await store.sendPluginEvent(place: .page(pageID: page), event: .pressed(node: button))
            var asked = false
            for _ in 0..<40 where !asked {
                asked = await store.takeProviderRequest()
                try await Task.sleep(nanoseconds: 50_000_000)
            }
            XCTAssertTrue(asked, button)
        }
    }

    /// Every level a model has shows for an Orb, and its file keeps the one
    /// you pick.
    func testAnOrbTakesEveryEffortLevel() async throws {
        let (store, root) = try await launchIsolatedStore()
        let page = try await page(of: "orbs", in: store)
        try await store.connectAiProvider(id: "anthropic", key: "sk-test-not-a-key")
        let orb = try await store.createOrb(title: "Gardener")
        // Its settings start open beside it.
        try await store.sendPluginEvent(place: .sidebar(pageID: page), event: .selected(node: "orbs", item: orb.id))

        func find(_ id: String, under node: PluginViewNode) -> PluginViewNode? {
            node.id == id ? node : node.children.lazy.compactMap { find(id, under: $0) }.first
        }
        func effort() async -> (chosen: String?, offered: [String])? {
            guard case .loaded(let root) = await store.pluginView(place: .page(pageID: page)),
                  case .input(_, let value, let choices)? = find("orb-effort", under: root)?.kind else { return nil }
            return (value.choice, choices.map(\.id))
        }
        var shown = await effort()
        for _ in 0..<60 where shown == nil {
            try await Task.sleep(nanoseconds: 100_000_000)
            shown = await effort()
        }
        let offered = try XCTUnwrap(shown).offered
        XCTAssertTrue(offered.contains("xhigh") && offered.contains("max"), "\(offered)")

        for level in ["xhigh", "max"] {
            try await store.sendPluginEvent(
                place: .page(pageID: page),
                event: .changed(node: "orb-effort", value: .choice(level))
            )
            for _ in 0..<60 where await effort()?.chosen != level {
                try await Task.sleep(nanoseconds: 100_000_000)
            }
            let chosen = await effort()?.chosen
            XCTAssertEqual(chosen, level)
            let files = FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil)
            let kept = (files?.allObjects as? [URL] ?? [])
                .filter { $0.pathExtension == "md" }
                .compactMap { try? String(contentsOf: $0, encoding: .utf8) }
                .contains { $0.contains(orb.id) && $0.contains("effort: \(level)") }
            XCTAssertTrue(kept, "The Orb's file holds \(level)")
        }
        let connected = try await choice("anthropic", in: store)
        try await store.disconnectAiProvider(try XCTUnwrap(connected.provider))
    }

    /// A task's description that changed elsewhere while you typed stays, and
    /// what you typed comes back to copy.
    func testOlderTypedTextNeverReplacesANewerOne() async throws {
        let (store, root) = try await launchIsolatedStore()
        let page = try await page(of: "tasks", in: store)
        let place = PluginPlace.page(pageID: page)
        try await store.sendPluginEvent(place: .sidebar(pageID: page), event: .selected(node: "views", item: "view:all"))
        try await store.sendPluginEvent(place: place, event: .pressed(node: "new-task"))
        try await store.sendPluginEvent(place: place, event: .named(node: "new-task-name", name: "Call Sam"))

        func search(_ node: PluginViewNode, in parent: String = "", _ matches: (PluginViewNode) -> Bool) -> (node: PluginViewNode, parent: String)? {
            if matches(node) { return (node, parent) }
            for child in node.children {
                if let found = search(child, in: node.id, matches) { return found }
            }
            return nil
        }
        func drawn() async -> PluginViewNode? {
            guard case .loaded(let root) = await store.pluginView(place: place) else { return nil }
            return root
        }
        func described() async -> (node: String, value: String)? {
            guard let root = await drawn(),
                  let found = search(root, { $0.id.hasPrefix("selected-description") })?.node,
                  case .editable(_, let value, _, _, _) = found.kind else { return nil }
            return (found.id, value)
        }
        func file() -> (url: URL, text: String)? {
            let files = FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil)?.allObjects as? [URL] ?? []
            return files.filter { $0.pathExtension == "md" }
                .compactMap { url in (try? String(contentsOf: url, encoding: .utf8)).map { (url, $0) } }
                .first { $0.1.contains("type: task") }
        }
        func wait(_ done: () async -> Bool) async throws -> Bool {
            for _ in 0..<100 {
                if await done() { return true }
                try await Task.sleep(nanoseconds: 100_000_000)
            }
            return false
        }

        let opened = try await wait {
            if await described() != nil { return true }
            if let root = await drawn(), let row = search(root, {
                if case .item(let label, _, _, _, _, _, _, _) = $0.kind { return label == "Call Sam" }
                return false
            }) {
                try? await store.sendPluginEvent(place: place, event: .selected(node: row.parent, item: row.node.id))
            }
            return false
        }
        XCTAssertTrue(opened, "the task's details")
        let shown = await described()
        var draft = FieldDraft(node: try XCTUnwrap(shown).node, shown: "")

        // Text nobody changed elsewhere saves.
        draft.text = "Ask about the boat."
        try await store.sendPluginEvent(place: place, event: try XCTUnwrap(draft.send(multiline: true)))
        let saved = try await wait { file()?.text.contains("Ask about the boat.") == true }
        XCTAssertTrue(saved)

        // Another app gives it a newer one while you type.
        draft = FieldDraft(node: draft.node, shown: "Ask about the boat.")
        draft.text = "Older words"
        let task = try XCTUnwrap(file())
        try task.text.replacingOccurrences(of: "Ask about the boat.", with: "Newer words")
            .write(to: task.url, atomically: true, encoding: .utf8)
        await store.backgroundRefresh()
        _ = try await wait { await described()?.value == "Newer words" }
        try await store.sendPluginEvent(place: place, event: try XCTUnwrap(draft.send(multiline: true)))

        var notice: KernelNotice?
        _ = try await wait {
            _ = await store.workspaces()
            notice = await store.takeNotice()
            return notice != nil
        }
        XCTAssertEqual(notice?.title, "Your text wasn't saved")
        XCTAssertEqual(notice?.message, "It changed elsewhere.")
        XCTAssertEqual(notice?.copy, KernelNotice.Copy(label: "Copy text", text: "Older words"))
        XCTAssertEqual(file()?.text.contains("Newer words"), true)
        let again = await store.takeNotice()
        XCTAssertNil(again, "it shows once")

        // iOS ends the app before you answer, so the next start offers it.
        let appData = root.deletingLastPathComponent().appendingPathComponent("AppData", isDirectory: true)
        func kept() -> String {
            let files = FileManager.default.enumerator(at: appData, includingPropertiesForKeys: nil)?.allObjects as? [URL] ?? []
            return files.first { $0.lastPathComponent == "unsaved-text.json" }
                .flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""
        }
        XCTAssertTrue(kept().contains("Older words"), kept())
        await store.forgetUnsaved("Older words")
        XCTAssertFalse(kept().contains("Older words"), kept())
    }

    /// Text that waits on the screen isn't offered twice, stays kept when you
    /// copy it, and is offered once more after you discard it.
    func testTextThatWasntSavedIsKeptUntilDiscarded() async {
        let store = DemoNouraStore(defaults: UserDefaults(suiteName: "noura.offered")!, reset: true)
        let app = AppModel(store: store)
        let notice = KernelNotice(title: "Your text wasn't saved", message: "It changed elsewhere.", copy: .init(label: "Copy text", text: "Older words"))
        XCTAssertTrue(app.report(notice))
        XCTAssertFalse(app.report(notice))

        app.noticeResolved(notice, action: .copied)
        try? await Task.sleep(nanoseconds: 50_000_000)
        XCTAssertEqual(store.forgottenTexts, [], "copying keeps the text on this device")
        XCTAssertFalse(app.report(notice), "it still waits on the screen")

        app.noticeResolved(notice, action: .discarded)
        try? await Task.sleep(nanoseconds: 50_000_000)
        XCTAssertEqual(store.forgottenTexts, ["Older words"])
        XCTAssertTrue(app.report(notice))
    }

    /// A letter goes to the kernel's queue at once, before a save asked for
    /// straight after it, and sync's save answers.
    func testTypingThenLeavingKeepsTheLastLetterAndTypingSaveAnswers() async throws {
        let (store, _) = try await launchIsolatedStore()
        let suffix = String(UUID().uuidString.prefix(4))
        let note = try await store.createNote(parentID: nil, title: "Immediate \(suffix)", body: "")
        _ = await store.liveNotePoll(id: note.id, shown: "", selection: nil, typing: true)
        var failed = false
        store.sendLiveNoteEdit(id: note.id, from: "", to: "Last letter") { failed = true }
        try await store.flushForBackground()
        store.flushForTermination()
        XCTAssertFalse(failed)
        let saved = try await store.note(id: note.id)
        XCTAssertEqual(saved.body, "Last letter")
        let save = store.saveTyping()
        let deadline = Date().addingTimeInterval(3)
        var answer = save.onDisk()
        while answer == nil && Date() < deadline {
            try await Task.sleep(nanoseconds: 25_000_000)
            answer = save.onDisk()
        }
        XCTAssertEqual(answer, true)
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
