import SwiftUI

struct FilesView: View {
    @Environment(AppModel.self) private var app
    @State private var router = FileStackRouter()

    var body: some View {
        @Bindable var router = router
        NavigationStack(path: $router.path) {
            FileBrowserScreen(parentID: nil, isRoot: true)
                .appDestinations()
        }
        .environment(router)
        .onAppear { consumePendingRoute() }
        .onChange(of: app.pendingFileRoute) { _, _ in consumePendingRoute() }
    }

    private func consumePendingRoute() {
        guard let route = app.pendingFileRoute else { return }
        app.pendingFileRoute = nil
        router.path = [route]
    }
}

private enum BrowserSheet: Identifiable {
    case newFolder
    case newWorkspace
    case rename(FileNode)
    case move(FileNode)

    var id: String {
        switch self {
        case .newFolder: return "new-folder"
        case .newWorkspace: return "new-workspace"
        case .rename(let node): return "rename-\(node.id)"
        case .move(let node): return "move-\(node.id)"
        }
    }
}

struct FolderScreen: View {
    let folderID: String

    @Environment(AppModel.self) private var app

    var body: some View {
        if app.file(id: folderID) != nil {
            FileBrowserScreen(parentID: folderID, isRoot: false)
        } else {
            ContentUnavailableView("Folder not found", systemImage: "folder", description: Text("It may have been deleted or moved."))
        }
    }
}

struct FileBrowserScreen: View {
    let parentID: String?
    let isRoot: Bool

    @Environment(AppModel.self) private var app
    @Environment(FileStackRouter.self) private var router
    @State private var sheet: BrowserSheet?
    @State private var deleteTarget: FileNode?
    @State private var errorMessage: String?
    @State private var isCreatingNote = false

    private var children: [FileNode] {
        app.children(of: parentID)
    }

    private var folderTitle: String {
        if let parentID, let folder = app.file(id: parentID) {
            return folder.title
        }
        return ""
    }

    var body: some View {
        Group {
            if children.isEmpty {
                emptyState
            } else {
                fileList
            }
        }
        .background(Theme.groupedBackground)
        .navigationTitle(isRoot ? "" : folderTitle)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { toolbarContent }
        .sheet(item: $sheet) { item in
            sheetContent(item)
        }
        .confirmationDialog(
            deleteTitle,
            isPresented: Binding(
                get: { deleteTarget != nil },
                set: { if !$0 { deleteTarget = nil } }
            ),
            titleVisibility: .visible,
            presenting: deleteTarget
        ) { node in
            Button("Delete", role: .destructive) { delete(node) }
            Button("Cancel", role: .cancel) {}
        } message: { node in
            Text(deleteMessage(for: node))
        }
        .errorAlert($errorMessage)
    }

    private var fileList: some View {
        List {
            Section {
                ForEach(children) { node in
                    NavigationLink(value: route(for: node)) {
                        FileRowContent(node: node, detail: rowDetail(node))
                    }
                    .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                        Button(role: .destructive) {
                            deleteTarget = node
                        } label: {
                            Label("Delete", systemImage: "trash")
                        }
                    }
                    .swipeActions(edge: .leading, allowsFullSwipe: false) {
                        Button {
                            sheet = .rename(node)
                        } label: {
                            Label("Rename", systemImage: "pencil")
                        }
                        .tint(Theme.brand)

                        Button {
                            sheet = .move(node)
                        } label: {
                            Label("Move", systemImage: "folder")
                        }
                        .tint(Theme.tint(named: "orange"))
                    }
                    .contextMenu {
                        Button {
                            sheet = .rename(node)
                        } label: {
                            Label("Rename", systemImage: "pencil")
                        }
                        Button {
                            sheet = .move(node)
                        } label: {
                            Label("Move…", systemImage: "folder")
                        }
                        Divider()
                        Button(role: .destructive) {
                            deleteTarget = node
                        } label: {
                            Label("Delete", systemImage: "trash")
                        }
                    }
                }
            } header: {
                if isRoot, let workspace = app.currentWorkspace {
                    Text("\(workspace.name) · \(children.count) item\(children.count == 1 ? "" : "s")")
                        .textCase(nil)
                }
            }
        }
        .listStyle(.insetGrouped)
        .animation(.default, value: children)
    }

    private var emptyState: some View {
        ContentUnavailableView {
            Label(isRoot ? "This workspace is empty" : "This folder is empty", systemImage: "folder")
        } description: {
            Text("Tap + to add a note or folder.")
        } actions: {
            Button("New note") { createNote() }
                .buttonStyle(.borderedProminent)
                .disabled(isCreatingNote)
        }
    }

    @ToolbarContentBuilder
    private var toolbarContent: some ToolbarContent {
        if isRoot {
            ToolbarItem(placement: .principal) {
                workspaceMenu
            }
        }
        ToolbarItem(placement: .topBarTrailing) {
            Menu {
                Button {
                    createNote()
                } label: {
                    Label("New Note", systemImage: "square.and.pencil")
                }
                Button {
                    sheet = .newFolder
                } label: {
                    Label("New Folder", systemImage: "folder.badge.plus")
                }
            } label: {
                Image(systemName: "plus")
            }
            .accessibilityLabel("Add")
            .disabled(isCreatingNote)
        }
    }

    private var workspaceMenu: some View {
        Menu {
            ForEach(app.workspaces) { workspace in
                Button {
                    switchWorkspace(workspace.id)
                } label: {
                    if workspace.id == app.currentWorkspace?.id {
                        Label(workspace.name, systemImage: "checkmark")
                    } else {
                        Text(workspace.name)
                    }
                }
            }
            Divider()
            Button {
                sheet = .newWorkspace
            } label: {
                Label("New Workspace…", systemImage: "plus")
            }
        } label: {
            HStack(spacing: 5) {
                Text(app.currentWorkspace?.name ?? "Workspace")
                    .font(.headline)
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                Image(systemName: "chevron.down")
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .accessibilityElement(children: .combine)
            .accessibilityLabel("Workspace, \(app.currentWorkspace?.name ?? "none"). Switch workspace")
        }
    }

    @ViewBuilder
    private func sheetContent(_ item: BrowserSheet) -> some View {
        switch item {
        case .newFolder:
            NameEntrySheet(title: "New Folder", placeholder: "Folder name", confirmLabel: "Create", initialValue: "") { name in
                _ = try await app.createFolder(parentID: parentID, name: name)
            }
        case .newWorkspace:
            NameEntrySheet(title: "New Workspace", placeholder: "Workspace name", confirmLabel: "Create", initialValue: "") { name in
                _ = try await app.createWorkspace(name: name)
            }
        case .rename(let node):
            NameEntrySheet(title: "Rename", placeholder: "Name", confirmLabel: "Save", initialValue: node.title) { name in
                try await app.renameFile(id: node.id, to: name)
            }
        case .move(let node):
            MoveSheet(file: node)
        }
    }

    private func route(for node: FileNode) -> FileRoute {
        switch node.kind {
        case .folder: return .folder(node.id)
        case .note: return .note(node.id)
        case .image, .pdf: return .attachment(node.id)
        }
    }

    private func rowDetail(_ node: FileNode) -> String {
        switch node.kind {
        case .folder:
            let count = app.files.filter { $0.parentID == node.id }.count
            return count == 0 ? "Empty" : "\(count) item\(count == 1 ? "" : "s")"
        case .note, .image, .pdf:
            return node.modifiedAt.map { DateText.relative($0) } ?? ""
        }
    }

    private var deleteTitle: String {
        guard let deleteTarget else { return "Delete" }
        return "Delete “\(deleteTarget.title)”?"
    }

    private func deleteMessage(for node: FileNode) -> String {
        node.kind == .folder ? "The folder and everything inside it will be removed." : "It will be removed from this workspace."
    }

    private func switchWorkspace(_ id: String) {
        guard id != app.currentWorkspace?.id else { return }
        Task {
            do {
                try await app.selectWorkspace(id: id)
                router.path.removeAll()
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
                let document = try await app.createNote(parentID: parentID)
                router.path.append(.note(document.id))
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func delete(_ node: FileNode) {
        Task {
            do {
                try await app.deleteFile(id: node.id)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

struct MoveSheet: View {
    let file: FileNode

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var errorMessage: String?
    @State private var isMoving = false

    var body: some View {
        let destinations = app.moveDestinations(for: file.id)
        NavigationStack {
            List {
                Section {
                    ForEach(Array(destinations.enumerated()), id: \.offset) { _, destination in
                        Button {
                            move(to: destination.id)
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: "folder")
                                    .foregroundStyle(Theme.brand)
                                Text(destination.title)
                                    .foregroundStyle(.primary)
                                Spacer(minLength: 0)
                            }
                            .padding(.leading, CGFloat(max(0, destination.depth - 1)) * 18)
                            .contentShape(Rectangle())
                        }
                        .disabled(isMoving)
                    }
                } header: {
                    Text("Move “\(file.title)” to")
                        .textCase(nil)
                } footer: {
                    if let errorMessage {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle("Move")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private func move(to parentID: String?) {
        guard !isMoving else { return }
        isMoving = true
        errorMessage = nil
        Task {
            do {
                try await app.moveFile(id: file.id, toParent: parentID)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
                isMoving = false
            }
        }
    }
}
