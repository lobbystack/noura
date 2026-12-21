import SwiftUI

struct ProjectsScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome

    @State private var showingNewProject = false
    @State private var deleteTarget: ProjectItem?
    @State private var errorMessage: String?
    @State private var openedProject: ProjectItem?

    var body: some View {
        Group {
            if app.projects.isEmpty {
                ContentUnavailableView {
                    Label(L10n.tr("No projects yet"), systemImage: "square.stack.3d.up")
                } description: {
                    Text(L10n.tr("Create a project to group tasks and notes."))
                } actions: {
                    Button(L10n.tr("New project")) { showingNewProject = true }
                        .buttonStyle(.borderedProminent)
                }
            } else {
                List {
                    Section {
                        ForEach(app.projects) { project in
                            NavigationLink(value: ProjectRoute(id: project.id)) {
                                ProjectRow(project: project, tasks: app.tasks(forProject: project.id))
                            }
                            .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                                Button(role: .destructive) {
                                    deleteTarget = project
                                } label: {
                                    Label(L10n.tr("Delete"), systemImage: "trash")
                                }
                            }
                            .contextMenu {
                                Button(role: .destructive) {
                                    deleteTarget = project
                                } label: {
                                    Label(L10n.tr("Delete"), systemImage: "trash")
                                }
                            }
                        }
                    }
                }
                .listStyle(.insetGrouped)
                .animation(.default, value: app.projects)
            }
        }
        .background(Theme.groupedBackground)
        .navigationTitle(L10n.tr("Projects"))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    showingNewProject = true
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel(L10n.tr("New project"))

                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .sheet(isPresented: $showingNewProject) {
            NewProjectSheet()
        }
        .navigationDestination(item: $openedProject) { project in
            ProjectDetailView(projectID: project.id)
        }
        .onAppear { consumePendingProject() }
        .onChange(of: app.pendingProjectID) { _, _ in consumePendingProject() }
        .confirmationDialog(
            deleteTitle,
            isPresented: Binding(
                get: { deleteTarget != nil },
                set: { if !$0 { deleteTarget = nil } }
            ),
            titleVisibility: .visible,
            presenting: deleteTarget
        ) { project in
            Button(L10n.tr("Delete"), role: .destructive) { delete(project) }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: { _ in
            Text(L10n.tr("Its tasks stay in the workspace without a project."))
        }
        .errorAlert($errorMessage)
    }

    private var deleteTitle: String {
        guard let deleteTarget else { return "Delete" }
        return "Delete “\(deleteTarget.name)”?"
    }

    private func delete(_ project: ProjectItem) {
        Task {
            do {
                try await app.deleteProject(id: project.id)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func consumePendingProject() {
        guard let id = app.pendingProjectID else { return }
        app.pendingProjectID = nil
        if let project = app.projects.first(where: { $0.id == id }) {
            openedProject = project
        }
    }
}

private struct ProjectRow: View {
    let project: ProjectItem
    let tasks: [TaskItem]

    private var doneCount: Int {
        tasks.filter(\.done).count
    }

    private var progress: Double {
        tasks.isEmpty ? 0 : Double(doneCount) / Double(tasks.count)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(project.name)
                    .font(.headline)
                    .foregroundStyle(.primary)
                Spacer(minLength: 8)
                StatusChip(title: project.status.label, tint: tint)
            }
            if !project.summary.isEmpty {
                Text(project.summary)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
            }
            if !tasks.isEmpty {
                ProgressView(value: progress)
                    .tint(tint)
                Text("\(doneCount) of \(tasks.count) done")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else if let due = project.due {
                Text(DateText.dueLabel(due) ?? "")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            if let due = project.due, !tasks.isEmpty {
                Text(DateText.dueLabel(due) ?? "")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 4)
    }

    private var tint: Color {
        Theme.tint(named: project.tint)
    }
}

struct ProjectDetailView: View {
    let projectID: String

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    @State private var showingNewTask = false
    @State private var showingDelete = false
    @State private var errorMessage: String?

    private var project: ProjectItem? {
        app.projects.first { $0.id == projectID }
    }

    private var tasks: [TaskItem] {
        app.tasks(forProject: projectID).sorted { lhs, rhs in
            if lhs.done != rhs.done { return !lhs.done }
            return (lhs.due ?? .distantFuture) < (rhs.due ?? .distantFuture)
        }
    }

    var body: some View {
        Group {
            if let project {
                content(project)
            } else {
                ContentUnavailableView(
                    L10n.tr("Project not found"),
                    systemImage: "square.stack.3d.up",
                    description: Text(L10n.tr("It may have been deleted."))
                )
            }
        }
        .navigationTitle(project?.name ?? "Project")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .hidesUniversalNewButton()
        .toolbar {
            if project != nil {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        showingNewTask = true
                    } label: {
                        Image(systemName: "plus")
                    }
                    .accessibilityLabel(L10n.tr("New task"))
                }
            }
        }
        .sheet(isPresented: $showingNewTask) {
            NewTaskSheet(projectID: projectID)
        }
        .confirmationDialog(
            "Delete “\(project?.name ?? "project")”?",
            isPresented: $showingDelete,
            titleVisibility: .visible
        ) {
            Button(L10n.tr("Delete"), role: .destructive) { deleteProject() }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: {
            Text(L10n.tr("Its tasks stay in the workspace without a project."))
        }
        .errorAlert($errorMessage)
    }

    @ViewBuilder
    private func content(_ project: ProjectItem) -> some View {
        let tint = Theme.tint(named: project.tint)
        let linkedTasks = tasks
        let doneCount = linkedTasks.filter(\.done).count
        let noteNodes = project.noteIDs.compactMap { app.file(id: $0) }

        List {
            Section {
                VStack(alignment: .leading, spacing: 10) {
                    if !project.summary.isEmpty {
                        Text(project.summary)
                            .font(.body)
                            .foregroundStyle(.secondary)
                    }
                    HStack(spacing: 10) {
                        StatusChip(title: project.status.label, tint: tint)
                        if let due = project.due {
                            Label(DateText.dueLabel(due) ?? "", systemImage: "calendar")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 0)
                    }
                    if !linkedTasks.isEmpty {
                        ProgressView(value: Double(doneCount), total: Double(linkedTasks.count))
                            .tint(tint)
                        Text("\(doneCount) of \(linkedTasks.count) tasks done")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                .padding(.vertical, 4)
            }

            Section(L10n.tr("Tasks")) {
                if linkedTasks.isEmpty {
                    QuietEmptyRow(text: "No tasks in this project yet.")
                        .listRowBackground(Color.clear)
                } else {
                    ForEach(linkedTasks) { task in
                        HStack(spacing: 12) {
                            Button {
                                toggle(task)
                            } label: {
                                Image(systemName: task.done ? "checkmark.circle.fill" : "circle")
                                    .font(.system(size: 21, weight: .regular))
                                    .foregroundStyle(task.done ? Theme.tint(named: "green") : Color.secondary)
                                    .frame(width: 30, height: 38)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(task.done ? "Reopen \(task.title)" : "Complete \(task.title)")

                            VStack(alignment: .leading, spacing: 2) {
                                Text(task.title)
                                    .strikethrough(task.done)
                                    .foregroundStyle(task.done ? .secondary : .primary)
                                if let due = DateText.dueLabel(task.due) {
                                    Text(due)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                            }
                            Spacer(minLength: 0)
                        }
                    }
                    .onDelete { offsets in
                        let ids = offsets.map { linkedTasks[$0].id }
                        for id in ids { deleteTask(id) }
                    }
                }
            }

            Section(L10n.tr("Notes")) {
                if noteNodes.isEmpty {
                    QuietEmptyRow(text: "No notes linked yet.")
                        .listRowBackground(Color.clear)
                } else {
                    ForEach(noteNodes) { node in
                        NavigationLink(value: FileRoute.note(node.id)) {
                            FileRowContent(node: node, detail: node.modifiedAt.map { DateText.relative($0) })
                        }
                    }
                }
            }

            Section {
                Button(role: .destructive) {
                    showingDelete = true
                } label: {
                    Text(L10n.tr("Delete Project"))
                }
            }
        }
        .listStyle(.insetGrouped)
    }

    private func toggle(_ task: TaskItem) {
        Task {
            do {
                try await app.toggleTask(id: task.id)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func deleteTask(_ id: String) {
        Task {
            do {
                try await app.deleteTask(id: id)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func deleteProject() {
        Task {
            do {
                try await app.deleteProject(id: projectID)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

struct NewProjectSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    @State private var name = ""
    @State private var summary = ""
    @State private var hasDueDate = false
    @State private var dueDate = Date()
    @State private var errorMessage: String?
    @State private var isSaving = false
    @FocusState private var isFocused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(L10n.tr("Name"), text: $name)
                        .focused($isFocused)
                        .submitLabel(.next)
                }
                Section {
                    TextField(L10n.tr("Summary"), text: $summary, axis: .vertical)
                        .lineLimit(2...4)
                }
                Section {
                    Toggle("Due date", isOn: $hasDueDate.animation())
                    if hasDueDate {
                        DatePicker("Due", selection: $dueDate, displayedComponents: .date)
                    }
                }
            }
            .navigationTitle(L10n.tr("New Project"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Create")) { save() }
                        .disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || isSaving)
                }
            }
        }
        .presentationDetents([.medium, .large])
        .onAppear {
            Task {
                try? await Task.sleep(nanoseconds: 300_000_000)
                isFocused = true
            }
        }
        .errorAlert($errorMessage)
    }

    private func save() {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !isSaving else { return }
        isSaving = true
        Task {
            do {
                _ = try await app.addProject(name: trimmed, summary: summary, due: hasDueDate ? dueDate : nil)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
                isSaving = false
            }
        }
    }
}
