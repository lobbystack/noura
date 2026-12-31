import SwiftUI

/// The item of a plugin's sidebar list that its page shows, or the button that
/// starts a new one.
struct PluginThread: Hashable {
    let pluginID: String
    let list: String
    /// The item, or `nil` to press `newButton`.
    let item: String?
    var newButton: String? = nil

    static func chat(_ id: String?) -> PluginThread {
        PluginThread(pluginID: "chat", list: "chats", item: id, newButton: "new-chat")
    }

    static func orb(_ id: String) -> PluginThread {
        PluginThread(pluginID: "orbs", list: "orbs", item: id)
    }
}

/// Opens one conversation of a plugin: it picks the item in the plugin's
/// sidebar, as a click on the desktop does, and shows the page that answers.
struct PluginThreadScreen: View {
    @Environment(AppModel.self) private var app
    let thread: PluginThread
    /// The page's button that opens its side panel. The panel shows beside the
    /// conversation as on the desktop, or as a sheet where it would cover it.
    var panelButton: String? = nil
    /// Takes an event instead of the plugin, such as opening a run natively.
    var intercept: (PluginEvent) -> Bool = { _ in false }
    /// Set to open the side panel, or to close one beside the conversation. It
    /// goes back to false at once.
    var openPanel: Binding<Bool> = .constant(false)
    @Binding var title: String

    @State private var state: PluginViewState?
    /// Whether you asked for the panel. The plugin keeps it open from the
    /// start, which a sheet over the conversation must not follow.
    @State private var wantsPanel = false
    @State private var width: CGFloat = 0
    @State private var showingProviders = false

    /// The page can appear after the screen, while the plugin still starts.
    private struct OpenKey: Hashable {
        let thread: PluginThread
        let pageID: String?
    }

    private var pageID: String? {
        app.pluginPages.first { $0.pluginID == thread.pluginID }?.pageID
    }

    private var root: PluginViewNode? {
        if case .loaded(let root)? = state { return root }
        return nil
    }

    private var panel: PluginViewNode? {
        guard let last = root?.children.last, case .sidePanel = last.kind else { return nil }
        return last
    }

    /// The narrowest conversation that still reads well, that of an iPhone.
    private static let conversationWidth: CGFloat = 375

    private var panelWidth: CGFloat {
        guard case .sidePanel(_, let width)? = panel?.kind, width > 0 else { return 320 }
        return CGFloat(width)
    }

    private var fitsPanel: Bool { width >= Self.conversationWidth + panelWidth }

    var body: some View {
        HStack(spacing: 0) {
            conversation
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            if fitsPanel, let panel {
                Divider().ignoresSafeArea(edges: .bottom)
                PluginViewRenderer(root: panel, pluginID: thread.pluginID, onEvent: send)
                    .frame(width: panelWidth)
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .task(id: OpenKey(thread: thread, pageID: pageID)) { await open() }
        .task(id: app.refreshGeneration) { if state != nil { await reload() } }
        // A run writes its answer faster than the kernel wakes the app.
        .task(id: root?.isWorking ?? false) {
            while root?.isWorking == true, (try? await Task.sleep(nanoseconds: 250_000_000)) != nil {
                await reload()
            }
        }
        .onChange(of: openPanel.wrappedValue, initial: true) { _, opens in
            guard opens else { return }
            openPanel.wrappedValue = false
            if fitsPanel, panel != nil, let panelButton {
                send(.pressed(node: panelButton))
            } else {
                wantsPanel = true
                showPanel()
            }
        }
        .sheet(isPresented: $showingProviders) { AiProviderSheet() }
        .sheet(isPresented: Binding(
            get: { wantsPanel && !fitsPanel && panel != nil },
            set: { if !$0 { wantsPanel = false } }
        )) {
            if let panel {
                NavigationStack {
                    PluginViewRenderer(root: panel, pluginID: thread.pluginID, onEvent: send)
                        .navigationTitle(title)
                        .navigationBarTitleDisplayMode(.inline)
                        .toolbar {
                            ToolbarItem(placement: .confirmationAction) {
                                Button(L10n.tr("Done")) { wantsPanel = false }
                            }
                        }
                }
            }
        }
    }

    static func fallbackDisplayName(pluginID: String, title: String) -> String {
        if let route = PluginRoute(rawValue: pluginID) {
            return route.title
        }
        return title.isEmpty ? pluginID : title
    }

    static func resolveMissingPageState(
        pluginID: String,
        title: String,
        enabled: Bool,
        plugin: PluginInfo?
    ) -> PluginHostState {
        let name = fallbackDisplayName(pluginID: pluginID, title: title)
        let problem = plugin?.problem.flatMap { $0.isEmpty ? nil : $0 }
        if plugin?.failed == true {
            return .failed(problem ?? L10n.format("%@ isn't running.", name), canRetry: plugin?.canRetry ?? true)
        }
        if enabled {
            if let problem {
                return .failed(problem, canRetry: plugin?.canRetry ?? true)
            }
            return .loading
        }
        return .off
    }

    private var conversation: some View {
        Group {
            if pageID == nil {
                let info = app.pluginInfo(thread.pluginID)
                let enabled = app.isPluginEnabled(thread.pluginID)
                let name = Self.fallbackDisplayName(pluginID: thread.pluginID, title: title)
                switch Self.resolveMissingPageState(
                    pluginID: thread.pluginID,
                    title: title,
                    enabled: enabled,
                    plugin: info
                ) {
                case .loading:
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                case .failed(let problem, let canRetry):
                    if let route = PluginRoute(rawValue: thread.pluginID) {
                        PluginFailedView(route: route, problem: problem, canRetry: canRetry)
                    } else {
                        ContentUnavailableView {
                            Label(name, systemImage: "puzzlepiece.extension")
                        } description: {
                            if let problem, !problem.isEmpty {
                                Text(problem)
                            }
                        } actions: {
                            if canRetry {
                                Button(L10n.tr("Try again")) {
                                    Task { @MainActor in
                                        await app.restartPlugin(id: thread.pluginID)
                                    }
                                }
                                .primaryButton()
                            }
                        }
                    }
                default:
                    ContentUnavailableView(
                        L10n.format("%@ isn't running.", name),
                        systemImage: "puzzlepiece.extension"
                    )
                }
            } else {
                switch state {
                case .none:
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                case .loaded(let root):
                    PluginViewRenderer(
                        root: root,
                        pluginID: thread.pluginID,
                        onEvent: send,
                        hiddenNodeIDs: Set([panelButton, "chat-chatgpt", "orb-chatgpt"].compactMap { $0 })
                    )
                case .failed(let message):
                    ContentUnavailableView(
                        L10n.tr("Can't show this plugin view"),
                        systemImage: "puzzlepiece.extension",
                        description: Text(message)
                    )
                }
            }
        }
    }

    private func open() async {
        guard let pageID else { return }
        let sidebar = PluginPlace.sidebar(pageID: pageID)
        if let item = thread.item {
            await app.sendPluginEvent(place: sidebar, event: .selected(node: thread.list, item: item))
        } else if let button = thread.newButton {
            await app.sendPluginEvent(place: sidebar, event: .pressed(node: button))
        }
        // The plugin draws on its own thread. Wait until it shows this item, so
        // another conversation never flashes by.
        for _ in 0..<40 {
            if case .loaded(let root) = await app.pluginView(place: sidebar), selected(in: root) { break }
            if (try? await Task.sleep(nanoseconds: 50_000_000)) == nil { return }
        }
        await reload()
        showPanel()
    }

    private func selected(in sidebar: PluginViewNode) -> Bool {
        guard let list = sidebar.children.first(where: { $0.id == thread.list }),
              case .list(_, _, let selected, _) = list.kind else { return false }
        return selected == (thread.item ?? "new-chat-draft")
    }

    private func reload() async {
        guard let pageID else { return }
        let next = await app.pluginView(place: .page(pageID: pageID))
        if case .failed = next, case .loaded = state { return }
        guard next != state else { return }
        state = next
        if case .conversation(let label)? = root?.conversation?.kind { title = label }
    }

    /// Opens the panel you asked for, once the page shows whether the plugin
    /// has it open already.
    private func showPanel() {
        guard wantsPanel, root != nil else { return }
        if panel == nil, let panelButton { send(.pressed(node: panelButton)) }
        if fitsPanel { wantsPanel = false }
    }

    private func send(_ event: PluginEvent) {
        guard let pageID, !intercept(event) else { return }
        Task { @MainActor in
            let before = state
            await app.sendPluginEvent(place: .page(pageID: pageID), event: event)
            await reload()
            for _ in 0..<12 {
                // Connect and Change key open settings on a computer.
                if await app.takeProviderRequest() {
                    showingProviders = true
                    return
                }
                guard state == before else { return }
                try? await Task.sleep(nanoseconds: 60_000_000)
                await reload()
            }
        }
    }
}

/// The menu a plugin gives an item of its sidebar list, for a long press on
/// the app's own row for it. A menu item that opens a name field asks for the
/// name in a sheet.
struct PluginItemMenu: ViewModifier {
    @Environment(AppModel.self) private var app
    let thread: PluginThread

    @State private var items: [PluginViewNode] = []
    @State private var naming: Naming?

    private struct Naming: Identifiable {
        let id: String
        let label: String
        let value: String
    }

    private var place: PluginPlace? {
        app.pluginPages.first { $0.pluginID == thread.pluginID }.map { .sidebar(pageID: $0.pageID) }
    }

    func body(content: Content) -> some View {
        content
            .contextMenu {
                ForEach(items) { item in
                    PluginMenuItemView(node: item) { event in choose(event) }
                }
            }
            .task(id: app.refreshGeneration) { await reload() }
            .sheet(item: $naming) { naming in
                NameEntrySheet(title: naming.label, placeholder: naming.label, confirmLabel: "Save", initialValue: naming.value) { name in
                    guard let place else { return }
                    await app.sendPluginEvent(place: place, event: .named(node: naming.id, name: name, over: naming.value))
                }
            }
    }

    private func item() async -> PluginViewNode? {
        guard let place, case .loaded(let root) = await app.pluginView(place: place) else { return nil }
        return root.children.first { $0.id == thread.list }?.children.first { $0.id == thread.item }
    }

    private func reload() async {
        let menu = await item()?.children.first { if case .menu = $0.kind { return true } else { return false } }
        // The page beside a list opens settings on a computer. Here the
        // conversation has a button for them.
        items = (menu?.children ?? []).filter { !$0.id.hasPrefix("orb-menu-settings:") }
    }

    private func choose(_ event: PluginEvent) {
        guard let place else { return }
        Task { @MainActor in
            await app.sendPluginEvent(place: place, event: event)
            guard case .chosen(let node) = event, node.contains("rename:") else { return }
            for _ in 0..<20 {
                for child in await item()?.children ?? [] {
                    if case .nameField(let label, let value) = child.kind {
                        naming = Naming(id: child.id, label: label, value: value)
                        return
                    }
                }
                try? await Task.sleep(nanoseconds: 50_000_000)
            }
        }
    }
}
