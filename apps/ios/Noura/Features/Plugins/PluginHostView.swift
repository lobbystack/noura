import SwiftUI

/// Renders a plugin screen inside an existing navigation stack.
struct PluginHostView: View {
    @Environment(AppModel.self) private var app
    let route: PluginRoute

    var body: some View {
        switch route {
        case .chat where app.isPluginEnabled(route.rawValue):
            AIThreadsScreen()
        case .orbs where app.isPluginEnabled(route.rawValue):
            OrbsHomeScreen()
        default:
            if route != .chat, route != .orbs, let page = app.pluginPages.first(where: { $0.pluginID == route.rawValue }) {
                PluginPageScreen(pageID: page.pageID)
            } else {
                PluginOffView(route: route)
                .navigationTitle(route.title)
                .navigationBarTitleDisplayMode(.inline)
            }
        }
    }
}

/// Stands in for a plugin that is off, for example when a link opens it.
private struct PluginOffView: View {
    @Environment(AppModel.self) private var app
    let route: PluginRoute

    var body: some View {
        ContentUnavailableView {
            Label(L10n.format("%@ is off", route.title), systemImage: route.symbol)
        } actions: {
            Button(L10n.tr("Turn on")) {
                Task { await app.setPluginEnabled(id: route.rawValue, enabled: true) }
            }
            .buttonStyle(.borderedProminent)
        }
    }
}

/// Wraps a plugin screen in its own stack for the iPad sidebar detail column.
struct PluginDetailView: View {
    let route: PluginRoute

    var body: some View {
        NavigationStack {
            PluginHostView(route: route)
                .appDestinations()
        }
    }
}
