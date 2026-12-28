#if MOBILE_FFI_ENABLED
import XCTest
@testable import Noura

/// Launching against the real kernel when the last workspace is gone, and when
/// this device never had one.
@MainActor
final class LauncherTests: XCTestCase {
    private var root: URL!
    private var documents: URL { root.appendingPathComponent("Documents", isDirectory: true) }
    private var appData: URL { root.appendingPathComponent("AppData", isDirectory: true) }

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory
            .appendingPathComponent("noura-launcher-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: documents, withIntermediateDirectories: true)
        L10n.setCurrent(.en)
    }

    override func tearDown() async throws {
        try FileManager.default.removeItem(at: root)
    }

    private func launcher() -> Launcher { Launcher(documents: documents, appData: appData) }

    private func failure(_ launcher: Launcher) -> StartupFailure? {
        if case .failed(let failure) = launcher.phase { return failure }
        return nil
    }

    private func model(_ launcher: Launcher) -> AppModel? {
        if case .ready(let model) = launcher.phase { return model }
        return nil
    }

    private func names() throws -> [String] {
        try FileManager.default.contentsOfDirectory(atPath: documents.path).sorted()
    }

    /// Makes a workspace the way the app does, then lets its kernel go.
    private func makeWorkspace(_ name: String) async throws {
        let store = try await FFINouraStore.boot(documentsURL: documents, appDataURL: appData)
        _ = try await store.openFolder(try folder(name, in: documents))
    }

    private func folder(_ name: String, in parent: URL) throws -> URL {
        let folder = parent.appendingPathComponent(name, isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }

    /// A folder on this iPhone outside the Noura folder of these tests.
    private func elsewhere() throws -> URL {
        let documents = try XCTUnwrap(FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first)
        let folder = try folder("noura-elsewhere-\(UUID().uuidString)", in: documents)
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        return folder
    }

    func testAChosenFolderOpensAgainAndIsFollowedWhenItMoves() async throws {
        let place = try elsewhere()
        let garden = try folder("Garden", in: place)
        let soup = Data("no title\r\n\r\n  odd   spacing  \r\n".utf8)
        try soup.write(to: garden.appendingPathComponent("soup.md"))

        let first = launcher()
        await first.start()
        let opened = try XCTUnwrap(model(first))
        _ = try await opened.openFolder(garden)
        XCTAssertEqual(opened.currentWorkspace?.name, "Garden")
        XCTAssertEqual(try Data(contentsOf: garden.appendingPathComponent("soup.md")), soup)
        opened.suspendFilePresentation()

        // Renamed while Noura was open.
        let yard = place.appendingPathComponent("Yard", isDirectory: true)
        try FileManager.default.moveItem(at: garden, to: yard)
        await opened.ingestSharedInboxAndReconcile(triggerRefresh: true)
        let followed = try XCTUnwrap(model(first))
        XCTAssertEqual(followed.currentWorkspace?.name, "Yard")
        XCTAssertFalse(FileManager.default.fileExists(atPath: garden.path))
        followed.suspendFilePresentation()

        // And moved while it was closed.
        let field = try folder("Deep", in: place).appendingPathComponent("Field", isDirectory: true)
        try FileManager.default.moveItem(at: yard, to: field)
        let second = launcher()
        await second.start()
        let again = try XCTUnwrap(model(second))
        XCTAssertEqual(again.currentWorkspace?.name, "Field")
        XCTAssertEqual(try Data(contentsOf: field.appendingPathComponent("soup.md")), soup)
        XCTAssertEqual(try names(), ["Noura"])
        again.suspendFilePresentation()
    }

    func testALostChosenFolderCanBeChosenAgain() async throws {
        let place = try elsewhere()
        let garden = try folder("Garden", in: place)
        let first = launcher()
        await first.start()
        let opened = try XCTUnwrap(model(first))
        let id = try await opened.openFolder(garden).id
        opened.suspendFilePresentation()

        // Gone while Noura is open: nothing takes its place.
        try FileManager.default.removeItem(at: appData.appendingPathComponent("workspace-folders.json"))
        let away = place.appendingPathComponent("Away", isDirectory: true)
        try FileManager.default.moveItem(at: garden, to: away)
        await opened.ingestSharedInboxAndReconcile(triggerRefresh: true)
        XCTAssertEqual(failure(first)?.message, "Noura couldn't find “Garden” on this device.")
        XCTAssertFalse(FileManager.default.fileExists(atPath: garden.path))

        let second = launcher()
        await second.start()
        XCTAssertEqual(failure(second)?.message, "Noura couldn't find “Garden” on this device.")
        XCTAssertEqual(try names(), ["Noura"])

        await second.openFolder(away)
        let again = try XCTUnwrap(model(second))
        XCTAssertEqual(again.currentWorkspace?.id, id)
        XCTAssertEqual(again.currentWorkspace?.name, "Away")
        again.suspendFilePresentation()
    }

    func testALostFolderOffersToChooseItAgain() async throws {
        let garden = try folder("Garden", in: try elsewhere())
        let first = launcher()
        await first.start()
        let opened = try XCTUnwrap(model(first))
        _ = try await opened.openFolder(garden)
        opened.suspendFilePresentation()
        try FileManager.default.removeItem(at: garden)

        let second = launcher()
        await second.start()
        XCTAssertEqual(failure(second)?.canChooseAgain, true)
        XCTAssertEqual(failure(second)?.choices.map(\.name), ["Noura"])
        XCTAssertFalse(FileManager.default.fileExists(atPath: garden.path))
    }

    func testALostFolderOfNourasOwnCanBeChosenAgainToo() async throws {
        let first = launcher()
        await first.start()
        let opened = try XCTUnwrap(model(first))
        opened.suspendFilePresentation()
        try FileManager.default.removeItem(at: documents.appendingPathComponent("Noura"))

        let second = launcher()
        await second.start()
        XCTAssertEqual(failure(second)?.message, "Noura couldn't find “Noura” on this device.")
        XCTAssertEqual(failure(second)?.canChooseAgain, true)
    }

    func testABookmarkTellsWhichServiceAFolderBelongsTo() throws {
        func service(_ text: String) -> String? { WorkspaceFolders.service(in: Data(text.utf8)) }
        XCTAssertEqual(service("path\0fp:/a+b_c=/com.apple.FileProvider.LocalStorage//fid=48\0"), "com.apple.FileProvider.LocalStorage")
        XCTAssertEqual(service("path\0fp:/a+b_c=/com.example.cloud//id\0"), "com.example.cloud")
        XCTAssertNil(service("path/com.apple.FileProvider.LocalStorage"))
        // What iOS really writes for a folder on this device.
        let bookmark = try elsewhere().bookmarkData()
        XCTAssertEqual(WorkspaceFolders.service(in: bookmark), "com.apple.FileProvider.LocalStorage")
    }

    func testAFolderWithAFileOnlyInTheCloudIsRefused() async throws {
        let folder = try folder("Notes", in: try elsewhere())
        let folders = WorkspaceFolders(documents: documents, appData: appData)
        XCTAssertTrue(folders.isOnThisDevice(folder))
        let deep = try self.folder("Deep", in: folder)
        try Data().write(to: deep.appendingPathComponent(".Plan.md.icloud"))
        XCTAssertFalse(folders.isOnThisDevice(folder))
    }

    func testAFolderNouraCannotKeepSafeIsRefused() async throws {
        let store = try await FFINouraStore.boot(documentsURL: documents, appDataURL: appData)
        func refusal(_ folder: URL) async -> String? {
            do { _ = try await store.openFolder(folder) } catch { return error.localizedDescription }
            return nil
        }
        // Neither Noura's folder nor another place on this iPhone.
        let cloud = try folder("Cloud", in: root)
        let isPad = UIDevice.current.userInterfaceIdiom == .pad
        let message = await refusal(cloud)
        XCTAssertEqual(message, isPad ? "Choose a folder on this iPad." : "Choose a folder on this iPhone.")
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: cloud.path), [])

        let garden = try folder("Garden", in: documents)
        _ = try await store.openFolder(garden)
        for nested in [documents, try folder("Notes", in: garden)] {
            let message = await refusal(nested)
            XCTAssertEqual(message, "A workspace can't hold another one.")
            XCTAssertFalse(FileManager.default.fileExists(atPath: nested.appendingPathComponent(".noura").path))
        }
    }

    func testAFirstLaunchMakesOneWorkspace() async throws {
        let launcher = launcher()
        await launcher.start()
        let model = try XCTUnwrap(model(launcher))
        XCTAssertEqual(model.currentWorkspace?.name, "Noura")
        XCTAssertEqual(try names(), ["Noura"])
        model.suspendFilePresentation()
    }

    func testAMissingWorkspaceShowsWhyAndChangesNothing() async throws {
        try await makeWorkspace("Garden")
        let away = root.appendingPathComponent("Away", isDirectory: true)
        try FileManager.default.moveItem(at: documents.appendingPathComponent("Garden"), to: away)

        let launcher = launcher()
        await launcher.start()
        XCTAssertEqual(failure(launcher)?.message, "Noura couldn't find “Garden” on this device.")
        XCTAssertEqual(failure(launcher)?.canCreate, true)
        XCTAssertEqual(try names(), [])
        let report = try String(contentsOf: try XCTUnwrap(launcher.report), encoding: .utf8)
        XCTAssertFalse(report.contains("Garden"))

        await launcher.tryAgain()
        XCTAssertNotNil(failure(launcher))
        XCTAssertEqual(try names(), [])

        // Once the folder is back, Try again opens it.
        try FileManager.default.moveItem(at: away, to: documents.appendingPathComponent("Garden"))
        await launcher.tryAgain()
        let model = try XCTUnwrap(model(launcher))
        XCTAssertEqual(model.currentWorkspace?.name, "Garden")
        XCTAssertEqual(try names(), ["Garden"])
        model.suspendFilePresentation()
    }

    func testARenamedFolderIsOfferedAndNeverOpenedByItself() async throws {
        try await makeWorkspace("Garden")
        try FileManager.default.moveItem(
            at: documents.appendingPathComponent("Garden"),
            to: documents.appendingPathComponent("Yard")
        )
        let launcher = launcher()
        await launcher.start()
        let failed = try XCTUnwrap(failure(launcher))
        XCTAssertEqual(failed.choices.map(\.name), ["Yard"])

        await launcher.open(try XCTUnwrap(failed.choices.first))
        let model = try XCTUnwrap(model(launcher))
        XCTAssertEqual(model.currentWorkspace?.name, "Yard")
        XCTAssertEqual(try names(), ["Yard"])
        model.suspendFilePresentation()
    }

    func testALostRecentListAsksWhichWorkspaceToOpen() async throws {
        try await makeWorkspace("Garden")
        try await makeWorkspace("Work")
        try FileManager.default.removeItem(at: appData.appendingPathComponent("recent-workspaces.json"))

        let launcher = launcher()
        await launcher.start()
        XCTAssertEqual(failure(launcher)?.choices.map(\.name), ["Garden", "Work"])
        XCTAssertEqual(try names(), ["Garden", "Work"])
    }

    func testAnUnreadableAppDataFolderIsExplained() async throws {
        try Data("not a folder".utf8).write(to: appData)
        let launcher = launcher()
        await launcher.start()
        XCTAssertEqual(failure(launcher)?.message, "Noura couldn't read its data on this device.")
        XCTAssertEqual(failure(launcher)?.canCreate, false)

        try FileManager.default.removeItem(at: appData)
        await launcher.tryAgain()
        let model = try XCTUnwrap(model(launcher))
        model.suspendFilePresentation()
    }
}
#endif
