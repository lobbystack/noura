import SwiftUI

private enum TaskLayout: String, CaseIterable {
    case list
    case board

    var title: String {
        switch self {
        case .list: return "List"
        case .board: return "Board"
        }
    }
}

private struct TaskSectionModel: Identifiable {
    let id: String
    let title: String
    let tasks: [TaskItem]
}

struct TasksScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome

    @State private var layout: TaskLayout = .list
    @State private var showingNewTask = false
    @State private var deleteTarget: TaskItem?
    @State private var errorMessage: String?

    var body: some View {
        VStack(spacing: 0) {
            Picker(L10n.tr("View"), selection: $layout) {
                ForEach(TaskLayout.allCases, id: \.self) { option in
                    Text(option.title).tag(option)
                }
            }
            .pickerStyle(.segmented)
            .padding(.horizontal, 16)
            .padding(.bottom, 10)

            if layout == .list {
                listContent
            } else {
                boardContent
            }
        }
        .background(Theme.groupedBackground)
        .navigationTitle(L10n.tr("Tasks"))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    showingNewTask = true
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel(L10n.tr("New task"))

                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .sheet(isPresented: $showingNewTask) {
            NewTaskSheet()
        }
        .confirmationDialog(
            deleteTitle,
            isPresented: Binding(
                get: { deleteTarget != nil },
                set: { if !$0 { deleteTarget = nil } }
            ),
            titleVisibility: .visible,
            presenting: deleteTarget
        ) { task in
            Button(L10n.tr("Delete"), role: .destructive) { delete(task) }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: { _ in
            Text(L10n.tr("The task will be removed from this workspace."))
        }
        .errorAlert($errorMessage)
    }

    // MARK: - Data groups

    private var sections: [TaskSectionModel] {
        let calendar = Calendar.current
        let today = calendar.startOfDay(for: Date())
        let open = app.tasks.filter { !$0.done }

        let overdue = open.filter { task in
            guard let due = task.due else { return false }
            return due < today && !calendar.isDateInToday(due)
        }.sorted { ($0.due ?? .distantPast) < ($1.due ?? .distantPast) }

        let dueToday = open.filter { task in
            guard let due = task.due else { return false }
            return calendar.isDateInToday(due)
        }.sorted { ($0.due ?? .distantPast) < ($1.due ?? .distantPast) }

        let upcoming = open.filter { task in
            guard let due = task.due else { return false }
            return due >= today && !calendar.isDateInToday(due)
        }.sorted { ($0.due ?? .distantPast) < ($1.due ?? .distantPast) }

        let noDate = open.filter { $0.due == nil }

        var result: [TaskSectionModel] = []
        if !overdue.isEmpty {
            result.append(TaskSectionModel(id: "overdue", title: "Overdue", tasks: overdue))
        }
        if !dueToday.isEmpty {
            result.append(TaskSectionModel(id: "today", title: "Today", tasks: dueToday))
        }
        if !upcoming.isEmpty {
            result.append(TaskSectionModel(id: "upcoming", title: "Upcoming", tasks: upcoming))
        }
        if !noDate.isEmpty {
            result.append(TaskSectionModel(id: "nodate", title: "No date", tasks: noDate))
        }
        return result
    }

    private var completedTasks: [TaskItem] {
        app.tasks.filter(\.done).sorted { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
    }

    private var columns: [TaskSectionModel] {
        let calendar = Calendar.current
        let today = calendar.startOfDay(for: Date())
        let open = app.tasks.filter { !$0.done }

        let todayTasks = open.filter { task in
            guard let due = task.due else { return false }
            return due < today.addingTimeInterval(24 * 3600) && calendar.isDate(due, inSameDayAs: today) || (task.due ?? today) < today
        }.sorted { ($0.due ?? .distantPast) < ($1.due ?? .distantPast) }

        let upcoming = open.filter { task in
            guard let due = task.due else { return false }
            return due >= today.addingTimeInterval(24 * 3600) && !calendar.isDateInToday(due)
        }.sorted { ($0.due ?? .distantPast) < ($1.due ?? .distantPast) }

        let noDate = open.filter { $0.due == nil }

        return [
            TaskSectionModel(id: "today", title: "Today", tasks: todayTasks),
            TaskSectionModel(id: "upcoming", title: "Upcoming", tasks: upcoming),
            TaskSectionModel(id: "nodate", title: "No date", tasks: noDate),
            TaskSectionModel(id: "done", title: "Done", tasks: completedTasks)
        ]
    }

    // MARK: - List

    private var listContent: some View {
        Group {
            if app.tasks.isEmpty {
                ContentUnavailableView {
                    Label(L10n.tr("No tasks yet"), systemImage: "checklist")
                } description: {
                    Text(L10n.tr("Add a task to plan your day."))
                } actions: {
                    Button(L10n.tr("New task")) { showingNewTask = true }
                        .buttonStyle(.borderedProminent)
                }
            } else {
                List {
                    ForEach(sections) { section in
                        Section(section.title) {
                            ForEach(section.tasks) { task in
                                taskRow(task)
                            }
                        }
                    }
                    if !completedTasks.isEmpty {
                        Section(L10n.tr("Completed")) {
                            ForEach(completedTasks) { task in
                                taskRow(task)
                            }
                        }
                    }
                }
                .listStyle(.insetGrouped)
                .animation(.default, value: app.tasks)
            }
        }
    }

    private func taskRow(_ task: TaskItem) -> some View {
        HStack(alignment: .center, spacing: 12) {
            Button {
                toggle(task)
            } label: {
                Image(systemName: task.done ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 22, weight: .regular))
                    .foregroundStyle(task.done ? Theme.tint(named: "green") : Color.secondary)
                    .frame(width: 32, height: 40)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(task.done ? "Reopen \(task.title)" : "Complete \(task.title)")

            if let noteID = task.noteID {
                NavigationLink(value: FileRoute.note(noteID)) {
                    TaskRowText(task: task, projectName: app.projectName(for: task.projectID))
                }
                .buttonStyle(.plain)
            } else {
                TaskRowText(task: task, projectName: app.projectName(for: task.projectID))
                Spacer(minLength: 0)
            }
        }
        .padding(.vertical, 2)
        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
            Button(role: .destructive) {
                deleteTarget = task
            } label: {
                Label(L10n.tr("Delete"), systemImage: "trash")
            }
        }
        .contextMenu {
            Button {
                toggle(task)
            } label: {
                Label(task.done ? "Reopen" : "Mark Done", systemImage: task.done ? "arrow.uturn.backward.circle" : "checkmark.circle")
            }
            if let noteID = task.noteID {
                Button {
                    app.selectedTab = .files
                } label: {
                    Label("Note: \(app.file(id: noteID)?.title ?? "Open")", systemImage: "doc.text")
                }
                .disabled(true)
            }
            Divider()
            Button(role: .destructive) {
                deleteTarget = task
            } label: {
                Label(L10n.tr("Delete"), systemImage: "trash")
            }
        }
    }

    // MARK: - Board

    private var boardContent: some View {
        GeometryReader { geometry in
            let columnWidth = max(220, geometry.size.width - 56)
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(alignment: .top, spacing: 12) {
                    ForEach(columns) { column in
                        boardColumn(column, width: columnWidth)
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 4)
                .scrollTargetLayout()
            }
            .scrollTargetBehavior(.viewAligned)
        }
    }

    private func boardColumn(_ column: TaskSectionModel, width: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(column.title)
                    .font(.subheadline.weight(.semibold))
                Text("\(column.tasks.count)")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                Spacer()
            }
            if column.tasks.isEmpty {
                Text(L10n.tr("Nothing here."))
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .padding(.vertical, 8)
            } else {
                ForEach(column.tasks) { task in
                    boardCard(task)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(12)
        .frame(width: width, alignment: .leading)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .fill(Color(uiColor: .secondarySystemGroupedBackground))
        )
    }

    private func boardCard(_ task: TaskItem) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top, spacing: 8) {
                Button {
                    toggle(task)
                } label: {
                    Image(systemName: task.done ? "checkmark.circle.fill" : "circle")
                        .font(.system(size: 19, weight: .regular))
                        .foregroundStyle(task.done ? Theme.tint(named: "green") : Color.secondary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(task.done ? "Reopen \(task.title)" : "Complete \(task.title)")

                VStack(alignment: .leading, spacing: 3) {
                    Text(task.title)
                        .font(.subheadline)
                        .foregroundStyle(task.done ? .secondary : .primary)
                        .strikethrough(task.done)
                        .multilineTextAlignment(.leading)
                    let detail = boardDetail(task)
                    if !detail.isEmpty {
                        Text(detail)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                Spacer(minLength: 0)
            }
            if let noteID = task.noteID {
                NavigationLink(value: FileRoute.note(noteID)) {
                    Label(L10n.tr("Open note"), systemImage: "doc.text")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(Theme.brand)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: 11, style: .continuous)
                .fill(Theme.cardBackground)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 11, style: .continuous)
                .stroke(Theme.cardStroke, lineWidth: 1)
        )
        .contextMenu {
            Button(role: .destructive) {
                deleteTarget = task
            } label: {
                Label(L10n.tr("Delete"), systemImage: "trash")
            }
        }
    }

    private func boardDetail(_ task: TaskItem) -> String {
        [app.projectName(for: task.projectID), DateText.dueLabel(task.due)]
            .compactMap { $0 }
            .joined(separator: " · ")
    }

    private var deleteTitle: String {
        guard let deleteTarget else { return "Delete" }
        return "Delete “\(deleteTarget.title)”?"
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

    private func delete(_ task: TaskItem) {
        Task {
            do {
                try await app.deleteTask(id: task.id)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

private struct TaskRowText: View {
    let task: TaskItem
    let projectName: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(task.title)
                .font(.body)
                .foregroundStyle(task.done ? .secondary : .primary)
                .strikethrough(task.done)
                .multilineTextAlignment(.leading)
            let detail = detailText
            if !detail.isEmpty {
                Text(detail)
                    .font(.caption)
                    .foregroundStyle(detailTint)
                    .lineLimit(1)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }

    private var detailText: String {
        [projectName, DateText.dueLabel(task.due)]
            .compactMap { $0 }
            .joined(separator: " · ")
    }

    private var detailTint: Color {
        guard !task.done, let due = task.due else { return .secondary }
        if DateText.dayBucket(due) == .today || DateText.dayBucket(due) == .overdue {
            return Theme.tint(named: "orange")
        }
        return .secondary
    }
}

struct NewTaskSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    @State private var title = ""
    @State private var hasDueDate = false
    @State private var dueDate = Date()
    @State private var projectID: String?
    @State private var errorMessage: String?
    @State private var isSaving = false
    @FocusState private var isFocused: Bool

    init(projectID: String? = nil) {
        _projectID = State(initialValue: projectID)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(L10n.tr("Task"), text: $title)
                        .focused($isFocused)
                        .submitLabel(.done)
                        .onSubmit(save)
                }
                Section {
                    Toggle("Due date", isOn: $hasDueDate.animation())
                    if hasDueDate {
                        DatePicker("Due", selection: $dueDate, displayedComponents: [.date, .hourAndMinute])
                    }
                    Picker("Project", selection: $projectID) {
                        Text(L10n.tr("None")).tag(String?.none)
                        ForEach(app.projects) { project in
                            Text(project.name).tag(String?.some(project.id))
                        }
                    }
                }
            }
            .navigationTitle(L10n.tr("New Task"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Add")) { save() }
                        .disabled(title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || isSaving)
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
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !isSaving else { return }
        isSaving = true
        Task {
            do {
                _ = try await app.addTask(title: trimmed, due: hasDueDate ? dueDate : nil, projectID: projectID)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
                isSaving = false
            }
        }
    }
}
