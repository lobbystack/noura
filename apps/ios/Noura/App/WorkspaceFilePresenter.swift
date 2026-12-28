import Foundation

/// Observes external filesystem changes inside a single directory (either the
/// open workspace root for Files.app / iCloud edits or the App Group shared
/// inbox for Share Extension captures) via `NSFilePresenter`.
final class DirectoryFilePresenter: NSObject, NSFilePresenter, @unchecked Sendable {
    let presentedItemURL: URL?
    let presentedItemOperationQueue: OperationQueue
    private let onExternalChange: @Sendable (URL) -> Void

    init(directoryURL: URL, label: String, onExternalChange: @escaping @Sendable (URL) -> Void) {
        self.presentedItemURL = directoryURL
        let queue = OperationQueue()
        queue.name = label
        queue.maxConcurrentOperationCount = 1
        queue.qualityOfService = .utility
        self.presentedItemOperationQueue = queue
        self.onExternalChange = onExternalChange
        super.init()
    }

    func presentedItemDidChange() {
        guard let url = presentedItemURL else { return }
        onExternalChange(url)
    }

    func presentedItemDidMove(to newURL: URL) {
        onExternalChange(newURL)
    }

    func presentedSubitemDidAppear(at url: URL) {
        guard shouldReport(url: url) else { return }
        onExternalChange(url)
    }

    func presentedSubitemDidChange(at url: URL) {
        guard shouldReport(url: url) else { return }
        onExternalChange(url)
    }

    func presentedSubitem(at oldURL: URL, didMoveTo newURL: URL) {
        if shouldReport(url: newURL) {
            onExternalChange(newURL)
        } else if shouldReport(url: oldURL) {
            onExternalChange(oldURL)
        }
    }

    func relinquishPresentedItem(toWriter writer: @escaping ((() -> Void)?) -> Void) {
        writer(nil)
    }

    func accommodatePresentedItemDeletion(completionHandler: @escaping (Error?) -> Void) {
        completionHandler(nil)
        presentedItemDidChange()
    }

    func accommodatePresentedSubitemDeletion(at url: URL, completionHandler: @escaping (Error?) -> Void) {
        completionHandler(nil)
    }

    private func shouldReport(url: URL) -> Bool {
        let name = url.lastPathComponent
        if name == ".DS_Store" || name.hasSuffix(".tmp") || name.hasPrefix("index.sqlite") {
            return false
        }
        let components = url.pathComponents
        if components.contains(".git") {
            return false
        }
        if let nouraIdx = components.firstIndex(of: ".noura") {
            let nextIdx = components.index(after: nouraIdx)
            if nextIdx < components.endIndex {
                let child = components[nextIdx]
                return child == "workspace.yaml"
            }
        }
        return true
    }
}

/// Coordinates `NSFilePresenter` registrations for the active workspace root
/// and the App Group shared inbox, coalescing bursts of external file events
/// into one `local-core` reconciliation pass on the main actor.
@MainActor
final class WorkspaceFilePresenterCoordinator {
    private var workspaceURL: URL?
    private var sharedInboxURL: URL?
    private var workspacePresenter: DirectoryFilePresenter?
    private var sharedInboxPresenter: DirectoryFilePresenter?
    private var isActive = false
    private var pendingDebounceTask: Task<Void, Never>?
    private let debounceNanoseconds: UInt64
    private let onReconcileRequested: @MainActor (URL) async -> Void

    init(
        debounceNanoseconds: UInt64 = 200_000_000,
        onReconcileRequested: @escaping @MainActor (URL) async -> Void
    ) {
        self.debounceNanoseconds = debounceNanoseconds
        self.onReconcileRequested = onReconcileRequested
    }

    func updatePresentedDirectories(workspaceRoot: URL?, sharedInbox: URL?) {
        let normalizedWorkspace = workspaceRoot?.standardizedFileURL
        let normalizedInbox = sharedInbox?.standardizedFileURL
        let changed = normalizedWorkspace != workspaceURL || normalizedInbox != sharedInboxURL
        workspaceURL = normalizedWorkspace
        sharedInboxURL = normalizedInbox

        guard changed else { return }
        if isActive {
            reregisterPresenters()
        }
    }

    func resume() {
        isActive = true
        reregisterPresenters()
    }

    /// Unregisters presenters while the app is backgrounded so iOS
    /// `filecoordinationd` never suspends or terminates the app waiting for a
    /// relinquished lock. On foregrounding, `resume()` re-adds them and
    /// `backgroundRefresh()` reconciles any missed edits.
    func suspend() {
        isActive = false
        pendingDebounceTask?.cancel()
        pendingDebounceTask = nil
        unregisterPresenters()
    }

    func stop() {
        suspend()
        workspaceURL = nil
        sharedInboxURL = nil
    }

    func handlePresentedChange(at url: URL) {
        pendingDebounceTask?.cancel()
        pendingDebounceTask = Task { @MainActor [weak self] in
            guard let self else { return }
            if self.debounceNanoseconds > 0 {
                try? await Task.sleep(nanoseconds: self.debounceNanoseconds)
            }
            guard !Task.isCancelled else { return }
            await self.onReconcileRequested(url)
        }
    }

    private func reregisterPresenters() {
        unregisterPresenters()

        if let workspaceURL {
            let presenter = DirectoryFilePresenter(
                directoryURL: workspaceURL,
                label: "org.noura.filepresenter.workspace"
            ) { [weak self] changedURL in
                Task { @MainActor [weak self] in
                    self?.handlePresentedChange(at: changedURL)
                }
            }
            workspacePresenter = presenter
            NSFileCoordinator.addFilePresenter(presenter)
        }

        if let sharedInboxURL {
            try? FileManager.default.createDirectory(at: sharedInboxURL, withIntermediateDirectories: true)
            let presenter = DirectoryFilePresenter(
                directoryURL: sharedInboxURL,
                label: "org.noura.filepresenter.inbox"
            ) { [weak self] changedURL in
                Task { @MainActor [weak self] in
                    self?.handlePresentedChange(at: changedURL)
                }
            }
            sharedInboxPresenter = presenter
            NSFileCoordinator.addFilePresenter(presenter)
        }
    }

    private func unregisterPresenters() {
        if let workspacePresenter {
            NSFileCoordinator.removeFilePresenter(workspacePresenter)
            self.workspacePresenter = nil
        }
        if let sharedInboxPresenter {
            NSFileCoordinator.removeFilePresenter(sharedInboxPresenter)
            self.sharedInboxPresenter = nil
        }
    }
}
