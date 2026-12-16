import SwiftUI
import UIKit

private enum SettingsRoute: Hashable {
    case workspaces
    case sync
    case plugins
    case about
}

struct SettingsView: View {
    @Environment(AppModel.self) private var app
    @AppStorage("noura.appearance") private var appearance = "system"
    @State private var path: [SettingsRoute] = []

    var body: some View {
        NavigationStack(path: $path) {
            List {
                Section("Workspace") {
                    NavigationLink(value: SettingsRoute.workspaces) {
                        HStack(spacing: 12) {
                            PluginIconTile(symbol: "folder.fill", tint: Theme.brand, size: 30)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(app.currentWorkspace?.name ?? "Workspace")
                                    .foregroundStyle(.primary)
                                Text(app.currentWorkspace?.detail ?? "On this iPhone")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }

                Section("Account") {
                    NavigationLink(value: SettingsRoute.sync) {
                        HStack(spacing: 12) {
                            Image(systemName: "lock.icloud")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(Theme.brand)
                                .frame(width: 24)
                            Text("Sync & account")
                                .foregroundStyle(.primary)
                            Spacer(minLength: 8)
                            Text(app.account.signedIn != nil ? app.sync.summaryLabel : "Signed out")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                Section("Plugins") {
                    NavigationLink(value: SettingsRoute.plugins) {
                        HStack(spacing: 12) {
                            Image(systemName: "puzzlepiece.extension")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(Theme.brand)
                                .frame(width: 24)
                            Text("Plugins")
                                .foregroundStyle(.primary)
                        }
                    }
                    .accessibilityIdentifier("settings-plugins-link")
                }

                Section("Appearance") {
                    Picker("Appearance", selection: $appearance) {
                        Text("System").tag("system")
                        Text("Light").tag("light")
                        Text("Dark").tag("dark")
                    }
                    .pickerStyle(.segmented)
                }

                Section("About") {
                    NavigationLink(value: SettingsRoute.about) {
                        HStack(spacing: 12) {
                            Image(systemName: "info.circle")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(Theme.brand)
                                .frame(width: 24)
                            Text("About Noura")
                                .foregroundStyle(.primary)
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle("Settings")
            .navigationDestination(for: SettingsRoute.self) { route in
                switch route {
                case .workspaces:
                    WorkspacesSettingsView()
                case .sync:
                    SyncSettingsView()
                case .plugins:
                    PluginsSettingsView()
                case .about:
                    AboutView()
                }
            }
        }
        .onAppear { consumePendingPage() }
        .onChange(of: app.pendingSettingsPage) { _, _ in consumePendingPage() }
    }

    private func consumePendingPage() {
        guard let page = app.pendingSettingsPage else { return }
        app.pendingSettingsPage = nil
        switch page {
        case "workspaces": path = [.workspaces]
        case "sync": path = [.sync]
        case "plugins": path = [.plugins]
        case "about": path = [.about]
        default: path = []
        }
    }
}

// MARK: - Workspaces

struct WorkspacesSettingsView: View {
    @Environment(AppModel.self) private var app

    @State private var showingNewWorkspace = false
    @State private var errorMessage: String?

    var body: some View {
        List {
            Section {
                ForEach(app.workspaces) { workspace in
                    Button {
                        select(workspace)
                    } label: {
                        HStack(spacing: 12) {
                            PluginIconTile(symbol: workspace.kind == .demo ? "sparkles" : "folder.fill", tint: Theme.brand, size: 30)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(workspace.name)
                                    .foregroundStyle(.primary)
                                Text(workspace.detail)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer(minLength: 8)
                            if workspace.id == app.currentWorkspace?.id {
                                Image(systemName: "checkmark")
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(Theme.brand)
                                    .accessibilityHidden(true)
                            }
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("\(workspace.name)\(workspace.id == app.currentWorkspace?.id ? ", current workspace" : "")")
                }
            } footer: {
                Text("Each workspace is a folder of Markdown files on this device.")
            }

            Section {
                Button {
                    showingNewWorkspace = true
                } label: {
                    Label("New Workspace", systemImage: "plus")
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle("Workspaces")
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $showingNewWorkspace) {
            NameEntrySheet(title: "New Workspace", placeholder: "Workspace name", confirmLabel: "Create", initialValue: "") { name in
                _ = try await app.createWorkspace(name: name)
            }
        }
        .errorAlert($errorMessage)
    }

    private func select(_ workspace: WorkspaceSummary) {
        guard workspace.id != app.currentWorkspace?.id else { return }
        Task {
            do {
                try await app.selectWorkspace(id: workspace.id)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

// MARK: - Sync & account

struct SyncSettingsView: View {
    @Environment(AppModel.self) private var app
    @State private var serverDraft = ""
    @State private var serverLoaded = false
    @State private var resetCode = ""
    @FocusState private var serverFocused: Bool

    var body: some View {
        List {
            if app.store.isDemo {
                demoSection
            } else {
                accountSection
                workspaceSyncSection
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle("Sync & Account")
        .navigationBarTitleDisplayMode(.inline)
        .refreshable {
            await app.backgroundRefresh()
        }
        .onAppear {
            if !serverLoaded {
                serverDraft = app.account.server
                serverLoaded = true
            }
        }
        .onChange(of: app.account.server) { _, newValue in
            if !serverFocused, newValue != serverDraft {
                serverDraft = newValue
            }
        }
        .task(id: serverDraft) {
            guard serverLoaded, !app.store.isDemo, serverDraft != app.account.server else { return }
            try? await Task.sleep(nanoseconds: 400_000_000)
            guard !Task.isCancelled, serverDraft != app.account.server else { return }
            await app.performAccount(.setServer(serverDraft))
        }
    }

    private var demoSection: some View {
        Section {
            LabeledContent("Status", value: app.syncStatus.label)
            LabeledContent("Storage", value: "Demo store on this device")
        } footer: {
            Text("The demo workspace stays on this device.")
        }
    }

    // MARK: Account

    @ViewBuilder
    private var accountSection: some View {
        Section {
            HStack(spacing: 10) {
                Image(systemName: "server.rack")
                    .foregroundStyle(.secondary)
                TextField("Server address", text: $serverDraft)
                    .focused($serverFocused)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .submitLabel(.done)
                    .onSubmit {
                        serverFocused = false
                        Task { await app.performAccount(.setServer(serverDraft)) }
                    }
                    .accessibilityIdentifier("account-server-field")
            }
            if let problem = app.account.serverProblem {
                Text(problem)
                    .font(.footnote)
                    .foregroundStyle(.red)
            }
            phaseContent
            if let problem = app.account.problem {
                Text(problem)
                    .font(.footnote)
                    .foregroundStyle(.red)
                    .accessibilityIdentifier("account-problem")
            }
        } header: {
            Text("Account")
        } footer: {
            if case .signedOut = app.account.phase {
                Text("Sign in through your browser, then approve this iPhone from a device that already uses your account.")
            }
        }
    }

    @ViewBuilder
    private var phaseContent: some View {
        switch app.account.phase {
        case .signedOut:
            Button {
                Task { await app.performAccount(.signIn) }
            } label: {
                Label("Sign in to Sync", systemImage: "person.crop.circle")
            }
            .disabled(app.account.busy || app.account.serverProblem != nil)
            .accessibilityIdentifier("account-sign-in-button")
            if app.account.canRetry {
                Button {
                    Task { await app.performAccount(.retry) }
                } label: {
                    Label("Try again", systemImage: "arrow.clockwise")
                }
                .accessibilityIdentifier("account-retry-button")
            }
            if app.account.reconnecting {
                Text("Trying to reach the sync server…")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }

        case .signingIn(let userCode):
            VStack(alignment: .leading, spacing: 8) {
                Text("Approve this code in your browser")
                    .font(.subheadline.weight(.medium))
                Text(userCode)
                    .font(.system(.title2, design: .monospaced).weight(.semibold))
                    .textSelection(.enabled)
                    .accessibilityIdentifier("account-sign-in-code")
                HStack {
                    Button {
                        Task { await app.openAuthPage() }
                    } label: {
                        Label("Open browser", systemImage: "safari")
                    }
                    .accessibilityIdentifier("account-open-browser-button")
                    Button {
                        UIPasteboard.general.string = userCode
                    } label: {
                        Label("Copy code", systemImage: "doc.on.doc")
                    }
                }
            }
            .padding(.vertical, 4)
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label("Cancel sign-in", systemImage: "xmark")
            }

        case .waitingForApproval(let fingerprint, let code, let confirmed):
            VStack(alignment: .leading, spacing: 8) {
                Text("Approve this iPhone on a device that is already signed in")
                    .font(.subheadline.weight(.medium))
                Text("This device: \(Self.shortFingerprint(fingerprint))")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                if let code {
                    Text("Check that both devices show the same code.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                    Text(code)
                        .font(.system(.title2, design: .monospaced).weight(.semibold))
                        .textSelection(.enabled)
                        .accessibilityIdentifier("account-approval-code")
                    Button {
                        Task { await app.performAccount(.confirmCode) }
                    } label: {
                        Label(confirmed ? "Code confirmed" : "Confirm code", systemImage: confirmed ? "checkmark.circle.fill" : "checkmark.circle")
                    }
                    .disabled(confirmed)
                    .accessibilityIdentifier("account-confirm-code-button")
                    if confirmed {
                        Text("Waiting for the other device to finish approving this iPhone…")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                } else {
                    Text("Waiting for a signed-in device to start the approval…")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .accessibilityIdentifier("account-waiting-approval")
                }
            }
            .padding(.vertical, 4)
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label("Cancel sign-in", systemImage: "xmark")
            }

        case .signedIn(let view):
            signedInRows(view)

        case .recovering(let view):
            Text("Recovering your account with a kit")
                .font(.subheadline.weight(.medium))
            ForEach(view.changes, id: \.self) { line in
                Text(line).font(.footnote)
            }
            ForEach(view.members, id: \.self) { line in
                Text(line).font(.footnote)
            }
            ForEach(view.unverified, id: \.self) { line in
                Text(line).font(.footnote).foregroundStyle(.orange)
            }
            Button("Confirm recovery") {
                Task { await app.performAccount(.confirmRecovery) }
            }

        case .resetCode:
            Text("Enter the code emailed to you to reset your devices.")
                .font(.footnote)
                .foregroundStyle(.secondary)
            TextField("Emailed code", text: $resetCode)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            Button("Start the new device list") {
                Task { await app.performAccount(.confirmReset(resetCode)) }
            }
            .disabled(resetCode.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label("Cancel", systemImage: "xmark")
            }

        case .kitLost:
            Text("The recovery kit can't restore this account. Reset your devices to sign in again.")
                .font(.footnote)
            Button("Reset devices") {
                Task { await app.performAccount(.startReset) }
            }
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label("Cancel", systemImage: "xmark")
            }

        case .chainStopped:
            Text("This device stopped trusting your account's device list. Try again or reset your devices.")
                .font(.footnote)
            Button {
                Task { await app.performAccount(.retry) }
            } label: {
                Label("Try again", systemImage: "arrow.clockwise")
            }
            Button("Reset devices") {
                Task { await app.performAccount(.startReset) }
            }

        case .removed(let by):
            Text("This device was removed from the account by \(Self.shortFingerprint(by)).")
                .font(.footnote)
            Button {
                Task { await app.performAccount(.signIn) }
            } label: {
                Label("Sign in again", systemImage: "person.crop.circle")
            }

        case .retired(let fingerprint):
            Text("Your account's device list was reset. Sign in again to join the new one (\(Self.shortFingerprint(fingerprint))).")
                .font(.footnote)
            Button {
                Task { await app.performAccount(.signIn) }
            } label: {
                Label("Sign in again", systemImage: "person.crop.circle")
            }
        }
    }

    @ViewBuilder
    private func signedInRows(_ view: AccountSignedInView) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "checkmark.seal.fill")
                .foregroundStyle(.green)
            Text("Signed in")
                .font(.subheadline.weight(.medium))
            Spacer()
            Text("\(view.devices.filter { !$0.removed }.count) device\(view.devices.filter { !$0.removed }.count == 1 ? "" : "s")")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .accessibilityIdentifier("account-signed-in")

        if let approval = view.approval {
            VStack(alignment: .leading, spacing: 8) {
                Text("Approving \(approval.label)")
                    .font(.subheadline.weight(.medium))
                Text(Self.shortFingerprint(approval.fingerprint))
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
                if let code = approval.code {
                    Text("Check that both devices show the same code.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                    Text(code)
                        .font(.system(.title2, design: .monospaced).weight(.semibold))
                        .accessibilityIdentifier("account-approval-code")
                    Button {
                        Task { await app.performAccount(.confirmApproval) }
                    } label: {
                        Label("Codes match", systemImage: "checkmark.shield")
                    }
                    .accessibilityIdentifier("account-confirm-approval-button")
                } else {
                    Text("Waiting for the new device to show its code…")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                Button(role: .cancel) {
                    Task { await app.performAccount(.cancelApproval) }
                } label: {
                    Label("Cancel approval", systemImage: "xmark")
                }
            }
            .padding(.vertical, 4)
        }

        ForEach(Array(view.requests.enumerated()), id: \.element.id) { index, request in
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(request.label)
                    Text(Self.shortFingerprint(request.fingerprint))
                        .font(.caption.monospaced())
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button("Approve") {
                    Task { await app.performAccount(.approve(index)) }
                }
                .buttonStyle(.bordered)
                .disabled(view.approval != nil)
                .accessibilityIdentifier("account-approve-\(index)")
            }
        }

        if let signOut = view.signOut {
            VStack(alignment: .leading, spacing: 6) {
                Text(signOut.lastDevice ? "Sign out on your only device?" : "Sign out of this account?")
                    .font(.subheadline.weight(.medium))
                Text(signOut.lastDevice
                     ? "This device keeps its keys, but no device will approve new ones until you sign in again."
                     : "This device keeps its keys. You can sign in again later.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                HStack {
                    Button("Sign out", role: .destructive) {
                        Task { await app.performAccount(.confirmSignOut) }
                    }
                    .accessibilityIdentifier("account-confirm-sign-out-button")
                    Button("Stay signed in") {
                        Task { await app.performAccount(.cancelSignOut) }
                    }
                }
            }
            .padding(.vertical, 4)
        } else {
            Button(role: .destructive) {
                Task { await app.performAccount(.signOut) }
            } label: {
                Label("Sign out", systemImage: "rectangle.portrait.and.arrow.right")
            }
            .accessibilityIdentifier("account-sign-out-button")
        }
    }

    // MARK: Workspace sync

    @ViewBuilder
    private var workspaceSyncSection: some View {
        let sync = app.sync
        Section {
            LabeledContent("Status", value: sync.summaryLabel)
                .accessibilityIdentifier("sync-status-row")
            if sync.phase == .on || sync.phase == .paused || sync.phase == .unreachable {
                LabeledContent("Waiting to upload", value: "\(sync.pending)")
            }
            if let lastSuccess = sync.lastSuccess {
                LabeledContent("Last synced", value: lastSuccess)
            }
            if let lastError = sync.lastError {
                Text(lastError)
                    .font(.footnote)
                    .foregroundStyle(.red)
                    .accessibilityIdentifier("sync-last-error")
            }
            syncControls(sync)
        } header: {
            Text("Workspace sync")
        } footer: {
            if app.account.signedIn == nil {
                Text("Sign in to keep this workspace encrypted end to end across your devices.")
            } else {
                Text("Files, notes, and attachments are encrypted on this device before they leave it.")
            }
        }

        if let notice = sync.restore {
            Section("Restore") {
                Text(notice.line).font(.footnote)
                if notice.resetDevices {
                    Button("Reset devices") {
                        Task { await app.performSync(.resetDevices) }
                    }
                }
                if notice.setUpAgain {
                    Button("Set up sync again") {
                        Task { await app.performSync(.setUpAgain) }
                    }
                }
                Button("Dismiss") {
                    Task { await app.performSync(.dismissRestore) }
                }
            }
        }

        if sync.phase == .off, !sync.onAccount.isEmpty {
            Section("On your account") {
                ForEach(sync.onAccount) { option in
                    HStack {
                        Image(systemName: "lock.doc")
                            .foregroundStyle(.secondary)
                        Text(option.name)
                        Spacer()
                        Button("Download") {
                            Task { await app.performSync(.downloadHere(option.workspace)) }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.conflicts.isEmpty {
            Section {
                ForEach(sync.conflicts) { conflict in
                    VStack(alignment: .leading, spacing: 8) {
                        Label(conflict.path, systemImage: "exclamationmark.triangle")
                            .font(.subheadline.weight(.medium))
                        Text("Choose the version to keep.")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                        ForEach(conflict.branches) { branch in
                            Button(branch.label) {
                                Task {
                                    await app.performSync(.choose(
                                        rid: conflict.rid,
                                        device: branch.device,
                                        counter: branch.counter
                                    ))
                                }
                            }
                            .buttonStyle(.bordered)
                            .accessibilityIdentifier("sync-conflict-\(conflict.path)-\(branch.label)")
                        }
                    }
                    .padding(.vertical, 4)
                }
            } header: {
                Text("Conflicts")
            } footer: {
                Text("Different devices changed this file at the same time. Pick the version to keep.")
            }
        }

        if !sync.stoppedNotes.isEmpty {
            Section("Live editing stopped") {
                ForEach(sync.stoppedNotes) { note in
                    HStack {
                        Text(note.path)
                        Spacer()
                        Button("Keep last good") {
                            Task { await app.performSync(.keepLastGood(note.rid)) }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.held.isEmpty {
            Section("Held versions") {
                ForEach(sync.held) { held in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(held.path)
                            .font(.subheadline.weight(.medium))
                        HStack {
                            Button("Keep synced") {
                                Task { await app.performSync(.keepHeld(rid: held.rid, choice: .keepLive)) }
                            }
                            Button("Keep mine") {
                                Task { await app.performSync(.keepHeld(rid: held.rid, choice: .keepMine)) }
                            }
                            Button("Keep both") {
                                Task { await app.performSync(.keepHeld(rid: held.rid, choice: .keepBoth)) }
                            }
                            .accessibilityIdentifier("sync-keep-both-\(held.path)")
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.heldRoots.isEmpty {
            Section("Folders waiting for confirmation") {
                ForEach(sync.heldRoots) { root in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(root.folder).font(.subheadline.weight(.medium))
                        Text("\(root.files.count) file\(root.files.count == 1 ? "" : "s") would be visible to \(root.people) people.")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                        Button("Share these files") {
                            Task { await app.performSync(.confirmFolder(root.folder)) }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.deletedAway.isEmpty {
            Section("Deleted on another device") {
                ForEach(sync.deletedAway, id: \.self) { path in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(path).font(.subheadline.weight(.medium))
                        HStack {
                            Button("Delete here") {
                                Task { await app.performSync(.confirmDeletedAway(path)) }
                            }
                            Button("Keep it") {
                                Task { await app.performSync(.keepDeletedAway(path)) }
                            }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.archived.isEmpty {
            Section("Earlier versions") {
                ForEach(sync.archived) { archived in
                    HStack {
                        Text(archived.path)
                        Spacer()
                        Button("Restore") {
                            Task { await app.performSync(.restoreArchived(archived.index)) }
                        }
                        Button("Discard", role: .destructive) {
                            Task { await app.performSync(.discardArchived(archived.index)) }
                        }
                    }
                }
            }
        }

        if !sync.textReviews.isEmpty || !sync.unreadable.isEmpty || sync.removalHold || sync.removalOverLimit {
            Section("Review") {
                ForEach(sync.textReviews, id: \.self) { line in
                    Text(line).font(.footnote)
                }
                ForEach(sync.unreadable, id: \.self) { line in
                    Text(line).font(.footnote)
                }
                if sync.removalHold {
                    Text("Changes wait until the workspace records a device removal.")
                        .font(.footnote)
                }
                if sync.removalOverLimit {
                    Text("The workspace is too full to record a device removal.")
                        .font(.footnote)
                }
                if let ended = sync.ended {
                    Text(ended).font(.footnote)
                }
            }
        }

        if let usage = sync.usage {
            Section("Storage") {
                Text(usage).font(.footnote)
                    .foregroundStyle(sync.overQuota ? .red : .secondary)
                if let overPlan = sync.overPlan {
                    Text(overPlan).font(.footnote).foregroundStyle(.orange)
                }
                if sync.waitingForSpace > 0 {
                    Text("\(sync.waitingForSpace) change\(sync.waitingForSpace == 1 ? "" : "s") wait for space on the server.")
                        .font(.footnote)
                }
            }
        }

        if !sync.skipped.isEmpty {
            Section("Not synced") {
                ForEach(sync.skipped, id: \.self) { line in
                    Text(line).font(.footnote).foregroundStyle(.secondary)
                }
            }
        }
    }

    @ViewBuilder
    private func syncControls(_ sync: SyncState) -> some View {
        switch sync.phase {
        case .unavailable:
            EmptyView()
        case .off:
            Button {
                Task { await app.performSync(.turnOn) }
            } label: {
                Label("Turn on sync", systemImage: "arrow.triangle.2.circlepath")
            }
            .disabled(app.account.signedIn == nil)
            .accessibilityIdentifier("sync-turn-on-button")
        case .on:
            HStack {
                Button {
                    Task { await app.performSync(.pause) }
                } label: {
                    Label("Pause", systemImage: "pause.circle")
                }
                .buttonStyle(.borderless)
                .accessibilityIdentifier("sync-pause-button")
                Button(role: .destructive) {
                    Task { await app.performSync(.turnOff) }
                } label: {
                    Label("Turn off", systemImage: "xmark.circle")
                }
                .buttonStyle(.borderless)
                .accessibilityIdentifier("sync-turn-off-button")
            }
        case .paused:
            HStack {
                Button {
                    Task { await app.performSync(.resume) }
                } label: {
                    Label("Resume", systemImage: "play.circle")
                }
                .buttonStyle(.borderless)
                .accessibilityIdentifier("sync-resume-button")
                Button(role: .destructive) {
                    Task { await app.performSync(.turnOff) }
                } label: {
                    Label("Turn off", systemImage: "xmark.circle")
                }
                .buttonStyle(.borderless)
            }
        case .unreachable:
            Button {
                Task { await app.backgroundRefresh() }
            } label: {
                Label("Try again", systemImage: "arrow.clockwise")
            }
            .accessibilityIdentifier("sync-retry-button")
        case .notConnected:
            Button {
                Task { await app.performSync(.connect) }
            } label: {
                Label("Connect this folder", systemImage: "link")
            }
            .accessibilityIdentifier("sync-connect-button")
        case .accountLost:
            if app.account.phase.isSignedIn || sync.canSetUpAgain {
                Button {
                    Task { await app.performSync(.setUpAgain) }
                } label: {
                    Label("Set up sync again", systemImage: "arrow.triangle.2.circlepath")
                }
                .accessibilityIdentifier("sync-set-up-again-button")
            }
        }
    }

    private static func shortFingerprint(_ fingerprint: String) -> String {
        let compact = fingerprint.replacingOccurrences(of: " ", with: "")
        let short = String(compact.prefix(16))
        return stride(from: 0, to: short.count, by: 4).map { offset -> String in
            let start = short.index(short.startIndex, offsetBy: offset)
            let end = short.index(start, offsetBy: min(4, short.count - offset))
            return String(short[start..<end])
        }.joined(separator: " ")
    }
}

// MARK: - Plugins settings

struct PluginsSettingsView: View {
    @Environment(AppModel.self) private var app

    private var onDevice: [PluginInfo] {
        app.plugins.filter { $0.availability == .available }
    }

    private var desktopOnly: [PluginInfo] {
        app.plugins.filter { $0.availability == .desktopOnly }
    }

    var body: some View {
        List {
            Section("On this device") {
                ForEach(onDevice) { plugin in
                    PluginSettingsRow(plugin: plugin)
                }
            }
            if !desktopOnly.isEmpty {
                Section("Desktop only") {
                    ForEach(desktopOnly) { plugin in
                        PluginSettingsRow(plugin: plugin)
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle("Plugins")
        .navigationBarTitleDisplayMode(.inline)
    }
}

private struct PluginSettingsRow: View {
    let plugin: PluginInfo

    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            PluginIconTile(symbol: plugin.symbol, tint: Theme.tint(named: plugin.tint), size: 30)
            VStack(alignment: .leading, spacing: 2) {
                Text(plugin.name)
                    .font(.body)
                    .foregroundStyle(plugin.availability == .desktopOnly ? .secondary : .primary)
                Text(plugin.summary)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
            }
            Spacer(minLength: 8)
            HStack(spacing: 5) {
                ForEach(PluginPlatform.allCases, id: \.self) { platform in
                    Image(systemName: platform.symbol)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(
                            plugin.platforms.contains(platform)
                                ? Color.primary.opacity(0.7)
                                : Color.secondary.opacity(0.25)
                        )
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(platformLabel)
        }
        .accessibilityElement(children: .combine)
    }

    private var platformLabel: String {
        let names = plugin.platforms.map(\.label)
        if plugin.availability == .desktopOnly {
            return "Desktop only"
        }
        return "Available on " + names.joined(separator: ", ")
    }
}

// MARK: - About

struct AboutView: View {
    @Environment(AppModel.self) private var app
    @State private var showingReset = false

    private var version: String {
        let short = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.1.0"
        let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "1"
        return "\(short) (\(build))"
    }

    var body: some View {
        List {
            Section {
                VStack(spacing: 10) {
                    ZStack {
                        RoundedRectangle(cornerRadius: 17, style: .continuous)
                            .fill(
                                LinearGradient(
                                    colors: [Theme.brand, Theme.tint(named: "lavender")],
                                    startPoint: .topLeading,
                                    endPoint: .bottomTrailing
                                )
                            )
                        Text("N")
                            .font(.system(size: 36, weight: .bold, design: .rounded))
                            .foregroundStyle(.white)
                    }
                    .frame(width: 74, height: 74)
                    .accessibilityHidden(true)

                    Text("Noura")
                        .font(.title2.bold())
                    Text("Version \(version)")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                    Text("A local-first workspace for humans and AI.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 12)
                .listRowBackground(Color.clear)
            }

            Section {
                LabeledContent("Storage", value: app.store.isDemo ? "Demo store on this device" : "Local workspace")
                LabeledContent("Editor", value: EditorHostRegistry.shared.isAvailable ? "editor-egui" : "Native Markdown")
                LabeledContent("License", value: "MIT")
                Link(destination: URL(string: "https://noura.app")!) {
                    LabeledContent("Website", value: "noura.app")
                }
            }

            if app.store.isDemo {
                Section {
                    Button("Reset Demo Data", role: .destructive) {
                        showingReset = true
                    }
                } footer: {
                    Text("Notes, tasks, events, and chats return to their starting state.")
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle("About")
        .navigationBarTitleDisplayMode(.inline)
        .confirmationDialog(
            "Reset demo data?",
            isPresented: $showingReset,
            titleVisibility: .visible
        ) {
            Button("Reset", role: .destructive) {
                Task { await app.resetDemo() }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Notes, tasks, events, and chats return to their starting state.")
        }
    }
}
