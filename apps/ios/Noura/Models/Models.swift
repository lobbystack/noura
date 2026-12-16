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

// MARK: - Account and Sync v2

struct AccountDeviceView: Identifiable, Hashable, Sendable {
    let device: String
    let fingerprint: String
    let title: String
    let how: String
    let thisDevice: Bool
    let recovery: Bool
    let removed: Bool
    var id: String { device + fingerprint }
}

struct AccountAlertView: Identifiable, Hashable, Sendable {
    let text: String
    let endSessions: String?
    let checkAgain: String?
    let id = UUID()
}

struct AccountWorkspaceView: Identifiable, Hashable, Sendable {
    let workspace: String
    let name: String
    let folder: String?
    var id: String { workspace }
}

struct AccountRequestView: Identifiable, Hashable, Sendable {
    let device: String
    let label: String
    let fingerprint: String
    var id: String { device + fingerprint }
}

struct AccountApprovalView: Hashable, Sendable {
    let device: String
    let label: String
    let fingerprint: String
    let code: String?
}

struct AccountSignOutView: Hashable, Sendable {
    let lastDevice: Bool
}

struct AccountPlanView: Hashable, Sendable {
    let name: String
    let usage: String
    let pastDue: Bool
    let paid: Bool
}

struct AccountResetWaitView: Identifiable, Hashable, Sendable {
    let workspace: String
    let code: String?
    let confirmed: Bool
    let setUpAgain: Bool
    var id: String { workspace }
}

struct AccountRemovalChoiceView: Identifiable, Hashable, Sendable {
    let device: String
    let label: String
    let keepable: Bool
    let keep: Bool
    var id: String { device }
}

struct AccountRemovalView: Hashable, Sendable {
    let target: String
    let label: String
    let withIt: [AccountRemovalChoiceView]
}

struct AccountKitView: Hashable, Sendable {
    let path: String
    let secret: String
}

struct AccountRecoveryView: Hashable, Sendable {
    let changes: [String]
    let members: [String]
    let unverified: [String]
    let devices: [String]
}

struct AccountSignedInView: Hashable, Sendable {
    let devices: [AccountDeviceView]
    let alerts: [AccountAlertView]
    let workspaces: [AccountWorkspaceView]
    let requests: [AccountRequestView]
    let approval: AccountApprovalView?
    let removal: AccountRemovalView?
    let signOut: AccountSignOutView?
    let kit: AccountKitView?
    let offerKit: Bool
    let plan: AccountPlanView?
    let resetFingerprint: String?
    let resetWaits: [AccountResetWaitView]
    let resetRequests: [AccountRequestView]
    let resetApproval: AccountApprovalView?
    let addedMembers: [String]
    let removedChanges: [String]
}

enum AccountPhaseView: Hashable, Sendable {
    case signedOut
    case signingIn(userCode: String)
    case waitingForApproval(fingerprint: String, code: String?, confirmed: Bool)
    case recovering(AccountRecoveryView)
    case signedIn(AccountSignedInView)
    case resetCode
    case kitLost
    case chainStopped
    case removed(by: String)
    case retired(fingerprint: String)

    var isSignedIn: Bool {
        if case .signedIn = self { return true }
        return false
    }

    var isWaitingForApproval: Bool {
        if case .waitingForApproval = self { return true }
        return false
    }

    var signingInCode: String? {
        if case .signingIn(let code) = self { return code }
        return nil
    }
}

struct AccountInvitationView: Hashable, Sendable {
    let workspace: String
    let inviter: String
    let role: String
    let stage: String
    let fingerprint: String?
    let code: String?
    let confirmed: Bool
    let downloading: Bool?
}

struct AccountState: Hashable, Sendable {
    var server: String = "https://sync.noura.app"
    var serverProblem: String?
    var phase: AccountPhaseView = .signedOut
    var busy: Bool = false
    var problem: String?
    var canRetry: Bool = false
    var reconnecting: Bool = false
    var invitation: AccountInvitationView?

    var signedIn: AccountSignedInView? {
        if case .signedIn(let view) = phase { return view }
        return nil
    }
}

enum AccountCommand: Hashable, Sendable {
    case setServer(String)
    case signIn
    case cancelSignIn
    case retry
    case confirmCode
    case approve(Int)
    case confirmApproval
    case cancelApproval
    case remove(String)
    case toggleKeep(String)
    case confirmRemove
    case cancelRemove
    case endSessions(String)
    case dismissKit
    case confirmRecovery
    case openInvitation(String)
    case acceptInvitation
    case confirmInvitationCode
    case cancelInvitation
    case download(workspace: String, folder: String)
    case downloadInvited(folder: String)
    case cancelDownload
    case checkChainAgain(String)
    case startReset
    case confirmReset(String)
    case confirmResetWait(Int)
    case setUpAfterReset(Int)
    case acceptReset(Int)
    case confirmAcceptReset
    case cancelAcceptReset
    case signOut
    case confirmSignOut
    case cancelSignOut
    case upgrade
    case manageBilling
    case keepSynced(String)
}

enum SyncPhaseView: Hashable, Sendable {
    case unavailable
    case off
    case on
    case paused
    case unreachable
    case notConnected
    case accountLost

    var label: String {
        switch self {
        case .unavailable: return "Sign in to sync"
        case .off: return "Not synced"
        case .on: return "Syncing"
        case .paused: return "Paused"
        case .unreachable: return "Offline"
        case .notConnected: return "Not connected"
        case .accountLost: return "Account lost"
        }
    }
}

struct SyncConflictBranchView: Identifiable, Hashable, Sendable {
    let label: String
    let device: String
    let counter: UInt64
    var id: String { "\(device):\(counter)" }
}

struct SyncConflictView: Identifiable, Hashable, Sendable {
    let rid: String
    let path: String
    let branches: [SyncConflictBranchView]
    var id: String { rid + path }
}

struct SyncStoppedNoteView: Identifiable, Hashable, Sendable {
    let rid: String
    let path: String
    let outside: Bool
    var id: String { rid + path }
}

struct SyncHeldView: Identifiable, Hashable, Sendable {
    let rid: String
    let path: String
    var id: String { rid + path }
}

struct SyncHeldRootView: Identifiable, Hashable, Sendable {
    let folder: String
    let files: [String]
    let people: Int
    let restore: String?
    var id: String { folder }
}

struct SyncArchivedView: Identifiable, Hashable, Sendable {
    let index: Int
    let path: String
    var id: Int { index }
}

struct SyncRestoreView: Hashable, Sendable {
    let line: String
    let resetDevices: Bool
    let setUpAgain: Bool
    let writtenAgain: [String]
    let toReview: [String]
}

struct SyncWorkspaceOptionView: Identifiable, Hashable, Sendable {
    let workspace: String
    let name: String
    var id: String { workspace }
}

struct SyncState: Hashable, Sendable {
    var phase: SyncPhaseView = .unavailable
    var pending: Int = 0
    var conflicts: [SyncConflictView] = []
    var stoppedNotes: [SyncStoppedNoteView] = []
    var textReviews: [String] = []
    var held: [SyncHeldView] = []
    var heldRoots: [SyncHeldRootView] = []
    var archived: [SyncArchivedView] = []
    var unreadable: [String] = []
    var removalHold: Bool = false
    var removalOverLimit: Bool = false
    var ended: String?
    var skipped: [String] = []
    var attention: String?
    var usage: String?
    var overQuota: Bool = false
    var overPlan: String?
    var waitingForSpace: Int = 0
    var deletedAway: [String] = []
    var restore: SyncRestoreView?
    var canSetUpAgain: Bool = false
    var onAccount: [SyncWorkspaceOptionView] = []
    var lastError: String?
    var lastSuccess: String?
    var busy: Bool = false

    var summaryLabel: String {
        switch phase {
        case .on:
            if !conflicts.isEmpty { return "Needs review" }
            if pending > 0 { return "Syncing \(pending)" }
            return "Synced"
        case .paused: return "Paused"
        case .unreachable: return "Offline"
        default: return phase.label
        }
    }
}

enum HeldChoiceOption: Hashable, Sendable {
    case keepLive
    case keepMine
    case keepBoth
}

enum SyncCommand: Hashable, Sendable {
    case turnOn
    case downloadHere(String)
    case turnOff
    case pause
    case resume
    case choose(rid: String, device: String, counter: UInt64)
    case keepLastGood(String)
    case keepHeld(rid: String, choice: HeldChoiceOption)
    case confirmFolder(String)
    case restoreMarker(String)
    case restoreArchived(Int)
    case discardArchived(Int)
    case confirmDeletedAway(String)
    case keepDeletedAway(String)
    case connect
    case dismissRestore
    case resetDevices
    case setUpAgain
}

// MARK: - Live text collaboration

struct LiveTextSplice: Hashable, Sendable {
    let start: Int
    let removed: Int
    let inserted: String
}

struct LiveCursorRange: Hashable, Sendable {
    let anchor: Int
    let head: Int
}

struct LiveCursorView: Identifiable, Hashable, Sendable {
    let device: String
    let color: Int
    let active: Bool
    let ranges: [LiveCursorRange]
    var id: String { device }
}

struct LiveNoteUpdate: Hashable, Sendable {
    var splices: [LiveTextSplice] = []
    var isLive: Bool = false
    var left: Bool = false
    var cursors: [LiveCursorView] = []
    var text: String? = nil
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
