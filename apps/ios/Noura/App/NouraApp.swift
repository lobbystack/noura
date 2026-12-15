import SwiftUI

@main
@MainActor
struct NouraApp: App {
    @State private var model: AppModel
    @AppStorage("noura.appearance") private var appearance = "system"

    init() {
        let store = StoreFactory.make()
        _model = State(initialValue: AppModel(store: store))
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(model)
                .tint(Theme.brand)
                .preferredColorScheme(preferredScheme)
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
