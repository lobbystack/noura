import SwiftUI

/// Loads a plugin view for one place, draws it with `PluginViewRenderer`, and
/// sends events back through the kernel, reloading the checked tree after each
/// event and on kernel wakeups.
struct PluginViewHost: View {
    @Environment(AppModel.self) private var app
    let place: PluginPlace
    var embedded = false
    var reloadToken = 0
    var suppressTitle: String? = nil
    var hiddenNodeIDs: Set<String> = []
    var suppressCalendarHeader = false

    @State private var state: PluginViewState?

    private struct ReloadKey: Hashable {
        let placeKey: String
        let generation: Int
        let reloadToken: Int
    }

    private var pluginID: String {
        switch place {
        case .page(let pageID), .sidebar(let pageID):
            return app.pluginPages.first { $0.pageID == pageID }?.pluginID ?? ""
        case .inbox(let pluginID, _): return pluginID
        case .settings, .panel: return ""
        }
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
                    pluginID: pluginID,
                    onEvent: { event in
                        send(event)
                    },
                    loadRows: { nodeID, start, count in
                        await loadRows(nodeID: nodeID, start: start, count: count)
                    },
                    embedded: embedded,
                    suppressTitle: suppressTitle,
                    hiddenNodeIDs: hiddenNodeIDs,
                    suppressCalendarHeader: suppressCalendarHeader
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
                        L10n.tr("Can't show this plugin view"),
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
    @State private var pageReloadToken = 0
    @State private var width: CGFloat = 0

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
    }

    /// Whether the plugin's own sidebar fits beside its page.
    private var fitsSidebar: Bool {
        horizontalSizeClass == .regular && width >= 700
    }

    private var projects: [PluginViewNode] {
        guard pluginID == "projects",
              let list = loadedSidebarRoot?.children.first(where: { $0.id == "sidebar-projects" }) else { return [] }
        return list.children
    }

    private var shownProject: Binding<String> {
        Binding(
            get: {
                guard let list = loadedSidebarRoot?.children.first(where: { $0.id == "sidebar-projects" }),
                      case .list(_, _, let selected, _) = list.kind else { return "" }
                return selected ?? ""
            },
            set: { sendSidebarEvent(.selected(node: "sidebar-projects", item: $0)) }
        )
    }

    private var pageInfo: PluginPageInfo? {
        app.pluginPages.first(where: { $0.pageID == pageID })
    }

    private var title: String {
        pageInfo?.title ?? L10n.tr("Plugin")
    }

    private var pluginID: String? {
        pageInfo?.pluginID
    }

    private var loadedSidebarRoot: PluginViewNode? {
        guard case .loaded(let root) = sidebar, !root.children.isEmpty else {
            return nil
        }
        return root
    }

    /// Whether the list beside the page has the plugin's own New project.
    private var sideListOffersNew: Bool {
        fitsSidebar && loadedSidebarRoot?.children.contains { $0.id == "new-project" } == true
    }

    var body: some View {
        Group {
            if pluginID == "calendar" {
                CalendarPluginView(pageID: pageID, title: title)
            } else if fitsSidebar {
                regularBody
            } else if pluginID == "tasks" {
                TasksPluginHubView(pageID: pageID, title: title)
            } else {
                PluginViewHost(
                    place: .page(pageID: pageID),
                    reloadToken: pageReloadToken,
                    suppressTitle: title,
                    hiddenNodeIDs: pluginID == "projects" ? ["new-project"] : []
                )
                .navigationTitle(title)
                .navigationBarTitleDisplayMode(.large)
                .toolbar { rootToolbar }
                .toolbar { projectMenu }
                .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration)) {
                    if pluginID == "projects" { await reloadSidebar() }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background {
            GeometryReader { proxy in
                Color.clear.onChange(of: proxy.size.width, initial: true) { _, next in width = next }
            }
        }
        .onChange(of: app.pendingProjectID, initial: true) { _, _ in openPendingProject() }
    }

    /// Switches projects where the plugin's sidebar doesn't fit.
    @ToolbarContentBuilder
    private var projectMenu: some ToolbarContent {
        if projects.count > 1 {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    Picker(title, selection: shownProject) {
                        ForEach(projects) { project in
                            if case .item(let name, _, _, _, _, _, _, _) = project.kind { Text(name).tag(project.id) }
                        }
                    }
                } label: {
                    Image(systemName: "square.stack")
                }
                .accessibilityLabel(title)
                .accessibilityIdentifier("projects-menu")
            }
        }
    }

    private func openPendingProject() {
        guard pluginID == "projects", let id = app.pendingProjectID else { return }
        app.pendingProjectID = nil
        sendSidebarEvent(.selected(node: "sidebar-projects", item: id))
    }

    private var regularBody: some View {
        Group {
            if let root = loadedSidebarRoot {
                HStack(alignment: .top, spacing: 0) {
                    PluginViewRenderer(
                        root: root,
                        onEvent: { event in
                            sendSidebarEvent(event)
                        },
                        embedded: true
                    )
                    .frame(width: 280)
                    .padding(.horizontal, 8)
                    // The keyboard is for the page beside it.
                    .ignoresSafeArea(.keyboard, edges: .bottom)
                    Divider()
                    PluginViewHost(
                        place: .page(pageID: pageID),
                        reloadToken: pageReloadToken,
                        suppressTitle: title,
                        hiddenNodeIDs: pluginID == "projects" ? ["new-project"] : []
                    )
                }
            } else {
                PluginViewHost(
                    place: .page(pageID: pageID),
                    reloadToken: pageReloadToken,
                    suppressTitle: title,
                    hiddenNodeIDs: pluginID == "projects" ? ["new-project"] : []
                )
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.large)
        .toolbar { rootToolbar }
        .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration)) {
            await reloadSidebar()
        }
    }

    @ToolbarContentBuilder
    private var rootToolbar: some ToolbarContent {
        if showsRootChrome {
            ToolbarItem(placement: .topBarLeading) {
                WorkspaceMenuButton()
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                if pluginID == "projects", !sideListOffersNew {
                    Button {
                        app.showingQuickNewProject = true
                    } label: {
                        Image(systemName: "plus")
                    }
                    .accessibilityLabel(L10n.tr("New project"))
                    .accessibilityIdentifier("projects-new-button")
                }
                SearchToolbarButton()
            }
        }
    }

    private func reloadSidebar() async {
        let next = await app.pluginView(place: .sidebar(pageID: pageID))
        if case .failed = next, case .loaded = sidebar {
            return
        }
        sidebar = next
    }

    private func sendSidebarEvent(_ event: PluginEvent) {
        PluginFieldStore.sendPending()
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
        }
    }
}

// MARK: - Tasks (Apple Reminders-style compact navigation)

private struct TasksListRoute: Identifiable, Hashable {
    let listNodeID: String
    let itemID: String
    let title: String
    var initialTaskID: String? = nil

    var id: String { "\(listNodeID):\(itemID):\(initialTaskID ?? "")" }
}

private struct TasksSidebarItem: Identifiable {
    let listNodeID: String
    let itemID: String
    let title: String
    let countText: String?
    let color: String?

    var id: String { "\(listNodeID):\(itemID)" }
}

private struct TasksPluginHubView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome
    let pageID: String
    let title: String

    @State private var sidebar: PluginViewState?
    @State private var selectedRoute: TasksListRoute?
    @State private var showingNewList = false
    @State private var pageReloadToken = 0

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
    }

    private let gridColumns = [
        GridItem(.flexible(), spacing: 12),
        GridItem(.flexible(), spacing: 12)
    ]

    private var sidebarRoot: PluginViewNode? {
        guard case .loaded(let root) = sidebar else { return nil }
        return root
    }

    private var smartViews: [TasksSidebarItem] {
        items(inListNamed: "views")
    }

    private var projectItems: [TasksSidebarItem] {
        items(inListNamed: "projects")
    }

    private var customLists: [TasksSidebarItem] {
        items(inListNamed: "my-lists")
    }

    private var listProblem: String? {
        guard let root = sidebarRoot else { return nil }
        for child in root.children where child.id == "list-problem" {
            if case .text(let message) = child.kind, !message.isEmpty {
                return message
            }
        }
        return nil
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                if sidebar == nil {
                    ProgressView()
                        .frame(maxWidth: .infinity)
                        .padding(.top, 48)
                } else {
                    if !smartViews.isEmpty {
                        LazyVGrid(columns: gridColumns, spacing: 12) {
                            ForEach(smartViews) { item in
                                smartCard(item)
                            }
                        }
                    }

                    if !projectItems.isEmpty {
                        groupedSection(title: L10n.tr("Projects"), items: projectItems, fallbackTint: "indigo", symbol: "square.stack.3d.up")
                    }

                    myListsSection
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .padding(.bottom, 24)
        }
        .background(Theme.groupedBackground)
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
                ToolbarItem(placement: .topBarTrailing) {
                    SearchToolbarButton()
                }
            }
        }
        .navigationDestination(item: $selectedRoute) { route in
            TasksListDetailScreen(pageID: pageID, route: route, reloadToken: pageReloadToken)
        }
        .sheet(isPresented: $showingNewList) {
            NameEntrySheet(
                title: "New List",
                placeholder: "List name",
                confirmLabel: "Create",
                initialValue: ""
            ) { name in
                await createList(named: name)
            }
        }
        .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration)) {
            await reloadSidebar()
            consumePendingTask()
        }
        .onChange(of: app.pendingTaskID) { _, _ in
            consumePendingTask()
        }
    }

    private func consumePendingTask() {
        guard let taskID = app.pendingTaskID else { return }
        app.pendingTaskID = nil
        selectedRoute = TasksListRoute(
            listNodeID: "views",
            itemID: "view:all",
            title: L10n.tr("All"),
            initialTaskID: taskID
        )
    }

    private func smartCard(_ item: TasksSidebarItem) -> some View {
        let style = smartViewStyle(for: item.itemID)
        let countLabel: String? = item.itemID == "view:completed" ? nil : (item.countText ?? "0")

        return Button {
            open(item)
        } label: {
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .center) {
                    Image(systemName: style.symbol)
                        .font(.system(size: 20, weight: .medium))
                        .foregroundStyle(style.tint)
                        .frame(height: 28)

                    Spacer(minLength: 8)

                    if let countLabel {
                        Text(countLabel)
                            .font(.system(size: 24, weight: .bold, design: .rounded).monospacedDigit())
                            .foregroundStyle(.primary)
                    }
                }

                Text(item.title)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(Theme.cardBackground)
            )
            .contentShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("tasks-card-\(item.itemID)")
    }

    private var myListsSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline) {
                Text(L10n.tr("My lists"))
                    .font(.title3.bold())
                Spacer()
                Button {
                    showingNewList = true
                } label: {
                    Label(L10n.tr("New list"), systemImage: "plus")
                        .font(.subheadline.weight(.medium))
                }
                .accessibilityIdentifier("tasks-new-list-button")
            }
            .padding(.horizontal, 4)

            if let listProblem {
                Text(listProblem)
                    .font(.footnote)
                    .foregroundStyle(Theme.tint(named: "orange"))
                    .padding(.horizontal, 4)
            }

            if customLists.isEmpty {
                HStack {
                    Text(L10n.tr("No lists yet"))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                    Spacer()
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 14)
                .background(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(Theme.cardBackground)
                )
            } else {
                groupedRows(items: customLists, fallbackTint: "indigo", symbol: "list.bullet")
            }
        }
    }

    private func groupedSection(title: String, items: [TasksSidebarItem], fallbackTint: String, symbol: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.title3.bold())
                .padding(.horizontal, 4)
            groupedRows(items: items, fallbackTint: fallbackTint, symbol: symbol)
        }
    }

    private func groupedRows(items: [TasksSidebarItem], fallbackTint: String, symbol: String) -> some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                Button {
                    open(item)
                } label: {
                    HStack(spacing: 12) {
                        Image(systemName: symbol)
                            .font(.system(size: 17, weight: .medium))
                            .foregroundStyle(Theme.tint(named: item.color ?? fallbackTint))
                            .frame(width: 24)

                        Text(item.title)
                            .font(.body)
                            .foregroundStyle(.primary)
                            .lineLimit(1)

                        Spacer(minLength: 8)

                        if let count = item.countText {
                            Text(count)
                                .font(.subheadline.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }

                        Image(systemName: "chevron.right")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.tertiary)
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 11)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)

                if index < items.count - 1 {
                    Divider()
                        .padding(.leading, 50)
                }
            }
        }
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(Theme.cardBackground)
        )
    }

    private func smartViewStyle(for itemID: String) -> (symbol: String, tint: Color) {
        switch itemID {
        case "view:today":
            return ("calendar", Theme.brand)
        case "view:week":
            return ("calendar.badge.clock", Theme.tint(named: "orange"))
        case "view:all":
            return ("tray.fill", Color(uiColor: .secondaryLabel))
        case "view:completed":
            return ("checkmark", Theme.tint(named: "green"))
        default:
            return ("list.bullet", Theme.brand)
        }
    }

    private func items(inListNamed listID: String) -> [TasksSidebarItem] {
        guard let root = sidebarRoot else { return [] }
        guard let listNode = root.children.first(where: { $0.id == listID }) else { return [] }
        return listNode.children.compactMap { child in
            guard case .item(let label, let detail, _, _, let color, _, _, _) = child.kind else {
                return nil
            }
            return TasksSidebarItem(
                listNodeID: listID,
                itemID: child.id,
                title: label,
                countText: detail,
                color: color
            )
        }
    }

    private func open(_ item: TasksSidebarItem) {
        let route = TasksListRoute(listNodeID: item.listNodeID, itemID: item.itemID, title: item.title)
        selectedRoute = route
        Task { @MainActor in
            await app.sendPluginEvent(
                place: .sidebar(pageID: pageID),
                event: .selected(node: item.listNodeID, item: item.itemID)
            )
            pageReloadToken &+= 1
            for _ in 0..<8 {
                try? await Task.sleep(nanoseconds: 70_000_000)
                await reloadSidebar()
                pageReloadToken &+= 1
                if case .loaded(let root) = await app.pluginView(place: .page(pageID: pageID)),
                   let heading = root.children.first(where: { $0.id == "view" }),
                   case .heading(let text, _, _, _) = heading.kind,
                   text.caseInsensitiveCompare(item.title) == .orderedSame {
                    break
                }
            }
        }
    }

    private func createList(named name: String) async {
        await app.sendPluginEvent(place: .sidebar(pageID: pageID), event: .pressed(node: "new-list"))
        await app.sendPluginEvent(place: .sidebar(pageID: pageID), event: .named(node: "new-list-name", name: name))
        let before = sidebar
        await reloadSidebar()
        for _ in 0..<8 where sidebar == before {
            try? await Task.sleep(nanoseconds: 80_000_000)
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
}

private struct TasksListDetailScreen: View {
    @Environment(AppModel.self) private var app
    let pageID: String
    let route: TasksListRoute
    let reloadToken: Int

    @State private var pageState: PluginViewState?
    @State private var localReloadToken = 0
    @State private var showingTaskDetails = false
    @State private var showingFiltersSheet = false
    @State private var openedInitialTask = false

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
        let reloadToken: Int
    }

    private var pageRoot: PluginViewNode? {
        guard case .loaded(let root) = pageState else { return nil }
        return root
    }

    private var detailPaneNode: PluginViewNode? {
        guard let root = pageRoot,
              let panes = root.children.first(where: { $0.id == "panes" }),
              let detail = panes.children.first(where: { $0.id == "panes-second" }),
              !detail.children.isEmpty else {
            return nil
        }
        return detail
    }

    private var filtersNode: PluginViewNode? {
        pageRoot?.children.first(where: { $0.id == "filters" })
    }

    var body: some View {
        Group {
            switch pageState {
            case .none:
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            case .loaded(let root):
                PluginViewRenderer(
                    root: root,
                    onEvent: { event in
                        handleEvent(event)
                    },
                    suppressTitle: route.title,
                    hiddenNodeIDs: ["toggle-filters", "new-task", "panes-second", "filters"]
                )
            case .failed(let message):
                ContentUnavailableView(
                    L10n.tr("Can't show Tasks"),
                    systemImage: "checklist",
                    description: Text(message)
                )
            }
        }
        .navigationTitle(route.title)
        .navigationBarTitleDisplayMode(.inline)
        .hidesUniversalNewButton()
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    Task { @MainActor in
                        if filtersNode == nil {
                            await app.sendPluginEvent(place: .page(pageID: pageID), event: .pressed(node: "toggle-filters"))
                            await reloadPage()
                        }
                        showingFiltersSheet = true
                    }
                } label: {
                    Image(systemName: "line.3.horizontal.decrease")
                }
                .accessibilityLabel(L10n.tr("Filters"))
                .accessibilityIdentifier("tasks-filters-button")

                Button {
                    handleEvent(.pressed(node: "new-task"))
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel(L10n.tr("New task"))
            }
        }
        .sheet(isPresented: $showingTaskDetails) {
            if let detail = detailPaneNode {
                TaskDetailsSheet(
                    detailRoot: detail,
                    onEvent: { event in
                        handleEvent(event)
                    },
                    onClose: {
                        showingTaskDetails = false
                    }
                )
            }
        }
        .sheet(isPresented: $showingFiltersSheet) {
            NavigationStack {
                Group {
                    if let filters = filtersNode {
                        PluginViewRenderer(
                            root: filters,
                            onEvent: { event in
                                handleEvent(event)
                            }
                        )
                    } else {
                        ProgressView()
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                }
                .background(Color(uiColor: .systemGroupedBackground))
                .navigationTitle(L10n.tr("Filters"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button(role: .cancel) {
                            showingFiltersSheet = false
                        } label: {
                            Image(systemName: "xmark")
                                .font(.system(size: 14, weight: .semibold))
                                .foregroundStyle(.primary)
                        }
                        .accessibilityLabel(L10n.tr("Close"))
                    }
                }
            }
            .presentationDetents([.medium, .large])
            .presentationBackground(Color(uiColor: .systemGroupedBackground))
        }
        .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration, reloadToken: reloadToken + localReloadToken)) {
            await reloadPage()
        }
        .task(id: route.id) {
            await app.sendPluginEvent(
                place: .sidebar(pageID: pageID),
                event: .selected(node: route.listNodeID, item: route.itemID)
            )
            for _ in 0..<4 {
                try? await Task.sleep(nanoseconds: 70_000_000)
                localReloadToken &+= 1
            }
            if let initialTaskID = route.initialTaskID, !openedInitialTask {
                for _ in 0..<10 {
                    await reloadPage()
                    if let root = pageRoot,
                       let listNodeID = findTaskListNodeID(in: root) {
                        openedInitialTask = true
                        handleEvent(.selected(node: listNodeID, item: initialTaskID))
                        break
                    }
                    try? await Task.sleep(nanoseconds: 80_000_000)
                }
            }
        }
    }

    private func findTaskListNodeID(in node: PluginViewNode) -> String? {
        if node.id.hasPrefix("tasks-") {
            return node.id
        }
        for child in node.children {
            if let found = findTaskListNodeID(in: child) {
                return found
            }
        }
        return nil
    }

    private func handleEvent(_ event: PluginEvent) {
        let shouldOpenDetails: Bool
        if case .selected(let node, _) = event, node.hasPrefix("tasks-") {
            shouldOpenDetails = true
        } else {
            shouldOpenDetails = false
        }

        Task { @MainActor in
            let before = pageState
            await app.sendPluginEvent(place: .page(pageID: pageID), event: event)
            await reloadPage()
            for _ in 0..<8 where pageState == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadPage()
            }
            if shouldOpenDetails && detailPaneNode != nil {
                showingTaskDetails = true
            }
        }
    }

    private func reloadPage() async {
        let next = await app.pluginView(place: .page(pageID: pageID))
        if case .failed = next, case .loaded = pageState {
            return
        }
        pageState = next
    }
}

/// A plugin's Settings section.
struct PluginSettingsScreen: View {
    @Environment(AppModel.self) private var app
    let sectionID: String

    private var title: String {
        app.pluginSettingsPages.first(where: { $0.sectionID == sectionID })?.title ?? L10n.tr("Plugin settings")
    }

    var body: some View {
        PluginViewHost(place: .settings(sectionID: sectionID))
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
    }
}
