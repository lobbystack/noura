import SwiftUI

struct InboxView: View {
    @Environment(AppModel.self) private var app
    @State private var path: [FileRoute] = []
    @State private var errorMessage: String?
    @State private var isCreatingNote = false

    var body: some View {
        NavigationStack(path: $path) {
            List {
                Section {
                    greeting
                }
                .listRowInsets(EdgeInsets(top: 4, leading: 20, bottom: 8, trailing: 20))
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)

                Section("Needs attention") {
                    if app.needsAttention.isEmpty {
                        QuietEmptyRow(text: "Nothing needs attention today.")
                            .listRowBackground(Color.clear)
                    } else {
                        ForEach(app.needsAttention) { item in
                            attentionRow(item)
                        }
                    }
                }

                Section("Recent") {
                    if app.recentNotes.isEmpty {
                        QuietEmptyRow(text: "New notes show up here.")
                            .listRowBackground(Color.clear)
                    } else {
                        ForEach(app.recentNotes) { node in
                            NavigationLink(value: FileRoute.note(node.id)) {
                                FileRowContent(node: node, detail: recentDetail(node))
                            }
                        }
                    }
                }

                ForEach(app.pluginInboxSections) { section in
                    Section(section.title) {
                        PluginInboxSectionCard(section: section)
                            .listRowInsets(EdgeInsets(top: 8, leading: 12, bottom: 8, trailing: 12))
                    }
                }
            }
            .listStyle(.insetGrouped)
            .animation(.default, value: app.needsAttention)
            .navigationTitle("")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        createNote()
                    } label: {
                        Image(systemName: "square.and.pencil")
                    }
                    .accessibilityLabel("New note")
                    .disabled(isCreatingNote)
                }
            }
            .appDestinations()
        }
        .errorAlert($errorMessage)
        .onAppear { consumePendingNote() }
        .onChange(of: app.pendingNoteID) { _, _ in consumePendingNote() }
    }

    private func consumePendingNote() {
        guard let id = app.pendingNoteID else { return }
        app.pendingNoteID = nil
        if path.last != .note(id) {
            path.append(.note(id))
        }
    }

    private var greeting: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(greetingText)
                .font(.largeTitle.bold())
                .foregroundStyle(.primary)
                .fixedSize(horizontal: false, vertical: true)
            Text(DateText.fullDay(Date()))
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }

    private var greetingText: String {
        let greeting = DateText.greeting()
        guard !app.profileName.isEmpty else { return greeting }
        return "\(greeting), \(app.profileName)"
    }

    private func recentDetail(_ node: FileNode) -> String {
        let folder = app.folderPathNames(for: node.parentID)
        let when = node.modifiedAt.map { DateText.relative($0) }
        return [folder.isEmpty ? nil : folder, when].compactMap { $0 }.joined(separator: " · ")
    }

    @ViewBuilder
    private func attentionRow(_ item: InboxItem) -> some View {
        if item.kind == .task, let taskID = item.taskID {
            HStack(spacing: 12) {
                Button {
                    completeTask(taskID)
                } label: {
                    Image(systemName: "circle")
                        .font(.system(size: 22, weight: .regular))
                        .foregroundStyle(Theme.tint(named: "green"))
                        .frame(width: 32, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Complete \(item.title)")

                VStack(alignment: .leading, spacing: 2) {
                    Text(item.title)
                        .font(.body)
                        .foregroundStyle(.primary)
                    Text(item.detail)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 2)
        } else if let noteID = item.noteID {
            NavigationLink(value: FileRoute.note(noteID)) {
                HStack(spacing: 12) {
                    Image(systemName: item.symbol)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(Theme.tint(named: "orange"))
                        .frame(width: 32, height: 32)
                        .background(Circle().fill(Theme.tint(named: "orange").opacity(0.14)))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.title)
                            .font(.body)
                            .foregroundStyle(.primary)
                        Text(item.detail)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    Spacer(minLength: 0)
                }
                .padding(.vertical, 2)
            }
        } else {
            HStack(spacing: 12) {
                Image(systemName: item.symbol)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: 32, height: 32)
                    .background(Circle().fill(Color(uiColor: .tertiarySystemFill)))
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.title)
                        .font(.body)
                        .foregroundStyle(.primary)
                    if !item.detail.isEmpty {
                        Text(item.detail)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 2)
        }
    }

    private func completeTask(_ taskID: String) {
        Task {
            do {
                try await app.toggleTask(id: taskID)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func createNote() {
        guard !isCreatingNote else { return }
        isCreatingNote = true
        Task {
            defer { isCreatingNote = false }
            do {
                let document = try await app.createNote(parentID: nil)
                path.append(.note(document.id))
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}
