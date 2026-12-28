import XCTest

final class KernelFlowUITests: XCTestCase {
    @MainActor
    func testCreateEditRenameSearchAndPluginsSettings() throws {
        let app = launchEnglishApp()

        // Wait for the shell and its store to load.
        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25), "Files tab should appear after the store loads")
        filesTab.tap()

        // Create a note from the universal floating New button.
        let create = newButton(app)
        XCTAssertTrue(create.waitForExistence(timeout: 10), "Universal New button should appear on Files")
        create.tap()
        let newNoteItem = app.buttons["Note"]
        XCTAssertTrue(newNoteItem.waitForExistence(timeout: 5), "Note item should appear in New menu")
        newNoteItem.tap()

        // Type into the note editor (floating New button should hide while editing).
        let editor = app.textViews.firstMatch
        XCTAssertTrue(editor.waitForExistence(timeout: 15), "The note editor should open")
        XCTAssertFalse(!isPad && newButton(app).exists, "Universal New button should hide inside the editor")
        editor.tap()
        let marker = "Kernel flow \(Int(Date().timeIntervalSince1970))"
        editor.typeText("Hello from the real kernel. \(marker).")

        // Rename the note from Properties.
        let properties = app.buttons["Properties"]
        XCTAssertTrue(properties.waitForExistence(timeout: 5))
        properties.tap()
        let titleField = app.textFields.firstMatch
        XCTAssertTrue(titleField.waitForExistence(timeout: 10), "Properties should show the title field")
        titleField.tap()
        titleField.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 24))
        titleField.typeText(marker)
        let done = app.navigationBars.buttons["Done"]
        XCTAssertTrue(done.waitForExistence(timeout: 5))
        done.tap()

        // Give autosave time to settle, then go back to the file list.
        sleep(2)
        let back = backButton(app)
        XCTAssertTrue(back.waitForExistence(timeout: 5))
        back.tap()

        let renamedRow = app.staticTexts[marker]
        XCTAssertTrue(renamedRow.waitForExistence(timeout: 10), "Renamed note should appear in Files")

        // The tab bar shows Files and plugins: no Search, Settings, Plugins, or Inbox tabs.
        XCTAssertFalse(app.tabBars.buttons["Search"].exists)
        XCTAssertFalse(app.tabBars.buttons["Settings"].exists)
        XCTAssertFalse(app.tabBars.buttons["Plugins"].exists)
        XCTAssertFalse(app.tabBars.buttons["Inbox"].exists)

        // Search opens from the top-right icon button with bottom-docked Notion-style bar.
        let searchButton = app.buttons["search-button"]
        XCTAssertTrue(searchButton.waitForExistence(timeout: 5))
        searchButton.tap()
        let searchField = app.textFields["search-field"]
        XCTAssertTrue(searchField.waitForExistence(timeout: 10), "Bottom search field should appear")
        XCTAssertTrue(app.buttons["search-filter-menu"].waitForExistence(timeout: 5), "Filter menu should sit inside search capsule")
        XCTAssertTrue(app.buttons["search-dismiss-button"].waitForExistence(timeout: 5), "Dismiss button should sit beside search capsule")
        searchField.tap()
        searchField.typeText(marker)
        let result = app.staticTexts[marker]
        XCTAssertTrue(result.waitForExistence(timeout: 10), "Search should find the renamed note")
        // The file list behind the sheet may show the same title.
        let hits = app.staticTexts.matching(identifier: marker)
        let hit = (0..<hits.count).map { hits.element(boundBy: $0) }.first { $0.isHittable }
        try XCTUnwrap(hit, "The result should be in reach").tap()

        let reopened = app.textViews.firstMatch
        XCTAssertTrue(reopened.waitForExistence(timeout: 10), "Tapping a search result should dismiss Search and open the note")
        let body = reopened.value as? String ?? ""
        XCTAssertTrue(body.contains(marker), "Saved note text should survive closing and reopening")

        // Leave the note back to Files.
        let backFromNote = backButton(app)
        XCTAssertTrue(backFromNote.waitForExistence(timeout: 5))
        backFromNote.tap()

        // Settings opens from the top-left workspace menu.
        openSettings(app)
        let interfaceLink = app.descendants(matching: .any).matching(identifier: "settings-interface-link").firstMatch
        if isPad {
            XCTAssertFalse(interfaceLink.waitForExistence(timeout: 3), "The iPad has no tab bar to set")
        } else {
            XCTAssertTrue(interfaceLink.waitForExistence(timeout: 8), "Tab bar settings row should exist")
            interfaceLink.tap()
            XCTAssertTrue(app.navigationBars["Tab bar"].waitForExistence(timeout: 8))
            app.navigationBars["Tab bar"].buttons.element(boundBy: 0).tap()
        }

        let pluginsLink = app.descendants(matching: .any).matching(identifier: "settings-plugins-link").firstMatch
        XCTAssertTrue(pluginsLink.waitForExistence(timeout: 8), "Plugins settings row should exist")
        pluginsLink.tap()
        for name in ["Tasks", "Projects", "Calendar", "Chat", "Orbs"] {
            let row = app.staticTexts[name].firstMatch
            if !row.waitForExistence(timeout: 4) { app.swipeUp() }
            XCTAssertTrue(row.waitForExistence(timeout: 8), "\(name) row should exist")
        }
    }

    /// Run it on an erased simulator, so this launch is the first one.
    @MainActor
    func testAStrangersFirstNoteSurvivesARelaunch() throws {
        var app = launchEnglishApp()
        XCTAssertTrue(tab(app, named: "Files").waitForExistence(timeout: 25), "A first launch should open a workspace")
        XCTAssertFalse(app.descendants(matching: .any)["startup-failure-message"].exists)
        XCTAssertFalse(app.buttons["account-sign-in-button"].exists, "Nobody should have to sign in first")
        tab(app, named: "Files").tap()

        newButton(app).tap()
        let note = app.buttons["Note"]
        XCTAssertTrue(note.waitForExistence(timeout: 5))
        note.tap()
        let editor = app.textViews.firstMatch
        XCTAssertTrue(editor.waitForExistence(timeout: 15))
        editor.tap()
        let marker = "Stranger \(Int(Date().timeIntervalSince1970))"
        editor.typeText(marker)
        sleep(2)
        app.terminate()

        app = launchEnglishApp()
        let search = app.buttons["search-button"]
        XCTAssertTrue(search.waitForExistence(timeout: 25))
        search.tap()
        let field = app.textFields["search-field"]
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        field.tap()
        field.typeText(marker)
        let found = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", marker)).firstMatch
        XCTAssertTrue(found.waitForExistence(timeout: 15), "The first note should survive a relaunch")
    }

    /// The New button makes the note, so an empty page repeats it nowhere.
    @MainActor
    func testAnEmptyPageLeavesNewNotesToTheNewButton() throws {
        let app = launchEnglishApp()
        XCTAssertTrue(tab(app, named: "Files").waitForExistence(timeout: 25))
        makeWorkspace(app)

        let empty = app.staticTexts["This workspace is empty"]
        XCTAssertTrue(empty.waitForExistence(timeout: 15))
        XCTAssertFalse(app.buttons["New note"].exists)
        XCTAssertTrue(newButton(app).isHittable)
        XCTAssertEqual(newButton(app).label, "New")
        newButton(app).tap()
        XCTAssertTrue(app.buttons["Note"].waitForExistence(timeout: 5))
        app.buttons["Folder"].tap()
        let name = app.textFields["Folder name"]
        XCTAssertTrue(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("Recipes")
        app.buttons["Create"].tap()

        let folder = app.staticTexts["Recipes"].firstMatch
        XCTAssertTrue(folder.waitForExistence(timeout: 10))
        folder.tap()
        XCTAssertTrue(app.staticTexts["This folder is empty"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons["New note"].exists)
        let add = app.buttons["Add"].firstMatch
        XCTAssertTrue(add.isHittable)
        add.tap()
        let note = app.buttons["New Note"]
        XCTAssertTrue(note.waitForExistence(timeout: 5))
        note.tap()
        XCTAssertTrue(app.textViews.firstMatch.waitForExistence(timeout: 15), "The + menu should make the note")
    }

    /// With no Orb yet, the page has one button. The + comes with the first.
    @MainActor
    func testTheEmptyOrbsPageHasOneButton() throws {
        let app = launchOnOrbs()
        let first = app.buttons["orbs-empty-new-button"]
        XCTAssertTrue(first.waitForExistence(timeout: 25))
        let plus = app.buttons["orbs-new-button"]
        XCTAssertFalse(plus.exists)

        makeOrb(first, app)
        let done = app.navigationBars["Gardener"].buttons["Done"]
        if done.waitForExistence(timeout: 5) { done.tap() }
        let back = app.navigationBars["Gardener"].buttons["BackButton"]
        XCTAssertTrue(back.waitForExistence(timeout: 5))
        back.tap()
        XCTAssertTrue(plus.waitForExistence(timeout: 10))
        XCTAssertFalse(first.exists)
    }

    /// A tap on an Orb shows its conversation. Its settings open from the
    /// menu, by themselves only for a new Orb, and beside the conversation
    /// where both fit.
    @MainActor
    func testAnOrbOpensOnItsConversation() throws {
        let app = launchOnOrbs()
        let first = app.buttons["orbs-empty-new-button"]
        XCTAssertTrue(first.waitForExistence(timeout: 25))
        makeOrb(first, app)
        let instructions = app.textFields.matching(
            NSPredicate(format: "placeholderValue == 'What should this Orb do?'")
        ).firstMatch
        XCTAssertTrue(instructions.waitForExistence(timeout: 10), "A new Orb opens its settings")

        app.terminate()
        app.launch()
        let row = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'orb-row-'")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 25))
        row.tap()
        let message = app.descendants(matching: .any)["plugin-composer"].firstMatch
        XCTAssertTrue(message.waitForExistence(timeout: 15))
        // Settings would come up within this time.
        sleep(3)
        XCTAssertFalse(instructions.exists, "An Orb opens on its conversation")
        XCTAssertTrue(message.isHittable)
        message.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))

        // The page reloads every two seconds, which must leave a menu open.
        app.buttons["orb-thread-menu"].firstMatch.tap()
        let settings = app.buttons["Settings"].firstMatch
        XCTAssertTrue(settings.waitForExistence(timeout: 5))
        sleep(10)
        XCTAssertTrue(settings.isHittable, "The menu should stay open")
        settings.tap()
        XCTAssertTrue(instructions.waitForExistence(timeout: 5))
        app.navigationBars["Gardener"].buttons["Done"].tap()
        XCTAssertTrue(instructions.waitForNonExistence(timeout: 5))

        guard UIDevice.current.userInterfaceIdiom == .pad else { return }
        XCUIDevice.shared.orientation = .landscapeLeft
        addTeardownBlock { @MainActor in XCUIDevice.shared.orientation = .portrait }
        XCTAssertTrue(instructions.waitForExistence(timeout: 10), "The settings fit beside the conversation")
        XCTAssertTrue(instructions.isHittable && message.isHittable)
        app.buttons["orb-thread-menu"].firstMatch.tap()
        app.buttons["Settings"].firstMatch.tap()
        XCTAssertTrue(instructions.waitForNonExistence(timeout: 5), "Settings closes them again")
    }

    /// A new workspace with Orbs on, open on their page.
    @MainActor
    private func launchOnOrbs() -> XCUIApplication {
        let app = launchEnglishApp()
        XCTAssertTrue(tab(app, named: "Files").waitForExistence(timeout: 25))
        makeWorkspace(app)
        XCTAssertTrue(app.staticTexts["This workspace is empty"].waitForExistence(timeout: 15))
        openSettings(app)
        app.descendants(matching: .any)["settings-plugins-link"].firstMatch.tap()
        let orbs = app.switches["plugin-toggle-orbs"].firstMatch
        XCTAssertTrue(orbs.waitForExistence(timeout: 10))
        if orbs.value as? String == "0" {
            orbs.switches.firstMatch.exists ? orbs.switches.firstMatch.tap() : orbs.tap()
        }
        wait(for: [expectation(for: NSPredicate(format: "value == '1'"), evaluatedWith: orbs)], timeout: 10)
        app.terminate()
        app.launchArguments += ["-nouraRoute", "orbs"]
        app.launch()
        return app
    }

    @MainActor
    private func makeOrb(_ new: XCUIElement, _ app: XCUIApplication) {
        new.tap()
        let name = app.textFields["new-orb-name-field"]
        XCTAssertTrue(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("Gardener")
        app.buttons["new-orb-create-button"].tap()
        XCTAssertTrue(app.buttons["orb-thread-menu"].waitForExistence(timeout: 15))
    }

    /// The key screen names who gets what Chat sends, before you connect and
    /// again after you disconnect.
    @MainActor
    func testAProviderSaysWhoGetsYourMessagesAndDisconnects() throws {
        let app = launchEnglishApp()
        XCTAssertTrue(tab(app, named: "Files").waitForExistence(timeout: 25))
        openSettings(app)
        app.descendants(matching: .any)["settings-plugins-link"].firstMatch.tap()
        let chat = app.switches["plugin-toggle-chat"]
        XCTAssertTrue(chat.waitForExistence(timeout: 10))
        if chat.value as? String == "0" {
            chat.switches.firstMatch.exists ? chat.switches.firstMatch.tap() : chat.tap()
        }
        let providers = app.buttons["plugin-settings-ai-providers"]
        if !providers.waitForExistence(timeout: 5) || !providers.isHittable { app.swipeUp() }
        providers.tap()

        let destination = app.staticTexts["ai-provider-destination"]
        let disconnect = app.buttons["ai-provider-disconnect-button"]
        let openAI = app.buttons["ai-provider-openai"]
        XCTAssertTrue(openAI.waitForExistence(timeout: 10))
        openAI.tap()
        XCTAssertTrue(destination.waitForExistence(timeout: 5))
        let line = "Chat sends your messages and the notes it reads to OpenAI."
        XCTAssertEqual(destination.label, line)
        // A key from an earlier run.
        if disconnect.exists {
            disconnect.tap()
            let alert = app.alerts.firstMatch
            XCTAssertTrue(alert.waitForExistence(timeout: 5))
            XCTAssertTrue(alert.staticTexts["Disconnect OpenAI?"].exists)
            XCTAssertTrue(alert.staticTexts["Chat and Orbs stop using this key. You'll need to paste it again."].exists)
            alert.buttons["Disconnect"].tap()
            XCTAssertTrue(disconnect.waitForNonExistence(timeout: 10))
        }
        let connect = app.buttons["ai-provider-connect-button"]
        XCTAssertLessThan(destination.frame.midY, connect.frame.midY)

        let key = app.secureTextFields["ai-provider-key-field"]
        key.tap()
        key.typeText("sk-test-not-a-key")
        connect.tap()
        XCTAssertTrue(providers.waitForExistence(timeout: 10))
        providers.tap()
        XCTAssertTrue(openAI.waitForExistence(timeout: 10))
        openAI.tap()
        XCTAssertTrue(disconnect.waitForExistence(timeout: 5))
        disconnect.tap()
        let alert = app.alerts.firstMatch
        XCTAssertTrue(alert.waitForExistence(timeout: 5))
        XCTAssertTrue(alert.staticTexts["Disconnect OpenAI?"].exists)
        alert.buttons["Disconnect"].tap()
        XCTAssertTrue(disconnect.waitForNonExistence(timeout: 10))
        XCTAssertEqual(destination.label, line)
        XCTAssertEqual(connect.label, "Connect OpenAI")

        backButton(app).tap()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 5))
        search.tap()
        search.typeText("Mistral")
        let mistral = app.buttons["ai-provider-mistral"]
        XCTAssertTrue(mistral.waitForExistence(timeout: 5))
        mistral.tap()
        XCTAssertTrue(destination.waitForExistence(timeout: 5))
        XCTAssertEqual(
            destination.label,
            "Chat sends your messages and the notes it reads to Mistral, and web searches to Exa, Parallel or Tavily."
        )
    }

    @MainActor
    func testStartupFailureOffersAWayForward() throws {
        let app = XCUIApplication()
        app.launchArguments += ["-nouraLanguage", "en", "-AppleLanguages", "(en)", "-nouraBrokenWorkspace"]
        app.launch()

        let message = app.descendants(matching: .any)["startup-failure-message"].firstMatch
        XCTAssertTrue(message.waitForExistence(timeout: 25), "Noura should say what failed")
        XCTAssertFalse(app.tabBars.firstMatch.exists, "No workspace should open in its place")
        XCTAssertTrue(app.buttons["startup-share-log"].waitForExistence(timeout: 5))

        // The folder is gone, so choosing a folder leads and trying again
        // is secondary.
        let choose = app.buttons["startup-choose-folder"]
        XCTAssertTrue(choose.waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["startup-try-again"].exists)
        XCTAssertLessThan(choose.frame.midY, app.buttons["startup-try-again"].frame.midY)

        // Trying again fails again and stays here.
        app.buttons["startup-try-again"].tap()
        XCTAssertTrue(message.waitForExistence(timeout: 25))

        choose.tap()
        chooseNewFolder("Fresh start \(Int(Date().timeIntervalSince1970))", app)
        XCTAssertTrue(tab(app, named: "Files").waitForExistence(timeout: 25), "The new workspace should open")
    }

    @MainActor
    func testChatIsOffUntilYouAddIt() throws {
        let app = launchEnglishApp()
        XCTAssertTrue(tab(app, named: "Files").waitForExistence(timeout: 25))
        openSettings(app)
        app.descendants(matching: .any).matching(identifier: "settings-plugins-link").firstMatch.tap()
        let toggle = app.switches["plugin-toggle-chat"].firstMatch
        XCTAssertTrue(toggle.waitForExistence(timeout: 8))
        if toggle.value as? String == "0" {
            toggle.switches.firstMatch.exists ? toggle.switches.firstMatch.tap() : toggle.tap()
        }
        XCTAssertFalse(app.switches["plugin-toggle-dictation"].exists, "A plugin for computers has no switch here")
        app.navigationBars["Plugins"].buttons.element(boundBy: 0).tap()
        let done = app.navigationBars.buttons["Done"]
        XCTAssertTrue(done.waitForExistence(timeout: 5))
        done.tap()

        // Chat gets a tab, and a new chat asks for a provider.
        let chat = tab(app, named: "Chat")
        XCTAssertTrue(chat.waitForExistence(timeout: 15), "Chat should get a tab once it's on")
        chat.tap()
        XCTAssertTrue(app.navigationBars["Chat"].waitForExistence(timeout: 10))
    }

    @MainActor
    func testSyncAndAccountScreenOpens() throws {
        let app = launchEnglishApp()

        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25))
        openSettings(app)

        let syncLink = app.staticTexts["Sync & account"].firstMatch
        XCTAssertTrue(syncLink.waitForExistence(timeout: 8), "Sync & account row should exist")
        syncLink.tap()
        XCTAssertTrue(app.navigationBars["Sync & Account"].waitForExistence(timeout: 8), "Sync & Account screen should open")

        XCTAssertTrue(
            app.buttons["account-sign-in-button"].waitForExistence(timeout: 10)
                || app.descendants(matching: .any)["account-signed-in"].exists,
            "Signed-out or signed-in account controls should show"
        )
        XCTAssertFalse(app.textFields["account-server-field"].exists, "Noura's own server needs no address")
    }

    @MainActor
    func testPluginPagesAndOrbs() throws {
        try XCTSkipIf(isPad, "The iPad draws these pages beside a sidebar")
        let app = launchEnglishApp()

        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25))
        XCTAssertFalse(app.tabBars.buttons["Inbox"].exists)
        XCTAssertFalse(app.tabBars.buttons["Plugins"].exists)
        XCTAssertFalse(app.tabBars.buttons["Search"].exists)
        XCTAssertFalse(app.tabBars.buttons["Settings"].exists)

        // Tasks and Calendar appear directly in the bottom bar (max 4 tabs total).
        let tasksTab = tab(app, named: "Tasks")
        let calendarTab = tab(app, named: "Calendar")
        XCTAssertTrue(tasksTab.waitForExistence(timeout: 15), "Tasks tab should appear")
        XCTAssertTrue(calendarTab.waitForExistence(timeout: 10), "Calendar tab should appear")
        XCTAssertLessThanOrEqual(app.tabBars.buttons.count, 4, "Bottom tab bar must show at most 4 tabs")

        // Open Tasks hub (Apple Reminders-style grid + My lists, no drawer button).
        tasksTab.tap()
        XCTAssertTrue(app.buttons["search-button"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["workspace-menu-button"].waitForExistence(timeout: 5))
        XCTAssertTrue(newButton(app).waitForExistence(timeout: 5))
        XCTAssertTrue(app.navigationBars["Tasks"].waitForExistence(timeout: 8), "Tasks large title should show")
        XCTAssertFalse(app.buttons["plugin-sidebar-button"].exists, "Tasks should not use a sidebar drawer button")
        XCTAssertTrue(app.staticTexts["My lists"].firstMatch.waitForExistence(timeout: 15), "Tasks hub should show My lists")

        let todayCard = app.descendants(matching: .any)["tasks-card-view:today"].firstMatch
        XCTAssertTrue(todayCard.waitForExistence(timeout: 8), "Today smart card should appear")
        todayCard.tap()
        XCTAssertTrue(app.navigationBars["Today"].waitForExistence(timeout: 8), "Pushing Today should show its title")
        XCTAssertTrue(app.buttons["tasks-filters-button"].waitForExistence(timeout: 5), "Filters button should sit in the toolbar")

        var addField = app.textFields.firstMatch
        if !addField.waitForExistence(timeout: 3) {
            let newTaskButton = app.buttons["New task"].firstMatch
            if newTaskButton.waitForExistence(timeout: 5) {
                newTaskButton.tap()
                addField = app.textFields.firstMatch
            }
        }
        if addField.waitForExistence(timeout: 8) {
            let marker = "Plugin task \(Int(Date().timeIntervalSince1970))"
            addField.tap()
            addField.typeText(marker + "\n")
            let createdRow = app.staticTexts[marker].firstMatch
            XCTAssertTrue(createdRow.waitForExistence(timeout: 15), "The plugin should draw the new task")
            createdRow.tap()
            XCTAssertTrue(app.buttons["details-close-button"].waitForExistence(timeout: 8), "Tapping a task should open the native details sheet")
            XCTAssertTrue(app.buttons["details-edit-button"].waitForExistence(timeout: 5), "Edit button should appear")
            XCTAssertTrue(app.buttons["task-delete-button"].waitForExistence(timeout: 5), "Delete task button should appear")
            app.buttons["details-close-button"].tap()
        }

        // Open Calendar tab and verify Apple Calendar-style grid and top-right view/filter menu.
        calendarTab.tap()
        XCTAssertTrue(app.buttons["search-button"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["workspace-menu-button"].waitForExistence(timeout: 5))
        XCTAssertTrue(newButton(app).waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["plugin-sidebar-button"].exists, "Calendar should not use a sidebar drawer button")
        XCTAssertFalse(app.segmentedControls["calendar-mode-picker"].exists, "Calendar should not show a segmented bar")

        let viewMenu = app.buttons["calendar-view-menu"]
        XCTAssertTrue(viewMenu.waitForExistence(timeout: 8), "Calendar view/filters menu should sit left of Search")
        viewMenu.tap()
        XCTAssertTrue(app.buttons["Week"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Previous"].exists, "Menu should not show Previous")
        XCTAssertFalse(app.buttons["Next"].exists, "Menu should not show Next")
        XCTAssertFalse(app.buttons["Today"].exists, "Menu should not show Today")
        app.buttons["Week"].tap()
        viewMenu.tap()
        XCTAssertTrue(app.buttons["Day"].waitForExistence(timeout: 5))
        app.buttons["Day"].tap()
        viewMenu.tap()
        XCTAssertTrue(app.buttons["Month"].waitForExistence(timeout: 5))
        app.buttons["Month"].tap()

        // Tapping an event pill opens its details sheet directly (no intermediate day agenda modal).
        let firstEntry = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'calendar-entry-'")).firstMatch
        if firstEntry.waitForExistence(timeout: 5) {
            firstEntry.tap()
            XCTAssertTrue(app.buttons["details-close-button"].waitForExistence(timeout: 8), "Event pill should open Apple-style details sheet directly")
            XCTAssertTrue(app.staticTexts["Options"].waitForExistence(timeout: 5), "Options section should appear")
            app.buttons["details-close-button"].tap()
        }

        // Tapping a day cell pushes into Apple Calendar's Day-in-Week view.
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyy-MM-dd"
        let targetDate = Calendar.current.date(byAdding: .day, value: 4, to: Date()) ?? Date()
        let dayButton = app.buttons["calendar-day-\(formatter.string(from: targetDate))"]
        XCTAssertTrue(dayButton.waitForExistence(timeout: 5), "Target day cell should exist")
        dayButton.tap()
        XCTAssertTrue(app.staticTexts["calendar-day-banner"].waitForExistence(timeout: 8), "Day-in-week banner should appear")
        XCTAssertTrue(app.buttons["calendar-today-button"].waitForExistence(timeout: 5), "Today pill should appear for a non-today day")
        let backButton = app.buttons["calendar-back-button"]
        XCTAssertTrue(backButton.waitForExistence(timeout: 5), "Back button should show month title")
        backButton.tap()
        XCTAssertTrue(dayButton.waitForExistence(timeout: 5), "Back button should return to Month view")

        // Scroll vertically in Month view to reveal the next month and Today pill.
        app.swipeUp()
        let todayButton = app.buttons["calendar-today-button"]
        XCTAssertTrue(todayButton.waitForExistence(timeout: 5), "Today pill should appear when scrolled away from current month")
        todayButton.tap()

        // Open Orbs tab if pinned, or check via Settings > Plugins.
        let orbsTab = tab(app, named: "Orbs")
        if orbsTab.exists {
            orbsTab.tap()
            XCTAssertTrue(app.buttons["search-button"].waitForExistence(timeout: 5))
            XCTAssertTrue(app.buttons["workspace-menu-button"].waitForExistence(timeout: 5))
            XCTAssertTrue(newButton(app).waitForExistence(timeout: 5))
            XCTAssertTrue(app.navigationBars["Orbs"].waitForExistence(timeout: 8), "Orbs large title should show")
            XCTAssertTrue(
                app.buttons["orbs-empty-new-button"].waitForExistence(timeout: 8) || app.buttons["orbs-new-button"].exists,
                "A way to make an Orb should appear"
            )
        }
    }

    @MainActor
    func testPluginPagesOnAnIPad() throws {
        try XCTSkipUnless(isPad, "The iPhone has its own test")
        let app = launchEnglishApp()
        let tasks = tab(app, named: "Tasks")
        XCTAssertTrue(tasks.waitForExistence(timeout: 25))
        tasks.tap()
        XCTAssertTrue(app.staticTexts["My lists"].firstMatch.waitForExistence(timeout: 15), "Tasks should show its lists")
        // In portrait the lists have the page to themselves.
        let today = app.descendants(matching: .any)["tasks-card-view:today"].firstMatch
        if today.exists { today.tap() }
        let field = app.textFields.firstMatch
        if !field.waitForExistence(timeout: 3) {
            app.buttons["New task"].firstMatch.tap()
        }
        XCTAssertTrue(field.waitForExistence(timeout: 8))
        // A day shows its first few entries, by name.
        let marker = "A task \(Int(9e9 - Date().timeIntervalSince1970))"
        field.tap()
        field.typeText(marker + "\n")
        let row = app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", marker)).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 15), "The plugin should draw the new task")

        tab(app, named: "Calendar").tap()
        let entry = app.buttons.matching(NSPredicate(
            format: "identifier BEGINSWITH 'calendar-entry-' AND label == %@", marker
        )).firstMatch
        XCTAssertTrue(entry.waitForExistence(timeout: 15), "The calendar should show the task due today")
        XCTAssertFalse(app.staticTexts["My lists"].firstMatch.exists, "Tasks should leave the screen")
    }

    /// Text typed in one task's field stays with that task when you go to
    /// another one at once.
    @MainActor
    func testATaskKeepsTheTextTypedInIt() throws {
        let app = launchEnglishApp()
        if isPad { XCUIDevice.shared.orientation = .landscapeLeft }
        defer { XCUIDevice.shared.orientation = .portrait }
        let tasks = tab(app, named: "Tasks")
        XCTAssertTrue(tasks.waitForExistence(timeout: 25))
        tasks.tap()
        let all = app.descendants(matching: .any)["tasks-card-view:all"].firstMatch
        if all.waitForExistence(timeout: 8) { all.tap() }
        let stamp = Int(Date().timeIntervalSince1970) % 100_000
        let first = "First \(stamp)", second = "Second \(stamp)"
        // A row is text or a button, by how the plugin draws it.
        func row(_ name: String) -> XCUIElement {
            app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", name)).firstMatch
        }
        for name in [first, second] {
            // A task's details can be open beside the list, with fields of their own.
            let field = app.textFields.matching(NSPredicate(
                format: "NOT (placeholderValue IN %@)",
                ["Title", "Description", "Add subtask", "Assignee", "Choose a date"]
            )).firstMatch
            if !field.waitForExistence(timeout: 3) { app.buttons["New task"].firstMatch.tap() }
            XCTAssertTrue(field.waitForExistence(timeout: 8))
            field.tap()
            field.typeText(name + "\n")
            XCTAssertTrue(row(name).waitForExistence(timeout: 15))
        }
        add(XCTAttachment(screenshot: app.screenshot()))
        row(first).tap()
        let edit = app.buttons["details-edit-button"]
        let sheet = edit.waitForExistence(timeout: 6)
        if sheet { edit.tap() }
        let title = app.textFields.matching(NSPredicate(format: "value == %@", first)).firstMatch
        XCTAssertTrue(title.waitForExistence(timeout: 8))
        title.tap()
        title.typeText(" changed")
        add(XCTAttachment(screenshot: app.screenshot()))
        if sheet { app.buttons["details-close-button"].tap() }
        row(second).tap()
        sleep(3)
        add(XCTAttachment(screenshot: app.screenshot()))
        if sheet { app.buttons["details-close-button"].tap() }
        for name in [first + " changed", second] {
            XCTAssertTrue(row(name).waitForExistence(timeout: 8), "\(name) should keep its own title")
        }

        // The same for a description.
        func describe(_ name: String) -> XCUIElement {
            row(name).tap()
            if sheet, edit.waitForExistence(timeout: 6) { edit.tap() }
            let title = app.textFields.matching(NSPredicate(format: "value == %@", name)).firstMatch
            XCTAssertTrue(title.waitForExistence(timeout: 8))
            return app.descendants(matching: .any)
                .matching(NSPredicate(format: "placeholderValue IN {'Description', 'Notes'}")).firstMatch
        }
        let note = "Only here \(stamp)"
        let description = describe(second)
        XCTAssertTrue(description.waitForExistence(timeout: 8))
        description.tap()
        description.typeText(note)
        if sheet { app.buttons["details-close-button"].tap() }
        let other = describe(first + " changed")
        sleep(3)
        XCTAssertFalse((other.value as? String ?? "").contains(note), "The description should stay with its own task")
    }

    /// What you type in a task twice in a row is all yours, so nothing says
    /// that it changed elsewhere.
    @MainActor
    func testATasksOwnTextIsNeverRefused() throws {
        let app = launchEnglishApp()
        if isPad { XCUIDevice.shared.orientation = .landscapeLeft }
        defer { XCUIDevice.shared.orientation = .portrait }
        let tasks = tab(app, named: "Tasks")
        XCTAssertTrue(tasks.waitForExistence(timeout: 25))
        tasks.tap()
        let all = app.descendants(matching: .any)["tasks-card-view:all"].firstMatch
        if all.waitForExistence(timeout: 8) { all.tap() }
        func row(_ name: String) -> XCUIElement {
            app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", name)).firstMatch
        }
        let name = "Mine \(Int(Date().timeIntervalSince1970) % 100_000)"
        let field = app.textFields.matching(NSPredicate(
            format: "NOT (placeholderValue IN %@)",
            ["Title", "Description", "Add subtask", "Assignee", "Choose a date"]
        )).firstMatch
        if !field.waitForExistence(timeout: 3) { app.buttons["New task"].firstMatch.tap() }
        XCTAssertTrue(field.waitForExistence(timeout: 8))
        field.tap()
        field.typeText(name + "\n")
        XCTAssertTrue(row(name).waitForExistence(timeout: 15))
        row(name).tap()

        let edit = app.buttons["details-edit-button"]
        let sheet = edit.waitForExistence(timeout: 6)
        if sheet { edit.tap() }
        var shown = name
        for word in [" one", " two"] {
            let title = app.textFields.matching(NSPredicate(format: "value == %@", shown)).firstMatch
            XCTAssertTrue(title.waitForExistence(timeout: 8))
            title.tap()
            title.typeText(word + "\n")
            shown += word
        }
        if sheet { app.buttons["details-close-button"].tap() }
        XCTAssertTrue(row(shown).waitForExistence(timeout: 10))
        XCTAssertFalse(app.alerts["Your text wasn't saved"].waitForExistence(timeout: 3))
        add(XCTAttachment(screenshot: app.screenshot()))
    }

    /// A note that opens without a touch or a key still draws its text.
    @MainActor
    func testANoteDrawsWhenItOpens() throws {
        let app = launchEnglishApp()
        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25))
        filesTab.tap()
        newButton(app).tap()
        app.buttons["Note"].tap()
        let editor = app.textViews.firstMatch
        XCTAssertTrue(editor.waitForExistence(timeout: 15))
        editor.tap()
        editor.typeText("# Drawn\nThe text shows as soon as the note opens.")
        sleep(2)
        backButton(app).tap()

        for _ in 0..<3 {
            let row = app.staticTexts["Untitled"].firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 10))
            row.tap()
            XCTAssertTrue(editor.waitForExistence(timeout: 10))
            sleep(2)
            let shot = editor.screenshot()
            add(XCTAttachment(screenshot: shot))
            XCTAssertTrue(hasInk(shot.image), "The note should draw its text")
            backButton(app).tap()
        }
    }

    /// A tap on a link to another note opens that note.
    @MainActor
    func testATapOnALinkOpensItsNote() throws {
        let app = launchEnglishApp()
        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25))
        filesTab.tap()
        let target = "Target \(Int(Date().timeIntervalSince1970))"
        let editor = app.textViews.firstMatch
        let source = "Source \(Int(Date().timeIntervalSince1970))"
        for (name, text) in [(target, "Where the link leads."), (source, "[[\(target)]]\n\nMore text.")] {
            newButton(app).tap()
            app.buttons["Note"].tap()
            XCTAssertTrue(editor.waitForExistence(timeout: 15))
            editor.tap()
            editor.typeText(text)
            app.buttons["Properties"].tap()
            let title = app.textFields.firstMatch
            XCTAssertTrue(title.waitForExistence(timeout: 10))
            title.tap()
            title.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 24) + name)
            app.navigationBars.buttons["Done"].tap()
            sleep(2)
            backButton(app).tap()
        }
        let row = app.staticTexts[source].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10))
        row.tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        XCTAssertTrue(app.navigationBars[source].waitForExistence(timeout: 5), "The row should open its own note")
        sleep(2)
        editor.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 60, dy: 22)).tap()
        let opened = app.navigationBars[target].waitForExistence(timeout: 10)
        add(XCTAttachment(screenshot: app.screenshot()))
        XCTAssertTrue(opened, "The link should open its note")
    }

    /// Whether the top half of `image` holds more than its background.
    private func hasInk(_ image: UIImage) -> Bool {
        let side = 200
        var pixels = [UInt8](repeating: 0, count: side * side)
        guard let context = CGContext(
            data: &pixels, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side,
            space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue
        ), let source = image.cgImage else { return false }
        context.draw(source, in: CGRect(x: 0, y: 0, width: side, height: side))
        let area = pixels[..<(side * side / 2)]
        return Int(area.max() ?? 0) - Int(area.min() ?? 0) > 60
    }

    @MainActor
    func testBackgroundAndForegroundRefreshKeepsWorkspace() throws {
        let app = launchEnglishApp()
        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25))
        filesTab.tap()
        XCTAssertTrue(newButton(app).waitForExistence(timeout: 8))

        XCUIDevice.shared.press(.home)
        sleep(1)
        app.activate()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 10))
        XCTAssertTrue(filesTab.waitForExistence(timeout: 12), "The workspace remains open after returning to the foreground")
        filesTab.tap()
        XCTAssertTrue(newButton(app).waitForExistence(timeout: 8))
    }

    @MainActor
    private func launchEnglishApp() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments += ["-nouraLanguage", "en", "-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()
        return app
    }

    @MainActor
    private func openSettings(_ app: XCUIApplication) {
        let menuButton = app.buttons["workspace-menu-button"]
        XCTAssertTrue(menuButton.waitForExistence(timeout: 10), "Workspace menu button should appear")
        menuButton.tap()
        let settingsItem = app.buttons["Settings"]
        XCTAssertTrue(settingsItem.waitForExistence(timeout: 5), "Settings menu item should appear")
        settingsItem.tap()
        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 8), "Settings sheet should open")
    }

    /// Makes an empty workspace and opens it.
    @MainActor
    private func makeWorkspace(_ app: XCUIApplication) {
        app.buttons["workspace-menu-button"].firstMatch.tap()
        let change = app.buttons["Switch workspace"]
        XCTAssertTrue(change.waitForExistence(timeout: 5))
        change.tap()
        let new = app.buttons["New workspace"]
        XCTAssertTrue(new.waitForExistence(timeout: 5))
        new.tap()
        chooseNewFolder("Empty \(Int(Date().timeIntervalSince1970))", app)
        XCTAssertTrue(new.waitForNonExistence(timeout: 15), "The list should close once the workspace opens")
    }

    /// Makes a folder on this device in Apple's folder window and opens it.
    @MainActor
    private func chooseNewFolder(_ name: String, _ app: XCUIApplication) {
        let open = app.buttons["Open"].firstMatch
        XCTAssertTrue(open.waitForExistence(timeout: 15), "Apple's folder window should open")
        let device = app.descendants(matching: .any)
            .matching(NSPredicate(format: "label IN {'On My iPhone', 'On My iPad'}")).firstMatch
        if device.exists, device.isHittable { device.tap() }

        let new = app.descendants(matching: .any).matching(NSPredicate(format: "label ==[c] 'New Folder'")).firstMatch
        if !new.exists { app.buttons["More"].firstMatch.tap() }
        XCTAssertTrue(new.waitForExistence(timeout: 5), "The folder window should make folders")
        new.tap()
        let field = app.textViews["DOC.inlineRenameField"]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.typeText(name + "\n")

        // The window goes into the new folder by itself, but not always.
        let inside = app.descendants(matching: .any)
            .matching(NSPredicate(format: "label == %@", name + ", Actions Menu")).firstMatch
        if !inside.waitForExistence(timeout: 4) {
            app.cells.matching(NSPredicate(format: "label BEGINSWITH %@", name)).firstMatch.tap()
        }
        XCTAssertTrue(inside.waitForExistence(timeout: 8), "The window should show the new folder")
        open.tap()
    }

    /// The iPad shows a sidebar in place of the tab bar.
    private var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    @MainActor
    private func tab(_ app: XCUIApplication, named name: String) -> XCUIElement {
        if isPad {
            return app.collectionViews["Sidebar"].cells.containing(.staticText, identifier: name).firstMatch
        }
        let tabBarButton = app.tabBars.buttons[name]
        if tabBarButton.exists {
            return tabBarButton
        }
        return app.buttons[name]
    }

    @MainActor
    private func newButton(_ app: XCUIApplication) -> XCUIElement {
        app.buttons[isPad ? "toolbar-new-button" : "universal-new-button"].firstMatch
    }

    /// The open screen's back button, which the iPad draws beside the sidebar's bar.
    @MainActor
    private func backButton(_ app: XCUIApplication) -> XCUIElement {
        isPad ? app.buttons["BackButton"].firstMatch : app.navigationBars.buttons.element(boundBy: 0)
    }
}
