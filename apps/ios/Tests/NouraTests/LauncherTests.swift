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
        _ = try await store.createWorkspace(name: name)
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
