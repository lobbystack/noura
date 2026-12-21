import SwiftUI
import UIKit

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
        .sheet(isPresented: $app.showingQuickNewTask) {
            NameEntrySheet(title: "New Task", placeholder: "Task name", confirmLabel: "Add", initialValue: "") { name in
                try await app.createTaskFromNewMenu(title: name)
            }
        }
        .sheet(isPresented: $app.showingQuickNewProject) {
            NameEntrySheet(title: "New project", placeholder: "Project name", confirmLabel: "Create", initialValue: "") { name in
                try await app.createProjectFromNewMenu(title: name)
            }
        }
        .sheet(isPresented: $app.showingQuickNewFolder) {
            NameEntrySheet(title: "New Folder", placeholder: "Folder name", confirmLabel: "Create", initialValue: "") { name in
                _ = try await app.createFolder(parentID: nil, name: name)
            }
        }
        .sheet(isPresented: $app.showingQuickNewOrb) {
            NameEntrySheet(title: "New Orb", placeholder: "Orb name", confirmLabel: "Create", initialValue: "") { name in
                if !app.store.isDemo {
                    _ = try await app.createOrb(title: name)
                } else {
                    _ = try await app.createThread(title: name)
                }
            }
        }
        .sheet(isPresented: $app.showingQuickNewEvent) {
            NewEventSheet(day: Date()) { _ in }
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
    @State private var isKeyboardVisible = false

    private var tabItems: [TabBarEntry] {
        [TabBarEntry(id: "files", label: "Files", symbol: "folder", isOrb: false)]
            + app.tabBarPlugins.map {
                TabBarEntry(id: $0.id, label: $0.name, symbol: $0.symbol, isOrb: $0.id == "ai")
            }
    }

    private var showsFloatingNewButton: Bool {
        !app.isShowingDetailScreen && !isKeyboardVisible
    }

    var body: some View {
        @Bindable var app = app
        TabView(selection: $app.selectedTab) {
            FilesView()
                .environment(\.showsRootChrome, true)
                .tabItem {
                    Image(systemName: "folder")
                        .accessibilityLabel("Files")
                }
                .tag(AppTab.files)

            ForEach(app.tabBarPlugins) { plugin in
                PluginTabRootView(plugin: plugin)
                    .id(plugin.id)
                    .tabItem {
                        if plugin.id == "ai" {
                            Image(app.selectedTab == .plugin(plugin.id) ? "OrbIconFilled" : "OrbIcon")
                                .renderingMode(.template)
                                .accessibilityLabel(plugin.name)
                        } else {
                            Image(systemName: plugin.symbol)
                                .accessibilityLabel(plugin.name)
                        }
                    }
                    .tag(AppTab.plugin(plugin.id))
            }
        }
        .background(TabBarIconOnlyConfigurator(entries: tabItems))
        .overlay(alignment: .bottomTrailing) {
            if showsFloatingNewButton {
                UniversalNewButton()
                    .padding(.trailing, 20)
                    .padding(.bottom, floatingBottomPadding)
                    .transition(.scale(scale: 0.85).combined(with: .opacity))
            }
        }
        .animation(.easeInOut(duration: 0.18), value: showsFloatingNewButton)
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
            isKeyboardVisible = true
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
            isKeyboardVisible = false
        }
    }

    private var floatingBottomPadding: CGFloat {
        if #available(iOS 26.0, *) {
            return 64
        }
        return 60
    }
}

private struct TabBarEntry: Equatable {
    let id: String
    let label: String
    let symbol: String
    let isOrb: Bool
}

/// Removes tab bar titles, centers icons vertically, sets custom Orb outline/solid
/// template images, and preserves accessibility labels for VoiceOver and UI tests.
private struct TabBarIconOnlyConfigurator: UIViewControllerRepresentable {
    let entries: [TabBarEntry]

    func makeUIViewController(context: Context) -> ProbeController {
        ProbeController(entries: entries)
    }

    func updateUIViewController(_ controller: ProbeController, context: Context) {
        controller.entries = entries
        controller.apply()
    }

    final class ProbeController: UIViewController {
        var entries: [TabBarEntry]

        init(entries: [TabBarEntry]) {
            self.entries = entries
            super.init(nibName: nil, bundle: nil)
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) {
            fatalError("init(coder:) has not been implemented")
        }

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            apply()
        }

        override func viewDidLayoutSubviews() {
            super.viewDidLayoutSubviews()
            apply()
        }

        func apply() {
            guard let tabBarController = findTabBarController(),
                  let items = tabBarController.tabBar.items else {
                return
            }
            for (index, item) in items.enumerated() where index < entries.count {
                let entry = entries[index]
                if item.title != nil {
                    item.title = nil
                }
                if item.accessibilityLabel != entry.label {
                    item.accessibilityLabel = entry.label
                }
                if entry.isOrb {
                    let outline = UIImage(named: "OrbIcon")?.withRenderingMode(.alwaysTemplate)
                    let filled = UIImage(named: "OrbIconFilled")?.withRenderingMode(.alwaysTemplate)
                    if item.image !== outline {
                        item.image = outline
                    }
                    if item.selectedImage !== filled {
                        item.selectedImage = filled
                    }
                }
                if #unavailable(iOS 26.0) {
                    let centered = UIEdgeInsets(top: 6, left: 0, bottom: -6, right: 0)
                    if item.imageInsets != centered {
                        item.imageInsets = centered
                    }
                }
            }
        }

        private func findTabBarController() -> UITabBarController? {
            if let direct = tabBarController { return direct }
            var current: UIViewController? = parent
            while let vc = current {
                if let tab = vc as? UITabBarController { return tab }
                if let tab = vc.children.compactMap({ $0 as? UITabBarController }).first { return tab }
                current = vc.parent
            }
            return nil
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
                                PluginIconTile(
                                    symbol: route.symbol,
                                    tint: Theme.tint(for: route),
                                    size: 22,
                                    assetName: route == .ai ? "OrbIcon" : nil
                                )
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
