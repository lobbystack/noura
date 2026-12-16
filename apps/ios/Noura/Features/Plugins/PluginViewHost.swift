import SwiftUI

/// Loads a plugin view for one place, draws it with `PluginViewRenderer`, and
/// sends events back through the kernel, reloading the checked tree after each
/// event and on kernel wakeups.
struct PluginViewHost: View {
    @Environment(AppModel.self) private var app
    let place: PluginPlace
    var embedded = false

    @State private var state: PluginViewState?

    private struct ReloadKey: Hashable {
        let placeKey: String
        let generation: Int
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
        .task(id: ReloadKey(placeKey: placeKey, generation: app.refreshGeneration)) {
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
    let pageID: String

    @State private var sidebar: PluginViewState?

    private var title: String {
        app.pluginPages.first(where: { $0.pageID == pageID })?.title ?? "Plugin"
    }

    var body: some View {
        Group {
            if horizontalSizeClass == .regular, case .loaded(let root) = sidebar {
                HStack(alignment: .top, spacing: 0) {
                    PluginViewRenderer(
                        root: root,
                        onEvent: { event in
                            Task { @MainActor in
                                await app.sendPluginEvent(place: .sidebar(pageID: pageID), event: event)
                                sidebar = await app.pluginView(place: .sidebar(pageID: pageID))
                            }
                        },
                        embedded: true
                    )
                    .frame(width: 280)
                    .padding(.horizontal, 8)
                    Divider()
                    PluginViewHost(place: .page(pageID: pageID))
                }
            } else {
                PluginViewHost(place: .page(pageID: pageID))
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .task(id: horizontalSizeClass == .regular) {
            guard horizontalSizeClass == .regular else { return }
            sidebar = await app.pluginView(place: .sidebar(pageID: pageID))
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

/// A plugin's Inbox section drawn inside the Inbox list.
struct PluginInboxSectionCard: View {
    let section: PluginInboxSectionView

    var body: some View {
        PluginViewHost(place: .inbox(pluginID: section.pluginID, sectionID: section.sectionID), embedded: true)
    }
}
