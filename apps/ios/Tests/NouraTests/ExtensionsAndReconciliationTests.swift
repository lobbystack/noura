import SwiftUI
import XCTest
@testable import Noura

@MainActor
final class ExtensionsAndReconciliationTests: XCTestCase {
    func testCanonicalMarkdownCaptureFormatAndSanitization() throws {
        // ULID format: note_<26 lowercase Crockford base32 chars>, first char in 0..7.
        let noteID = QuickCaptureWriter.generateNoteID()
        XCTAssertTrue(noteID.hasPrefix("note_"))
        let ulidPart = String(noteID.dropFirst("note_".count))
        XCTAssertEqual(ulidPart.count, 26)
        XCTAssertEqual(ulidPart, ulidPart.lowercased())
        let allowed = CharacterSet(charactersIn: "0123456789abcdefghjkmnpqrstvwxyz")
        XCTAssertTrue(ulidPart.unicodeScalars.allSatisfy { allowed.contains($0) })
        if let first = ulidPart.first {
            XCTAssertTrue("01234567".contains(first), "ULID timestamp overflow char: \(first)")
        }

        // Filename sanitization matches workspace-format::normalize_file_name.
        XCTAssertEqual(QuickCaptureWriter.sanitizeFileName("..  /bad\\:name*?\"<>|.. "), "badname")
        XCTAssertEqual(QuickCaptureWriter.sanitizeFileName("CON"), "CON_")
        XCTAssertEqual(QuickCaptureWriter.sanitizeFileName("com1.md"), "com1_.md")
        XCTAssertEqual(QuickCaptureWriter.sanitizeFileName("   ...   ", fallback: "Captured note"), "Captured note")
        let overlong = String(repeating: "a", count: 250)
        XCTAssertEqual(QuickCaptureWriter.sanitizeFileName(overlong).count, 200)

        let tempRoot = FileManager.default.temporaryDirectory
            .appendingPathComponent("noura-capture-test-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tempRoot) }

        let date = Date(timeIntervalSince1970: 1_797_473_700) // 2026-12-17T02:15:00Z
        let pngBytes = Data([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])
        let input = QuickCaptureInput(
            title: "Shared: Design / Notes?",
            text: "Key takeaways from the article.\r\nSecond line.",
            url: URL(string: "https://noura.app/docs?a=1&b=2"),
            source: "share-extension",
            attachments: [
                QuickCaptureAttachment(filename: "../diagram.png", data: pngBytes, isImage: true)
            ],
            createdAt: date
        )

        let first = try QuickCaptureWriter.writeCapture(
            input,
            toInboxDirectory: tempRoot,
            coordinateWithFileCoordinator: false
        )
        XCTAssertEqual(first.filename, "Shared Design  Notes.md")
        XCTAssertTrue(FileManager.default.fileExists(atPath: first.noteURL.path))
        XCTAssertEqual(first.attachmentURLs.count, 1)
        XCTAssertTrue(FileManager.default.fileExists(atPath: first.attachmentURLs[0].path))
        XCTAssertEqual(try Data(contentsOf: first.attachmentURLs[0]), pngBytes)

        // Verify canonical frontmatter layout & LF body with no synthetic heading.
        let written = try String(contentsOf: first.noteURL, encoding: .utf8)
        XCTAssertFalse(written.contains("\r\n"))
        let expectedFrontmatter = [
            "---",
            "id: \(first.objectID)",
            "type: note",
            "source: share-extension",
            "url: https://noura.app/docs?a=1&b=2",
            "created: 2026-12-17T02:15:00Z",
            "updated: 2026-12-17T02:15:00Z",
            "---"
        ].joined(separator: "\n")
        XCTAssertTrue(written.hasPrefix(expectedFrontmatter + "\n"), "Unexpected frontmatter:\n\(written)")
        XCTAssertTrue(written.contains("[Shared: Design / Notes?](https://noura.app/docs?a=1&b=2)"))
        XCTAssertTrue(written.contains("Key takeaways from the article.\nSecond line."))
        XCTAssertTrue(written.contains("![diagram.png](Attachments/diagram.png)"))

        // Second capture with the same title deduplicates instead of overwriting.
        let second = try QuickCaptureWriter.writeCapture(
            input,
            toInboxDirectory: tempRoot,
            coordinateWithFileCoordinator: false
        )
        XCTAssertEqual(second.filename, "Shared Design  Notes 2.md")
        XCTAssertNotEqual(first.objectID, second.objectID)

        // Zero SQLite files in the shared inbox directory.
        let allFiles = FileManager.default.enumerator(at: tempRoot, includingPropertiesForKeys: nil)?
            .compactMap { $0 as? URL } ?? []
        XCTAssertFalse(allFiles.contains { $0.pathExtension.lowercased().contains("sqlite") })
    }

    #if MOBILE_FFI_ENABLED
    func testQuickCaptureIngestionIntoLocalCoreWorkspace() async throws {
        let home = FileManager.default.temporaryDirectory
            .appendingPathComponent("noura-kernel-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: home) }
        let documents = home.appendingPathComponent("Documents", isDirectory: true)
        let appData = home.appendingPathComponent("AppData", isDirectory: true)
        for folder in [documents, appData] {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        }
        let store = try await FFINouraStore.launch(documentsURL: documents, appDataURL: appData)
        let workspaceRootPath = try XCTUnwrap(store.activeWorkspaceRootPath)
        let workspaceRoot = URL(fileURLWithPath: workspaceRootPath, isDirectory: true)

        let stagedInbox = FileManager.default.temporaryDirectory
            .appendingPathComponent("noura-staged-inbox-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: stagedInbox) }

        let marker = "CaptureMarker\(UUID().uuidString.prefix(8))"
        let title = "Captured \(marker)"
        let pngBytes = Data([0x89, 0x50, 0x4E, 0x47, 0x01, 0x02, 0x03, 0x04])
        let capture = try QuickCaptureWriter.writeCapture(
            QuickCaptureInput(
                title: title,
                text: "Captured body containing \(marker).",
                url: URL(string: "https://example.org/\(marker)"),
                source: "share-extension",
                attachments: [
                    QuickCaptureAttachment(filename: "shot-\(marker).png", data: pngBytes, isImage: true)
                ]
            ),
            toInboxDirectory: stagedInbox,
            coordinateWithFileCoordinator: false
        )

        let ingestedPaths = try QuickCaptureInbox.ingest(
            from: stagedInbox,
            intoWorkspaceRoot: workspaceRoot
        )
        XCTAssertEqual(ingestedPaths.count, 1)
        let ingestedPath = try XCTUnwrap(ingestedPaths.first)
        XCTAssertTrue(ingestedPath.hasPrefix("Inbox/"))
        XCTAssertFalse(FileManager.default.fileExists(atPath: capture.noteURL.path))

        // Reconcile through local-core and verify the note + attachment appear in the workspace.
        await store.backgroundRefresh()

        let tree = await store.fileTree()
        XCTAssertTrue(tree.contains { $0.id == ingestedPath && $0.kind == .note })
        let attachmentRelativePath = "Inbox/Attachments/shot-\(marker).png"
        XCTAssertTrue(tree.contains { $0.id == attachmentRelativePath && $0.kind == .image })

        let loadedNote = try await store.note(id: ingestedPath)
        XCTAssertEqual(loadedNote.title, title)
        XCTAssertTrue(loadedNote.body.contains(marker))
        XCTAssertTrue(loadedNote.body.contains("![shot-\(marker).png](Attachments/shot-\(marker).png)"))

        let loadedAttachment = await store.fileData(id: attachmentRelativePath)
        XCTAssertEqual(loadedAttachment, pngBytes)

        let searchGroups = await store.search(query: marker)
        XCTAssertTrue(searchGroups.contains { group in
            group.results.contains { $0.targetID == ingestedPath }
        }, "local-core FTS5 search should index the ingested canonical capture note")

        // Clean up ingested note and attachment from the workspace.
        try await store.deleteFile(id: ingestedPath)
        try await store.deleteFile(id: attachmentRelativePath)
    }
    #endif

    func testDeepLinksCaptureAndWorkspace() async throws {
        let suite = "NouraDeepLinkTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        let app = AppModel(store: store, defaults: defaults)
        await app.start()
        defer { app.suspendFilePresentation() }

        XCTAssertFalse(app.handle(url: URL(string: "https://noura.app")!))

        XCTAssertTrue(app.handle(url: URL(string: "noura://capture?mode=task")!))
        XCTAssertEqual(app.selectedTab, .tasks)
        XCTAssertEqual(app.sidebarSelection, .plugin(.tasks))

        let initialCount = app.files.count
        XCTAssertTrue(app.handle(url: URL(string: "noura://capture?title=Quick%20Idea&body=Hello")!))
        XCTAssertEqual(app.selectedTab, .files)
        XCTAssertEqual(app.sidebarSelection, .files)
        for _ in 0..<20 where app.files.count == initialCount {
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertTrue(app.files.contains { $0.title == "Quick Idea" })
        XCTAssertNotNil(app.pendingNoteID)

        // Direct plugin tab deep links select pinned tabs or open a sheet for unpinned ones.
        XCTAssertTrue(app.handle(url: URL(string: "noura://calendar")!))
        XCTAssertEqual(app.selectedTab, .calendar)
        XCTAssertEqual(app.sidebarSelection, .plugin(.calendar))

        XCTAssertTrue(app.handle(url: URL(string: "noura://orbs")!))
        XCTAssertEqual(app.presentedPluginRoute, .orbs)
        XCTAssertEqual(app.sidebarSelection, .plugin(.orbs))
        app.presentedPluginRoute = nil

        XCTAssertTrue(app.handle(url: URL(string: "noura://chat")!))
        XCTAssertEqual(app.presentedPluginRoute, .chat)
        XCTAssertEqual(app.sidebarSelection, .plugin(.chat))
        app.presentedPluginRoute = nil

        XCTAssertTrue(app.handle(url: URL(string: "noura://projects")!))
        XCTAssertEqual(app.selectedTab, .plugin("projects"))
        XCTAssertEqual(app.sidebarSelection, .plugin(.projects))

        // Search and Settings open as sheets without dropping the active tab.
        XCTAssertTrue(app.handle(url: URL(string: "noura://search?q=roadmap")!))
        XCTAssertTrue(app.showingSearch)
        XCTAssertEqual(app.pendingSearchQuery, "roadmap")
        XCTAssertEqual(app.selectedTab, .plugin("projects"))
        app.showingSearch = false

        XCTAssertTrue(app.handle(url: URL(string: "noura://settings/interface")!))
        XCTAssertTrue(app.showingSettings)
        XCTAssertEqual(app.pendingSettingsPage, "interface")
        app.showingSettings = false

        // Legacy noura://inbox links route to Files home.
        app.selectedTab = .tasks
        app.sidebarSelection = .search
        XCTAssertTrue(app.handle(url: URL(string: "noura://inbox")!))
        XCTAssertEqual(app.selectedTab, .files)
        XCTAssertEqual(app.sidebarSelection, .files)

        XCTAssertTrue(app.handle(url: URL(string: "noura://files")!))
        XCTAssertEqual(app.selectedTab, .files)

        XCTAssertTrue(app.handle(url: URL(string: "noura://workspace")!))
        XCTAssertEqual(app.selectedTab, .files)

        XCTAssertTrue(app.handle(url: URL(string: "noura://workspace/ws-field/note/f-field-note")!))
        for _ in 0..<20 where app.currentWorkspace?.id != "ws-field" {
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertEqual(app.currentWorkspace?.id, "ws-field")
        XCTAssertEqual(app.pendingNoteID, "f-field-note")
    }

    func testTabBarPreferencesPersistenceAndDisabling() async {
        let suite = "NouraTabBarTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        let app = AppModel(store: store, defaults: defaults)
        await app.start()
        defer { app.suspendFilePresentation() }

        // Until you choose, the first plugins that are on fill the tab bar.
        XCTAssertEqual(app.tabBarPlugins.map(\.id), ["tasks", "calendar", "projects"])
        XCTAssertFalse(app.hasCustomTabBarPlugins)
        app.setPluginInTabBar("projects", visible: false)
        XCTAssertEqual(app.tabBarPlugins.map(\.id), ["tasks", "calendar"])
        XCTAssertTrue(app.canAddMoreTabBarPlugins)

        // Pinning a third plugin fills the 4-tab limit (Files + 3 plugins).
        app.setPluginInTabBar("projects", visible: true)
        XCTAssertEqual(app.tabBarPlugins.map(\.id), ["tasks", "calendar", "projects"])
        XCTAssertFalse(app.canAddMoreTabBarPlugins)

        // Enable Orbs and Chat and confirm pinning respects the 3-plugin cap.
        app.plugins = app.plugins.map { plugin in
            var copy = plugin
            if copy.id == "orbs" || copy.id == "chat" { copy.enabled = true }
            return copy
        }
        // The tabs you chose stay, and the workspace menu opens the others.
        XCTAssertEqual(app.tabBarPlugins.map(\.id), ["tasks", "calendar", "projects"])
        XCTAssertEqual(app.pluginsOutsideTabBar, [.chat, .orbs])
        XCTAssertFalse(app.canAddMoreTabBarPlugins)

        // Removing the tab you're on returns to Files, and Chat takes its place.
        app.selectedTab = .projects
        app.setPluginInTabBar("projects", visible: false)
        XCTAssertEqual(app.selectedTab, .files)
        app.setPluginInTabBar("chat", visible: true)
        XCTAssertEqual(app.tabBarPlugins.map(\.id), ["tasks", "calendar", "chat"])

        // Disabling Chat removes it from the tab bar immediately and returns to Files.
        app.selectedTab = .chat
        app.plugins = app.plugins.map { plugin in
            var copy = plugin
            if copy.id == "chat" { copy.enabled = false }
            return copy
        }
        app.setPluginInTabBar("projects", visible: true)
        XCTAssertEqual(app.tabBarPlugins.map(\.id), ["tasks", "calendar", "projects"])
        XCTAssertEqual(app.selectedTab, .files)

        // Custom selection persists across AppModel launches (active tabs capped at 3 plugins).
        let reloaded = AppModel(store: store, defaults: defaults)
        await reloaded.start()
        defer { reloaded.suspendFilePresentation() }
        XCTAssertEqual(reloaded.tabBarPlugins.map(\.id), ["tasks", "calendar", "projects"])
        XCTAssertEqual(reloaded.tabBarPlugins.count, AppModel.maxTabBarPlugins)

        reloaded.resetTabBarPlugins()
        XCTAssertNil(reloaded.pinnedTabPluginIDs)
        XCTAssertEqual(reloaded.tabBarPlugins.map(\.id), ["tasks", "calendar", "projects"])
    }

    /// A field sends only what you typed in it, with the text it showed when
    /// you began, so a newer one from elsewhere stays.
    func testADraftSendsOnlyWhatYouTyped() {
        var draft = FieldDraft(node: "selected-title:task_1", shown: "Call Sam")
        XCTAssertNil(draft.send(required: true), "a field you never touched sends nothing")

        draft.text = "Call Sam back "
        XCTAssertEqual(
            draft.send(required: true),
            .changed(node: "selected-title:task_1", value: .text("Call Sam back"), over: "Call Sam")
        )
        XCTAssertNil(draft.send(required: true), "it goes once")

        draft.text = "Write to Sam"
        XCTAssertEqual(draft.send(required: true)?.over, "Call Sam back")
        draft.text = "  "
        XCTAssertNil(draft.send(required: true), "a title is never empty")

        var notes = FieldDraft(node: "event-notes:event_1", shown: "Room 2")
        notes.text = ""
        XCTAssertEqual(
            notes.send(multiline: true),
            .changed(node: "event-notes:event_1", value: .multiline(""), over: "Room 2")
        )
    }

    func testFailuresAreShownAndUnsavedTextIsKept() async throws {
        let suite = "NouraProblemTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        let app = AppModel(store: store, defaults: defaults)
        app.setLanguage(.en)
        await app.start()
        defer {
            app.suspendFilePresentation()
            ProblemAlert.window?.isHidden = true
            ProblemAlert.window?.rootViewController = nil
            ProblemAlert.window = nil
        }

        store.pluginEventFailure = .kernel("The plugin stopped.")
        await app.sendPluginEvent(place: .page(pageID: "tasks:main"), event: .pressed(node: "new-task"))
        XCTAssertEqual(app.problem, "The plugin stopped.")

        // An editor that closes with text its note can't take puts the text
        // in a note beside it.
        let note = try await app.createNote(parentID: nil, title: "Draft", body: "Before")
        store.saveFailure = .conflict("The note changed.")
        await app.saveClosedNote(id: note.id, title: note.title, body: "Typed last")
        XCTAssertEqual(app.problem, "“Draft” couldn't save, so your text is in “Draft 2”.")
        let kept = try XCTUnwrap(app.files.first { $0.title == "Draft 2" })
        let keptNote = try await store.note(id: kept.id)
        XCTAssertEqual(keptNote.body, "Typed last")
        let original = try await store.note(id: note.id)
        XCTAssertEqual(original.body, "Before")
    }

    func testWidgetOnlyClaimsAFreeDayItKnowsAbout() {
        var snapshot = WidgetWorkspaceSnapshot.empty
        XCTAssertFalse(snapshot.knowsTasks(on: Date()))
        snapshot.tasksKnown = true
        snapshot.updatedAt = Date()
        XCTAssertTrue(snapshot.knowsTasks(on: Date()))
        XCTAssertFalse(snapshot.knowsTasks(on: Date().addingTimeInterval(86_400)))
        snapshot.tasksKnown = nil
        XCTAssertFalse(snapshot.knowsTasks(on: Date()))
    }

    func testUniversalNewMenuActionsAndDetailVisibility() async throws {
        let suite = "NouraNewMenuTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        let app = AppModel(store: store, defaults: defaults)
        await app.start()
        defer { app.suspendFilePresentation() }

        XCTAssertFalse(app.isShowingDetailScreen)
        let token = UUID()
        app.activeDetailScreens.insert(token)
        XCTAssertTrue(app.isShowingDetailScreen)
        app.activeDetailScreens.remove(token)
        XCTAssertFalse(app.isShowingDetailScreen)

        // New buttons press the plugin's own button, then name the item.
        try await app.createTaskFromNewMenu(title: "  Menu task ")
        XCTAssertEqual(store.sentEvents, [.pressed(node: "new-task"), .named(node: "new-task-name", name: "Menu task")])
        XCTAssertEqual(app.selectedTab, .tasks)

        try await app.createProjectFromNewMenu(title: "Menu project")
        XCTAssertEqual(store.sentEvents.last, .named(node: "new-project-name", name: "Menu project"))

        app.createEventFromNewMenu()
        XCTAssertEqual(app.selectedTab, .calendar)
        for _ in 0..<20 where store.sentEvents.last != .pressed(node: "new-event") {
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertEqual(store.sentEvents.last, .pressed(node: "new-event"))

        let fileCountBefore = app.files.count
        app.createNoteFromNewMenu()
        XCTAssertEqual(app.selectedTab, .files)
        for _ in 0..<20 where app.files.count == fileCountBefore {
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertNotNil(app.pendingNoteID)
    }

    func testCalendarEntryParserAllDayAndTimed() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current

        let allDay = CalendarEntryParser.parseEntry(
            id: "task-1",
            title: "Submit report",
            start: "2026-12-20",
            end: "2026-12-22",
            color: "orange",
            calendar: calendar
        )
        XCTAssertNotNil(allDay)
        XCTAssertEqual(allDay?.isAllDay, true)
        XCTAssertEqual(allDay?.timeLabel, "All day")
        let dec20 = CalendarEntryParser.parseDay("2026-12-20", calendar: calendar)!
        let dec21 = CalendarEntryParser.parseDay("2026-12-21", calendar: calendar)!
        let dec22 = CalendarEntryParser.parseDay("2026-12-22", calendar: calendar)!
        let dec23 = CalendarEntryParser.parseDay("2026-12-23", calendar: calendar)!
        XCTAssertTrue(allDay!.occurs(on: dec20, calendar: calendar))
        XCTAssertTrue(allDay!.occurs(on: dec21, calendar: calendar))
        XCTAssertTrue(allDay!.occurs(on: dec22, calendar: calendar))
        XCTAssertFalse(allDay!.occurs(on: dec23, calendar: calendar))

        let timed = CalendarEntryParser.parseEntry(
            id: "evt-1",
            title: "Design sync",
            start: "2026-12-20T14:00:00",
            end: "2026-12-20T15:30:00",
            color: "indigo",
            calendar: calendar
        )
        XCTAssertNotNil(timed)
        XCTAssertEqual(timed?.isAllDay, false)
        XCTAssertTrue(timed!.occurs(on: dec20, calendar: calendar))
        XCTAssertEqual(timed!.endDate.timeIntervalSince(timed!.startDate), 5400, accuracy: 1)

        let isoTimed = CalendarEntryParser.parseEntry(
            id: "evt-2",
            title: "Standup",
            start: "2026-12-20T09:00:00Z",
            end: nil,
            color: "green",
            calendar: calendar
        )
        XCTAssertNotNil(isoTimed)
        XCTAssertEqual(isoTimed!.endDate.timeIntervalSince(isoTimed!.startDate), 3600, accuracy: 1)
    }

    func testCalendarMonthHelperAndOverflowLayout() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.firstWeekday = 1
        calendar.timeZone = .current

        let dec2026 = CalendarMonthHelper.monthDate(fromKey: "2026-12", calendar: calendar)!
        let jan2027 = CalendarMonthHelper.monthDate(fromKey: "2027-01", calendar: calendar)!

        XCTAssertEqual(CalendarMonthHelper.monthKey(for: dec2026, calendar: calendar), "2026-12")
        XCTAssertEqual(CalendarMonthHelper.monthDelta(from: dec2026, to: jan2027, calendar: calendar), 1)
        XCTAssertEqual(CalendarMonthHelper.monthDelta(from: jan2027, to: dec2026, calendar: calendar), -1)

        let range = CalendarMonthHelper.monthRange(around: dec2026, radius: 12, calendar: calendar)
        XCTAssertEqual(range.count, 25)
        XCTAssertEqual(CalendarMonthHelper.monthKey(for: range[12], calendar: calendar), "2026-12")

        let decWeeks = CalendarMonthHelper.weeks(for: dec2026, calendar: calendar)
        XCTAssertEqual(decWeeks.count, 5)
        XCTAssertNil(decWeeks[0][0])
        XCTAssertNil(decWeeks[0][1])
        XCTAssertNotNil(decWeeks[0][2]) // Dec 1, 2026 is Tuesday
        XCTAssertNotNil(decWeeks[4][4]) // Dec 31, 2026 is Thursday
        XCTAssertNil(decWeeks[4][5])

        XCTAssertEqual(CalendarMonthHelper.monthTitle(for: dec2026, referenceDate: dec2026, calendar: calendar), "December")
        XCTAssertEqual(CalendarMonthHelper.monthTitle(for: jan2027, referenceDate: dec2026, calendar: calendar), "January 2027")

        let fitThree = CalendarMonthHelper.visiblePillLayout(entryCount: 3, rowHeight: 108)
        XCTAssertEqual(fitThree.shown, 3)
        XCTAssertEqual(fitThree.overflow, 0)

        let overflowFive = CalendarMonthHelper.visiblePillLayout(entryCount: 5, rowHeight: 108)
        XCTAssertEqual(overflowFive.shown, 2)
        XCTAssertEqual(overflowFive.overflow, 3)
        let renderedHeight = 38 + CGFloat(overflowFive.shown) * 16 + CGFloat(overflowFive.shown) * 2 + 14 + 6
        XCTAssertLessThanOrEqual(renderedHeight, 108)

        let dec24 = CalendarEntryParser.parseDay("2026-12-24", calendar: calendar)!
        XCTAssertEqual(CalendarMonthHelper.dayKey(for: dec24, calendar: calendar), "2026-12-24")
        let weekOfDec24 = CalendarMonthHelper.weekDays(containing: dec24, calendar: calendar)
        XCTAssertEqual(weekOfDec24.count, 7)
        XCTAssertEqual(CalendarMonthHelper.dayKey(for: weekOfDec24[0], calendar: calendar), "2026-12-20")
        XCTAssertEqual(CalendarMonthHelper.dayKey(for: weekOfDec24[6], calendar: calendar), "2026-12-26")
        XCTAssertTrue(CalendarMonthHelper.dayBannerText(for: dec24, calendar: calendar).contains("2026"))
    }

    func testFilePresenterDetectsExternalCoordinatedWrite() async throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("noura-presenter-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }

        let reconciled = expectation(description: "NSFilePresenter triggers reconciliation")
        reconciled.assertForOverFulfill = false
        var observedURL: URL?

        let coordinator = WorkspaceFilePresenterCoordinator(debounceNanoseconds: 20_000_000) { url in
            observedURL = url
            reconciled.fulfill()
        }
        coordinator.updatePresentedDirectories(workspaceRoot: directory, sharedInbox: nil)
        coordinator.resume()
        defer { coordinator.stop() }

        let externalFile = directory.appendingPathComponent("External Capture.md")
        // iOS registers a presenter in another process and doesn't say when it
        // is done, so write again until the change arrives.
        for attempt in 0..<30 where observedURL == nil {
            var coordinationError: NSError?
            var writeError: Error?
            NSFileCoordinator(filePresenter: nil).coordinate(
                writingItemAt: externalFile,
                options: [.forReplacing],
                error: &coordinationError
            ) { coordinatedURL in
                do {
                    try Data("# External \(attempt)\n".utf8).write(to: coordinatedURL, options: [.atomic])
                } catch {
                    writeError = error
                }
            }
            XCTAssertNil(coordinationError)
            XCTAssertNil(writeError)
            try await Task.sleep(nanoseconds: 1_000_000_000)
        }

        await fulfillment(of: [reconciled], timeout: 1.0)
        XCTAssertNotNil(observedURL)
    }

    func testRemoteOrbsModelsAndApprovalDecisions() {
        let decisions: [ToolApprovalDecisionView] = [.once, .run, .deny]
        XCTAssertEqual(decisions.map(\.rawValue), ["once", "run", "deny"])
        XCTAssertFalse(decisions.map(\.rawValue).contains("always"))

        let approval = ToolApprovalView(
            runID: "orb-run_1",
            chatID: "chat_1",
            callID: "call_1",
            title: "Read Secret.md",
            heading: "Read file",
            orb: "Helper",
            runTitle: "Check inbox",
            pluginName: "Files",
            detailLines: ["Notes/Secret.md"]
        )
        XCTAssertEqual(approval.id, "orb-run_1:call_1")

        let row = OrbRunRowView(
            id: "orb-run_2",
            orb: "orb_1",
            thread: "chat_1",
            title: "Daily summary",
            status: "queued",
            statusLabel: "Queued for your computer",
            step: nil,
            place: OrbPlaceView(id: "mac-mini", name: "Office Mac"),
            started: "2026-12-20T14:00:00Z",
            finished: nil,
            changedFiles: 0,
            sources: 0,
            duration: "",
            undone: false
        )
        XCTAssertEqual(row.status, "queued")
        XCTAssertEqual(row.statusLabel, "Queued for your computer")
        XCTAssertNotEqual(row.place?.id, "this-device")
    }

    func testRestartPluginUpdatesStateAndReportsFailure() async {
        let suite = "NouraPluginRestartTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        var plugins = await store.plugins()
        if let idx = plugins.firstIndex(where: { $0.id == "tasks" }) {
            plugins[idx].running = false
            plugins[idx].failed = true
            plugins[idx].problem = "Stopped for this session."
        }
        store.pluginsOverride = plugins
        store.pluginPagesOverride = []

        let app = AppModel(store: store, defaults: defaults)
        app.setLanguage(.en)
        await app.start()
        defer {
            app.suspendFilePresentation()
            ProblemAlert.window?.isHidden = true
            ProblemAlert.window?.rootViewController = nil
            ProblemAlert.window = nil
        }

        XCTAssertEqual(app.pluginInfo("tasks")?.failed, true)
        XCTAssertEqual(app.pluginInfo("tasks")?.problem, "Stopped for this session.")

        await app.restartPlugin(id: "tasks")
        XCTAssertEqual(store.restartedPluginIDs, ["tasks"])
        XCTAssertEqual(app.pluginInfo("tasks")?.failed, false)
        XCTAssertEqual(app.pluginInfo("tasks")?.running, true)
        XCTAssertNil(app.pluginInfo("tasks")?.problem)

        store.pluginRestartFailure = .kernel("Couldn't start the plugin.")
        await app.restartPlugin(id: "tasks")
        XCTAssertEqual(app.problem, "Couldn't start the plugin.")
    }

    func testPluginHostViewShowsFailedAndLoadingStatesInsteadOfOff() async {
        let suite = "NouraPluginHostStateTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        let app = AppModel(store: store, defaults: defaults)
        app.setLanguage(.en)
        await app.start()
        defer { app.suspendFilePresentation() }

        let tasksPage = PluginPageInfo(pageID: "tasks:main", title: "Tasks", pluginID: "tasks")
        let problem = "It failed too often and stopped for this session."

        // 1. Enabled + registered page + healthy => renders the plugin page.
        let healthy = PluginInfo(
            id: "tasks", name: "Tasks", summary: "", symbol: "checklist",
            platforms: [.desktop, .mobile], availability: .available, tint: "green",
            installed: true, enabled: true, running: true, failed: false, problem: nil
        )
        XCTAssertEqual(
            PluginHostView.resolveState(route: .tasks, enabled: true, plugin: healthy, pages: [tasksPage]),
            .page("tasks:main")
        )

        // 2. Enabled + failed + no page => failed state with localized problem (never .off).
        var failed = healthy
        failed.running = false
        failed.failed = true
        failed.problem = problem
        XCTAssertEqual(
            PluginHostView.resolveState(route: .tasks, enabled: true, plugin: failed, pages: []),
            .failed(problem, canRetry: true)
        )
        // Even if a stale page entry remained, failed still wins over rendering a stopped page.
        XCTAssertEqual(
            PluginHostView.resolveState(route: .tasks, enabled: true, plugin: failed, pages: [tasksPage]),
            .failed(problem, canRetry: true)
        )

        // 2b. Single failing Job::Refresh / load failure: failed == false + non-empty problem + no page => retryable failed (never infinite spinner).
        var refreshFailed = healthy
        refreshFailed.running = true
        refreshFailed.failed = false
        refreshFailed.canRetry = true
        refreshFailed.problem = "The plugin failed while running it."
        XCTAssertEqual(
            PluginHostView.resolveState(route: .calendar, enabled: true, plugin: refreshFailed, pages: []),
            .failed("The plugin failed while running it.", canRetry: true)
        )

        // 2c. NeedsNewerNoura: failed == false, canRetry == false, non-empty problem => non-retryable failed state.
        var tooOld = healthy
        tooOld.running = false
        tooOld.failed = false
        tooOld.canRetry = false
        tooOld.problem = "This plugin needs a newer version of Noura."
        XCTAssertEqual(
            PluginHostView.resolveState(route: .calendar, enabled: true, plugin: tooOld, pages: []),
            .failed("This plugin needs a newer version of Noura.", canRetry: false)
        )

        // 2d. Healthy plugin whose page IS registered with a non-fatal warning still renders its page.
        var warned = healthy
        warned.problem = "Noura didn't add the type foo: unsupported"
        XCTAssertEqual(
            PluginHostView.resolveState(route: .tasks, enabled: true, plugin: warned, pages: [tasksPage]),
            .page("tasks:main")
        )

        // 2e. PluginThreadScreen missing-page fallback never renders an empty plugin name and exposes retry when failed.
        XCTAssertEqual(
            PluginThreadScreen.fallbackDisplayName(pluginID: "orbs", title: ""),
            PluginRoute.orbs.title
        )
        XCTAssertEqual(
            PluginThreadScreen.fallbackDisplayName(pluginID: "custom-plugin", title: ""),
            "custom-plugin"
        )
        var orbsFailed = healthy
        orbsFailed.id = "orbs"
        orbsFailed.name = "Orbs"
        orbsFailed.running = false
        orbsFailed.failed = true
        orbsFailed.canRetry = true
        orbsFailed.problem = nil
        XCTAssertEqual(
            PluginThreadScreen.resolveMissingPageState(
                pluginID: "orbs",
                title: "",
                enabled: true,
                plugin: orbsFailed
            ),
            .failed(L10n.format("%@ isn't running.", PluginRoute.orbs.title), canRetry: true)
        )
        var orbsStarting = orbsFailed
        orbsStarting.failed = false
        orbsStarting.problem = nil
        XCTAssertEqual(
            PluginThreadScreen.resolveMissingPageState(
                pluginID: "orbs",
                title: "",
                enabled: true,
                plugin: orbsStarting
            ),
            .loading
        )

        // 3. Enabled + not failed + no page yet => loading spinner (never .off).
        var starting = healthy
        starting.running = false
        XCTAssertEqual(
            PluginHostView.resolveState(route: .tasks, enabled: true, plugin: starting, pages: []),
            .loading
        )
        XCTAssertEqual(
            PluginHostView.resolveState(route: .calendar, enabled: true, plugin: nil, pages: []),
            .loading
        )

        // 4. Disabled => .off.
        var off = healthy
        off.enabled = false
        off.running = false
        XCTAssertEqual(
            PluginHostView.resolveState(route: .tasks, enabled: false, plugin: off, pages: []),
            .off
        )

        // 5. Chat and Orbs keep their native screens when enabled and .off when disabled.
        XCTAssertEqual(PluginHostView.resolveState(route: .chat, enabled: true, plugin: nil, pages: []), .chat)
        XCTAssertEqual(PluginHostView.resolveState(route: .orbs, enabled: true, plugin: nil, pages: []), .orbs)
        XCTAssertEqual(PluginHostView.resolveState(route: .chat, enabled: false, plugin: nil, pages: []), .off)
        XCTAssertEqual(PluginHostView.resolveState(route: .orbs, enabled: false, plugin: nil, pages: []), .off)

        // Verify the loading host renders a live ProgressView spinner.
        app.pluginPages = []
        app.plugins = [starting]
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
        window.rootViewController = UIHostingController(rootView: PluginHostView(route: .tasks).environment(app))
        window.isHidden = false
        window.layoutIfNeeded()
        func hasSpinner(in view: UIView) -> Bool {
            (view is UIActivityIndicatorView) || view.subviews.contains(where: hasSpinner(in:))
        }
        XCTAssertTrue(hasSpinner(in: window))
        window.isHidden = true
    }

    func testPluginSettingsShowsTryAgainOnlyForFailedPlugins() async {
        let suite = "NouraPluginSettingsFailedTests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }

        let store = DemoNouraStore(defaults: defaults, storageKey: "state", reset: true)
        let app = AppModel(store: store, defaults: defaults)
        app.setLanguage(.en)
        await app.start()
        defer { app.suspendFilePresentation() }

        let healthy = PluginInfo(
            id: "tasks", name: "Tasks", summary: "Tasks with due dates.", symbol: "checklist",
            platforms: [.desktop, .mobile], availability: .available, tint: "green",
            installed: true, enabled: true, running: true, failed: false, problem: nil
        )
        var failed = healthy
        failed.running = false
        failed.failed = true
        failed.problem = "Stopped for this session."

        func rowHeight(for plugin: PluginInfo) -> CGFloat {
            let view = PluginSettingsRow(plugin: plugin).environment(app)
            return UIHostingController(rootView: view).sizeThatFits(in: CGSize(width: 350, height: 2_000)).height
        }

        // The failed row includes the "Try again" button below the toggle and problem line.
        XCTAssertGreaterThan(rowHeight(for: failed), rowHeight(for: healthy) + 20)
    }

    func testPluginRetryLocalizations() {
        XCTAssertEqual(L10n.tr("Try again", lang: .en), "Try again")
        XCTAssertEqual(L10n.tr("Try again", lang: .fr), "Réessayer")
        XCTAssertEqual(L10n.tr("Try again", lang: .es), "Reintentar")
        XCTAssertEqual(
            L10n.tr("Noura couldn't restart this plugin.", lang: .en),
            "Noura couldn't restart this plugin."
        )
        XCTAssertEqual(
            L10n.tr("Noura couldn't restart this plugin.", lang: .fr),
            "Noura n’a pas pu redémarrer cette extension."
        )
        XCTAssertEqual(
            L10n.tr("Noura couldn't restart this plugin.", lang: .es),
            "Noura no pudo reiniciar este complemento."
        )
    }
}
