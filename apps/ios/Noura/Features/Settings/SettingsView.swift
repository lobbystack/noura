import SwiftUI
import UIKit

private enum SettingsRoute: Hashable {
    case workspaces
    case sync
    case interface
    case plugins
    case about
}

struct SettingsView: View {
    var showsDoneButton = false

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @AppStorage("noura.appearance") private var appearance = "system"
    @State private var path: [SettingsRoute] = []

    var body: some View {
        NavigationStack(path: $path) {
            List {
                Section(L10n.tr("Workspace")) {
                    NavigationLink(value: SettingsRoute.workspaces) {
                        HStack(spacing: 12) {
                            PluginIconTile(symbol: "folder.fill", tint: Theme.brand, size: 30)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(app.currentWorkspace?.name ?? L10n.tr("Workspace"))
                                    .foregroundStyle(.primary)
                                Text(L10n.tr(app.currentWorkspace?.detail ?? "This iPhone"))
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }

                Section(L10n.tr("Account")) {
                    NavigationLink(value: SettingsRoute.sync) {
                        HStack(spacing: 12) {
                            Image(systemName: "lock.icloud")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(Theme.brand)
                                .frame(width: 24)
                            Text(L10n.tr("Sync & account"))
                                .foregroundStyle(.primary)
                            Spacer(minLength: 8)
                            Text(app.account.signedIn != nil ? app.sync.summaryLabel : L10n.tr("Signed out"))
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                Section(L10n.tr("Interface")) {
                    NavigationLink(value: SettingsRoute.interface) {
                        HStack(spacing: 12) {
                            Image(systemName: "rectangle.bottomthird.inset.filled")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(Theme.brand)
                                .frame(width: 24)
                            Text(L10n.tr("Tab bar"))
                                .foregroundStyle(.primary)
                            Spacer(minLength: 8)
                            Text(tabBarSummary)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                        }
                    }
                    .accessibilityIdentifier("settings-interface-link")
                }

                Section(L10n.tr("Plugins")) {
                    NavigationLink(value: SettingsRoute.plugins) {
                        HStack(spacing: 12) {
                            Image(systemName: "puzzlepiece.extension")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(Theme.brand)
                                .frame(width: 24)
                            Text(L10n.tr("Plugins"))
                                .foregroundStyle(.primary)
                        }
                    }
                    .accessibilityIdentifier("settings-plugins-link")
                }

                let pluginSettings = app.pluginSettingsPages
                if !pluginSettings.isEmpty {
                    Section(L10n.tr("Plugin settings")) {
                        ForEach(pluginSettings) { page in
                            NavigationLink {
                                PluginSettingsScreen(sectionID: page.sectionID)
                            } label: {
                                HStack(spacing: 12) {
                                    Image(systemName: "gearshape")
                                        .font(.system(size: 16, weight: .medium))
                                        .foregroundStyle(Theme.brand)
                                        .frame(width: 24)
                                    Text(page.title)
                                        .foregroundStyle(.primary)
                                }
                            }
                        }
                    }
                }

                Section(L10n.tr("General")) {
                    Picker(
                        L10n.tr("Language"),
                        selection: Binding(
                            get: { app.language },
                            set: { app.setLanguage($0) }
                        )
                    ) {
                        ForEach(AppLanguage.allCases) { option in
                            Text(option.title).tag(option)
                        }
                    }
                    .accessibilityIdentifier("settings-language-picker")

                    Picker(L10n.tr("Appearance"), selection: $appearance) {
                        Text(L10n.tr("System")).tag("system")
                        Text(L10n.tr("Light")).tag("light")
                        Text(L10n.tr("Dark")).tag("dark")
                    }
                    .pickerStyle(.segmented)
                }

                Section(L10n.tr("About")) {
                    NavigationLink(value: SettingsRoute.about) {
                        HStack(spacing: 12) {
                            Image(systemName: "info.circle")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(Theme.brand)
                                .frame(width: 24)
                            Text(L10n.tr("About Noura"))
                                .foregroundStyle(.primary)
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle(L10n.tr("Settings"))
            .navigationBarTitleDisplayMode(showsDoneButton ? .inline : .automatic)
            .toolbar {
                if showsDoneButton {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button(L10n.tr("Done")) { dismiss() }
                    }
                }
            }
            .navigationDestination(for: SettingsRoute.self) { route in
                switch route {
                case .workspaces:
                    WorkspacesSettingsView()
                case .sync:
                    SyncSettingsView()
                case .interface:
                    TabBarSettingsView()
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

    private var tabBarSummary: String {
        let names = app.tabBarPlugins.map { L10n.tr($0.name) }
        return names.isEmpty ? L10n.tr("Files only") : names.joined(separator: ", ")
    }

    private func consumePendingPage() {
        guard let page = app.pendingSettingsPage else { return }
        app.pendingSettingsPage = nil
        switch page {
        case "workspaces": path = [.workspaces]
        case "sync": path = [.sync]
        case "interface", "tabbar": path = [.interface]
        case "plugins": path = [.plugins]
        case "about": path = [.about]
        default: path = []
        }
    }
}

// MARK: - Interface (Tab bar)

struct TabBarSettingsView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        let enabledPlugins = app.enabledMobilePlugins
        List {
            Section {
                HStack(spacing: 12) {
                    PluginIconTile(symbol: "folder.fill", tint: Theme.brand, size: 30)
                    Text(L10n.tr("Files"))
                        .foregroundStyle(.primary)
                    Spacer(minLength: 8)
                    Text(L10n.tr("Always shown"))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }

                ForEach(enabledPlugins) { plugin in
                    let isShown = app.isPluginInTabBar(plugin.id)
                    let canToggleOn = isShown || app.canAddMoreTabBarPlugins
                    HStack(spacing: 12) {
                        PluginIconTile(symbol: plugin.symbol, tint: Theme.tint(named: plugin.tint), size: 30, assetName: plugin.id == "orbs" ? "OrbIcon" : nil)
                        Toggle(
                            L10n.tr(plugin.name),
                            isOn: Binding(
                                get: { isShown },
                                set: { visible in
                                    app.setPluginInTabBar(plugin.id, visible: visible)
                                }
                            )
                        )
                        .disabled(!canToggleOn)
                        .accessibilityIdentifier("tabbar-toggle-\(plugin.id)")
                    }
                }
            } footer: {
                Text(L10n.format("Up to %d plugins fit next to Files.", AppModel.maxTabBarPlugins))
            }

            if app.hasCustomTabBarPlugins {
                Section {
                    Button(L10n.tr("Reset defaults")) {
                        app.resetTabBarPlugins()
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(L10n.tr("Tab bar"))
        .navigationBarTitleDisplayMode(.inline)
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
                            PluginIconTile(symbol: workspace.kind == .demo ? "doc.text.fill" : "folder.fill", tint: Theme.brand, size: 30)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(workspace.name)
                                    .foregroundStyle(.primary)
                                Text(L10n.tr(workspace.detail))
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
                    .accessibilityLabel(
                        workspace.id == app.currentWorkspace?.id
                            ? L10n.format("%@, current workspace", workspace.name)
                            : workspace.name
                    )
                }
            } footer: {
                Text(L10n.tr("Each workspace is a folder of Markdown files on this device."))
            }

            Section {
                Button {
                    showingNewWorkspace = true
                } label: {
                    Label(L10n.tr("New Workspace"), systemImage: "plus")
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(L10n.tr("Workspaces"))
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
    @State private var invitationLink = ""
    @State private var showingKitImporter = false
    @State private var kitImport: RecoveryKitImport?
    @State private var kitImportError: String?
    @State private var sharingKitURL: URL?
    @State private var showingDeleteSyncedCopy = false
    @State private var showingDeleteAccount = false
    @State private var deleteAccountError: String?
    @FocusState private var serverFocused: Bool

    var body: some View {
        List {
            if app.store.isDemo {
                demoSection
            } else {
                accountSection
                if case .signedIn(let view) = app.account.phase {
                    signedInExtraSections(view)
                }
                if app.account.invitation != nil {
                    invitationSection
                } else if case .signedOut = app.account.phase {
                    invitationOpenSection
                    recoveryOpenSection
                }
                workspaceSyncSection
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(L10n.tr("Sync & Account"))
        .navigationBarTitleDisplayMode(.inline)
        .refreshable {
            await app.backgroundRefresh()
            await app.refreshMembers()
        }
        .fileImporter(isPresented: $showingKitImporter, allowedContentTypes: [.data]) { result in
            switch result {
            case .failure(let error):
                kitImportError = error.localizedDescription
            case .success(let url):
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                do {
                    let data = try Data(contentsOf: url)
                    let directory = recoveryKitTempDirectory()
                    let destination = directory.appendingPathComponent("kit-\(UUID().uuidString).noura-kit")
                    try data.write(to: destination, options: .atomic)
                    kitImport = RecoveryKitImport(path: destination.path)
                } catch {
                    kitImportError = "Couldn't read that recovery kit file. Choose a valid .noura-kit file and try again."
                }
            }
        }
        .sheet(item: $kitImport, onDismiss: {
            cleanupTempKitFiles(ifInside: recoveryKitTempDirectory())
        }) { item in
            RecoverKitSheet(path: item.path) { secret in
                await app.performAccount(.recover(path: item.path, secret: secret))
            }
        }
        .sheet(item: Binding(
            get: { sharingKitURL.map { RecoveryKitShareItem(url: $0) } },
            set: { sharingKitURL = $0?.url }
        )) { item in
            RecoveryKitShareSheet(url: item.url) {
                try? FileManager.default.removeItem(at: item.url)
                sharingKitURL = nil
            }
        }
        .alert("Couldn't open recovery kit", isPresented: Binding(
            get: { kitImportError != nil },
            set: { if !$0 { kitImportError = nil } }
        )) {
            Button(L10n.tr("OK"), role: .cancel) { kitImportError = nil }
        } message: {
            Text(kitImportError ?? "")
        }
        .alert("Delete synced copy?", isPresented: $showingDeleteSyncedCopy) {
            Button(L10n.tr("Delete synced copy"), role: .destructive) {
                Task { await app.performSync(.deleteSyncedCopy) }
            }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: {
            Text(L10n.tr("This removes the workspace from Noura's servers and stops syncing it on every device. Files on your devices stay."))
        }
        .alert(L10n.tr("Delete account?"), isPresented: $showingDeleteAccount) {
            Button(L10n.tr("Delete account"), role: .destructive) {
                Task {
                    await app.deleteAccount()
                    if let problem = app.account.problem, !problem.isEmpty {
                        deleteAccountError = problem
                    }
                }
            }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: {
            Text(L10n.tr("This permanently deletes your cloud account and synced copies, while files on this iPhone stay intact."))
        }
        .alert("Couldn't delete account", isPresented: Binding(
            get: { deleteAccountError != nil },
            set: { if !$0 { deleteAccountError = nil } }
        )) {
            Button(L10n.tr("OK"), role: .cancel) { deleteAccountError = nil }
        } message: {
            Text(deleteAccountError ?? "")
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
            LabeledContent(L10n.tr("Status"), value: app.syncStatus.label)
            LabeledContent(L10n.tr("Storage"), value: "Demo store on this device")
        } footer: {
            Text(L10n.tr("The demo workspace stays on this device."))
        }
    }

    // MARK: Account

    @ViewBuilder
    private var accountSection: some View {
        Section {
            HStack(spacing: 10) {
                Image(systemName: "server.rack")
                    .foregroundStyle(.secondary)
                TextField(L10n.tr("Server address"), text: $serverDraft)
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
            Text(L10n.tr("Account"))
        } footer: {
            if case .signedOut = app.account.phase {
                Text(L10n.tr("Sign in through your browser, then approve this iPhone from a device that already uses your account."))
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
                Label(L10n.tr("Sign in to Sync"), systemImage: "person.crop.circle")
            }
            .disabled(app.account.busy || app.account.serverProblem != nil)
            .accessibilityIdentifier("account-sign-in-button")
            if app.account.canRetry {
                Button {
                    Task { await app.performAccount(.retry) }
                } label: {
                    Label(L10n.tr("Try again"), systemImage: "arrow.clockwise")
                }
                .accessibilityIdentifier("account-retry-button")
            }
            if app.account.reconnecting {
                Text(L10n.tr("Trying to reach the sync server…"))
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }

        case .signingIn(let userCode):
            VStack(alignment: .leading, spacing: 8) {
                Text(L10n.tr("Approve this code in your browser"))
                    .font(.subheadline.weight(.medium))
                Text(userCode)
                    .font(.system(.title2, design: .monospaced).weight(.semibold))
                    .textSelection(.enabled)
                    .accessibilityIdentifier("account-sign-in-code")
                HStack {
                    Button {
                        Task { await app.openAuthPage() }
                    } label: {
                        Label(L10n.tr("Open browser"), systemImage: "safari")
                    }
                    .accessibilityIdentifier("account-open-browser-button")
                    Button {
                        UIPasteboard.general.string = userCode
                    } label: {
                        Label(L10n.tr("Copy code"), systemImage: "doc.on.doc")
                    }
                }
            }
            .padding(.vertical, 4)
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label(L10n.tr("Cancel sign-in"), systemImage: "xmark")
            }

        case .waitingForApproval(let fingerprint, let code, let confirmed):
            VStack(alignment: .leading, spacing: 8) {
                Text(L10n.tr("Approve this iPhone on a device that is already signed in"))
                    .font(.subheadline.weight(.medium))
                Text("This device: \(Self.shortFingerprint(fingerprint))")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                if let code {
                    Text(L10n.tr("Check that both devices show the same code."))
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
                        Text(L10n.tr("Waiting for the other device to finish approving this iPhone…"))
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                } else {
                    Text(L10n.tr("Waiting for a signed-in device to start the approval…"))
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .accessibilityIdentifier("account-waiting-approval")
                }
            }
            .padding(.vertical, 4)
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label(L10n.tr("Cancel sign-in"), systemImage: "xmark")
            }

        case .signedIn(let view):
            signedInRows(view)

        case .recovering(let view):
            Text(L10n.tr("Recovering your account with a kit"))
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
            if !view.devices.isEmpty {
                Text(L10n.tr("Other devices"))
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.secondary)
                ForEach(view.devices) { device in
                    Toggle(isOn: Binding(
                        get: { device.keep },
                        set: { newValue in
                            guard newValue != device.keep else { return }
                            Task { await app.performAccount(.toggleKeep(device.device)) }
                        }
                    )) {
                        VStack(alignment: .leading, spacing: 1) {
                            Text(device.label)
                            Text(Self.shortFingerprint(device.device))
                                .font(.caption2.monospaced())
                                .foregroundStyle(.secondary)
                        }
                    }
                    .accessibilityLabel("\(device.label), keep device")
                }
                Text(L10n.tr("Devices you don't keep are removed when recovery finishes."))
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Button(L10n.tr("Confirm recovery")) {
                Task { await app.performAccount(.confirmRecovery) }
            }
            .disabled(app.account.busy)

        case .resetCode:
            Text(L10n.tr("Enter the code emailed to you to reset your devices."))
                .font(.footnote)
                .foregroundStyle(.secondary)
            TextField(L10n.tr("Emailed code"), text: $resetCode)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            Button(L10n.tr("Start the new device list")) {
                Task { await app.performAccount(.confirmReset(resetCode)) }
            }
            .disabled(resetCode.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label(L10n.tr("Cancel"), systemImage: "xmark")
            }

        case .kitLost:
            Text(L10n.tr("The recovery kit can't restore this account. Reset your devices to sign in again."))
                .font(.footnote)
            Button(L10n.tr("Reset devices")) {
                Task { await app.performAccount(.startReset) }
            }
            Button(role: .cancel) {
                Task { await app.performAccount(.cancelSignIn) }
            } label: {
                Label(L10n.tr("Cancel"), systemImage: "xmark")
            }

        case .chainStopped:
            Text(L10n.tr("This device stopped trusting your account's device list. Try again or reset your devices."))
                .font(.footnote)
            Button {
                Task { await app.performAccount(.retry) }
            } label: {
                Label(L10n.tr("Try again"), systemImage: "arrow.clockwise")
            }
            Button(L10n.tr("Reset devices")) {
                Task { await app.performAccount(.startReset) }
            }

        case .removed(let by):
            Text("This device was removed from the account by \(Self.shortFingerprint(by)).")
                .font(.footnote)
            Button {
                Task { await app.performAccount(.signIn) }
            } label: {
                Label(L10n.tr("Sign in again"), systemImage: "person.crop.circle")
            }

        case .retired(let fingerprint):
            Text("Your account's device list was reset. Sign in again to join the new one (\(Self.shortFingerprint(fingerprint))).")
                .font(.footnote)
            Button {
                Task { await app.performAccount(.signIn) }
            } label: {
                Label(L10n.tr("Sign in again"), systemImage: "person.crop.circle")
            }
        }
    }

    @ViewBuilder
    private func signedInRows(_ view: AccountSignedInView) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "checkmark.seal.fill")
                .foregroundStyle(.green)
            Text(L10n.tr("Signed in"))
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
                    Text(L10n.tr("Check that both devices show the same code."))
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                    Text(code)
                        .font(.system(.title2, design: .monospaced).weight(.semibold))
                        .accessibilityIdentifier("account-approval-code")
                    Button {
                        Task { await app.performAccount(.confirmApproval) }
                    } label: {
                        Label(L10n.tr("Codes match"), systemImage: "checkmark.shield")
                    }
                    .accessibilityIdentifier("account-confirm-approval-button")
                } else {
                    Text(L10n.tr("Waiting for the new device to show its code…"))
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                Button(role: .cancel) {
                    Task { await app.performAccount(.cancelApproval) }
                } label: {
                    Label(L10n.tr("Cancel approval"), systemImage: "xmark")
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
                Button(L10n.tr("Approve")) {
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
                    Button(L10n.tr("Sign out"), role: .destructive) {
                        Task { await app.performAccount(.confirmSignOut) }
                    }
                    .accessibilityIdentifier("account-confirm-sign-out-button")
                    Button(L10n.tr("Stay signed in")) {
                        Task { await app.performAccount(.cancelSignOut) }
                    }
                }
            }
            .padding(.vertical, 4)
        } else {
            Button(role: .destructive) {
                Task { await app.performAccount(.signOut) }
            } label: {
                Label(L10n.tr("Sign out"), systemImage: "rectangle.portrait.and.arrow.right")
            }
            .accessibilityIdentifier("account-sign-out-button")
        }

        Button(role: .destructive) {
            showingDeleteAccount = true
        } label: {
            Label(L10n.tr("Delete account"), systemImage: "trash")
        }
        .disabled(app.account.busy)
        .accessibilityIdentifier("account-delete-button")
    }

    // MARK: Invitation, recovery kit and signed-in sections

    private struct RecoveryKitImport: Identifiable {
        let id = UUID()
        let path: String
    }

    @ViewBuilder
    private var invitationOpenSection: some View {
        Section(L10n.tr("Invitation")) {
            TextField(L10n.tr("Invitation link"), text: $invitationLink)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.URL)
                .accessibilityIdentifier("invitation-link-field")
            Button {
                Task {
                    await app.performAccount(.openInvitation(invitationLink))
                    invitationLink = ""
                }
            } label: {
                Label(L10n.tr("Open invitation"), systemImage: "envelope.open")
            }
            .disabled(invitationLink.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || app.account.busy)
        }
    }

    @ViewBuilder
    private var recoveryOpenSection: some View {
        Section {
            Button {
                showingKitImporter = true
            } label: {
                Label(L10n.tr("Recover from a kit"), systemImage: "key")
            }
            .accessibilityIdentifier("recover-kit-button")
        } header: {
            Text(L10n.tr("Recovery kit"))
        } footer: {
            Text(L10n.tr("Use a recovery kit you exported earlier and its secret to restore your account on this iPhone."))
        }
    }

    @ViewBuilder
    private var invitationSection: some View {
        if let invitation = app.account.invitation {
            Section(L10n.tr("Invitation")) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(invitation.workspace)
                        .font(.subheadline.weight(.medium))
                    Text("\(invitation.inviter) invited you as \(invitation.role)")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                switch invitation.stage {
                case "waiting":
                    Text("Approve this iPhone on \(invitation.inviter)'s device.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                    if let fingerprint = invitation.fingerprint {
                        Text(Self.shortFingerprint(fingerprint))
                            .font(.caption.monospaced())
                            .foregroundStyle(.secondary)
                    }
                    if let code = invitation.code {
                        Text(L10n.tr("Check that both devices show the same code."))
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                        Text(code)
                            .font(.system(.title2, design: .monospaced).weight(.semibold))
                            .accessibilityIdentifier("invitation-approval-code")
                        Button {
                            Task { await app.performAccount(.confirmInvitationCode) }
                        } label: {
                            Label(invitation.confirmed ? "Code confirmed" : "Confirm code", systemImage: invitation.confirmed ? "checkmark.circle.fill" : "checkmark.circle")
                        }
                        .disabled(invitation.confirmed)
                        .accessibilityIdentifier("invitation-confirm-code")
                    } else {
                        Text(L10n.tr("Waiting for the approving device…"))
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                    Button(role: .cancel) {
                        Task { await app.performAccount(.cancelInvitation) }
                    } label: {
                        Label(L10n.tr("Cancel invitation"), systemImage: "xmark")
                    }
                case "joined":
                    if invitation.downloading == true {
                        HStack(spacing: 8) {
                            ProgressView().controlSize(.small)
                            Text(L10n.tr("Downloading the workspace…")).font(.footnote)
                        }
                        Button(role: .cancel) {
                            Task { await app.performAccount(.cancelDownload) }
                        } label: {
                            Label("Cancel download", systemImage: "xmark")
                        }
                    } else {
                        Button {
                            Task {
                                await app.performAccount(.downloadInvited(folder: downloadFolderPath(invitation.workspace)))
                            }
                        } label: {
                            Label(L10n.tr("Download workspace here"), systemImage: "arrow.down.circle")
                        }
                        .accessibilityIdentifier("invitation-download-button")
                        Button(role: .cancel) {
                            Task { await app.performAccount(.cancelInvitation) }
                        } label: {
                            Label(L10n.tr("Close invitation"), systemImage: "xmark")
                        }
                    }
                default:
                    Button {
                        Task { await app.performAccount(.acceptInvitation) }
                    } label: {
                        Label(L10n.tr("Accept invitation"), systemImage: "checkmark.circle")
                    }
                    .accessibilityIdentifier("invitation-accept-button")
                    Button(role: .cancel) {
                        Task { await app.performAccount(.cancelInvitation) }
                    } label: {
                        Label(L10n.tr("Decline invitation"), systemImage: "xmark")
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func signedInExtraSections(_ view: AccountSignedInView) -> some View {
        if !view.alerts.isEmpty {
            Section(L10n.tr("Account alerts")) {
                ForEach(view.alerts) { alert in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(alert.text).font(.footnote)
                        HStack {
                            if let device = alert.endSessions {
                                Button(L10n.tr("End sessions")) {
                                    Task { await app.performAccount(.endSessions(device)) }
                                }
                                .buttonStyle(.bordered)
                            }
                            if let account = alert.checkAgain {
                                Button(L10n.tr("Check again")) {
                                    Task { await app.performAccount(.checkChainAgain(account)) }
                                }
                                .buttonStyle(.bordered)
                            }
                        }
                    }
                }
            }
        }

        if let removal = view.removal {
            Section("Remove \(removal.label)") {
                ForEach(removal.withIt) { choice in
                    if choice.keepable {
                        Toggle(isOn: Binding(
                            get: { choice.keep },
                            set: { newValue in
                                guard newValue != choice.keep else { return }
                                Task { await app.performAccount(.toggleKeep(choice.device)) }
                            }
                        )) {
                            VStack(alignment: .leading, spacing: 1) {
                                Text(choice.label)
                                Text(Self.shortFingerprint(choice.device))
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(.secondary)
                            }
                        }
                    } else {
                        Text(choice.label)
                    }
                }
                HStack {
                    Button(L10n.tr("Remove"), role: .destructive) {
                        Task { await app.performAccount(.confirmRemove) }
                    }
                    .accessibilityIdentifier("account-confirm-remove-button")
                    Button(L10n.tr("Cancel")) {
                        Task { await app.performAccount(.cancelRemove) }
                    }
                }
            }
        }

        Section(L10n.tr("Devices")) {
            ForEach(view.devices) { device in
                HStack(alignment: .center, spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            Text(device.title)
                            if device.thisDevice {
                                Text(L10n.tr("This iPhone"))
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            if device.removed {
                                Text(L10n.tr("Removed"))
                                    .font(.caption)
                                    .foregroundStyle(Theme.tint(named: "orange"))
                            }
                            if device.recovery {
                                Text(L10n.tr("Recovery"))
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                        Text("\(device.how) · \(Self.shortFingerprint(device.fingerprint))")
                            .font(.caption2.monospaced())
                            .foregroundStyle(.secondary)
                    }
                    Spacer(minLength: 8)
                    if !device.thisDevice && !device.removed {
                        Button(L10n.tr("Remove"), role: .destructive) {
                            Task { await app.performAccount(.remove(device.device)) }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !view.workspaces.isEmpty {
            Section(L10n.tr("Account workspaces")) {
                ForEach(view.workspaces) { workspace in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(workspace.name)
                            if let folder = workspace.folder, !folder.isEmpty {
                                Text(folder)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(1)
                            }
                        }
                        Spacer(minLength: 8)
                        if view.downloading == workspace.workspace {
                            ProgressView().controlSize(.small)
                        } else if workspace.folder == nil || workspace.folder?.isEmpty == true {
                            Button(L10n.tr("Download")) {
                                Task {
                                    await app.performAccount(.download(
                                        workspace: workspace.workspace,
                                        folder: downloadFolderPath(workspace.name)
                                    ))
                                }
                            }
                            .buttonStyle(.bordered)
                        }
                    }
                }
                if view.downloading != nil {
                    Button(role: .cancel) {
                        Task { await app.performAccount(.cancelDownload) }
                    } label: {
                        Label("Cancel download", systemImage: "xmark")
                    }
                }
            }
        }

        if let plan = view.plan {
            Section(L10n.tr("Plan")) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(plan.name).font(.subheadline.weight(.medium))
                    if !plan.usage.isEmpty {
                        Text(plan.usage).font(.caption).foregroundStyle(plan.pastDue ? .red : .secondary)
                    }
                }
            }
        }

        if let kit = view.kit {
            Section(L10n.tr("Recovery kit")) {
                Text(L10n.tr("Write this secret down. It is shown once and can't be recovered."))
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                Text(kit.secret)
                    .font(.system(.headline, design: .monospaced))
                    .textSelection(.enabled)
                    .accessibilityIdentifier("account-kit-secret")
                Button {
                    sharingKitURL = URL(fileURLWithPath: kit.path)
                } label: {
                    Label(L10n.tr("Share kit file"), systemImage: "square.and.arrow.up")
                }
                Button(L10n.tr("I wrote it down")) {
                    try? FileManager.default.removeItem(atPath: kit.path)
                    Task { await app.performAccount(.dismissKit) }
                }
                .accessibilityIdentifier("account-kit-dismiss-button")
            }
        } else if view.kitReplacement == nil {
            Section(L10n.tr("Recovery kit")) {
                Button {
                    Task { await app.performAccount(.exportKit(path: exportKitPath())) }
                } label: {
                    Label(L10n.tr("Export recovery kit"), systemImage: "key")
                }
                .accessibilityIdentifier("account-export-kit-button")
                if view.offerKit {
                    Text(L10n.tr("Export a new kit after changing devices or joining a workspace."))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        }

        if let replacement = view.kitReplacement {
            Section(L10n.tr("Replace recovery kit")) {
                Text(L10n.tr("Replacing the kit removes the devices the old kit recovered unless you keep them."))
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                ForEach(replacement.devices) { device in
                    Toggle(isOn: Binding(
                        get: { device.keep },
                        set: { newValue in
                            guard newValue != device.keep else { return }
                            Task { await app.performAccount(.toggleKeep(device.device)) }
                        }
                    )) {
                        VStack(alignment: .leading, spacing: 1) {
                            Text(device.label)
                            Text(Self.shortFingerprint(device.device))
                                .font(.caption2.monospaced())
                                .foregroundStyle(.secondary)
                        }
                    }
                }
                HStack {
                    Button(L10n.tr("Replace kit"), role: .destructive) {
                        Task { await app.performAccount(.confirmExportKit) }
                    }
                    Button(L10n.tr("Cancel")) {
                        Task { await app.performAccount(.cancelExportKit) }
                    }
                }
            }
        }

        if view.resetFingerprint != nil || !view.resetWaits.isEmpty || !view.resetRequests.isEmpty || view.resetApproval != nil {
            Section(L10n.tr("Device reset")) {
                if let fingerprint = view.resetFingerprint {
                    Text("Your device list was reset. New fingerprint: \(Self.shortFingerprint(fingerprint)).")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                ForEach(Array(view.resetWaits.enumerated()), id: \.offset) { index, wait in
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Workspace \(wait.workspace)")
                            .font(.subheadline.weight(.medium))
                        if let code = wait.code {
                            Text(L10n.tr("Check that both devices show the same code."))
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                            Text(code)
                                .font(.system(.title3, design: .monospaced).weight(.semibold))
                            Button(wait.confirmed ? "Code confirmed" : "Confirm code") {
                                Task { await app.performAccount(.confirmResetWait(index)) }
                            }
                            .disabled(wait.confirmed)
                        } else if wait.setUpAgain {
                            Button(L10n.tr("Set up sync again")) {
                                Task { await app.performAccount(.setUpAfterReset(index)) }
                            }
                        } else {
                            Text(L10n.tr("Waiting for a member to accept the reset."))
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        }
                    }
                }
                ForEach(Array(view.resetRequests.enumerated()), id: \.element.id) { index, request in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(request.label)
                            Text(Self.shortFingerprint(request.fingerprint))
                                .font(.caption2.monospaced())
                                .foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 8)
                        Button(L10n.tr("Answer")) {
                            Task { await app.performAccount(.acceptReset(index)) }
                        }
                        .buttonStyle(.bordered)
                        .disabled(view.resetApproval != nil)
                    }
                }
                if let approval = view.resetApproval {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Accepting reset for \(approval.label)")
                            .font(.subheadline.weight(.medium))
                        if let code = approval.code {
                            Text(L10n.tr("Check that both devices show the same code."))
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                            Text(code)
                                .font(.system(.title2, design: .monospaced).weight(.semibold))
                        } else {
                            Text(L10n.tr("Waiting for the resetting device to show its code…"))
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        }
                        HStack {
                            Button(L10n.tr("Accept reset")) {
                                Task { await app.performAccount(.confirmAcceptReset) }
                            }
                            .disabled(approval.code == nil)
                            Button(L10n.tr("Cancel")) {
                                Task { await app.performAccount(.cancelAcceptReset) }
                            }
                        }
                    }
                }
            }
        }

        if !view.addedMembers.isEmpty || !view.removedChanges.isEmpty {
            Section(L10n.tr("Review")) {
                ForEach(view.addedMembers, id: \.self) { line in
                    Text(line).font(.footnote)
                }
                ForEach(view.removedChanges, id: \.self) { line in
                    Text(line).font(.footnote)
                }
            }
        }

        Section(L10n.tr("Members")) {
            NavigationLink {
                MembersScreen()
            } label: {
                Label(L10n.tr("Members and invitations"), systemImage: "person.2")
            }
            .accessibilityIdentifier("members-link")
            if let members = app.members, members.busy {
                HStack(spacing: 8) {
                    ProgressView().controlSize(.small)
                    Text(L10n.tr("Updating members…")).font(.footnote).foregroundStyle(.secondary)
                }
            }
        }
    }

    private func recoveryKitTempDirectory() -> URL {
        var directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("noura-recovery-kit", isDirectory: true)
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? directory.setResourceValues(values)
        return directory
    }

    private func cleanupTempKitFiles(ifInside directory: URL) {
        guard let urls = try? FileManager.default.contentsOfDirectory(
            at: directory,
            includingPropertiesForKeys: nil
        ) else {
            return
        }
        for url in urls where url.pathExtension == "noura-kit" {
            try? FileManager.default.removeItem(at: url)
        }
    }

    private func exportKitPath() -> String {
        let directory = recoveryKitTempDirectory()
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyy-MM-dd HHmmss"
        let name = "Noura recovery kit \(formatter.string(from: Date())).noura-kit"
        return directory.appendingPathComponent(name).path
    }

    private func downloadFolderPath(_ name: String) -> String {
        let directory = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        let base = name.replacingOccurrences(of: "/", with: "-")
        var candidate = directory.appendingPathComponent(base, isDirectory: true)
        var suffix = 2
        while FileManager.default.fileExists(atPath: candidate.path) {
            candidate = directory.appendingPathComponent("\(base) \(suffix)", isDirectory: true)
            suffix += 1
        }
        return candidate.path
    }

    // MARK: Workspace sync

    @ViewBuilder
    private var workspaceSyncSection: some View {
        let sync = app.sync
        Section {
            LabeledContent(L10n.tr("Status"), value: sync.summaryLabel)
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
            if sync.deletingSyncedCopy {
                HStack(spacing: 8) {
                    ProgressView().controlSize(.small)
                    Text(L10n.tr("Deleting synced copy…"))
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            } else if sync.phase == .off && sync.deleted {
                Text(L10n.tr("Synced copy deleted."))
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .accessibilityIdentifier("sync-deleted-label")
            }
            syncControls(sync)
        } header: {
            Text(L10n.tr("Workspace sync"))
        } footer: {
            if app.account.signedIn == nil {
                Text(L10n.tr("Sign in to keep this workspace encrypted end to end across your devices."))
            } else {
                Text(L10n.tr("Files, notes, and attachments are encrypted on this device before they leave it."))
            }
        }

        if let notice = sync.restore {
            Section(L10n.tr("Restore")) {
                Text(notice.line).font(.footnote)
                if notice.resetDevices {
                    Button(L10n.tr("Reset devices")) {
                        Task { await app.performSync(.resetDevices) }
                    }
                }
                if notice.setUpAgain {
                    Button(L10n.tr("Set up sync again")) {
                        Task { await app.performSync(.setUpAgain) }
                    }
                }
                Button(L10n.tr("Dismiss")) {
                    Task { await app.performSync(.dismissRestore) }
                }
            }
        }

        if sync.phase == .off, !sync.onAccount.isEmpty {
            Section(L10n.tr("On your account")) {
                ForEach(sync.onAccount) { option in
                    HStack {
                        Image(systemName: "lock.doc")
                            .foregroundStyle(.secondary)
                        Text(option.name)
                        Spacer()
                        Button(L10n.tr("Download")) {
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
                        Text(L10n.tr("Choose the version to keep."))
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
                Text(L10n.tr("Conflicts"))
            } footer: {
                Text(L10n.tr("Different devices changed this file at the same time. Pick the version to keep."))
            }
        }

        if !sync.stoppedNotes.isEmpty {
            Section(L10n.tr("Live editing stopped")) {
                ForEach(sync.stoppedNotes) { note in
                    HStack {
                        Text(note.path)
                        Spacer()
                        Button(L10n.tr("Keep last good")) {
                            Task { await app.performSync(.keepLastGood(note.rid)) }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.held.isEmpty {
            Section(L10n.tr("Held versions")) {
                ForEach(sync.held) { held in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(held.path)
                            .font(.subheadline.weight(.medium))
                        HStack {
                            Button(L10n.tr("Keep synced")) {
                                Task { await app.performSync(.keepHeld(rid: held.rid, choice: .keepLive)) }
                            }
                            Button(L10n.tr("Keep mine")) {
                                Task { await app.performSync(.keepHeld(rid: held.rid, choice: .keepMine)) }
                            }
                            Button(L10n.tr("Keep both")) {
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
            Section(L10n.tr("Folders waiting for confirmation")) {
                ForEach(sync.heldRoots) { root in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(root.folder).font(.subheadline.weight(.medium))
                        Text("\(root.files.count) file\(root.files.count == 1 ? "" : "s") would be visible to \(root.people) people.")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                        Button(L10n.tr("Share these files")) {
                            Task { await app.performSync(.confirmFolder(root.folder)) }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.deletedAway.isEmpty {
            Section(L10n.tr("Deleted on another device")) {
                ForEach(sync.deletedAway, id: \.self) { path in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(path).font(.subheadline.weight(.medium))
                        HStack {
                            Button(L10n.tr("Delete here")) {
                                Task { await app.performSync(.confirmDeletedAway(path)) }
                            }
                            Button(L10n.tr("Keep it")) {
                                Task { await app.performSync(.keepDeletedAway(path)) }
                            }
                        }
                        .buttonStyle(.bordered)
                    }
                }
            }
        }

        if !sync.archived.isEmpty {
            Section(L10n.tr("Earlier versions")) {
                ForEach(sync.archived) { archived in
                    HStack {
                        Text(archived.path)
                        Spacer()
                        Button(L10n.tr("Restore")) {
                            Task { await app.performSync(.restoreArchived(archived.index)) }
                        }
                        Button(L10n.tr("Discard"), role: .destructive) {
                            Task { await app.performSync(.discardArchived(archived.index)) }
                        }
                    }
                }
            }
        }

        if !sync.textReviews.isEmpty || !sync.unreadable.isEmpty || sync.removalHold || sync.removalOverLimit {
            Section(L10n.tr("Review")) {
                ForEach(sync.textReviews, id: \.self) { line in
                    Text(line).font(.footnote)
                }
                ForEach(sync.unreadable, id: \.self) { line in
                    Text(line).font(.footnote)
                }
                if sync.removalHold {
                    Text(L10n.tr("Changes wait until the workspace records a device removal."))
                        .font(.footnote)
                }
                if sync.removalOverLimit {
                    Text(L10n.tr("The workspace is too full to record a device removal."))
                        .font(.footnote)
                }
                if let ended = sync.ended {
                    Text(ended).font(.footnote)
                }
            }
        }

        if let usage = sync.usage {
            Section(L10n.tr("Storage")) {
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
            Section(L10n.tr("Not synced")) {
                ForEach(sync.skipped, id: \.self) { line in
                    Text(line).font(.footnote).foregroundStyle(.secondary)
                }
            }
        }

        if canDeleteRemote(sync) {
            Section(L10n.tr("Synced copy")) {
                Button(role: .destructive) {
                    showingDeleteSyncedCopy = true
                } label: {
                    Label(L10n.tr("Delete synced copy"), systemImage: "trash")
                }
                .disabled(sync.busy)
                .accessibilityIdentifier("sync-delete-synced-copy-button")
            }
        }
    }

    private func canDeleteRemote(_ sync: SyncState) -> Bool {
        guard sync.canDeleteRemote && !sync.deleted else { return false }
        switch sync.phase {
        case .off:
            return true
        case .on, .paused:
            return sync.ended == nil
        case .unavailable, .unreachable, .notConnected, .accountLost:
            return false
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
                Label(
                    (sync.deleted || !sync.onAccount.isEmpty) ? "Start a new workspace" : "Turn on sync",
                    systemImage: "arrow.triangle.2.circlepath"
                )
            }
            .disabled(app.account.signedIn == nil || sync.busy)
            .accessibilityIdentifier("sync-turn-on-button")
        case .on:
            HStack {
                Button {
                    Task { await app.performSync(.pause) }
                } label: {
                    Label(L10n.tr("Pause"), systemImage: "pause.circle")
                }
                .buttonStyle(.borderless)
                .accessibilityIdentifier("sync-pause-button")
                Button(role: .destructive) {
                    Task { await app.performSync(.turnOff) }
                } label: {
                    Label(L10n.tr("Turn off"), systemImage: "xmark.circle")
                }
                .buttonStyle(.borderless)
                .accessibilityIdentifier("sync-turn-off-button")
            }
        case .paused:
            HStack {
                Button {
                    Task { await app.performSync(.resume) }
                } label: {
                    Label(L10n.tr("Resume"), systemImage: "play.circle")
                }
                .buttonStyle(.borderless)
                .accessibilityIdentifier("sync-resume-button")
                Button(role: .destructive) {
                    Task { await app.performSync(.turnOff) }
                } label: {
                    Label(L10n.tr("Turn off"), systemImage: "xmark.circle")
                }
                .buttonStyle(.borderless)
            }
        case .unreachable:
            Button {
                Task { await app.backgroundRefresh() }
            } label: {
                Label(L10n.tr("Try again"), systemImage: "arrow.clockwise")
            }
            .accessibilityIdentifier("sync-retry-button")
        case .notConnected:
            Button {
                Task { await app.performSync(.connect) }
            } label: {
                Label(L10n.tr("Connect this folder"), systemImage: "link")
            }
            .accessibilityIdentifier("sync-connect-button")
        case .accountLost:
            if app.account.phase.isSignedIn || sync.canSetUpAgain {
                Button {
                    Task { await app.performSync(.setUpAgain) }
                } label: {
                    Label(L10n.tr("Set up sync again"), systemImage: "arrow.triangle.2.circlepath")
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
    @State private var showingAiProviders = false

    private var onDevice: [PluginInfo] {
        app.plugins.filter { $0.availability == .available }
    }

    private var desktopOnly: [PluginInfo] {
        app.plugins.filter { $0.availability == .desktopOnly }
    }

    private var showsAiProviders: Bool {
        !app.store.isDemo && app.plugins.contains { $0.id == "chat" || $0.id == "orbs" }
    }

    var body: some View {
        List {
            let pages = app.pluginSettingsPages
            if (!pages.isEmpty && !app.store.isDemo) || showsAiProviders {
                Section(L10n.tr("Plugin settings")) {
                    if showsAiProviders {
                        Button {
                            showingAiProviders = true
                        } label: {
                            HStack(spacing: 12) {
                                Image(systemName: "key")
                                    .font(.system(size: 16, weight: .medium))
                                    .foregroundStyle(Theme.brand)
                                    .frame(width: 24)
                                Text(L10n.tr("AI providers"))
                                    .foregroundStyle(.primary)
                                Spacer(minLength: 8)
                                Image(systemName: "chevron.right")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(.tertiary)
                            }
                        }
                        .accessibilityIdentifier("plugin-settings-ai-providers")
                    }
                    if !app.store.isDemo {
                        ForEach(pages) { page in
                            NavigationLink {
                                PluginSettingsScreen(sectionID: page.sectionID)
                            } label: {
                                HStack(spacing: 12) {
                                    Image(systemName: "gearshape")
                                        .font(.system(size: 16, weight: .medium))
                                        .foregroundStyle(Theme.brand)
                                        .frame(width: 24)
                                    Text(page.title)
                                        .foregroundStyle(.primary)
                                }
                            }
                        }
                    }
                }
            }
            Section(L10n.tr("On this device")) {
                ForEach(onDevice) { plugin in
                    PluginSettingsRow(plugin: plugin)
                }
            }
            if !desktopOnly.isEmpty {
                Section(L10n.tr("Desktop only")) {
                    ForEach(desktopOnly) { plugin in
                        PluginSettingsRow(plugin: plugin)
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(L10n.tr("Plugins"))
        .navigationBarTitleDisplayMode(.inline)
        .sheet(isPresented: $showingAiProviders) {
            AiProviderSheet()
        }
        .refreshable {
            await app.refreshPluginSurfaces()
            await app.refreshAll()
        }
    }
}

private struct PluginSettingsRow: View {
    @Environment(AppModel.self) private var app
    let plugin: PluginInfo
    @State private var updating = false

    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            PluginIconTile(symbol: plugin.symbol, tint: Theme.tint(named: plugin.tint), size: 30, assetName: plugin.id == "orbs" ? "OrbIcon" : nil)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(L10n.tr(plugin.name))
                        .font(.body)
                        .foregroundStyle(plugin.availability == .desktopOnly ? .secondary : .primary)
                    if !app.store.isDemo && plugin.availability == .available && plugin.running {
                        Circle()
                            .fill(Theme.tint(named: "green"))
                            .frame(width: 7, height: 7)
                            .accessibilityLabel(L10n.tr("Running"))
                    }
                }
                if let problem = plugin.problem, !problem.isEmpty {
                    Text(problem)
                        .font(.caption)
                        .foregroundStyle(Theme.tint(named: "orange"))
                        .lineLimit(2)
                } else if plugin.availability == .desktopOnly {
                    Text(
                        plugin.summary.isEmpty
                            ? L10n.tr("Desktop only")
                            : L10n.format("Desktop only · %@", L10n.tr(plugin.summary))
                    )
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(2)
                } else if !app.store.isDemo && !plugin.installed {
                    Text(L10n.tr("Not installed in this build"))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 8)
            if !plugin.platforms.isEmpty {
                HStack(spacing: 5) {
                    ForEach(plugin.platforms, id: \.self) { platform in
                        Image(systemName: platform.symbol)
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(Color.primary.opacity(0.65))
                    }
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(platformLabel)
            }
            if !app.store.isDemo && plugin.availability == .available && plugin.installed {
                if updating {
                    ProgressView().controlSize(.small)
                } else {
                    Toggle(L10n.format("Enable %@", L10n.tr(plugin.name)), isOn: Binding(
                        get: { plugin.enabled },
                        set: { newValue in toggle(newValue) }
                    ))
                    .labelsHidden()
                    .accessibilityLabel(L10n.format("%@ enabled", L10n.tr(plugin.name)))
                }
            }
        }
        .accessibilityElement(children: .combine)
    }

    private func toggle(_ enabled: Bool) {
        updating = true
        Task { @MainActor in
            let ok = await app.setPluginEnabled(id: plugin.id, enabled: enabled)
            _ = ok
            updating = false
        }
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
                    Image("AppIconPreview")
                        .resizable()
                        .scaledToFit()
                        .frame(width: 74, height: 74)
                        .clipShape(RoundedRectangle(cornerRadius: 17, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 17, style: .continuous)
                                .stroke(Theme.cardStroke, lineWidth: 1)
                        )
                        .shadow(color: Color.black.opacity(0.08), radius: 8, x: 0, y: 3)
                        .accessibilityHidden(true)

                    Text("Noura")
                        .font(.title2.bold())
                    Text("Version \(version)")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                    Text(L10n.tr("A local-first workspace for humans and AI."))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 12)
                .listRowBackground(Color.clear)
            }

            Section {
                LabeledContent(L10n.tr("Storage"), value: app.store.isDemo ? "Demo store on this device" : "Local workspace")
                LabeledContent("Editor", value: EditorHostRegistry.shared.isAvailable ? "editor-egui" : "Native Markdown")
                LabeledContent("License", value: "MIT")
                NavigationLink(L10n.tr("Open-source licenses")) {
                    OpenSourceLicensesView()
                }
            }

            Section {
                Link(destination: URL(string: "https://noura.app/privacy")!) {
                    LabeledContent(L10n.tr("Privacy Policy"), value: "noura.app/privacy")
                }
                Link(destination: URL(string: "https://noura.app/terms")!) {
                    LabeledContent(L10n.tr("Terms of Service"), value: "noura.app/terms")
                }
                Link(destination: URL(string: "https://noura.app")!) {
                    LabeledContent(L10n.tr("Website"), value: "noura.app")
                }
            }

            if app.store.isDemo {
                Section {
                    Button(L10n.tr("Reset Demo Data"), role: .destructive) {
                        showingReset = true
                    }
                } footer: {
                    Text(L10n.tr("Notes, tasks, events, and chats return to their starting state."))
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(L10n.tr("About"))
        .navigationBarTitleDisplayMode(.inline)
        .confirmationDialog(
            "Reset demo data?",
            isPresented: $showingReset,
            titleVisibility: .visible
        ) {
            Button(L10n.tr("Reset"), role: .destructive) {
                Task { await app.resetDemo() }
            }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: {
            Text(L10n.tr("Notes, tasks, events, and chats return to their starting state."))
        }
    }
}

private struct RecoveryKitShareItem: Identifiable {
    let url: URL
    var id: String { url.path }
}

private struct RecoveryKitShareSheet: UIViewControllerRepresentable {
    let url: URL
    let onComplete: () -> Void

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let controller = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        controller.completionWithItemsHandler = { _, _, _, _ in
            onComplete()
        }
        return controller
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

private struct OpenSourceLicensesView: View {
    private let blocks: [String]

    init() {
        if let url = Bundle.main.url(forResource: "THIRD_PARTY_NOTICES", withExtension: "md"),
           let text = try? String(contentsOf: url, encoding: .utf8) {
            self.blocks = text
                .components(separatedBy: "\n\n")
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { !$0.isEmpty }
        } else {
            self.blocks = []
        }
    }

    var body: some View {
        Group {
            if blocks.isEmpty {
                ContentUnavailableView(L10n.tr("Notices unavailable"), systemImage: "doc.text")
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 12) {
                        ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                            Text(block)
                                .font(.system(.caption, design: .monospaced))
                                .foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .textSelection(.enabled)
                        }
                    }
                    .padding(16)
                }
                .background(Theme.groupedBackground)
            }
        }
        .navigationTitle(L10n.tr("Open-source licenses"))
        .navigationBarTitleDisplayMode(.inline)
    }
}
