import SwiftUI
import WidgetKit

struct NouraWidgetEntry: TimelineEntry {
    let date: Date
    let snapshot: WidgetWorkspaceSnapshot
}

struct NouraWidgetProvider: TimelineProvider {
    func placeholder(in context: Context) -> NouraWidgetEntry {
        NouraWidgetEntry(
            date: Date(),
            snapshot: WidgetWorkspaceSnapshot(
                workspaceID: "noura",
                workspaceName: "Noura",
                todayTasks: [
                    WidgetTaskSummary(id: "1", title: "Review project notes", dueText: "Today", isOverdue: false),
                    WidgetTaskSummary(id: "2", title: "Draft weekly summary", dueText: "Today", isOverdue: false)
                ],
                openTaskCount: 2,
                recentNoteTitle: "Weekly review",
                recentNoteID: nil,
                updatedAt: Date(),
                tasksKnown: true
            )
        )
    }

    func getSnapshot(in context: Context, completion: @escaping (NouraWidgetEntry) -> Void) {
        let snapshot = WidgetSnapshotStore.read()
        completion(NouraWidgetEntry(date: Date(), snapshot: snapshot))
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<NouraWidgetEntry>) -> Void) {
        let entry = NouraWidgetEntry(date: Date(), snapshot: WidgetSnapshotStore.read())
        // A second entry at midnight, so yesterday's list never passes for today's.
        let midnight = Calendar.current.startOfDay(for: Date().addingTimeInterval(86_400))
        let tomorrow = NouraWidgetEntry(date: midnight, snapshot: entry.snapshot)
        completion(Timeline(entries: [entry, tomorrow], policy: .after(Date().addingTimeInterval(1800))))
    }
}

struct QuickCaptureWidget: Widget {
    let kind = "QuickCaptureWidget"

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: NouraWidgetProvider()) { entry in
            QuickCaptureWidgetView(entry: entry)
                .containerBackground(.fill.tertiary, for: .widget)
        }
        .configurationDisplayName(L10n.tr("Quick Capture"))
        .description(L10n.tr("Create a note or jump to Files, Tasks, or Search."))
        .supportedFamilies([.systemSmall, .systemMedium, .accessoryCircular, .accessoryRectangular])
    }
}

struct TodayTasksWidget: Widget {
    let kind = "TodayTasksWidget"

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: NouraWidgetProvider()) { entry in
            TodayTasksWidgetView(entry: entry)
                .containerBackground(.fill.tertiary, for: .widget)
        }
        .configurationDisplayName(L10n.tr("Today Tasks"))
        .description(L10n.tr("See today's tasks and capture a new note."))
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
    }
}

private enum NouraDeepLink {
    static let capture = URL(string: "noura://capture")!
    static let captureTask = URL(string: "noura://capture?mode=task")!
    static let files = URL(string: "noura://files")!
    static let search = URL(string: "noura://search")!
    static let tasks = URL(string: "noura://plugins/tasks")!

    static func workspace(id: String) -> URL {
        let encoded = id.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? ""
        if encoded.isEmpty {
            return URL(string: "noura://workspace")!
        }
        return URL(string: "noura://workspace/\(encoded)")!
    }
}

private struct QuickCaptureWidgetView: View {
    @Environment(\.widgetFamily) private var family
    let entry: NouraWidgetEntry

    private let brandColor = Color(red: 0.34, green: 0.42, blue: 0.90)

    var body: some View {
        switch family {
        case .accessoryCircular:
            ZStack {
                AccessoryWidgetBackground()
                Image(systemName: "square.and.pencil")
                    .font(.system(size: 18, weight: .semibold))
            }
            .widgetURL(NouraDeepLink.capture)
            .accessibilityLabel(L10n.tr("New note"))

        case .accessoryRectangular:
            HStack(spacing: 8) {
                Image(systemName: "square.and.pencil")
                    .font(.headline)
                VStack(alignment: .leading, spacing: 2) {
                    Text(L10n.tr("New note"))
                        .font(.headline)
                    Text(entry.snapshot.workspaceName)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                Spacer(minLength: 0)
            }
            .widgetURL(NouraDeepLink.capture)

        case .systemSmall:
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Image(systemName: "square.and.pencil")
                        .font(.title3.weight(.semibold))
                        .foregroundStyle(brandColor)
                    Spacer()
                    Text(entry.snapshot.workspaceName)
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                Spacer(minLength: 0)
                Text(L10n.tr("New note"))
                    .font(.headline)
                    .foregroundStyle(.primary)
                if let recent = entry.snapshot.recentNoteTitle, !recent.isEmpty {
                    Text(recent)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .widgetURL(NouraDeepLink.capture)

        default:
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Link(destination: NouraDeepLink.workspace(id: entry.snapshot.workspaceID)) {
                        Text(entry.snapshot.workspaceName)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.primary)
                            .lineLimit(1)
                    }
                    Spacer()
                    if entry.snapshot.openTaskCount > 0, entry.snapshot.knowsTasks(on: entry.date) {
                        Text(L10n.format("%d due", entry.snapshot.openTaskCount))
                            .font(.caption.weight(.medium))
                            .foregroundStyle(.secondary)
                    }
                }

                HStack(spacing: 8) {
                    actionTile(title: L10n.tr("New note"), symbol: "square.and.pencil", destination: NouraDeepLink.capture, tint: brandColor)
                    actionTile(title: L10n.tr("Tasks"), symbol: "checklist", destination: NouraDeepLink.captureTask, tint: .green)
                    actionTile(title: L10n.tr("Files"), symbol: "folder", destination: NouraDeepLink.files, tint: .orange)
                    actionTile(title: L10n.tr("Search"), symbol: "magnifyingglass", destination: NouraDeepLink.search, tint: .indigo)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }

    private func actionTile(title: String, symbol: String, destination: URL, tint: Color) -> some View {
        Link(destination: destination) {
            VStack(spacing: 6) {
                Image(systemName: symbol)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(tint)
                Text(title)
                    .font(.caption2.weight(.medium))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .padding(.vertical, 8)
            .background(Color.secondary.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
    }
}

private struct TodayTasksWidgetView: View {
    @Environment(\.widgetFamily) private var family
    let entry: NouraWidgetEntry

    private let brandColor = Color(red: 0.34, green: 0.42, blue: 0.90)

    private var visibleLimit: Int {
        switch family {
        case .systemSmall: return 2
        case .systemMedium: return 3
        case .systemLarge: return 7
        default: return 3
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Link(destination: NouraDeepLink.tasks) {
                    HStack(spacing: 5) {
                        Image(systemName: "checklist")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.green)
                        Text(L10n.tr("Today"))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.primary)
                    }
                }
                Spacer()
                if family != .systemSmall {
                    Link(destination: NouraDeepLink.workspace(id: entry.snapshot.workspaceID)) {
                        Text(entry.snapshot.workspaceName)
                            .font(.caption2.weight(.medium))
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                }
                Link(destination: NouraDeepLink.capture) {
                    Image(systemName: "square.and.pencil")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(brandColor)
                }
                .accessibilityLabel(L10n.tr("New note"))
            }

            if !entry.snapshot.knowsTasks(on: entry.date) {
                Spacer(minLength: 0)
                Text(L10n.tr("Open Noura to see today's tasks"))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                Spacer(minLength: 0)
            } else if entry.snapshot.todayTasks.isEmpty {
                Spacer(minLength: 0)
                VStack(alignment: .leading, spacing: 2) {
                    Text(L10n.tr("No tasks today"))
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(.primary)
                    Text(L10n.tr("Tap to open Tasks"))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
            } else {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(entry.snapshot.todayTasks.prefix(visibleLimit)) { task in
                        HStack(spacing: 6) {
                            Image(systemName: "circle")
                                .font(.caption)
                                .foregroundStyle(task.isOverdue ? Color.orange : Color.green)
                            Text(task.title)
                                .font(.caption)
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                            Spacer(minLength: 0)
                            if family != .systemSmall, let due = task.dueText, !due.isEmpty {
                                Text(due)
                                    .font(.caption2)
                                    .foregroundStyle(task.isOverdue ? .orange : .secondary)
                            }
                        }
                    }
                }
                Spacer(minLength: 0)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .widgetURL(NouraDeepLink.tasks)
    }
}
