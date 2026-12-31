import SwiftUI

/// Which screen `PluginHostView` shows for a plugin route.
enum PluginHostState: Equatable {
    case chat
    case orbs
    case page(String)
    case failed(String?, canRetry: Bool)
    case loading
    case off
}

/// Renders a plugin screen inside an existing navigation stack.
struct PluginHostView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome
    let route: PluginRoute

    static func resolveState(
        route: PluginRoute,
        enabled: Bool,
        plugin: PluginInfo?,
        pages: [PluginPageInfo]
    ) -> PluginHostState {
        switch route {
        case .chat where enabled:
            return .chat
        case .orbs where enabled:
            return .orbs
        default:
            if plugin?.failed == true {
                return .failed(plugin?.problem, canRetry: plugin?.canRetry ?? true)
            }
            if route != .chat,
               route != .orbs,
               let page = pages.first(where: { $0.pluginID == route.rawValue }) {
                return .page(page.pageID)
            }
            if enabled {
                if let plugin, let problem = plugin.problem, !problem.isEmpty {
                    return .failed(problem, canRetry: plugin.canRetry)
                }
                return .loading
            }
            return .off
        }
    }

    private var state: PluginHostState {
        Self.resolveState(
            route: route,
            enabled: app.isPluginEnabled(route.rawValue),
            plugin: app.pluginInfo(route.rawValue),
            pages: app.pluginPages
        )
    }

    var body: some View {
        switch state {
        case .chat:
            AIThreadsScreen()
        case .orbs:
            OrbsHomeScreen()
        case .page(let pageID):
            PluginPageScreen(pageID: pageID)
        case .failed(let problem, let canRetry):
            PluginFailedView(route: route, problem: problem, canRetry: canRetry)
                .navigationTitle(route.title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar { rootToolbar }
        case .loading:
            ProgressView()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .navigationTitle(route.title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar { rootToolbar }
                .accessibilityIdentifier("plugin-loading-\(route.rawValue)")
        case .off:
            PluginOffView(route: route)
                .navigationTitle(route.title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar { rootToolbar }
        }
    }

    @ToolbarContentBuilder
    private var rootToolbar: some ToolbarContent {
        if showsRootChrome {
            ToolbarItem(placement: .topBarLeading) {
                WorkspaceMenuButton()
            }
            ToolbarItem(placement: .topBarTrailing) {
                SearchToolbarButton()
            }
        }
    }
}

/// Stands in for an enabled plugin that stopped or failed to start.
struct PluginFailedView: View {
    @Environment(AppModel.self) private var app
    let route: PluginRoute
    let problem: String?
    let canRetry: Bool
    @State private var restarting = false

    var body: some View {
        ContentUnavailableView {
            Label(route.title, systemImage: route.symbol)
        } description: {
            if let problem, !problem.isEmpty {
                Text(problem)
            }
        } actions: {
            if canRetry {
                Button(L10n.tr("Try again")) {
                    restarting = true
                    Task { @MainActor in
                        await app.restartPlugin(id: route.rawValue)
                        restarting = false
                    }
                }
                .primaryButton()
                .disabled(restarting)
                .accessibilityIdentifier("plugin-retry-\(route.rawValue)")
            }
        }
        .accessibilityIdentifier("plugin-failed-\(route.rawValue)")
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
            .primaryButton()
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
