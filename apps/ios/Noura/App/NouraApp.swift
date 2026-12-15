import SwiftUI

@main
@MainActor
struct NouraApp: App {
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
        }
    }

    private func bootstrap() async {
        guard model == nil else { return }
        let store = await StoreFactory.makeAsync()
        model = AppModel(store: store)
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
