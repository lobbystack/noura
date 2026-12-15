import Foundation

// Value types shared between the SwiftUI shell and a NouraStore implementation.
// They mirror the snapshots the mobile-ffi crate exposes over UniFFI, so a
// store backed by the Rust kernel can return the same shapes without the views
// changing.

// MARK: - Workspace

struct UserProfile: Codable, Hashable, Sendable {
    var displayName: String
}

enum WorkspaceKind: String, Codable, Hashable, Sendable {
    case demo
    case local
}

struct WorkspaceSummary: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var name: String
    var detail: String
    var kind: WorkspaceKind
}

// MARK: - Files

enum FileKind: String, Codable, Hashable, Sendable {
    case folder
    case note
    case image
    case pdf

    var isAttachment: Bool { self == .image || self == .pdf }
}

struct FileNode: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var parentID: String?
    var title: String
    var kind: FileKind
    /// Nil when the store doesn't report timestamps, such as the kernel tree.
    var modifiedAt: Date?
    var byteSize: Int?
}

struct NoteProperty: Identifiable, Codable, Hashable, Sendable {
    var id: String { key }
    var key: String
    var value: String
}

struct NoteDocument: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var title: String
    var body: String
    var createdAt: Date
    var modifiedAt: Date
    var tags: [String]

    var wordCount: Int {
        body.split { $0.isWhitespace || $0.isNewline }.count
    }
}

// MARK: - Inbox

enum InboxItemKind: String, Codable, Hashable, Sendable {
    case task
    case note
}

struct InboxItem: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var kind: InboxItemKind
    var title: String
    var detail: String
    var symbol: String
    var noteID: String?
    var taskID: String?
    var projectName: String?
}

struct InboxState: Codable, Hashable, Sendable {
    var needsAttention: [InboxItem]
    var recent: [FileNode]
}

// MARK: - Search

enum SearchResultKind: String, Codable, Hashable, Sendable {
    case note
    case folder
    case attachment
    case task
    case project
}

struct SearchResult: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var kind: SearchResultKind
    var title: String
    var detail: String
    var snippet: String?
    var targetID: String
}

struct SearchGroup: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var title: String
    var results: [SearchResult]
}

// MARK: - Plugins

enum PluginPlatform: String, Codable, Hashable, Sendable, CaseIterable {
    case desktop
    case mobile
    case web

    var label: String {
        switch self {
        case .desktop: return "Desktop"
        case .mobile: return "Mobile"
        case .web: return "Web"
        }
    }

    var symbol: String {
        switch self {
        case .desktop: return "desktopcomputer"
        case .mobile: return "iphone"
        case .web: return "globe"
        }
    }
}

enum PluginAvailability: String, Codable, Hashable, Sendable {
    case available
    case desktopOnly
}

struct PluginInfo: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var name: String
    var summary: String
    var symbol: String
    var platforms: [PluginPlatform]
    var availability: PluginAvailability
    var tint: String
}

// MARK: - Tasks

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

// MARK: - AI

enum ChatRole: String, Codable, Hashable, Sendable {
    case user
    case assistant
}

struct ChatMessage: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var role: ChatRole
    var text: String
    var createdAt: Date
}

struct ChatThread: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var title: String
    var updatedAt: Date
}

// MARK: - Sync

enum SyncStatus: Hashable, Sendable {
    case localOnly
    case synced(Date)
    case offline

    var label: String {
        switch self {
        case .localOnly: return "Local only"
        case .synced: return "Synced"
        case .offline: return "Offline"
        }
    }
}

// MARK: - Errors

enum NouraStoreError: LocalizedError, Equatable {
    case notFound
    case invalidName
    case conflict(String)
    case kernel(String)
    case notSupported(String)

    var errorDescription: String? {
        switch self {
        case .notFound:
            return "That item is no longer in this workspace."
        case .invalidName:
            return "Enter a name first."
        case .conflict(let message), .kernel(let message), .notSupported(let message):
            return message
        }
    }
}
