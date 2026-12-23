import Foundation
@testable import Noura

struct TaskItem: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var title: String
    var done: Bool
    var due: Date?
    var projectID: String?
    var noteID: String?
    var createdAt: Date
}

// MARK: - Projects

enum ProjectStatus: String, Codable, Hashable, Sendable {
    case active
    case paused
    case done

    var label: String {
        switch self {
        case .active: return "Active"
        case .paused: return "Paused"
        case .done: return "Done"
        }
    }
}

struct ProjectItem: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var name: String
    var summary: String
    var status: ProjectStatus
    var due: Date?
    var noteIDs: [String]
    var tint: String
}

// MARK: - Calendar

struct CalendarEvent: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var title: String
    var start: Date
    var end: Date
    var isAllDay: Bool
    var location: String?
    var noteID: String?
    var color: String?
}
