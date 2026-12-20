import SwiftUI

struct SearchView: View {
    var isSheet = false

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var router = FileStackRouter()
    @State private var query = ""
    @State private var groups: [SearchGroup] = []
    @State private var searchTask: Task<Void, Never>?
    @FocusState private var isFocused: Bool

    var body: some View {
        @Bindable var router = router
        NavigationStack(path: $router.path) {
            VStack(spacing: 0) {
                searchField
                    .padding(.horizontal, 16)
                    .padding(.top, isSheet ? 8 : 0)
                    .padding(.bottom, 10)
                Divider()
                content
            }
            .background(Theme.groupedBackground)
            .navigationTitle("Search")
            .navigationBarTitleDisplayMode(isSheet ? .inline : .large)
            .toolbar {
                if isSheet {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Done") { dismiss() }
                    }
                }
            }
            .appDestinations()
        }
        .environment(router)
        .onChange(of: query) { _, newValue in
            scheduleSearch(newValue)
        }
        .onChange(of: router.path) { _, newPath in
            // Leaving for a result drops focus so the keyboard stays closed
            // when the note or folder is popped back to the results list.
            if !newPath.isEmpty {
                isFocused = false
            }
        }
        .onAppear {
            consumePendingSearch()
            if isSheet && router.path.isEmpty {
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 150_000_000)
                    isFocused = true
                }
            }
        }
        .onChange(of: app.pendingSearchQuery) { _, _ in consumePendingSearch() }
    }

    private func consumePendingSearch() {
        guard let pending = app.pendingSearchQuery else { return }
        app.pendingSearchQuery = nil
        query = pending
    }

    private var searchField: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            TextField("Search notes, tasks, and projects", text: $query)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.search)
                .focused($isFocused)
            if !query.isEmpty {
                Button {
                    query = ""
                    isFocused = true
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(.tertiary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Clear search")
            }
        }
        .padding(.horizontal, 10)
        .frame(height: 38)
        .background(
            RoundedRectangle(cornerRadius: 11, style: .continuous)
                .fill(Color(uiColor: .tertiarySystemFill))
        )
    }

    private var trimmedQuery: String {
        query.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    @ViewBuilder
    private var content: some View {
        if trimmedQuery.isEmpty {
            emptyQueryContent
        } else if groups.isEmpty {
            ContentUnavailableView.search(text: trimmedQuery)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            resultsList
        }
    }

    @ViewBuilder
    private var emptyQueryContent: some View {
        if app.recentNotes.isEmpty {
            ContentUnavailableView {
                Label("Search your workspace", systemImage: "magnifyingglass")
            } description: {
                Text("Find notes, tasks, and projects as you type.")
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            List {
                Section("Recent") {
                    ForEach(app.recentNotes) { node in
                        NavigationLink(value: FileRoute.note(node.id)) {
                            HStack(spacing: 12) {
                                Image(systemName: "clock")
                                    .font(.system(size: 14, weight: .medium))
                                    .foregroundStyle(.secondary)
                                    .frame(width: 24)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(node.title)
                                        .font(.body)
                                        .foregroundStyle(.primary)
                                        .lineLimit(1)
                                    Text(recentDetail(node))
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                            }
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
        }
    }

    private var resultsList: some View {
        List {
            ForEach(groups) { group in
                Section(group.title) {
                    ForEach(group.results) { result in
                        resultRow(result)
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .scrollDismissesKeyboard(.immediately)
    }

    @ViewBuilder
    private func resultRow(_ result: SearchResult) -> some View {
        switch result.kind {
        case .note, .folder, .attachment:
            NavigationLink(value: route(for: result)) {
                SearchResultContent(result: result, query: trimmedQuery)
            }
        case .task, .project:
            Button {
                isFocused = false
                let target: PluginRoute = result.kind == .task ? .tasks : .projects
                if isSheet {
                    dismiss()
                }
                app.openPlugin(target)
            } label: {
                HStack(spacing: 8) {
                    SearchResultContent(result: result, query: trimmedQuery)
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.tertiary)
                }
            }
            .buttonStyle(.plain)
        }
    }

    private func route(for result: SearchResult) -> FileRoute {
        switch result.kind {
        case .folder:
            return .folder(result.targetID)
        case .attachment:
            return .attachment(result.targetID)
        case .note, .task, .project:
            return .note(result.targetID)
        }
    }

    private func recentDetail(_ node: FileNode) -> String {
        let folder = app.folderPathNames(for: node.parentID)
        let when = node.modifiedAt.map { DateText.relative($0) }
        return [folder.isEmpty ? nil : folder, when].compactMap { $0 }.joined(separator: " · ")
    }

    private func scheduleSearch(_ value: String) {
        searchTask?.cancel()
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            groups = []
            return
        }
        searchTask = Task { @MainActor in
            try? await Task.sleep(nanoseconds: 140_000_000)
            guard !Task.isCancelled else { return }
            let results = await app.search(query: trimmed)
            guard !Task.isCancelled, trimmedQuery == trimmed else { return }
            groups = results
        }
    }
}

private struct SearchResultContent: View {
    let result: SearchResult
    let query: String

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: symbol)
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(tint)
                .frame(width: 24, height: 22)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 3) {
                Text(result.title)
                    .font(.body)
                    .foregroundStyle(.primary)
                    .lineLimit(2)
                if let snippet = result.snippet, !snippet.isEmpty {
                    Text(highlighted(snippet))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .lineLimit(3)
                }
                if !result.detail.isEmpty {
                    Text(result.detail)
                        .font(.caption)
                        .foregroundStyle(.tertiary)
                        .lineLimit(1)
                }
            }
            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
    }

    private var symbol: String {
        switch result.kind {
        case .note: return "doc.text"
        case .folder: return "folder.fill"
        case .attachment: return "paperclip"
        case .task: return "checklist"
        case .project: return "square.stack.3d.up"
        }
    }

    private var tint: Color {
        switch result.kind {
        case .note: return .secondary
        case .folder: return Theme.brand
        case .attachment: return Theme.tint(named: "orange")
        case .task: return Theme.tint(named: "green")
        case .project: return Theme.tint(named: "indigo")
        }
    }

    /// Bolds the matched words in the snippet without changing the rest of the text.
    private func highlighted(_ snippet: String) -> AttributedString {
        var attributed = AttributedString(snippet)
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !term.isEmpty else { return attributed }
        var searchStart = attributed.startIndex
        while searchStart < attributed.endIndex,
              let range = attributed[searchStart...].range(of: term, options: [.caseInsensitive, .diacriticInsensitive]) {
            attributed[range].font = .subheadline.weight(.semibold)
            attributed[range].foregroundColor = .primary
            searchStart = range.upperBound
        }
        return attributed
    }
}
