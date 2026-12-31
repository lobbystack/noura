import BackgroundTasks
import SwiftUI

@main
@MainActor
struct NouraApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @State private var launcher = Launcher.forThisProcess()
    @State private var wasInBackground = false
    @State private var pendingOpenURL: URL?
    @AppStorage("noura.appearance") private var appearance = "system"

    init() {
        LocalNotificationCoordinator.shared.installDelegate()
    }

    var body: some Scene {
        WindowGroup {
            Group {
                switch launcher.phase {
                case .opening:
                    LaunchView()
                case .failed(let failure):
                    StartupFailureView(failure: failure, report: launcher.report, launcher: launcher)
                case .ready(let model):
                    RootView()
                        .environment(model)
                }
            }
            .tint(Theme.brand)
            .preferredColorScheme(preferredScheme)
            .environment(\.locale, model?.language.locale ?? L10n.locale)
            .task {
                L10n.setCurrent(AppModel.savedLanguage())
                await launcher.start()
            }
            .onChange(of: model != nil) { _, isReady in
                if isReady { finishLaunch() }
            }
            .onOpenURL { url in
                if let model, model.isLoaded {
                    _ = model.handle(url: url)
                } else {
                    pendingOpenURL = url
                }
            }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.willResignActiveNotification)) { _ in
                saveOnLeaving()
            }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.willTerminateNotification)) { _ in
                saveOnTerminate()
            }
            .onChange(of: scenePhase) { _, phase in
                switch phase {
                case .active:
                    LeavingFront.returnedToFront()
                    model?.resumeFilePresentation()
                    let returned = wasInBackground
                    wasInBackground = false
                    Task {
                        // The files may be readable now, for example once the
                        // device is unlocked.
                        if returned, case .failed = launcher.phase { await launcher.tryAgain() }
                        await model?.backgroundRefresh()
                    }
                case .background:
                    wasInBackground = true
                    model?.suspendFilePresentation()
                    saveOnLeaving()
                    BackgroundSync.shared.schedule()
                default:
                    break
                }
            }
        }
        .backgroundTask(.appRefresh(BackgroundSync.identifier)) {
            await BackgroundSync.shared.perform()
        }
    }

    private var model: AppModel? {
        if case .ready(let model) = launcher.phase { return model }
        return nil
    }

    private func finishLaunch() {
        guard let model else { return }
        if let pendingOpenURL {
            self.pendingOpenURL = nil
            _ = model.handle(url: pendingOpenURL)
        }
        BackgroundSync.shared.configure {
            await model.backgroundRefresh()
        }
        LocalNotificationCoordinator.shared.configure { key, action in
            Task { await model.handleNotificationAction(key: key, action: action) }
        }
    }

    private func saveOnLeaving() {
        guard let model else { return }
        LeavingFront.save({ await model.flushForBackground() }, saveTyping: { model.saveTyping() })
    }

    private func saveOnTerminate() {
        guard let model else { return }
        LeavingFront.terminate(flush: { model.flushForTermination() }, saveTyping: { model.saveTyping() })
    }

    private var preferredScheme: ColorScheme? {
        switch appearance {
        case "light": return .light
        case "dark": return .dark
        default: return nil
        }
    }
}

extension Launcher {
    /// The launcher of this process. UI tests start a Debug build with
    /// `-nouraBrokenWorkspace` to see a real failure: a recent list that names
    /// a missing workspace, in a temporary folder.
    static func forThisProcess() -> Launcher {
        #if DEBUG
        if ProcessInfo.processInfo.arguments.contains("-nouraBrokenWorkspace") {
            let root = FileManager.default.temporaryDirectory
                .appendingPathComponent("broken-\(UUID().uuidString)", isDirectory: true)
            let documents = root.appendingPathComponent("Documents", isDirectory: true)
            let appData = root.appendingPathComponent("AppData", isDirectory: true)
            let recents = [["workspaceId": "ws_01h00000000000000000000000", "path": documents.appendingPathComponent("Garden").path]]
            do {
                try FileManager.default.createDirectory(at: documents, withIntermediateDirectories: true)
                try FileManager.default.createDirectory(at: appData, withIntermediateDirectories: true)
                try JSONEncoder().encode(recents).write(to: appData.appendingPathComponent("recent-workspaces.json"))
            } catch {
                fatalError("The broken workspace couldn't be set up: \(error)")
            }
            return Launcher(documents: documents, appData: appData)
        }
        #endif
        return Launcher()
    }
}

/// Shown while the kernel launches and opens the last workspace.
private struct LaunchView: View {
    var body: some View {
        ProgressView()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Theme.groupedBackground)
        .accessibilityLabel(L10n.tr("Opening your workspace"))
    }
}


/// Opportunistic background refresh (`BGAppRefreshTask`). The kernel's sync
/// account thread and the collab sandbox run the same work as the foreground;
/// iOS only decides when the system allows it while the device is unlocked.
@MainActor
final class BackgroundSync {
    nonisolated static let identifier = "org.noura.ios.sync"
    static let shared = BackgroundSync()

    private var handler: (() async -> Void)?

    func configure(_ handler: @escaping () async -> Void) {
        self.handler = handler
    }

    func perform() async {
        await handler?()
        schedule()
    }

    nonisolated func schedule() {
        let request = BGAppRefreshTaskRequest(identifier: Self.identifier)
        request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(request)
    }
}
