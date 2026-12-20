import SwiftUI

/// Loads a plugin view for one place, draws it with `PluginViewRenderer`, and
/// sends events back through the kernel, reloading the checked tree after each
/// event and on kernel wakeups.
struct PluginViewHost: View {
    @Environment(AppModel.self) private var app
    let place: PluginPlace
    var embedded = false
    var reloadToken = 0

    @State private var state: PluginViewState?

    private struct ReloadKey: Hashable {
        let placeKey: String
        let generation: Int
        let reloadToken: Int
    }

    private var placeKey: String {
        switch place {
        case .page(let pageID): return "page:\(pageID)"
        case .sidebar(let pageID): return "sidebar:\(pageID)"
        case .settings(let sectionID): return "settings:\(sectionID)"
        case .inbox(let pluginID, let sectionID): return "inbox:\(pluginID):\(sectionID)"
        case .panel(let tabID): return "panel:\(tabID)"
        }
    }

    var body: some View {
        Group {
            switch state {
            case .none:
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: embedded ? nil : .infinity)
                    .padding(embedded ? 12 : 0)
            case .loaded(let root):
                PluginViewRenderer(
                    root: root,
                    onEvent: { event in
                        send(event)
                    },
                    loadRows: { nodeID, start, count in
                        await loadRows(nodeID: nodeID, start: start, count: count)
                    },
                    embedded: embedded
                )
            case .failed(let message):
                if embedded {
                    HStack(alignment: .top, spacing: 8) {
                        Image(systemName: "exclamationmark.triangle")
                            .foregroundStyle(Theme.tint(named: "orange"))
                        Text(message)
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                        Spacer(minLength: 0)
                    }
                    .padding(.vertical, 4)
                } else {
                    ContentUnavailableView(
                        "Can't show this plugin view",
                        systemImage: "puzzlepiece.extension",
                        description: Text(message)
                    )
                }
            }
        }
        .task(id: ReloadKey(placeKey: placeKey, generation: app.refreshGeneration, reloadToken: reloadToken)) {
            await reload()
        }
    }

    private func reload() async {
        let next = await app.pluginView(place: place)
        if case .failed = next, case .loaded = state {
            return
        }
        state = next
    }

    private func loadRows(nodeID: String, start: Int, count: Int) async -> PluginRowsResult {
        guard case .page(let pageID) = place else {
            return PluginRowsResult(rows: [], error: nil)
        }
        return await app.pluginRows(pageID: pageID, nodeID: nodeID, start: start, count: count)
    }

    private func send(_ event: PluginEvent) {
        Task { @MainActor in
            await app.sendPluginEvent(place: place, event: event)
            // The plugin draws again on its own worker. Give the answer a
            // brief window to land before showing the new tree.
            let before = state
            await reload()
            for _ in 0..<8 where state == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reload()
            }
        }
    }
}

/// A plugin's rail page.
struct PluginPageScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass
    @Environment(\.showsRootChrome) private var showsRootChrome
    let pageID: String

    @State private var sidebar: PluginViewState?
    @State private var showingSidebarSheet = false
    @State private var pageReloadToken = 0

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
    }

    private var title: String {
        app.pluginPages.first(where: { $0.pageID == pageID })?.title ?? "Plugin"
    }

    private var loadedSidebarRoot: PluginViewNode? {
        guard case .loaded(let root) = sidebar, !root.children.isEmpty else {
            return nil
        }
        return root
    }

    var body: some View {
        Group {
            if horizontalSizeClass == .regular, let root = loadedSidebarRoot {
                HStack(alignment: .top, spacing: 0) {
                    PluginViewRenderer(
                        root: root,
                        onEvent: { event in
                            sendSidebarEvent(event, dismissAfterSelection: false)
                        },
                        embedded: true
                    )
                    .frame(width: 280)
                    .padding(.horizontal, 8)
                    Divider()
                    PluginViewHost(place: .page(pageID: pageID), reloadToken: pageReloadToken)
                }
            } else {
                PluginViewHost(place: .page(pageID: pageID), reloadToken: pageReloadToken)
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            if (horizontalSizeClass != .regular && loadedSidebarRoot != nil) || showsRootChrome {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    if horizontalSizeClass != .regular, loadedSidebarRoot != nil {
                        Button {
                            showingSidebarSheet = true
                        } label: {
                            Image(systemName: "sidebar.left")
                        }
                        .accessibilityLabel("Sidebar")
                        .accessibilityIdentifier("plugin-sidebar-button")
                    }
                    if showsRootChrome {
                        SearchToolbarButton()
                    }
                }
            }
        }
        .sheet(isPresented: $showingSidebarSheet) {
            NavigationStack {
                Group {
                    if let root = loadedSidebarRoot {
                        PluginViewRenderer(
                            root: root,
                            onEvent: { event in
                                sendSidebarEvent(event, dismissAfterSelection: true)
                            },
                            embedded: false
                        )
                    } else {
                        ProgressView()
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                }
                .navigationTitle(title)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Done") { showingSidebarSheet = false }
                    }
                }
            }
            .presentationDetents([.medium, .large])
        }
        .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration)) {
            await reloadSidebar()
        }
    }

    private func reloadSidebar() async {
        let next = await app.pluginView(place: .sidebar(pageID: pageID))
        if case .failed = next, case .loaded = sidebar {
            return
        }
        sidebar = next
    }

    private func sendSidebarEvent(_ event: PluginEvent, dismissAfterSelection: Bool) {
        let shouldDismiss: Bool
        switch event {
        case .selected, .activated:
            shouldDismiss = dismissAfterSelection
        default:
            shouldDismiss = false
        }
        Task { @MainActor in
            let before = sidebar
            await app.sendPluginEvent(place: .sidebar(pageID: pageID), event: event)
            await reloadSidebar()
            pageReloadToken &+= 1
            for _ in 0..<8 where sidebar == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadSidebar()
                pageReloadToken &+= 1
            }
            if shouldDismiss {
                showingSidebarSheet = false
            }
        }
    }
}

/// A plugin's Settings section.
struct PluginSettingsScreen: View {
    @Environment(AppModel.self) private var app
    let sectionID: String

    private var title: String {
        app.pluginSettingsPages.first(where: { $0.sectionID == sectionID })?.title ?? "Plugin settings"
    }

    var body: some View {
        PluginViewHost(place: .settings(sectionID: sectionID))
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
    }
}
