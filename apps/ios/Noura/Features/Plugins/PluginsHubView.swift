import SwiftUI

/// The Plugins tab: a hub of first-party plugins available on this device plus
/// the desktop-only plugins that stay visible but marked.
struct PluginsHubView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        @Bindable var app = app
        NavigationStack(path: $app.pluginPath) {
            List {
                Section("On this device") {
                    ForEach(PluginRoute.allCases) { route in
                        NavigationLink(value: route) {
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

                let desktopOnly = app.plugins.filter { $0.availability == .desktopOnly }
                if !desktopOnly.isEmpty {
                    Section("Desktop only") {
                        ForEach(desktopOnly) { plugin in
                            HStack(spacing: 12) {
                                PluginIconTile(symbol: plugin.symbol, tint: Theme.tint(named: plugin.tint), size: 32)
                                    .opacity(0.8)
                                Text(plugin.name)
                                    .foregroundStyle(.secondary)
                                Spacer(minLength: 0)
                            }
                            .accessibilityElement(children: .combine)
                            .accessibilityLabel("\(plugin.name), desktop only")
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle("Plugins")
            .appDestinations()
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
        case .ai:
            let count = app.threads.count
            return count == 0 ? "No threads yet" : "\(count) thread\(count == 1 ? "" : "s")"
        }
    }
}

/// Renders a plugin screen inside an existing navigation stack.
struct PluginHostView: View {
    let route: PluginRoute

    var body: some View {
        switch route {
        case .tasks:
            TasksScreen()
        case .projects:
            ProjectsScreen()
        case .calendar:
            CalendarScreen()
        case .ai:
            AIThreadsScreen()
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
