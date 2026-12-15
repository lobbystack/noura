import SwiftUI

struct RootView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass

    var body: some View {
        Group {
            if horizontalSizeClass == .regular {
                SplitRootView()
            } else {
                TabRootView()
            }
        }
        .task {
            await app.start()
            if let route = Self.launchRoute, let url = URL(string: "noura://\(route)") {
                _ = app.handle(url: url)
            }
        }
        .onOpenURL { url in
            _ = app.handle(url: url)
        }
    }

    /// Optional start route for UI checks, for example
    /// `-nouraRoute plugins/tasks` or `-nouraRoute new`.
    private static var launchRoute: String? {
        let arguments = ProcessInfo.processInfo.arguments
        guard let index = arguments.firstIndex(of: "-nouraRoute"), index + 1 < arguments.count else {
            return nil
        }
        return arguments[index + 1]
    }
}

struct TabRootView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        @Bindable var app = app
        TabView(selection: $app.selectedTab) {
            InboxView()
                .tabItem { Label("Inbox", systemImage: "tray") }
                .tag(AppTab.inbox)

            FilesView()
                .tabItem { Label("Files", systemImage: "folder") }
                .tag(AppTab.files)

            SearchView()
                .tabItem { Label("Search", systemImage: "magnifyingglass") }
                .tag(AppTab.search)

            PluginsHubView()
                .tabItem { Label("Plugins", systemImage: "puzzlepiece.extension") }
                .tag(AppTab.plugins)

            SettingsView()
                .tabItem { Label("Settings", systemImage: "gearshape") }
                .tag(AppTab.settings)
        }
    }
}

struct SplitRootView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        @Bindable var app = app
        NavigationSplitView {
            List(selection: $app.sidebarSelection) {
                Section {
                    Label("Inbox", systemImage: "tray")
                        .tag(SidebarDestination.inbox)
                    Label("Files", systemImage: "folder")
                        .tag(SidebarDestination.files)
                    Label("Search", systemImage: "magnifyingglass")
                        .tag(SidebarDestination.search)
                }

                Section("Plugins") {
                    ForEach(PluginRoute.allCases) { route in
                        HStack(spacing: 10) {
                            PluginIconTile(symbol: route.symbol, tint: Theme.tint(for: route), size: 22)
                            Text(route.title)
                        }
                        .tag(SidebarDestination.plugin(route))
                    }
                }

                Section {
                    Label("Settings", systemImage: "gearshape")
                        .tag(SidebarDestination.settings)
                }
            }
            .listStyle(.sidebar)
            .navigationTitle("Noura")
        } detail: {
            switch app.sidebarSelection ?? .inbox {
            case .inbox:
                InboxView()
            case .files:
                FilesView()
            case .search:
                SearchView()
            case .pluginsHub:
                PluginsHubView()
            case .plugin(let route):
                PluginDetailView(route: route)
            case .settings:
                SettingsView()
            }
        }
        .navigationSplitViewStyle(.balanced)
    }
}
