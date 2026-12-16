import BackgroundTasks
import SwiftUI

@main
@MainActor
struct NouraApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @State private var model: AppModel?
    @AppStorage("noura.appearance") private var appearance = "system"

    var body: some Scene {
        WindowGroup {
            Group {
                if let model {
                    RootView()
                        .environment(model)
                } else {
                    LaunchView()
                }
            }
            .tint(Theme.brand)
            .preferredColorScheme(preferredScheme)
            .task { await bootstrap() }
            .onChange(of: scenePhase) { _, phase in
                switch phase {
                case .active:
                    Task { await model?.backgroundRefresh() }
                case .background:
                    Task { await model?.flushForBackground() }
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

    private func bootstrap() async {
        guard model == nil else { return }
        let store = await StoreFactory.makeAsync()
        let created = AppModel(store: store)
        model = created
        await BackgroundSync.shared.configure {
            await created.backgroundRefresh()
        }
    }

    private var preferredScheme: ColorScheme? {
        switch appearance {
        case "light": return .light
        case "dark": return .dark
        default: return nil
        }
    }
}

/// Shown while the kernel launches and opens the last workspace.
private struct LaunchView: View {
    var body: some View {
        VStack(spacing: 18) {
            ZStack {
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .fill(
                        LinearGradient(
                            colors: [Theme.brand, Theme.tint(named: "lavender")],
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                    )
                Text("N")
                    .font(.system(size: 38, weight: .bold, design: .rounded))
                    .foregroundStyle(.white)
            }
            .frame(width: 78, height: 78)
            .accessibilityHidden(true)

            ProgressView()
                .controlSize(.regular)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Theme.groupedBackground)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Opening your workspace")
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
