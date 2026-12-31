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
    /// Text the desktop opens too, such as a table or code.
    case text
    /// A file Noura can't show.
    case other

    var isAttachment: Bool { self != .folder && self != .note }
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

struct InboxItem: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var title: String
    var detail: String
    var symbol: String
    var noteID: String?
    /// What it asks is answered in the sync settings.
    var opensSyncSettings = false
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
    case event
    case project
    case chat
    case orb

    var label: String {
        switch self {
        case .note: return L10n.tr("Note")
        case .folder: return L10n.tr("Folder")
        case .attachment: return L10n.tr("File")
        case .task: return L10n.tr("Task")
        case .event: return L10n.tr("Event")
        case .project: return L10n.tr("Project")
        case .chat: return L10n.tr("Chat")
        case .orb: return L10n.tr("Orb")
        }
    }

    var locationName: String {
        switch self {
        case .note, .folder, .attachment: return L10n.tr("Workspace")
        case .task: return L10n.tr("Tasks")
        case .event: return L10n.tr("Calendar")
        case .project: return L10n.tr("Projects")
        case .chat: return L10n.tr("Chats")
        case .orb: return L10n.tr("Orbs")
        }
    }
}

enum SearchFilter: String, CaseIterable, Identifiable, Sendable {
    case all
    case notes
    case tasks
    case events
    case projects
    case chats
    case orbs

    var id: String { rawValue }

    var label: String {
        switch self {
        case .all: return L10n.tr("All")
        case .notes: return L10n.tr("Notes")
        case .tasks: return L10n.tr("Tasks")
        case .events: return L10n.tr("Events")
        case .projects: return L10n.tr("Projects")
        case .chats: return L10n.tr("Chats")
        case .orbs: return L10n.tr("Orbs")
        }
    }

    var symbol: String {
        switch self {
        case .all: return "square.grid.2x2"
        case .notes: return "doc.text"
        case .tasks: return "checkmark.circle"
        case .events: return "calendar"
        case .projects: return "square.stack.3d.up"
        case .chats: return "bubble.left"
        case .orbs: return "circle"
        }
    }

    var requiredPluginID: String? {
        switch self {
        case .all, .notes: return nil
        case .tasks: return "tasks"
        case .events: return "calendar"
        case .projects: return "projects"
        case .chats: return "chat"
        case .orbs: return "orbs"
        }
    }

    var ffiKind: String? {
        switch self {
        case .all: return nil
        case .notes: return "note"
        case .tasks: return "task"
        case .events: return "event"
        case .projects: return "project"
        case .chats: return "chat"
        case .orbs: return "orb"
        }
    }

    func matches(_ kind: SearchResultKind) -> Bool {
        switch self {
        case .all: return true
        case .notes: return kind == .note || kind == .folder || kind == .attachment
        case .tasks: return kind == .task
        case .events: return kind == .event
        case .projects: return kind == .project
        case .chats: return kind == .chat
        case .orbs: return kind == .orb
        }
    }
}

struct SearchResult: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var kind: SearchResultKind
    var title: String
    var detail: String
    var snippet: String?
    var targetID: String
    var objectID: String? = nil
    var updatedAt: Date? = nil
    var color: String? = nil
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
        case .desktop: return L10n.tr("Desktop")
        case .mobile: return L10n.tr("Mobile")
        case .web: return L10n.tr("Web")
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
    /// On in this workspace, but someone installed it on another device. iOS
    /// runs only the plugins that come with the app.
    case otherDevice
}

struct PluginInfo: Identifiable, Codable, Hashable, Sendable {
    var id: String
    var name: String
    var summary: String
    var symbol: String
    var platforms: [PluginPlatform]
    var availability: PluginAvailability
    var tint: String
    var installed: Bool = false
    var enabled: Bool = false
    var running: Bool = false
    var failed: Bool = false
    var canRetry: Bool = true
    var problem: String? = nil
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
        case .localOnly: return L10n.tr("Local only")
        case .synced: return L10n.tr("Synced")
        case .offline: return L10n.tr("Offline")
        }
    }
}

// MARK: - Account and Sync v2

struct AccountDeviceView: Identifiable, Hashable, Sendable {
    let device: String
    let fingerprint: String
    let title: String
    let subtitle: String?
    let thisDevice: Bool
    let recovery: Bool
    let removed: Bool
    var id: String { device + fingerprint }

    init(
        device: String,
        fingerprint: String,
        title: String,
        subtitle: String? = nil,
        thisDevice: Bool,
        recovery: Bool,
        removed: Bool
    ) {
        self.device = device
        self.fingerprint = fingerprint
        self.title = title
        self.subtitle = subtitle
        self.thisDevice = thisDevice
        self.recovery = recovery
        self.removed = removed
    }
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

struct AccountLabeledDeviceView: Identifiable, Hashable, Sendable {
    let device: String
    let label: String
    let keep: Bool
    var id: String { device }
}

struct AccountRecoveryView: Hashable, Sendable {
    let changes: [String]
    let members: [String]
    let unverified: [String]
    let devices: [AccountLabeledDeviceView]
}

struct AccountKitReplacementDeviceView: Identifiable, Hashable, Sendable {
    let device: String
    let label: String
    let keep: Bool
    var id: String { device }
}

struct AccountKitReplacementView: Hashable, Sendable {
    let path: String
    let devices: [AccountKitReplacementDeviceView]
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
    let kitReplacement: AccountKitReplacementView?
    let downloading: String?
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
    case signingIn(userCode: String, verificationUri: String)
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
        if case .signingIn(let code, _) = self { return code }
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
    /// This device holds an account that isn't connected yet.
    var offline: Bool = false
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
    case renameDevice(String)
    case exportKit(path: String)
    case confirmExportKit
    case cancelExportKit
    case dismissKit
    case recover(path: String, secret: String)
    case confirmRecovery
    case folderNotEmpty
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
    case deleteAccount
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
        case .unavailable: return L10n.tr("Sign in to sync")
        case .off: return L10n.tr("Not synced")
        case .on: return L10n.tr("Syncing")
        case .paused: return L10n.tr("Paused")
        case .unreachable: return L10n.tr("Offline")
        case .notConnected: return L10n.tr("Not connected")
        case .accountLost: return L10n.tr("Account lost")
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

/// A version of a file that waits for an answer. The kernel words the question
/// and its buttons, and `shown` goes back with the answer.
struct SyncHeldView: Identifiable, Hashable, Sendable {
    let rid: String
    let path: String
    /// Whether keeping it may share text from a restricted folder.
    let copy: Bool
    let line: String
    let choices: [SyncHeldChoiceView]
    let shown: String
    var id: String { rid + path }
}

struct SyncHeldChoiceView: Identifiable, Hashable, Sendable {
    let label: String
    let choice: HeldChoiceOption
    var id: HeldChoiceOption { choice }
}

struct SyncHeldRootView: Identifiable, Hashable, Sendable {
    let folder: String
    let shownFolder: String
    let files: [String]
    let people: Int
    let restore: String?
    let line: String
    let syncLabel: String
    let restoreLabel: String?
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
    var heldTitle = ""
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
    var canDeleteRemote: Bool = false
    var deleted: Bool = false
    var deletingSyncedCopy: Bool = false
    var onAccount: [SyncWorkspaceOptionView] = []
    var lastError: String?
    var lastSuccess: String?
    var standingLabel: String = ""
    var lastSynced: String?
    var busy: Bool = false

    var summaryLabel: String {
        switch phase {
        case .on, .paused:
            return standingLabel.isEmpty ? phase.label : standingLabel
        case .unreachable:
            return L10n.tr("Offline")
        default:
            return phase.label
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
    case keepHeld(rid: String, choice: HeldChoiceOption, shown: String)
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
    case deleteSyncedCopy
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
    /// Why the kernel couldn't save the live note.
    var saveProblem: String? = nil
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
            return L10n.tr("That item is no longer in this workspace.")
        case .invalidName:
            return L10n.tr("Enter a name first.")
        case .conflict(let message), .kernel(let message), .notSupported(let message):
            return message
        }
    }
}

/// Why Noura has no workspace to show at launch, and what else can open.
struct StartupFailure: LocalizedError, Equatable {
    var message: String
    var choices: [StartupChoice] = []
    /// Whether a new workspace is a way out.
    var canCreate = false
    /// Whether the lost folder is one the person chose, so they can choose it
    /// again.
    var canChooseAgain = false

    var errorDescription: String? { message }
}

/// Another workspace on this device: its ID, or its folder's path when it
/// isn't in the recent list.
struct StartupChoice: Identifiable, Equatable {
    var id: String
    var name: String
}

// MARK: - Plugin view trees

struct PluginPageInfo: Identifiable, Hashable, Sendable {
    let pageID: String
    let title: String
    let pluginID: String
    var id: String { pageID }
}

struct PluginSettingsPageInfo: Identifiable, Hashable, Sendable {
    let sectionID: String
    let title: String
    let pluginID: String
    var id: String { sectionID }
}

struct PluginAvatarView: Hashable, Sendable {
    let text: String?
    let color: String?
}

struct PluginTableColumnView: Hashable, Sendable {
    let id: String
    let title: String
    let sorted: String?
}

struct PluginChoiceView: Identifiable, Hashable, Sendable {
    let id: String
    let label: String
}

struct PluginInputValueView: Hashable, Sendable {
    var kind: String
    var text: String?
    var flag: Bool?
    var choice: String?
    var date: String?

    static func text(_ value: String) -> PluginInputValueView {
        PluginInputValueView(kind: "text", text: value, flag: nil, choice: nil, date: nil)
    }

    static func multiline(_ value: String) -> PluginInputValueView {
        PluginInputValueView(kind: "multiline", text: value, flag: nil, choice: nil, date: nil)
    }

    static func checkbox(_ value: Bool) -> PluginInputValueView {
        PluginInputValueView(kind: "checkbox", text: nil, flag: value, choice: nil, date: nil)
    }

    static func choice(_ value: String?) -> PluginInputValueView {
        PluginInputValueView(kind: "choice", text: nil, flag: nil, choice: value, date: nil)
    }

    static func date(_ value: String?, dateTime: Bool = false) -> PluginInputValueView {
        PluginInputValueView(kind: dateTime ? "dateTime" : "date", text: nil, flag: nil, choice: nil, date: value)
    }

    var textValue: String {
        text ?? ""
    }
}

struct PluginPickerOptionView: Identifiable, Hashable, Sendable {
    let id: String
    let label: String
    let color: String?
}

struct PluginGroupedPickerOptionView: Identifiable, Hashable, Sendable {
    let id: String
    let label: String
    let detail: String?
}

struct PluginGroupedPickerSectionView: Identifiable, Hashable, Sendable {
    let heading: String
    let options: [PluginGroupedPickerOptionView]
    var id: String { heading }
}

enum PluginHostKindView: Hashable, Sendable {
    case waiting
    case orbCapabilities(orbID: String)
    case browserPane(runID: String)
    case runLocation(runID: String)
    case composerLocation
}

enum PluginViewState: Hashable, Sendable {
    case loaded(PluginViewNode)
    case failed(String)
}

enum PluginPlace: Hashable, Sendable {
    case page(pageID: String)
    case sidebar(pageID: String)
    case settings(sectionID: String)
    case inbox(pluginID: String, sectionID: String)
    case panel(tabID: UInt64)
}

struct PluginFieldValue: Hashable, Sendable {
    let node: String
    let value: PluginInputValueView
}

/// A problem the kernel reported outside any call, in its own words.
struct KernelNotice: Hashable, Sendable {
    /// Text that wasn't saved, and what the button that copies it says.
    struct Copy: Hashable, Sendable {
        let label: String
        let text: String
    }

    let title: String
    let message: String
    var copy: Copy?

    /// Why it failed, or what failed when it gives no reason.
    var reason: String { message.isEmpty ? title : message }
}

enum PluginEvent: Hashable, Sendable {
    case pressed(node: String)
    case selected(node: String, item: String)
    case activated(node: String, item: String)
    case sorted(node: String, column: String)
    /// `over` is the text the field showed when you began to type, so yours
    /// never replaces a newer one from elsewhere.
    case changed(node: String, value: PluginInputValueView, over: String? = nil)
    case submitted(node: String, fields: [PluginFieldValue])
    case chosen(node: String)
    case checked(node: String, item: String, checked: Bool)
    case named(node: String, name: String, over: String? = nil)
    case cancelled(node: String)

    var over: String? {
        switch self {
        case .changed(_, _, let over), .named(_, _, let over): return over
        default: return nil
        }
    }
}

/// Text you type in a field, and what the field showed when you began.
struct FieldDraft: Hashable, Sendable {
    var text = ""
    private(set) var node = ""
    private(set) var shown = ""

    init() {}

    init(node: String, shown: String) {
        self.node = node
        self.shown = shown
        text = shown
    }

    /// The event that sends what you typed, once, or none when you typed
    /// nothing. The field may show another text by now, which one you never
    /// touched must not replace.
    mutating func send(multiline: Bool = false, required: Bool = false) -> PluginEvent? {
        let typed = multiline ? text : text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard typed != shown, !(required && typed.isEmpty) else { return nil }
        defer { shown = typed }
        return .changed(node: node, value: multiline ? .multiline(typed) : .text(typed), over: shown)
    }
}

struct PluginChipView: Hashable, Sendable {
    let icon: String?
    let detail: String?
    let marks: [String]
}

struct PluginRowItem: Identifiable, Hashable, Sendable {
    let id: String
    let label: String
    let detail: String?
    let checked: Bool?
    let warning: String?
    let color: String?
    let avatar: PluginAvatarView?
    let statusLabel: String?
    let statusColor: String?
    var itemIcon: String? = nil
}

struct PluginRowsResult: Hashable, Sendable {
    let rows: [PluginRowItem?]
    let error: String?
}

struct PluginInboxSectionView: Identifiable, Hashable, Sendable {
    let pluginID: String
    let sectionID: String
    let title: String
    let view: PluginViewState
    var id: String { "\(pluginID):\(sectionID)" }
}

// MARK: - Orbs

struct OrbPlaceView: Identifiable, Hashable, Sendable {
    let id: String
    let name: String
}

struct OrbRunRowView: Identifiable, Hashable, Sendable {
    let id: String
    let orb: String
    let thread: String
    let title: String
    let status: String
    let statusLabel: String
    let step: String?
    let place: OrbPlaceView?
    let started: String
    let finished: String?
    let changedFiles: Int
    let sources: Int
    let duration: String
    let undone: Bool

    var shortDetail: String {
        [step ?? statusLabel, place?.name, duration.isEmpty ? nil : duration]
            .compactMap { $0 }
            .filter { !$0.isEmpty }
            .joined(separator: " · ")
    }
}

struct OrbScheduleView: Identifiable, Hashable, Sendable {
    let orb: String
    let words: String
    let next: String
    let nextDay: String
    let paused: Bool
    let trigger: String
    var id: String { orb + trigger }
}

struct OrbSuggestionView: Identifiable, Hashable, Sendable {
    let id: String
    let title: String
    let reason: String
}

struct OrbsHomeView: Hashable, Sendable {
    let firstRun: Bool
    let needsProvider: Bool
    let waiting: Int
    let places: [OrbPlaceView]
    let running: [OrbRunRowView]
    let done: [OrbRunRowView]
    let scheduled: [OrbScheduleView]
    let suggested: [OrbSuggestionView]
    let suggestedMore: Bool
    let suggestionProblem: String?
    let composerPlace: OrbPlaceView
}

struct OrbSummaryView: Identifiable, Hashable, Sendable {
    let id: String
    let title: String
    let revision: String
    let avatar: String?
    let color: String?
    let provider: String?
    let model: String?
    let effort: String?
    let state: String
    let thread: String?
    let tools: [String]
    let triggers: [String]
    let problem: String?
    var lastMessagePreview: String? = nil
    var lastActivityAt: String? = nil
    var activeRunStatus: String? = nil
    var hasPendingApproval: Bool = false
}

struct OrbRunSummaryView: Identifiable, Hashable, Sendable {
    let id: String
    let orb: String
    let thread: String
    let title: String?
    let startedBy: String
    let trigger: String?
    let status: String
    let statusLabel: String
    let started: String
    let finished: String?
    let duration: String
    let place: OrbPlaceView?
    let changedFiles: Int
    let sources: Int
    let toolCalls: Int
    let errorCode: String?
    let quiet: Bool
}

enum OrbTemplateKindView: String, CaseIterable, Identifiable, Sendable {
    case blank
    case dailyBriefing

    var id: String { rawValue }

    var label: String {
        switch self {
        case .blank: return L10n.tr("Blank")
        case .dailyBriefing: return L10n.tr("Daily briefing")
        }
    }
}

struct ProposalView: Identifiable, Hashable, Sendable {
    let id: String
    let runID: String
    let chatID: String
    let path: String
    let kind: String
    let diff: String
    let since: String
}

struct RunMessageView: Identifiable, Hashable, Sendable {
    let id: String
    let author: String
    let text: String
    let detail: String?
    let warning: String?
}

struct RunStepView: Identifiable, Hashable, Sendable {
    let id: String
    let words: String
    let icon: String
    let state: String
    let input: String
    let output: String?
    let note: String?
    let web: Bool
}

enum RunThreadItemView: Hashable, Sendable {
    case message(RunMessageView)
    case step(RunStepView)
    case line(String)
    case runCard(OrbRunRowView)
}

struct RunPlanItemView: Hashable, Sendable {
    let text: String
    let state: String
}

struct RunFileChangeView: Hashable, Sendable {
    let object: String?
    let path: String
    let kind: String
}

struct RunSourceView: Hashable, Sendable {
    let title: String
    let url: String
    let host: String
}

struct OrbRunViewState: Hashable, Sendable {
    let row: OrbRunRowView
    let thread: [RunThreadItemView]
    let canStop: Bool
    let canContinue: Bool
    let plan: [RunPlanItemView]
    let planPath: String?
    let hasBrowser: Bool
    let files: [RunFileChangeView]
    let sources: [RunSourceView]
    let canUndo: Bool
    let undone: Bool
    let kept: [String]
}

struct OrbCapabilityPlaceView: Identifiable, Hashable, Sendable {
    let id: String
    let name: String
    let current: Bool
}

struct OrbReviewChangeView: Hashable, Sendable {
    let added: Bool
    let words: String
}

struct OrbReviewView: Hashable, Sendable {
    let orbID: String
    let title: String
    let avatar: String?
    let color: String?
    let because: String
    let changes: [OrbReviewChangeView]
}

struct OrbCapabilitiesView: Hashable, Sendable {
    let orbID: String
    let isDefault: Bool
    let runsOn: [OrbCapabilityPlaceView]
    let askBeforeChanges: Bool
    let fullAccess: Bool
    let access: AccessLevelView
}

/// How far Chat or an Orb goes before it asks you.
enum AccessLevelView: String, CaseIterable, Identifiable, Hashable, Sendable {
    case ask
    case auto
    case full

    var id: String { rawValue }

    var title: String {
        switch self {
        case .ask: return L10n.tr("Ask first")
        case .auto: return L10n.tr("Auto")
        case .full: return L10n.tr("Full access")
        }
    }

    var detail: String {
        switch self {
        case .ask: return L10n.tr("Asks before changes and risky steps")
        case .auto: return L10n.tr("Asks only before risky steps")
        case .full: return L10n.tr("Acts without asking, outside the workspace too. Payments still ask.")
        }
    }
}

/// A file attached to a message you haven't sent.
struct ChatAttachmentView: Identifiable, Hashable, Sendable {
    let id: String
    let name: String
    let isImage: Bool
}

enum ToolApprovalDecisionView: String, Hashable, Sendable {
    case once
    case run
    case deny
}

struct ToolApprovalView: Identifiable, Hashable, Sendable {
    let runID: String
    let chatID: String
    let callID: String
    let title: String
    let heading: String
    let orb: String?
    let runTitle: String
    let pluginName: String
    let detailLines: [String]
    var id: String { "\(runID):\(callID)" }
}

// MARK: - Members

struct MemberSummaryView: Identifiable, Hashable, Sendable {
    let account: String
    let label: String
    let role: String
    let you: Bool
    let roles: [String]
    let removable: Bool
    let transferable: Bool
    var id: String { account }
}

struct MemberInvitationView: Identifiable, Hashable, Sendable {
    let invitation: String
    let label: String
    let role: String
    let status: String
    let sentHere: Bool
    let returning: String?
    var id: String { invitation }
}

struct MemberRequestView: Identifiable, Hashable, Sendable {
    let commit: String
    let label: String
    let fingerprint: String
    let returning: String?
    var id: String { commit }
}

struct MemberApprovalView: Hashable, Sendable {
    let fingerprint: String
    let code: String?
    let returning: String?
}

struct MemberFolderGrantView: Identifiable, Hashable, Sendable {
    let account: String
    let label: String
    let removable: Bool
    let mayHandOff: Bool
    var id: String { account }
}

struct MemberFolderCandidateView: Identifiable, Hashable, Sendable {
    let account: String
    let label: String
    let returning: String?
    var id: String { account }
}

struct MemberFolderView: Identifiable, Hashable, Sendable {
    let domain: String
    let label: String
    let grants: [MemberFolderGrantView]
    let candidates: [MemberFolderCandidateView]
    let deletable: Bool
    var id: String { domain }
}

struct MemberMoveView: Identifiable, Hashable, Sendable {
    let rid: String
    let label: String
    let shown: String
    var id: String { rid }
}

struct MemberHeldView: Identifiable, Hashable, Sendable {
    let folder: String
    let label: String
    let shown: String
    var id: String { folder }
}

struct MembersView: Hashable, Sendable {
    let unavailable: String?
    let you: String?
    let members: [MemberSummaryView]
    let invitations: [MemberInvitationView]
    let requests: [MemberRequestView]
    let approval: MemberApprovalView?
    let inviteRoles: [String]
    let mayLeave: Bool
    let mayRestrict: Bool
    let folders: [MemberFolderView]
    let moves: [MemberMoveView]
    let held: [MemberHeldView]
    let movedIn: String?
    let copyLink: String?
    let notice: String?
    let problem: String?
    let busy: Bool

    static let empty = MembersView(
        unavailable: nil,
        you: nil,
        members: [],
        invitations: [],
        requests: [],
        approval: nil,
        inviteRoles: [],
        mayLeave: false,
        mayRestrict: false,
        folders: [],
        moves: [],
        held: [],
        movedIn: nil,
        copyLink: nil,
        notice: nil,
        problem: nil,
        busy: false
    )
}

enum MembersCommand: Hashable, Sendable {
    case refresh
    case invite(role: String, yourName: String)
    case copyLink(invitation: String)
    case copied
    case revoke(invitation: String)
    case setRole(account: String, role: String)
    case remove(account: String)
    case transferOwner(account: String)
    case leave
    case approve(commit: String)
    case confirmApproval
    case cancelApproval
    case restrict(path: String)
    case grant(domain: String, account: String, level: String)
    case takeOff(domain: String, account: String)
    case handOff(domain: String, account: String)
    case deleteFolder(domain: String)
    case confirmMove(rid: String, shown: String)
    case confirmHeld(folder: String, shown: String)
    case dismissMovedIn
}

struct AiProviderChoiceView: Identifiable, Hashable, Sendable {
    let id: String
    let name: String
    let kind: String
    let defaultModel: String
    let endpoint: String?
    let featured: Bool
    let provider: String?
    let connected: Bool
    /// Whether its chats' web searches go to it, and not to the search services.
    let searchesItself: Bool
}
