import XCTest

final class KernelFlowUITests: XCTestCase {
    @MainActor
    func testCreateEditRenameSearchAndPluginsSettings() throws {
        let app = XCUIApplication()
        app.launch()

        // Wait for the shell and its store to load.
        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25), "Files tab should appear after the store loads")
        filesTab.tap()

        // Create a note from the Files toolbar.
        let addButton = app.buttons["Add"]
        XCTAssertTrue(addButton.waitForExistence(timeout: 10))
        addButton.tap()
        let newNoteItem = app.buttons["New Note"]
        XCTAssertTrue(newNoteItem.waitForExistence(timeout: 5))
        newNoteItem.tap()

        // Type into the note editor.
        let editor = app.textViews.firstMatch
        XCTAssertTrue(editor.waitForExistence(timeout: 15), "The note editor should open")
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
        let back = app.navigationBars.buttons.element(boundBy: 0)
        XCTAssertTrue(back.waitForExistence(timeout: 5))
        back.tap()

        let renamedRow = app.staticTexts[marker]
        XCTAssertTrue(renamedRow.waitForExistence(timeout: 10), "Renamed note should appear in Files")

        // Search finds the note and opens it with its saved text.
        let searchTab = tab(app, named: "Search")
        XCTAssertTrue(searchTab.waitForExistence(timeout: 5))
        searchTab.tap()
        let searchField = app.textFields.firstMatch
        XCTAssertTrue(searchField.waitForExistence(timeout: 10))
        searchField.tap()
        searchField.typeText(marker)
        let result = app.staticTexts[marker]
        XCTAssertTrue(result.waitForExistence(timeout: 10), "Search should find the renamed note")
        result.firstMatch.tap()

        let reopened = app.textViews.firstMatch
        XCTAssertTrue(reopened.waitForExistence(timeout: 10), "Tapping a search result should open the note")
        let body = reopened.value as? String ?? ""
        XCTAssertTrue(body.contains(marker), "Saved note text should survive closing and reopening")

        // Leave the note so the tab bar is visible again.
        let backFromNote = app.navigationBars.buttons.element(boundBy: 0)
        XCTAssertTrue(backFromNote.waitForExistence(timeout: 5))
        backFromNote.tap()
        sleep(1)

        // Settings > Plugins shows the shipped plugin rows.
        let settingsTab = tab(app, named: "Settings")
        XCTAssertTrue(settingsTab.waitForExistence(timeout: 8))
        settingsTab.tap()
        if !app.navigationBars["Settings"].waitForExistence(timeout: 3) {
            settingsTab.tap()
        }
        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 8), "Settings tab should open")

        let pluginsLink = app.descendants(matching: .any).matching(identifier: "settings-plugins-link").firstMatch
        XCTAssertTrue(pluginsLink.waitForExistence(timeout: 8), "Plugins settings row should exist")
        pluginsLink.tap()
        for name in ["Tasks", "Projects", "Calendar", "AI", "Dictation", "Transcription"] {
            XCTAssertTrue(app.staticTexts[name].firstMatch.waitForExistence(timeout: 8), "\(name) row should exist")
        }
    }


    @MainActor
    func testSyncAndAccountScreenOpens() throws {
        let app = XCUIApplication()
        app.launch()

        let settingsTab = tab(app, named: "Settings")
        XCTAssertTrue(settingsTab.waitForExistence(timeout: 25), "Settings tab should appear")
        settingsTab.tap()
        if !app.navigationBars["Settings"].waitForExistence(timeout: 3) {
            settingsTab.tap()
        }
        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 8))

        let syncLink = app.staticTexts["Sync & account"].firstMatch
        XCTAssertTrue(syncLink.waitForExistence(timeout: 8), "Sync & account row should exist")
        syncLink.tap()
        XCTAssertTrue(app.navigationBars["Sync & Account"].waitForExistence(timeout: 8), "Sync & Account screen should open")

        let serverField = app.textFields["account-server-field"].firstMatch
        if serverField.waitForExistence(timeout: 5) {
            XCTAssertTrue(
                app.buttons["account-sign-in-button"].exists
                    || app.descendants(matching: .any)["account-signed-in"].exists,
                "Signed-out or signed-in account controls should show"
            )
        }
    }

    @MainActor
    func testPluginPagesOrbsAndInboxSections() throws {
        let app = XCUIApplication()
        app.launch()

        // The Inbox includes a real plugin section next to the kernel Inbox.
        let inboxTab = tab(app, named: "Inbox")
        XCTAssertTrue(inboxTab.waitForExistence(timeout: 25))
        inboxTab.tap()
        XCTAssertTrue(app.staticTexts["Due today"].firstMatch.waitForExistence(timeout: 15), "Calendar plugin Inbox section should draw")

        // Plugins hub lists the real plugin pages.
        let pluginsTab = tab(app, named: "Plugins")
        XCTAssertTrue(pluginsTab.waitForExistence(timeout: 5))
        pluginsTab.tap()
        let tasksRow = app.descendants(matching: .any)["plugin-row-tasks"].firstMatch
        XCTAssertTrue(tasksRow.waitForExistence(timeout: 15), "Tasks plugin page row should appear")
        XCTAssertTrue(app.descendants(matching: .any)["plugin-row-calendar"].firstMatch.exists)
        XCTAssertTrue(app.descendants(matching: .any)["plugin-row-orbs"].firstMatch.exists)

        // Open the plugin-drawn Tasks page and add a task through its editable node.
        tasksRow.tap()
        XCTAssertTrue(app.staticTexts["Today"].firstMatch.waitForExistence(timeout: 15), "Tasks page heading should draw")
        let addField = app.textFields.firstMatch
        XCTAssertTrue(addField.waitForExistence(timeout: 8))
        let marker = "Plugin task \(Int(Date().timeIntervalSince1970))"
        addField.tap()
        addField.typeText(marker + "\n")
        XCTAssertTrue(app.staticTexts[marker].firstMatch.waitForExistence(timeout: 15), "The plugin should draw the new task")

        // Back to the hub, then open the native Orbs Home built from orbsHome().
        let back = app.navigationBars.buttons.element(boundBy: 0)
        XCTAssertTrue(back.waitForExistence(timeout: 5))
        back.tap()
        let orbsRow = app.descendants(matching: .any)["plugin-row-orbs"].firstMatch
        XCTAssertTrue(orbsRow.waitForExistence(timeout: 8))
        orbsRow.tap()
        XCTAssertTrue(app.navigationBars["Orbs"].waitForExistence(timeout: 8), "Orbs Home should open")
        XCTAssertTrue(app.staticTexts["Your Orbs"].firstMatch.waitForExistence(timeout: 8))
        XCTAssertTrue(app.staticTexts["Noura"].firstMatch.exists)
    }

    @MainActor
    func testBackgroundAndForegroundRefreshKeepsWorkspace() throws {
        let app = XCUIApplication()
        app.launch()
        let filesTab = tab(app, named: "Files")
        XCTAssertTrue(filesTab.waitForExistence(timeout: 25))
        filesTab.tap()
        XCTAssertTrue(app.buttons["Add"].waitForExistence(timeout: 8))

        XCUIDevice.shared.press(.home)
        sleep(1)
        app.activate()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 10))
        XCTAssertTrue(filesTab.waitForExistence(timeout: 12), "The workspace remains open after returning to the foreground")
        filesTab.tap()
        XCTAssertTrue(app.buttons["Add"].waitForExistence(timeout: 8))
    }

    @MainActor
    private func tab(_ app: XCUIApplication, named name: String) -> XCUIElement {
        let tabBarButton = app.tabBars.buttons[name]
        if tabBarButton.exists {
            return tabBarButton
        }
        return app.buttons[name]
    }
}
