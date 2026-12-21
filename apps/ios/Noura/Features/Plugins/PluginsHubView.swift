import SwiftUI

/// The Plugins tab: a hub of first-party plugins available on this device plus
/// the desktop-only plugins that stay visible but marked. With the kernel
/// linked, it opens the real plugin pages the running plugins draw; with the
/// offline demo store, it opens the hand-built sample screens.
struct PluginsHubView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        @Bindable var app = app
        NavigationStack(path: $app.pluginPath) {
            List {
                if app.store.isDemo {
                    Section(L10n.tr("On this device")) {
                        ForEach(PluginRoute.allCases) { route in
                            NavigationLink(value: PluginDestination.builtin(route)) {
                                HStack(spacing: 12) {
                                    PluginIconTile(symbol: route.symbol, tint: Theme.tint(for: route), size: 32)
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(route.title)
                                            .font(.body)
                                            .foregroundStyle(.primary)
                                        Text(detail(for: route))
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                    }
                                }
                            }
                        }
                    }
                } else {
                    Section(L10n.tr("AI")) {
                        NavigationLink(value: PluginDestination.builtin(.chat)) {
                            HStack(spacing: 12) {
                                PluginIconTile(symbol: "bubble.left", tint: Theme.tint(named: "lavender"), size: 32)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(L10n.tr("Chat"))
                                        .font(.body)
                                        .foregroundStyle(.primary)
                                    Text(chatDetail)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                        .accessibilityIdentifier("plugin-row-chat")

                        NavigationLink(value: PluginDestination.builtin(.orbs)) {
                            HStack(spacing: 12) {
                                PluginIconTile(symbol: "circle", tint: Theme.tint(named: "lavender"), size: 32, assetName: "OrbIcon")
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(L10n.tr("Orbs"))
                                        .font(.body)
                                        .foregroundStyle(.primary)
                                    Text(orbsDetail)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                        .accessibilityIdentifier("plugin-row-orbs")
                    }

                    let pages = app.pluginPages.filter { $0.pluginID != "chat" && $0.pluginID != "orbs" }
                    if !pages.isEmpty {
                        Section(L10n.tr("Plugins")) {
                            ForEach(pages) { page in
                                NavigationLink(value: PluginDestination.page(pageID: page.pageID)) {
                                    HStack(spacing: 12) {
                                        PluginIconTile(
                                            symbol: symbol(for: page.pluginID),
                                            tint: Theme.tint(named: tint(for: page.pluginID)),
                                            size: 32,
                                            assetName: page.pluginID == "orbs" ? "OrbIcon" : nil
                                        )
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(page.title)
                                                .font(.body)
                                                .foregroundStyle(.primary)
                                            Text(page.pluginID.capitalized)
                                                .font(.caption)
                                                .foregroundStyle(.secondary)
                                        }
                                    }
                                }
                                .accessibilityIdentifier("plugin-row-\(page.pluginID)")
                            }
                        }
                    }
                }

                let desktopOnly = app.plugins.filter { $0.availability == .desktopOnly }
                if !desktopOnly.isEmpty {
                    Section(L10n.tr("Desktop only")) {
                        ForEach(desktopOnly) { plugin in
                            HStack(spacing: 12) {
                                PluginIconTile(symbol: plugin.symbol, tint: Theme.tint(named: plugin.tint), size: 32)
                                    .opacity(0.8)
                                Text(L10n.tr(plugin.name))
                                    .foregroundStyle(.secondary)
                                Spacer(minLength: 0)
                            }
                            .accessibilityElement(children: .combine)
                            .accessibilityLabel(L10n.format("%@, desktop only", L10n.tr(plugin.name)))
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle(L10n.tr("Plugins"))
            .appDestinations()
        }
    }

    private var chatDetail: String {
        let count = app.threads.count
        return count == 0 ? "No chats yet" : "\(count) chat\(count == 1 ? "" : "s")"
    }

    private var orbsDetail: String {
        guard let home = app.orbsHome else { return "No Orbs yet" }
        let running = home.running.count
        if running > 0 { return "\(running) running" }
        if !home.done.isEmpty { return "\(home.done.count) done this week" }
        return app.orbs.isEmpty ? "Create your first Orb" : "Ready"
    }

    private func symbol(for pluginID: String) -> String {
        switch pluginID {
        case "tasks": return "checklist"
        case "projects": return "square.stack.3d.up"
        case "calendar": return "calendar"
        case "chat": return "bubble.left"
        case "orbs": return "circle"
        default: return "puzzlepiece.extension"
        }
    }

    private func tint(for pluginID: String) -> String {
        switch pluginID {
        case "tasks": return "green"
        case "projects": return "indigo"
        case "calendar": return "orange"
        case "chat", "orbs": return "lavender"
        default: return "teal"
        }
    }

    private func detail(for route: PluginRoute) -> String {
        let calendar = Calendar.current
        switch route {
        case .tasks:
            let open = app.tasks.filter { !$0.done }.count
            let dueToday = app.tasks.filter {
                !$0.done && $0.due != nil && calendar.isDateInToday($0.due!)
            }.count
            if dueToday > 0 {
                return "\(dueToday) due today · \(open) open"
            }
            return open == 0 ? "No open tasks" : "\(open) open"
        case .projects:
            let active = app.projects.filter { $0.status == .active }.count
            return active == 0 ? "No active projects" : "\(active) active"
        case .calendar:
            let count = app.events.filter { calendar.isDateInToday($0.start) }.count
            return count == 0 ? "No events today" : "\(count) event\(count == 1 ? "" : "s") today"
        case .chat:
            return chatDetail
        case .orbs:
            return orbsDetail
        }
    }
}

/// Renders a plugin screen inside an existing navigation stack.
struct PluginHostView: View {
    @Environment(AppModel.self) private var app
    let route: PluginRoute

    var body: some View {
        if !app.store.isDemo {
            switch route {
            case .chat:
                AIThreadsScreen()
            case .orbs:
                OrbsHomeScreen()
            default:
                if let page = app.pluginPages.first(where: { $0.pluginID == route.rawValue }) {
                    PluginPageScreen(pageID: page.pageID)
                } else {
                    ContentUnavailableView(
                        "\(route.title) isn't running",
                        systemImage: route.symbol,
                        description: Text(L10n.tr("Turn it on in Settings > Plugins."))
                    )
                    .navigationTitle(route.title)
                    .navigationBarTitleDisplayMode(.inline)
                }
            }
        } else {
            switch route {
            case .tasks:
                TasksScreen()
            case .projects:
                ProjectsScreen()
            case .calendar:
                CalendarScreen()
            case .chat:
                AIThreadsScreen()
            case .orbs:
                OrbsHomeScreen()
            }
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
