import SwiftUI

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
                            Text(app.syncStatus.label)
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
    @State private var showingSyncNotice = false

    var body: some View {
        List {
            Section {
                LabeledContent("Status", value: app.syncStatus.label)
                LabeledContent("Storage", value: app.store.isDemo ? "Demo store on this device" : "On this iPhone")
            } footer: {
                Text("Sync keeps workspaces encrypted end to end across your devices. Sign-in arrives with the mobile kernel.")
            }

            Section {
                Button {
                    showingSyncNotice = true
                } label: {
                    Label("Sign in to Sync", systemImage: "person.crop.circle")
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle("Sync & Account")
        .navigationBarTitleDisplayMode(.inline)
        .alert("Sync isn't connected", isPresented: $showingSyncNotice) {
            Button("OK", role: .cancel) {}
        } message: {
            Text("The demo workspace stays on this device. Sign-in arrives with the mobile kernel.")
        }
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
