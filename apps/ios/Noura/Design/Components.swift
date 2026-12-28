import SwiftUI

/// A row showing a note or file with its icon, title, and a quiet detail line.
struct FileRowContent: View {
    let node: FileNode
    var detail: String?
    var showsDisclosure: Bool = false

    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            Image(systemName: symbolName)
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(iconTint)
                .frame(width: 24)
                .accessibilityHidden(true)

            VStack(alignment: .leading, spacing: 2) {
                Text(node.title)
                    .font(.body)
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                if let detail, !detail.isEmpty {
                    Text(detail)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }

            Spacer(minLength: 8)
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    private var symbolName: String {
        switch node.kind {
        case .folder: return "folder.fill"
        case .note: return "doc.text"
        case .image: return "photo"
        case .pdf: return "doc.richtext"
        case .text: return "doc.plaintext"
        case .other: return "doc"
        }
    }

    private var iconTint: Color {
        switch node.kind {
        case .folder: return Theme.brand
        case .note, .text, .other: return .secondary
        case .image: return Theme.tint(named: "teal")
        case .pdf: return Theme.tint(named: "orange")
        }
    }
}

/// A small rounded tag, used for note properties and filters.
struct TagPill: View {
    let title: String
    var tint: Color = Theme.brand

    var body: some View {
        Text(title)
            .font(.caption.weight(.medium))
            .foregroundStyle(tint)
            .padding(.horizontal, 9)
            .padding(.vertical, 4)
            .background(Capsule(style: .continuous).fill(tint.opacity(0.12)))
    }
}

/// Trailing save state shown in the note editor.
enum EditorSaveState: Equatable {
    case loading
    case saved(Date?)
    case edited
    case saving
    case failed(String)

    var symbol: String {
        switch self {
        case .loading: return "ellipsis.circle"
        case .saved: return "checkmark.circle"
        case .edited: return "pencil.circle"
        case .saving: return "arrow.triangle.2.circlepath.circle"
        case .failed: return "exclamationmark.circle"
        }
    }

    var label: String {
        switch self {
        case .loading: return L10n.tr("Loading note")
        case .saved: return L10n.tr("Saved")
        case .edited: return L10n.tr("Unsaved changes")
        case .saving: return L10n.tr("Saving")
        case .failed(let message): return L10n.format("Save failed: %@", message)
        }
    }

    /// What the editor shows of it. In a synced note the words go through
    /// sync, which doesn't say yet when they're on disk, so only a problem
    /// shows there.
    func shown(inSyncedNote synced: Bool) -> EditorSaveState? {
        if synced, case .failed = self { return self }
        return synced ? nil : self
    }

    /// The text is back to what the file held. An older text may still be on
    /// its way there.
    static func backToSaved(at date: Date?, whileSaving: Bool) -> EditorSaveState {
        whileSaving ? .saving : .saved(date)
    }
}

extension View {
    /// Registers every push destination the app uses. Apply once at the root of
    /// each NavigationStack.
    func appDestinations() -> some View {
        modifier(AppDestinations())
    }
}

struct AppDestinations: ViewModifier {
    @Environment(AppModel.self) private var app

    func body(content: Content) -> some View {
        content
            .navigationDestination(for: FileRoute.self) { route in
                switch route {
                case .note(let id):
                    if (app.file(id: id)?.kind ?? .note) == .note {
                        NoteEditorView(noteID: id)
                    } else {
                        AttachmentViewerScreen(fileID: id)
                    }
                case .folder(let id):
                    FolderScreen(folderID: id)
                case .attachment(let id):
                    AttachmentViewerScreen(fileID: id)
                }
            }
            .navigationDestination(for: ChatThreadRoute.self) { route in
                ChatThreadView(threadID: route.id)
            }
            .navigationDestination(for: PluginRoute.self) { route in
                PluginHostView(route: route)
            }
    }
}

/// Quiet inline empty state used inside lists.
struct QuietEmptyRow: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.subheadline)
            .foregroundStyle(.secondary)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, 4)
    }
}

/// A small sheet that asks for one name and runs an async action. Used for new
/// notes' folders, renames, and new workspaces.
struct NameEntrySheet: View {
    let title: String
    let placeholder: String
    let confirmLabel: String
    let initialValue: String
    let onSubmit: (String) async throws -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var value = ""
    @State private var errorMessage: String?
    @State private var isSubmitting = false
    @FocusState private var isFocused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(L10n.tr(placeholder), text: $value)
                        .focused($isFocused)
                        .textInputAutocapitalization(.words)
                        .autocorrectionDisabled()
                        .submitLabel(.done)
                        .onSubmit(submit)
                } footer: {
                    if let errorMessage {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle(L10n.tr(title))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr(confirmLabel)) { submit() }
                        .disabled(value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || isSubmitting)
                }
            }
        }
        .presentationDetents([.medium])
        .onAppear {
            value = initialValue
            Task {
                try? await Task.sleep(nanoseconds: 300_000_000)
                isFocused = true
            }
        }
    }

    private func submit() {
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !isSubmitting else { return }
        isSubmitting = true
        errorMessage = nil
        Task {
            do {
                try await onSubmit(trimmed)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
                isSubmitting = false
            }
        }
    }
}

extension View {
    /// Shows a short alert for a store error. The error's description already
    /// says what failed and what to do next.
    func errorAlert(_ message: Binding<String?>) -> some View {
        alert(
            L10n.tr("That didn't work"),
            isPresented: Binding(
                get: { message.wrappedValue != nil },
                set: { if !$0 { message.wrappedValue = nil } }
            )
        ) {
            Button(L10n.tr("OK"), role: .cancel) {}
        } message: {
            Text(message.wrappedValue ?? "")
        }
    }
}
