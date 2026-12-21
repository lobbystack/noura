import SwiftUI

struct SearchView: View {
    var isSheet = false

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var router = FileStackRouter()
    @State private var query = ""
    @State private var filter: SearchFilter = .all
    @State private var items: [SearchResult] = []
    @State private var isLoading = false
    @State private var searchTask: Task<Void, Never>?
    @FocusState private var isFocused: Bool

    private var chatEnabled: Bool {
        app.isPluginEnabled("chat")
    }

    private var availableFilters: [SearchFilter] {
        SearchFilter.allCases.filter { candidate in
            guard let pluginID = candidate.requiredPluginID else { return true }
            return app.isPluginEnabled(pluginID)
        }
    }

    private var trimmedQuery: String {
        query.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var workspaceName: String {
        let trimmed = app.currentWorkspace?.name.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return trimmed.isEmpty ? "Noura" : trimmed
    }

    private var placeholderText: String {
        chatEnabled ? "Search or ask…" : "Search…"
    }

    private var groupedRecents: [ChronologicalSection] {
        Self.groupByDate(items)
    }

    var body: some View {
        @Bindable var router = router
        NavigationStack(path: $router.path) {
            content
                .background(Color(uiColor: .systemBackground))
                .toolbar(.hidden, for: .navigationBar)
                .safeAreaInset(edge: .bottom, spacing: 0) {
                    bottomSearchBar
                }
                .appDestinations()
        }
        .environment(router)
        .onChange(of: query) { _, newValue in
            scheduleLoad(query: newValue, filter: filter)
        }
        .onChange(of: filter) { _, newFilter in
            scheduleLoad(query: query, filter: newFilter, immediate: true)
        }
        .onChange(of: router.path) { _, newPath in
            if !newPath.isEmpty {
                isFocused = false
            }
        }
        .onAppear {
            consumePendingSearch()
            scheduleLoad(query: query, filter: filter, immediate: true)
            if isSheet && router.path.isEmpty {
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 120_000_000)
                    isFocused = true
                }
            }
        }
        .onChange(of: app.pendingSearchQuery) { _, _ in
            consumePendingSearch()
        }
    }

    private func consumePendingSearch() {
        guard let pending = app.pendingSearchQuery else { return }
        app.pendingSearchQuery = nil
        query = pending
    }

    @ViewBuilder
    private var content: some View {
        List {
            if chatEnabled {
                askAIRow
                    .listRowBackground(Color(uiColor: .systemBackground))
                    .listRowInsets(EdgeInsets(top: 12, leading: 20, bottom: 12, trailing: 20))
                    .listRowSeparator(.hidden)
            }

            if trimmedQuery.isEmpty {
                if items.isEmpty && !isLoading {
                    emptyState(
                        title: filter == .all ? "No recent items" : "No recent \(filter.label.lowercased())",
                        description: "Notes, tasks, and more appear here as you work."
                    )
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)
                } else {
                    ForEach(groupedRecents) { section in
                        Section {
                            ForEach(section.items) { item in
                                searchRow(item)
                            }
                        } header: {
                            Text(section.title)
                                .font(.subheadline.weight(.medium))
                                .foregroundStyle(.secondary)
                                .textCase(nil)
                                .padding(.horizontal, 4)
                        }
                    }
                }
            } else if items.isEmpty && !isLoading {
                ContentUnavailableView.search(text: trimmedQuery)
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)
                    .padding(.top, 48)
            } else {
                ForEach(items) { item in
                    searchRow(item)
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Color(uiColor: .systemBackground))
        .scrollDismissesKeyboard(.interactively)
        .contentMargins(.top, isSheet ? 10 : 4, for: .scrollContent)
    }

    private var askAIRow: some View {
        Button {
            let prompt = trimmedQuery
            isFocused = false
            if isSheet {
                dismiss()
            }
            app.askAIFromSearch(prompt: prompt)
        } label: {
            HStack(spacing: 14) {
                ZStack {
                    Circle()
                        .fill(Color(uiColor: .secondarySystemFill))
                    Image(systemName: "bubble.left")
                        .font(.system(size: 16, weight: .medium))
                        .foregroundStyle(.primary)
                }
                .frame(width: 34, height: 34)
                .accessibilityHidden(true)

                Text(
                    trimmedQuery.isEmpty
                        ? "Ask AI in \(workspaceName)"
                        : "Ask AI “\(trimmedQuery)”"
                )
                .font(.system(size: 17, weight: .medium))
                .foregroundStyle(.primary)
                .lineLimit(2)

                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("search-ask-ai-row")
    }

    private func searchRow(_ item: SearchResult) -> some View {
        Button {
            isFocused = false
            if isSheet {
                dismiss()
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 60_000_000)
                    app.openSearchItem(item)
                }
            } else {
                app.openSearchItem(item)
            }
        } label: {
            SearchRowContent(item: item, query: trimmedQuery)
        }
        .buttonStyle(.plain)
        .listRowBackground(Color(uiColor: .systemBackground))
        .listRowInsets(EdgeInsets(top: 10, leading: 20, bottom: 10, trailing: 20))
        .listRowSeparatorTint(Color(uiColor: .separator).opacity(0.35))
        .alignmentGuide(.listRowSeparatorLeading) { _ in 58 }
        .accessibilityIdentifier("search-result-\(item.id)")
    }

    private func emptyState(title: String, description: String) -> some View {
        ContentUnavailableView {
            Label(title, systemImage: "magnifyingglass")
        } description: {
            Text(description)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 56)
    }

    private var bottomSearchBar: some View {
        HStack(spacing: 10) {
            searchCapsule
            if isSheet {
                dismissButton
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 8)
        .padding(.bottom, 10)
        .background(
            LinearGradient(
                colors: [
                    Color(uiColor: .systemBackground).opacity(0.0),
                    Color(uiColor: .systemBackground).opacity(0.92),
                    Color(uiColor: .systemBackground)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea(edges: .bottom)
        )
    }

    @ViewBuilder
    private var searchCapsule: some View {
        let inner = HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)

            TextField(placeholderText, text: $query)
                .font(.body)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.search)
                .focused($isFocused)
                .accessibilityIdentifier("search-field")

            if !query.isEmpty {
                Button {
                    query = ""
                    isFocused = true
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .font(.system(size: 16))
                        .foregroundStyle(.tertiary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Clear search")
            }

            Menu {
                ForEach(availableFilters) { candidate in
                    Button {
                        filter = candidate
                    } label: {
                        if filter == candidate {
                            Label(candidate.label, systemImage: "checkmark")
                        } else {
                            Label(candidate.label, systemImage: candidate.symbol)
                        }
                    }
                }
            } label: {
                Image(systemName: "line.3.horizontal.decrease")
                    .font(.system(size: 15, weight: filter == .all ? .medium : .semibold))
                    .foregroundStyle(filter == .all ? Color.secondary : Theme.brand)
                    .frame(width: 28, height: 28)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel(filter == .all ? "Filter" : "Filter, \(filter.label)")
            .accessibilityIdentifier("search-filter-menu")
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        .frame(height: 46)

        if #available(iOS 26.0, *) {
            inner
                .glassEffect(.regular.interactive(), in: .capsule)
        } else {
            inner
                .background(
                    Capsule()
                        .fill(Color(uiColor: .secondarySystemBackground))
                )
                .overlay(
                    Capsule()
                        .stroke(Color(uiColor: .separator).opacity(0.28), lineWidth: 0.75)
                )
        }
    }

    @ViewBuilder
    private var dismissButton: some View {
        let icon = Image(systemName: "xmark")
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(.primary)
            .frame(width: 46, height: 46)
            .contentShape(Circle())

        Button {
            isFocused = false
            dismiss()
        } label: {
            if #available(iOS 26.0, *) {
                icon.glassEffect(.regular.interactive(), in: .circle)
            } else {
                icon
                    .background(Circle().fill(Color(uiColor: .secondarySystemBackground)))
                    .overlay(Circle().stroke(Color(uiColor: .separator).opacity(0.28), lineWidth: 0.75))
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Close")
        .accessibilityIdentifier("search-dismiss-button")
    }

    private func scheduleLoad(query: String, filter: SearchFilter, immediate: Bool = false) {
        searchTask?.cancel()
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        isLoading = true
        searchTask = Task { @MainActor in
            if !immediate {
                try? await Task.sleep(nanoseconds: 130_000_000)
                guard !Task.isCancelled else { return }
            }
            let loaded: [SearchResult]
            if trimmed.isEmpty {
                loaded = await app.searchRecents(kind: filter, limit: 60)
            } else {
                loaded = await app.searchUnified(query: trimmed, kind: filter, limit: 60)
            }
            guard !Task.isCancelled else { return }
            items = loaded
            isLoading = false
        }
    }

    private struct ChronologicalSection: Identifiable {
        let id: String
        let title: String
        let items: [SearchResult]
    }

    private static func groupByDate(_ items: [SearchResult]) -> [ChronologicalSection] {
        let calendar = Calendar.current
        let now = Date()
        let monthFormatter = DateFormatter()
        monthFormatter.dateFormat = "MMMM yyyy"

        var buckets: [String: (title: String, sortDate: Date, items: [SearchResult])] = [:]

        for item in items {
            let date = item.updatedAt
            let key: String
            let title: String
            let sortDate: Date

            if let date {
                if calendar.isDateInToday(date) {
                    key = "0-today"
                    title = "Today"
                    sortDate = .distantFuture
                } else if calendar.isDateInYesterday(date) {
                    key = "1-yesterday"
                    title = "Yesterday"
                    sortDate = calendar.startOfDay(for: date)
                } else if let weekAgo = calendar.date(byAdding: .day, value: -7, to: calendar.startOfDay(for: now)),
                          date >= weekAgo {
                    key = "2-past7"
                    title = "Past 7 days"
                    sortDate = weekAgo
                } else {
                    let comps = calendar.dateComponents([.year, .month], from: date)
                    let startOfMonth = calendar.date(from: comps) ?? date
                    key = String(format: "3-%04d-%02d", comps.year ?? 0, comps.month ?? 0)
                    title = monthFormatter.string(from: startOfMonth)
                    sortDate = startOfMonth
                }
            } else {
                key = "4-older"
                title = "Earlier"
                sortDate = .distantPast
            }

            if var existing = buckets[key] {
                existing.items.append(item)
                buckets[key] = existing
            } else {
                buckets[key] = (title: title, sortDate: sortDate, items: [item])
            }
        }

        return buckets
            .sorted { lhs, rhs in
                if lhs.value.sortDate != rhs.value.sortDate {
                    return lhs.value.sortDate > rhs.value.sortDate
                }
                return lhs.key < rhs.key
            }
            .map { ChronologicalSection(id: $0.key, title: $0.value.title, items: $0.value.items) }
    }
}

private struct SearchRowContent: View {
    let item: SearchResult
    let query: String

    private static let orbPalette: [Color] = [
        Color(red: 0.42, green: 0.41, blue: 0.86),
        Color(red: 0.23, green: 0.62, blue: 0.56),
        Color(red: 0.86, green: 0.37, blue: 0.39),
        Color(red: 0.85, green: 0.56, blue: 0.24),
        Color(red: 0.36, green: 0.54, blue: 0.84),
        Color(red: 0.62, green: 0.44, blue: 0.78),
        Color(red: 0.46, green: 0.52, blue: 0.58)
    ]

    private var subtitle: String {
        switch item.kind {
        case .note, .folder, .attachment:
            return "in \(item.detail.isEmpty ? "Workspace" : item.detail)"
        case .task:
            return item.detail.isEmpty ? "in Tasks" : "in Tasks · \(item.detail)"
        case .event:
            return item.detail.isEmpty ? "in Calendar" : "in Calendar · \(item.detail)"
        case .project:
            return item.detail.isEmpty ? "in Projects" : "in Projects · \(item.detail)"
        case .chat:
            return "in Chats"
        case .orb:
            return item.detail.isEmpty ? "in Orbs" : "in Orbs · \(item.detail)"
        }
    }

    private var orbTint: Color {
        if let color = item.color, !color.isEmpty {
            return Theme.tint(named: color)
        }
        let hash = (item.objectID ?? item.id).unicodeScalars.reduce(0) { ($0 &* 31) &+ Int($1.value) }
        return Self.orbPalette[abs(hash) % Self.orbPalette.count]
    }

    var body: some View {
        HStack(alignment: .center, spacing: 14) {
            icon
                .frame(width: 24, height: 24)
                .accessibilityHidden(true)

            VStack(alignment: .leading, spacing: 2) {
                Text(item.title)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(.primary)
                    .lineLimit(1)

                if let snippet = item.snippet, !snippet.isEmpty, !query.isEmpty {
                    Text(highlighted(snippet))
                        .font(.system(size: 13))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }

                Text(subtitle)
                    .font(.system(size: 13))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
    }

    @ViewBuilder
    private var icon: some View {
        switch item.kind {
        case .orb:
            Image("OrbIconFilled")
                .renderingMode(.template)
                .resizable()
                .scaledToFit()
                .frame(width: 26, height: 26)
                .foregroundStyle(orbTint)
        case .note:
            Image(systemName: "doc.text")
                .font(.system(size: 19, weight: .regular))
                .foregroundStyle(.secondary)
        case .folder:
            Image(systemName: "folder")
                .font(.system(size: 19, weight: .regular))
                .foregroundStyle(.secondary)
        case .attachment:
            Image(systemName: "paperclip")
                .font(.system(size: 18, weight: .regular))
                .foregroundStyle(.secondary)
        case .task:
            Image(systemName: "checkmark.circle")
                .font(.system(size: 20, weight: .regular))
                .foregroundStyle(.secondary)
        case .event:
            Image(systemName: "calendar")
                .font(.system(size: 19, weight: .regular))
                .foregroundStyle(.secondary)
        case .project:
            Image(systemName: "square.stack.3d.up")
                .font(.system(size: 18, weight: .regular))
                .foregroundStyle(.secondary)
        case .chat:
            Image(systemName: "bubble.left")
                .font(.system(size: 19, weight: .regular))
                .foregroundStyle(.secondary)
        }
    }

    private func highlighted(_ snippet: String) -> AttributedString {
        var attributed = AttributedString(snippet)
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !term.isEmpty else { return attributed }
        var searchStart = attributed.startIndex
        while searchStart < attributed.endIndex,
              let range = attributed[searchStart...].range(of: term, options: [.caseInsensitive, .diacriticInsensitive]) {
            attributed[range].font = .system(size: 13, weight: .semibold)
            attributed[range].foregroundColor = .primary
            searchStart = range.upperBound
        }
        return attributed
    }
}
