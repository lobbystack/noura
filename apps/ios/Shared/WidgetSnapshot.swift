import Foundation

struct WidgetTaskSummary: Codable, Hashable, Sendable, Identifiable {
    var id: String
    var title: String
    var dueText: String?
    var isOverdue: Bool
}

struct WidgetWorkspaceSnapshot: Codable, Hashable, Sendable {
    var workspaceID: String
    var workspaceName: String
    var todayTasks: [WidgetTaskSummary]
    var openTaskCount: Int
    var recentNoteTitle: String?
    var recentNoteID: String?
    var updatedAt: Date
    /// False when Tasks was off or couldn't be read, so an empty list isn't
    /// shown as a free day.
    var tasksKnown: Bool?

    /// Whether `todayTasks` still describes `date`.
    func knowsTasks(on date: Date, calendar: Calendar = .current) -> Bool {
        tasksKnown == true && calendar.isDate(updatedAt, inSameDayAs: date)
    }

    static let empty = WidgetWorkspaceSnapshot(
        workspaceID: "",
        workspaceName: "Noura",
        todayTasks: [],
        openTaskCount: 0,
        recentNoteTitle: nil,
        recentNoteID: nil,
        updatedAt: .distantPast,
        tasksKnown: false
    )
}

/// Read-only derived cache stored in the shared App Group container so
/// WidgetKit extensions can render Today Tasks and workspace context without
/// touching SQLite. Canonical state always remains in workspace Markdown files.
enum WidgetSnapshotStore {
    static func read(fileManager: FileManager = .default) -> WidgetWorkspaceSnapshot {
        guard let url = NouraAppGroup.widgetSnapshotURL(fileManager: fileManager),
              let data = try? Data(contentsOf: url),
              let decoded = try? JSONDecoder().decode(WidgetWorkspaceSnapshot.self, from: data) else {
            return .empty
        }
        return decoded
    }

    static func write(_ snapshot: WidgetWorkspaceSnapshot, fileManager: FileManager = .default) {
        guard let url = NouraAppGroup.widgetSnapshotURL(fileManager: fileManager) else { return }
        let directory = url.deletingLastPathComponent()
        try? fileManager.createDirectory(at: directory, withIntermediateDirectories: true)
        guard let data = try? JSONEncoder().encode(snapshot) else { return }
        try? data.write(to: url, options: [.atomic])
    }
}
