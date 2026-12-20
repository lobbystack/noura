import SwiftUI

struct RootView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass

    var body: some View {
        @Bindable var app = app
        Group {
            if horizontalSizeClass == .regular {
                SplitRootView()
            } else {
                TabRootView()
            }
        }
        .sheet(isPresented: $app.showingSearch) {
            SearchSheetView()
        }
        .sheet(isPresented: $app.showingSettings) {
            SettingsSheetView()
        }
        .sheet(isPresented: $app.showingWorkspaceSwitcher) {
            WorkspaceSwitcherSheet()
        }
        .sheet(isPresented: $app.showingUpgrade) {
            UpgradeSheet()
        }
        .sheet(item: $app.presentedPluginRoute) { route in
            PluginModalView(route: route)
        }
        .task {
            await app.start()
            if let route = Self.launchRoute, let url = URL(string: "noura://\(route)") {
                _ = app.handle(url: url)
            }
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
            FilesView()
                .environment(\.showsRootChrome, true)
                .tabItem { Label("Files", systemImage: "folder") }
                .tag(AppTab.files)

            ForEach(app.tabBarPlugins) { plugin in
                PluginTabRootView(plugin: plugin)
                    .id(plugin.id)
                    .tabItem { Label(plugin.name, systemImage: plugin.symbol) }
                    .tag(AppTab.plugin(plugin.id))
            }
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
                    Label("Files", systemImage: "folder")
                        .tag(SidebarDestination.files)
                }

                let enabledPlugins = app.enabledMobilePlugins.compactMap { PluginRoute(rawValue: $0.id) }
                if !enabledPlugins.isEmpty {
                    Section("Plugins") {
                        ForEach(enabledPlugins) { route in
                            HStack(spacing: 10) {
                                PluginIconTile(symbol: route.symbol, tint: Theme.tint(for: route), size: 22)
                                Text(route.title)
                            }
                            .tag(SidebarDestination.plugin(route))
                        }
                    }
                }
            }
            .listStyle(.sidebar)
            .navigationTitle(app.currentWorkspace?.name ?? "Noura")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
                ToolbarItem(placement: .topBarTrailing) {
                    SearchToolbarButton()
                }
            }
        } detail: {
            switch app.sidebarSelection ?? .files {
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
