import Foundation
import Observation

#if !MOBILE_FFI_ENABLED && !DEBUG
#error("A Release build needs the Rust kernel. Run scripts/build-ios-ffi.sh and apps/ios/scripts/sync-mobile-ffi.sh.")
#endif

/// Starts the kernel and opens the last workspace. When that fails it says
/// why and waits for the person: it never opens another workspace, and never
/// creates, moves or deletes anything, unless they ask.
@MainActor
@Observable
final class Launcher {
    enum Phase {
        case opening
        case failed(StartupFailure)
        case ready(AppModel)
    }

    private(set) var phase: Phase = .opening
    /// The diagnostic report to share after a failure.
    private(set) var report: URL?

    @ObservationIgnored private let documents: URL?
    @ObservationIgnored private let appData: URL?
    @ObservationIgnored private var isWorking = false
    #if MOBILE_FFI_ENABLED
    /// The running kernel, kept across attempts: a process launches one.
    @ObservationIgnored private var store: FFINouraStore?
    @ObservationIgnored private static var isLogging = false
    #endif

    init(documents: URL? = nil, appData: URL? = nil) {
        let fileManager = FileManager.default
        self.documents = documents
            ?? fileManager.urls(for: .documentDirectory, in: .userDomainMask).first
        self.appData = appData
            ?? fileManager.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?
                .appendingPathComponent("Noura", isDirectory: true)
    }

    func start() async {
        guard case .opening = phase else { return }
        await attempt { store in try await store.prepare() }
    }

    func tryAgain() async {
        await attempt { store in try await store.prepare(retrying: true) }
    }

    func open(_ choice: StartupChoice) async {
        await attempt { store in
            try await store.selectWorkspace(id: choice.id)
            try await store.prepare()
        }
    }

    /// Someone moved, renamed or deleted the open workspace's folder. Follows
    /// it, or says that it's gone.
    func findFolder() async {
        await attempt { store in try await store.prepare(retrying: true) }
    }

    func openFolder(_ folder: URL) async {
        await attempt { store in
            _ = try await store.openFolder(folder)
            try await store.prepare()
        }
    }

    #if MOBILE_FFI_ENABLED
    private func attempt(_ open: (FFINouraStore) async throws -> Void) async {
        guard !isWorking else { return }
        isWorking = true
        defer { isWorking = false }
        let previous: StartupFailure?
        if case .failed(let failure) = phase { previous = failure } else { previous = nil }
        phase = .opening
        do {
            let store = try await runningStore()
            try await open(store)
            let model = AppModel(store: store)
            model.onFolderLost = { [weak self] in await self?.findFolder() }
            await model.start()
            report = nil
            phase = .ready(model)
        } catch let failure as StartupFailure {
            fail(failure)
        } catch {
            // Opening or creating another workspace failed. Keep the ways out
            // the first failure offered.
            fail(StartupFailure(
                message: store == nil
                    ? L10n.tr("Noura couldn't read its data on this device.")
                    : error.localizedDescription,
                choices: previous?.choices ?? [],
                canCreate: previous?.canCreate ?? false,
                canChooseAgain: previous?.canChooseAgain ?? false
            ))
        }
    }

    private func runningStore() async throws -> FFINouraStore {
        if let store { return store }
        guard let documents, let appData else {
            throw StartupFailure(message: L10n.tr("Noura couldn't read its data on this device."))
        }
        if !Self.isLogging {
            Self.isLogging = startDiagnosticLog(appDataPath: appData.path)
        }
        let store = try await FFINouraStore.boot(documentsURL: documents, appDataURL: appData)
        self.store = store
        return store
    }

    private func fail(_ failure: StartupFailure) {
        // The kernel logs nothing for a workspace that is simply gone, and an
        // empty log gives no report.
        logAppProblem(code: "startup")
        report = writeReport()
        phase = .failed(failure)
    }

    private func writeReport() -> URL? {
        let text = appData.flatMap { startupDiagnostics(appDataPath: $0.path) } ?? Self.reportWithoutLog
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("Noura diagnostics.txt")
        do {
            try Data(text.utf8).write(to: file, options: .atomic)
            return file
        } catch {
            return nil
        }
    }

    /// What to share when even the log can't be written, such as on a full
    /// device.
    private static var reportWithoutLog: String {
        let info = Bundle.main.infoDictionary
        let version = info?["CFBundleShortVersionString"] as? String ?? "?"
        let build = info?["CFBundleVersion"] as? String ?? "?"
        return """
        Noura \(version) (\(build))
        \(ProcessInfo.processInfo.operatingSystemVersionString)
        Noura couldn't start, and couldn't write its log.
        """
    }
    #else
    /// A Debug build without the kernel has nothing to open.
    private func attempt(_ open: (any StartupStore) async throws -> Void) async {
        phase = .failed(StartupFailure(message: "This build has no Rust kernel. Run apps/ios/scripts/sync-mobile-ffi.sh."))
    }
    #endif
}

#if !MOBILE_FFI_ENABLED
/// The launch calls `FFINouraStore` answers, so `Launcher` compiles without it.
@MainActor
protocol StartupStore: NouraStore {
    func prepare(retrying: Bool) async throws
}

extension StartupStore {
    func prepare() async throws { try await prepare(retrying: false) }
}
#endif
