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
    @State private var pageReloadToken = 0

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
    }

    private var pageInfo: PluginPageInfo? {
        app.pluginPages.first(where: { $0.pageID == pageID })
    }

    private var title: String {
        pageInfo?.title ?? "Plugin"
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

    var body: some View {
        Group {
            if horizontalSizeClass == .regular {
                regularBody
            } else if pluginID == "tasks" {
                TasksPluginHubView(pageID: pageID, title: title)
            } else if pluginID == "calendar" {
                CalendarPluginView(pageID: pageID, title: title)
            } else {
                PluginViewHost(
                    place: .page(pageID: pageID),
                    reloadToken: pageReloadToken,
                    suppressTitle: title
                )
                .navigationTitle(title)
                .navigationBarTitleDisplayMode(.large)
                .toolbar { rootToolbar }
            }
        }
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
                    Divider()
                    PluginViewHost(
                        place: .page(pageID: pageID),
                        reloadToken: pageReloadToken,
                        suppressTitle: title
                    )
                }
            } else {
                PluginViewHost(
                    place: .page(pageID: pageID),
                    reloadToken: pageReloadToken,
                    suppressTitle: title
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
            ToolbarItem(placement: .topBarTrailing) {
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

    var id: String { "\(listNodeID):\(itemID)" }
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
                        groupedSection(title: "Projects", items: projectItems, fallbackTint: "indigo", symbol: "square.stack.3d.up")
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
        }
    }

    private func smartCard(_ item: TasksSidebarItem) -> some View {
        let style = smartViewStyle(for: item.itemID)
        let countLabel: String? = item.itemID == "view:completed" ? nil : (item.countText ?? "0")

        return Button {
            open(item)
        } label: {
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .center) {
                    ZStack {
                        Circle()
                            .fill(style.tint)
                        Image(systemName: style.symbol)
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(.white)
                    }
                    .frame(width: 32, height: 32)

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
                Text("My lists")
                    .font(.title3.bold())
                Spacer()
                Button {
                    showingNewList = true
                } label: {
                    Label("New list", systemImage: "plus")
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
                    Text("No lists yet")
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
                        ZStack {
                            Circle()
                                .fill(Theme.tint(named: item.color ?? fallbackTint))
                            Image(systemName: symbol)
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(.white)
                        }
                        .frame(width: 30, height: 30)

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
                        .padding(.leading, 56)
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

    @State private var localReloadToken = 0

    var body: some View {
        PluginViewHost(
            place: .page(pageID: pageID),
            reloadToken: reloadToken + localReloadToken,
            suppressTitle: route.title
        )
        .navigationTitle(route.title)
        .navigationBarTitleDisplayMode(.inline)
        .hidesUniversalNewButton()
        .task(id: route.id) {
            await app.sendPluginEvent(
                place: .sidebar(pageID: pageID),
                event: .selected(node: route.listNodeID, item: route.itemID)
            )
            for _ in 0..<4 {
                try? await Task.sleep(nanoseconds: 70_000_000)
                localReloadToken &+= 1
            }
        }
    }
}

// MARK: - Calendar (inline controls, no drawer)

private struct CalendarFilterItem: Identifiable {
    let listNodeID: String
    let itemID: String
    let title: String
    let checked: Bool
    let color: String?

    var id: String { "\(listNodeID):\(itemID)" }
}

private struct CalendarPluginView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome
    let pageID: String
    let title: String

    @State private var pageState: PluginViewState?
    @State private var sidebarState: PluginViewState?

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
    }

    private var pageRoot: PluginViewNode? {
        guard case .loaded(let root) = pageState else { return nil }
        return root
    }

    private var periodHeadingNode: PluginViewNode? {
        pageRoot?.children.first(where: { $0.id == "title" })
    }

    private var periodLabel: String {
        guard let node = periodHeadingNode,
              case .heading(let text, _, let detail, _) = node.kind else {
            return ""
        }
        return [text, detail].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " ")
    }

    private var modeChoiceNode: (id: String, options: [PluginChoiceView], selected: String)? {
        guard let heading = periodHeadingNode else { return nil }
        for child in heading.children where child.id == "mode" {
            if case .input(_, let value, let choices) = child.kind, !choices.isEmpty {
                return (child.id, choices, value.choice ?? choices[0].id)
            }
        }
        return nil
    }

    private var calendarFilters: [CalendarFilterItem] {
        guard case .loaded(let root) = sidebarState else { return [] }
        var items: [CalendarFilterItem] = []
        for listID in ["calendars", "other-calendars"] {
            guard let listNode = root.children.first(where: { $0.id == listID }) else { continue }
            for child in listNode.children {
                if case .item(let label, _, let checked, _, let color, _, _, _) = child.kind {
                    items.append(CalendarFilterItem(
                        listNodeID: listID,
                        itemID: child.id,
                        title: label,
                        checked: checked ?? true,
                        color: color
                    ))
                }
            }
        }
        return items
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let root = pageRoot {
                    inlineControls

                    PluginViewRenderer(
                        root: root,
                        onEvent: { event in
                            sendPageEvent(event)
                        },
                        loadRows: { nodeID, start, count in
                            await app.pluginRows(pageID: pageID, nodeID: nodeID, start: start, count: count)
                        },
                        embedded: true,
                        suppressTitle: title,
                        hiddenNodeIDs: ["title"],
                        suppressCalendarHeader: true
                    )
                } else if case .failed(let message) = pageState {
                    ContentUnavailableView(
                        "Can't show Calendar",
                        systemImage: "calendar",
                        description: Text(message)
                    )
                    .padding(.top, 32)
                } else {
                    ProgressView()
                        .frame(maxWidth: .infinity)
                        .padding(.top, 48)
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 4)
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
        .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration)) {
            await reloadAll()
        }
    }

    private var inlineControls: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let mode = modeChoiceNode {
                Picker("View", selection: Binding(
                    get: { mode.selected },
                    set: { newValue in
                        sendPageEvent(.changed(node: mode.id, value: .choice(newValue)))
                    }
                )) {
                    ForEach(mode.options) { option in
                        Text(option.label).tag(option.id)
                    }
                }
                .pickerStyle(.segmented)
                .accessibilityIdentifier("calendar-mode-picker")
            }

            HStack(spacing: 8) {
                if !periodLabel.isEmpty {
                    Text(periodLabel)
                        .font(.title3.bold())
                        .lineLimit(1)
                }

                Spacer(minLength: 8)

                if !calendarFilters.isEmpty {
                    Menu {
                        ForEach(calendarFilters) { filter in
                            Button {
                                sendSidebarEvent(.checked(
                                    node: filter.listNodeID,
                                    item: filter.itemID,
                                    checked: !filter.checked
                                ))
                            } label: {
                                if filter.checked {
                                    Label(filter.title, systemImage: "checkmark")
                                } else {
                                    Text(filter.title)
                                }
                            }
                        }
                    } label: {
                        Image(systemName: "line.3.horizontal.decrease.circle")
                            .font(.system(size: 19, weight: .regular))
                    }
                    .accessibilityLabel("Calendars")
                }

                HStack(spacing: 4) {
                    Button {
                        sendPageEvent(.pressed(node: "previous"))
                    } label: {
                        Image(systemName: "chevron.left")
                            .font(.footnote.weight(.semibold))
                            .frame(width: 28, height: 28)
                    }
                    .accessibilityLabel("Previous")

                    Button("Today") {
                        sendPageEvent(.pressed(node: "today"))
                    }
                    .font(.subheadline.weight(.medium))

                    Button {
                        sendPageEvent(.pressed(node: "next"))
                    } label: {
                        Image(systemName: "chevron.right")
                            .font(.footnote.weight(.semibold))
                            .frame(width: 28, height: 28)
                    }
                    .accessibilityLabel("Next")
                }
                .buttonStyle(.borderless)

                Button {
                    sendPageEvent(.pressed(node: "new-event"))
                } label: {
                    Image(systemName: "plus.circle.fill")
                        .font(.system(size: 22, weight: .regular))
                }
                .accessibilityLabel("New event")
            }
        }
    }

    private func reloadAll() async {
        let nextPage = await app.pluginView(place: .page(pageID: pageID))
        if !(nextPage.isFailed && pageState?.isLoaded == true) {
            pageState = nextPage
        }
        let nextSidebar = await app.pluginView(place: .sidebar(pageID: pageID))
        if !(nextSidebar.isFailed && sidebarState?.isLoaded == true) {
            sidebarState = nextSidebar
        }
    }

    private func sendPageEvent(_ event: PluginEvent) {
        Task { @MainActor in
            let before = pageState
            await app.sendPluginEvent(place: .page(pageID: pageID), event: event)
            await reloadAll()
            for _ in 0..<8 where pageState == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadAll()
            }
        }
    }

    private func sendSidebarEvent(_ event: PluginEvent) {
        Task { @MainActor in
            let before = sidebarState
            await app.sendPluginEvent(place: .sidebar(pageID: pageID), event: event)
            await reloadAll()
            for _ in 0..<8 where sidebarState == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadAll()
            }
        }
    }
}

private extension PluginViewState {
    var isLoaded: Bool {
        if case .loaded = self { return true }
        return false
    }

    var isFailed: Bool {
        if case .failed = self { return true }
        return false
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
