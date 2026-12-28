import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

struct NoteEditorView: View {
    /// The path the note had when it opened.
    let noteID: String

    @Environment(AppModel.self) private var app
    @Environment(FileStackRouter.self) private var router: FileStackRouter?
    @Environment(\.openURL) private var openURL

    /// Where the note is now, once a rename or a move took it elsewhere.
    @State private var movedID: String?
    @State private var title = ""
    @State private var text = ""
    @State private var isLoaded = false
    @State private var loadProblem: String?
    /// A live edit the kernel refused, so the file save takes over.
    @State private var liveEditFailed = false
    @State private var saveState: EditorSaveState = .loading
    @State private var lastSavedText = ""
    @State private var saveTask: Task<Void, Never>?
    @State private var isSaving = false
    @State private var controller = MarkdownEditorController()
    @State private var showingProperties = false
    @State private var showingLinkPicker = false
    @State private var showingAttachMenu = false
    @State private var showingPhotoPicker = false
    @State private var showingFileImporter = false
    @State private var selectedPhoto: PhotosPickerItem?
    @State private var isAttaching = false
    @State private var attachError: String?
    @State private var previousText = ""
    @State private var isLive = false
    @State private var liveCursors: [LiveCursorView] = []
    @State private var lastTypingAt = Date.distantPast

    private var fileID: String { movedID ?? noteID }

    var body: some View {
        Group {
            if let loadProblem {
                ContentUnavailableView {
                    Label(L10n.tr("Couldn't open this note"), systemImage: "doc.text")
                } description: {
                    Text(loadProblem)
                } actions: {
                    Button(L10n.tr("Try again")) { Task { await load() } }
                }
            } else if !isLoaded {
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Color(uiColor: .systemBackground))
            } else {
                ZStack(alignment: .topLeading) {
                    EditorHostView(text: $text, noteID: noteID, controller: controller)
                    if text.isEmpty {
                        Text(L10n.tr("Start writing…"))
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
        .navigationTitle(title.isEmpty ? L10n.tr("Untitled") : title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .hidesUniversalNewButton()
        .toolbar { toolbarContent }
        .task(id: noteID) {
            movedID = nil
            await load()
            await livePollLoop()
        }
        .onChange(of: text) { _, newValue in handleTextChange(newValue) }
        .onLeavingFront {
            saveTask?.cancel()
            Task { @MainActor in await saveNow() }
        }
        .onChange(of: app.lastMove) { _, move in
            if let next = move?.path(of: fileID) { movedID = next }
        }
        .onDisappear { flushSave() }
        .sheet(isPresented: $showingProperties) {
            NotePropertiesSheet(
                noteID: fileID,
                title: title,
                text: text,
                modifiedAt: app.file(id: fileID)?.modifiedAt
            ) { newTitle in
                let path = try await app.renameFile(id: fileID, to: newTitle)
                movedID = path
                title = try await app.loadNote(id: path).title
            }
        }
        .sheet(isPresented: $showingLinkPicker) {
            LinkPickerSheet(currentNoteID: fileID) { pickedTitle in
                controller.insertLink(title: pickedTitle)
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 350_000_000)
                    controller.focus()
                }
            }
        }
        .confirmationDialog("Attach", isPresented: $showingAttachMenu, titleVisibility: .visible) {
            Button(L10n.tr("Photo Library")) {
                showingPhotoPicker = true
            }
            Button(L10n.tr("Choose File")) {
                showingFileImporter = true
            }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        }
        .photosPicker(
            isPresented: $showingPhotoPicker,
            selection: $selectedPhoto,
            matching: .images,
            photoLibrary: .shared()
        )
        .fileImporter(
            isPresented: $showingFileImporter,
            allowedContentTypes: [.image, .pdf],
            allowsMultipleSelection: false
        ) { result in
            handleFileImport(result)
        }
        .onChange(of: selectedPhoto) { _, item in
            guard let item else { return }
            Task { @MainActor in
                await attachPhoto(item)
                selectedPhoto = nil
            }
        }
        .alert(L10n.tr("Couldn't attach file"), isPresented: Binding(
            get: { attachError != nil },
            set: { if !$0 { attachError = nil } }
        )) {
            Button(L10n.tr("OK"), role: .cancel) { attachError = nil }
        } message: {
            Text(attachError ?? "")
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
                .accessibilityLabel(liveCursors.isEmpty ? L10n.tr("Live collaboration") : L10n.count(liveCursors.count, one: "Live with %d other person", other: "Live with %d other people"))
                .accessibilityIdentifier("note-live-indicator")
            }
            if let shown = saveState.shown(inSyncedNote: isLive || app.syncStatus != .localOnly) {
                Image(systemName: shown.symbol)
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(saveTint)
                    .accessibilityLabel(shown.label)
            }

            Button {
                showingProperties = true
            } label: {
                Image(systemName: "info.circle")
            }
            .accessibilityLabel(L10n.tr("Properties"))
            .disabled(!isLoaded)

            ShareLink(item: shareText) {
                Image(systemName: "square.and.arrow.up")
            }
            .accessibilityLabel(L10n.tr("Share note"))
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

    private func attachPhoto(_ item: PhotosPickerItem) async {
        guard !isAttaching else { return }
        isAttaching = true
        defer { isAttaching = false }
        do {
            guard let data = try await item.loadTransferable(type: Data.self) else {
                attachError = L10n.tr("Noura couldn't read that photo.")
                return
            }
            let type = item.supportedContentTypes.first(where: { $0.conforms(to: .image) })
            let ext = type?.preferredFilenameExtension ?? "jpg"
            let name = uniqueAttachmentName(base: "Photo", ext: ext)
            let parentID = app.file(id: fileID)?.parentID
            let node = try await app.importAttachment(parentID: parentID, name: name, data: data)
            controller.insertAttachment(
                name: name,
                path: node.id,
                isImage: node.kind == .image
            )
        } catch {
            attachError = error.localizedDescription
        }
    }

    private func handleFileImport(_ result: Result<[URL], Error>) {
        guard !isAttaching else { return }
        switch result {
        case .failure(let error):
            attachError = error.localizedDescription
        case .success(let urls):
            guard let url = urls.first else { return }
            isAttaching = true
            Task { @MainActor in
                defer { isAttaching = false }
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                do {
                    let data = try Data(contentsOf: url)
                    let original = url.lastPathComponent
                    let ext = url.pathExtension
                    let base = ext.isEmpty ? original : String(original.dropLast(ext.count + 1))
                    let name = uniqueAttachmentName(base: base, ext: ext)
                    let parentID = app.file(id: fileID)?.parentID
                    let node = try await app.importAttachment(parentID: parentID, name: name, data: data)
                    let isImage = node.kind == .image
                    controller.insertAttachment(name: name, path: node.id, isImage: isImage)
                } catch {
                    attachError = error.localizedDescription
                }
            }
        }
    }

    private func uniqueAttachmentName(base: String, ext: String) -> String {
        let parentID = app.file(id: fileID)?.parentID
        let taken = Set(app.files.filter { $0.parentID == parentID }.map { $0.title.lowercased() })
        let cleanBase = base.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "Attachment" : base
        let suffix = ext.isEmpty ? "" : ".\(ext)"
        var candidate = "\(cleanBase)\(suffix)"
        var index = 2
        while taken.contains(candidate.lowercased()) {
            candidate = "\(cleanBase) \(index)\(suffix)"
            index += 1
        }
        return candidate
    }

    private var shareText: String {
        "\(title)\n\n\(text)"
    }

    // MARK: - Loading and saving

    @MainActor
    private func load() async {
        let document: NoteDocument
        do {
            document = try await app.loadNote(id: fileID)
        } catch {
            loadProblem = error.localizedDescription
            saveState = .loading
            return
        }
        loadProblem = nil
        title = document.title
        previousText = document.body
        text = document.body
        lastSavedText = document.body
        saveState = .saved(document.modifiedAt)
        controller.links = await app.store.noteLinks(id: fileID)
        controller.onOpenLink = openLink
        isLoaded = true
        controller.onRequestLink = { showingLinkPicker = true }
        controller.onRequestAttach = { showingAttachMenu = true }
        if document.body.isEmpty {
            try? await Task.sleep(nanoseconds: 350_000_000)
            guard isLoaded else { return }
            controller.focus()
        }
    }

    private func openLink(_ link: String) {
        switch controller.links?.target(of: link) {
        case .web(let url)?:
            openURL(url)
        case .file(let path)?:
            let lower = path.lowercased()
            if !lower.hasSuffix(".md"), !lower.hasSuffix(".markdown") {
                show(.attachment(path))
            } else if path != fileID {
                show(.note(path))
            }
        case nil:
            break
        }
    }

    private func show(_ route: FileRoute) {
        controller.dismissKeyboard()
        if let router {
            router.path.append(route)
        } else {
            app.pendingFileRoute = route
        }
    }

    private func handleTextChange(_ newValue: String) {
        guard isLoaded else { return }
        let oldValue = previousText
        previousText = newValue
        if newValue != oldValue {
            lastTypingAt = Date()
            Task { @MainActor in
                do {
                    try await app.liveNoteLocalEdit(id: fileID, from: oldValue, to: newValue)
                } catch {
                    guard isLive else { return }
                    liveEditFailed = true
                    lastSavedText = oldValue
                    saveState = .edited
                    scheduleSave()
                }
            }
        }
        if isLive, !liveEditFailed {
            lastSavedText = newValue
            saveTask?.cancel()
            saveState = .saved(Date())
            return
        }
        if newValue == lastSavedText {
            saveTask?.cancel()
            saveState = .backToSaved(at: app.file(id: fileID)?.modifiedAt, whileSaving: isSaving)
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
            guard isLoaded, loadProblem == nil else { continue }
            let selection = controller.selectedRange
            let typing = Date().timeIntervalSince(lastTypingAt) < 1.5
            let update = await app.liveNotePoll(
                id: fileID,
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
                if let refreshed = try? await app.loadNote(id: fileID) {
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
            } else if liveEditFailed {
                continue
            } else if let problem = update.saveProblem {
                saveState = .failed(problem)
            } else if case .failed = saveState, update.isLive {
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
        if isLive, !liveEditFailed {
            return
        }
        guard isLoaded, body != lastSavedText else { return }
        saveState = .saving
        isSaving = true
        defer { isSaving = false }
        do {
            try await app.saveNote(id: fileID, body: body)
            lastSavedText = body
            liveEditFailed = false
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
        guard isLoaded, !isLive || liveEditFailed else { return }
        let body = text
        guard body != lastSavedText else { return }
        let title = title
        let id = fileID
        Task { @MainActor in
            await app.saveClosedNote(id: id, title: title, body: body)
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
                        .accessibilityLabel(L10n.format("Link to %@", node.title))
                    }
                }
            }
            .navigationTitle(L10n.tr("Link to Note"))
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Filter notes")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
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
                Section(L10n.tr("Title")) {
                    TextField(L10n.tr("Title"), text: $draftTitle)
                        .textInputAutocapitalization(.words)
                        .autocorrectionDisabled()
                        .submitLabel(.done)
                        .onSubmit(saveTitle)
                }

                Section(L10n.tr("Details")) {
                    LabeledContent(L10n.tr("Folder"), value: folderLabel)
                    if let createdAt {
                        LabeledContent(L10n.tr("Created"), value: DateText.label(createdAt, "yMMMd"))
                    }
                    if let modifiedAt {
                        LabeledContent(L10n.tr("Modified"), value: DateText.relative(modifiedAt))
                    }
                    LabeledContent(L10n.tr("Words"), value: "\(wordCount)")
                }

                if !tags.isEmpty {
                    Section(L10n.tr("Tags")) {
                        HStack(spacing: 6) {
                            ForEach(tags, id: \.self) { tag in
                                TagPill(title: "#\(tag)")
                            }
                            Spacer(minLength: 0)
                        }
                    }
                }

                if !backlinks.isEmpty {
                    Section(L10n.tr("Backlinks")) {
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
            .navigationTitle(L10n.tr("Properties"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Done")) { saveTitle() }
                        .disabled(isSaving || draftTitle.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        .presentationDetents([.medium, .large])
        .task {
            if let document = try? await app.loadNote(id: noteID) {
                tags = document.tags
                createdAt = document.createdAt
            }
            backlinks = await app.backlinks(to: noteID)
        }
        .errorAlert($errorMessage)
    }

    private var folderLabel: String {
        let path = app.folderPathNames(for: app.file(id: noteID)?.parentID)
        return path.isEmpty ? (app.currentWorkspace?.name ?? L10n.tr("Workspace")) : path
    }

    private var wordCount: Int {
        text.split { $0.isWhitespace || $0.isNewline }.count
    }

    private func saveTitle() {
        let trimmed = draftTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            errorMessage = L10n.tr("Enter a title first.")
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
