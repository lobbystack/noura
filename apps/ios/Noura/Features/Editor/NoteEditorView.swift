import SwiftUI

struct NoteEditorView: View {
    let noteID: String

    @Environment(AppModel.self) private var app
    @Environment(\.scenePhase) private var scenePhase

    @State private var title = ""
    @State private var text = ""
    @State private var isLoaded = false
    @State private var notFound = false
    @State private var saveState: EditorSaveState = .loading
    @State private var lastSavedText = ""
    @State private var saveTask: Task<Void, Never>?
    @State private var controller = MarkdownEditorController()
    @State private var showingProperties = false
    @State private var showingLinkPicker = false
    @State private var showingAttachNotice = false
    @State private var previousText = ""
    @State private var isLive = false
    @State private var liveCursors: [LiveCursorView] = []
    @State private var lastTypingAt = Date.distantPast

    var body: some View {
        Group {
            if notFound {
                ContentUnavailableView(
                    "Note not found",
                    systemImage: "doc.text",
                    description: Text("It may have been deleted or moved.")
                )
            } else if !isLoaded {
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Color(uiColor: .systemBackground))
            } else {
                ZStack(alignment: .topLeading) {
                    EditorHostView(text: $text, noteID: noteID, controller: controller)
                    if text.isEmpty {
                        Text("Start writing…")
                            .font(.system(size: 17.5))
                            .foregroundStyle(.tertiary)
                            .padding(.leading, 16)
                            .padding(.top, 16)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                }
                .background(Color(uiColor: .systemBackground))
            }
        }
        .navigationTitle(title.isEmpty ? "Untitled" : title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .toolbar { toolbarContent }
        .task(id: noteID) {
            await load()
            await livePollLoop()
        }
        .onChange(of: text) { _, newValue in handleTextChange(newValue) }
        .onChange(of: scenePhase) { _, phase in
            if phase != .active {
                saveTask?.cancel()
                Task { @MainActor in await saveNow() }
            }
        }
        .onDisappear { flushSave() }
        .sheet(isPresented: $showingProperties) {
            NotePropertiesSheet(
                noteID: noteID,
                title: title,
                text: text,
                modifiedAt: app.file(id: noteID)?.modifiedAt
            ) { newTitle in
                try await app.renameFile(id: noteID, to: newTitle)
                if let document = await app.loadNote(id: noteID) {
                    title = document.title
                }
            }
        }
        .sheet(isPresented: $showingLinkPicker) {
            LinkPickerSheet(currentNoteID: noteID) { pickedTitle in
                controller.insertLink(title: pickedTitle)
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 350_000_000)
                    controller.focus()
                }
            }
        }
        .alert("Attach", isPresented: $showingAttachNotice) {
            Button("OK", role: .cancel) {}
        } message: {
            Text("Attaching photos and PDFs arrives with the workspace bridge.")
        }
    }

    @ToolbarContentBuilder
    private var toolbarContent: some ToolbarContent {
        ToolbarItemGroup(placement: .topBarTrailing) {
            if isLive {
                HStack(spacing: 3) {
                    Image(systemName: "person.2.wave.2")
                    if !liveCursors.isEmpty {
                        Text("\(liveCursors.count)")
                    }
                }
                .font(.caption.weight(.medium))
                .foregroundStyle(Theme.brand)
                .accessibilityLabel(liveCursors.isEmpty ? "Live collaboration" : "Live with \(liveCursors.count) collaborator\(liveCursors.count == 1 ? "" : "s")")
                .accessibilityIdentifier("note-live-indicator")
            }
            Image(systemName: saveState.symbol)
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(saveTint)
                .accessibilityLabel(saveState.label)

            Button {
                showingProperties = true
            } label: {
                Image(systemName: "info.circle")
            }
            .accessibilityLabel("Properties")
            .disabled(!isLoaded)

            ShareLink(item: shareText) {
                Image(systemName: "square.and.arrow.up")
            }
            .accessibilityLabel("Share note")
            .disabled(!isLoaded)
        }
    }

    private var saveTint: Color {
        switch saveState {
        case .saved, .loading:
            return .secondary
        case .edited, .saving:
            return Theme.tint(named: "orange")
        case .failed:
            return .red
        }
    }

    private var shareText: String {
        "\(title)\n\n\(text)"
    }

    // MARK: - Loading and saving

    @MainActor
    private func load() async {
        guard let document = await app.loadNote(id: noteID) else {
            notFound = true
            saveState = .loading
            return
        }
        title = document.title
        previousText = document.body
        text = document.body
        lastSavedText = document.body
        saveState = .saved(document.modifiedAt)
        isLoaded = true
        controller.onRequestLink = { showingLinkPicker = true }
        controller.onRequestAttach = { showingAttachNotice = true }
        if document.body.isEmpty {
            try? await Task.sleep(nanoseconds: 350_000_000)
            guard isLoaded else { return }
            controller.focus()
        }
    }

    private func handleTextChange(_ newValue: String) {
        guard isLoaded else { return }
        let oldValue = previousText
        previousText = newValue
        if newValue != oldValue {
            lastTypingAt = Date()
            Task { await app.liveNoteLocalEdit(id: noteID, from: oldValue, to: newValue) }
        }
        if isLive {
            lastSavedText = newValue
            saveTask?.cancel()
            saveState = .saved(Date())
            return
        }
        if newValue == lastSavedText {
            saveTask?.cancel()
            saveState = .saved(app.file(id: noteID)?.modifiedAt)
            return
        }
        saveState = .edited
        scheduleSave()
    }

    /// Polls the note's collaboration document while the editor is visible.
    /// Remote edits from other devices and collaborators arrive as UTF-16
    /// splices and update the native text view in place.
    @MainActor
    private func livePollLoop() async {
        while !Task.isCancelled {
            try? await Task.sleep(nanoseconds: 100_000_000)
            guard isLoaded, !notFound else { continue }
            let selection = controller.textView?.selectedRange
            let typing = Date().timeIntervalSince(lastTypingAt) < 1.5
            let update = await app.liveNotePoll(
                id: noteID,
                shown: text,
                selection: selection,
                typing: typing
            )
            let wasLive = isLive
            if update.isLive != isLive {
                isLive = update.isLive
            }
            liveCursors = update.cursors
            if update.left {
                isLive = false
                liveCursors = []
                if let refreshed = await app.loadNote(id: noteID) {
                    previousText = refreshed.body
                    text = refreshed.body
                    lastSavedText = refreshed.body
                    saveState = .saved(refreshed.modifiedAt)
                }
                continue
            }
            if let updated = update.text, updated != text {
                previousText = updated
                text = updated
                lastSavedText = updated
                saveState = .saved(Date())
            } else if update.isLive && !wasLive {
                lastSavedText = text
                saveState = .saved(Date())
            }
        }
    }

    private func scheduleSave() {
        saveTask?.cancel()
        saveTask = Task { @MainActor in
            try? await Task.sleep(nanoseconds: 650_000_000)
            guard !Task.isCancelled else { return }
            await saveNow()
        }
    }

    @MainActor
    private func saveNow() async {
        let body = text
        if isLive {
            lastSavedText = body
            saveState = .saved(Date())
            return
        }
        guard isLoaded, body != lastSavedText else { return }
        saveState = .saving
        do {
            try await app.saveNote(id: noteID, body: body)
            lastSavedText = body
            if text == body {
                saveState = .saved(Date())
            } else {
                saveState = .edited
                scheduleSave()
            }
        } catch {
            saveState = .failed(error.localizedDescription)
        }
    }

    /// Writes the current text when leaving the screen so no keystroke is lost
    /// if the debounce has not fired yet.
    private func flushSave() {
        saveTask?.cancel()
        guard isLoaded, !isLive else { return }
        let body = text
        guard body != lastSavedText else { return }
        lastSavedText = body
        Task { @MainActor in
            try? await app.saveNote(id: noteID, body: body)
        }
    }
}

// MARK: - Link picker

struct LinkPickerSheet: View {
    let currentNoteID: String
    let onPick: (String) -> Void

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""

    private var notes: [FileNode] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return app.files
            .filter { $0.kind == .note && $0.id != currentNoteID }
            .filter { trimmed.isEmpty || $0.title.localizedCaseInsensitiveContains(trimmed) }
            .sorted { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
    }

    var body: some View {
        NavigationStack {
            List {
                if notes.isEmpty {
                    QuietEmptyRow(text: query.isEmpty ? "No other notes to link yet." : "No notes match “\(query)”.")
                        .listRowBackground(Color.clear)
                } else {
                    ForEach(notes) { node in
                        Button {
                            onPick(node.title)
                            dismiss()
                        } label: {
                            HStack(spacing: 12) {
                                Image(systemName: "doc.text")
                                    .foregroundStyle(.secondary)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(node.title)
                                        .foregroundStyle(.primary)
                                    let path = app.folderPathNames(for: node.parentID)
                                    if !path.isEmpty {
                                        Text(path)
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                    }
                                }
                                Spacer(minLength: 0)
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Link to \(node.title)")
                    }
                }
            }
            .navigationTitle("Link to Note")
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Filter notes")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
    }
}

// MARK: - Properties

struct NotePropertiesSheet: View {
    let noteID: String
    let title: String
    let text: String
    let modifiedAt: Date?
    let onRename: (String) async throws -> Void

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    @State private var draftTitle: String
    @State private var tags: [String] = []
    @State private var createdAt: Date?
    @State private var backlinks: [FileNode] = []
    @State private var errorMessage: String?
    @State private var isSaving = false

    init(noteID: String, title: String, text: String, modifiedAt: Date?, onRename: @escaping (String) async throws -> Void) {
        self.noteID = noteID
        self.title = title
        self.text = text
        self.modifiedAt = modifiedAt
        self.onRename = onRename
        _draftTitle = State(initialValue: title)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section("Title") {
                    TextField("Title", text: $draftTitle)
                        .textInputAutocapitalization(.words)
                        .autocorrectionDisabled()
                        .submitLabel(.done)
                        .onSubmit(saveTitle)
                }

                Section("Details") {
                    LabeledContent("Folder", value: folderLabel)
                    if let createdAt {
                        LabeledContent("Created", value: createdAt.formatted(.dateTime.day().month(.abbreviated).year()))
                    }
                    if let modifiedAt {
                        LabeledContent("Modified", value: DateText.relative(modifiedAt))
                    }
                    LabeledContent("Words", value: "\(wordCount)")
                }

                if !tags.isEmpty {
                    Section("Tags") {
                        HStack(spacing: 6) {
                            ForEach(tags, id: \.self) { tag in
                                TagPill(title: "#\(tag)")
                            }
                            Spacer(minLength: 0)
                        }
                    }
                }

                Section("Backlinks") {
                    if backlinks.isEmpty {
                        QuietEmptyRow(text: "No notes link here yet.")
                            .listRowBackground(Color.clear)
                    } else {
                        ForEach(backlinks) { node in
                            HStack(spacing: 10) {
                                Image(systemName: "link")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(Theme.brand)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(node.title)
                                    let path = app.folderPathNames(for: node.parentID)
                                    if !path.isEmpty {
                                        Text(path)
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            .navigationTitle("Properties")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { saveTitle() }
                        .disabled(isSaving || draftTitle.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        .presentationDetents([.medium, .large])
        .task {
            if let document = await app.loadNote(id: noteID) {
                tags = document.tags
                createdAt = document.createdAt
            }
            backlinks = await app.backlinks(to: noteID)
        }
        .errorAlert($errorMessage)
    }

    private var folderLabel: String {
        let path = app.folderPathNames(for: app.file(id: noteID)?.parentID)
        return path.isEmpty ? (app.currentWorkspace?.name ?? "Workspace") : path
    }

    private var wordCount: Int {
        text.split { $0.isWhitespace || $0.isNewline }.count
    }

    private func saveTitle() {
        let trimmed = draftTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            errorMessage = "Enter a title first."
            return
        }
        guard trimmed != title else {
            dismiss()
            return
        }
        guard !isSaving else { return }
        isSaving = true
        Task {
            do {
                try await onRename(trimmed)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
                isSaving = false
            }
        }
    }
}
