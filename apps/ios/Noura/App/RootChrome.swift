import SwiftUI
import UIKit

private struct ShowsRootChromeKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var showsRootChrome: Bool {
        get { self[ShowsRootChromeKey.self] }
        set { self[ShowsRootChromeKey.self] = newValue }
    }
}

/// Top-left circular workspace badge opening Switch workspace, Upgrade, and Settings.
struct WorkspaceMenuButton: View {
    @Environment(AppModel.self) private var app

    private var workspaceName: String {
        let trimmed = app.currentWorkspace?.name.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return trimmed.isEmpty ? "Noura" : trimmed
    }

    private var initial: String {
        String(workspaceName.prefix(1)).uppercased()
    }

    private var badgeImage: UIImage {
        let side: CGFloat = 24
        let renderer = UIGraphicsImageRenderer(size: CGSize(width: side, height: side))
        let image = renderer.image { _ in
            let font = UIFont.systemFont(ofSize: 16, weight: .semibold)
            let roundedFont: UIFont
            if let descriptor = font.fontDescriptor.withDesign(.rounded) {
                roundedFont = UIFont(descriptor: descriptor, size: 16)
            } else {
                roundedFont = font
            }
            let attributes: [NSAttributedString.Key: Any] = [
                .font: roundedFont,
                .foregroundColor: UIColor.black
            ]
            let textSize = (initial as NSString).size(withAttributes: attributes)
            let rect = CGRect(
                x: (side - textSize.width) / 2,
                y: (side - textSize.height) / 2,
                width: textSize.width,
                height: textSize.height
            )
            (initial as NSString).draw(in: rect, withAttributes: attributes)
        }
        return image.withRenderingMode(.alwaysTemplate)
    }

    var body: some View {
        Menu {
            Button {
                app.showingWorkspaceSwitcher = true
            } label: {
                Label("Switch workspace", systemImage: "arrow.left.arrow.right")
            }

            Divider()

            Button {
                app.showingUpgrade = true
            } label: {
                Label("Upgrade", systemImage: "arrow.up.circle")
            }

            Button {
                app.showingSettings = true
            } label: {
                Label("Settings", systemImage: "gearshape")
            }
        } label: {
            if #available(iOS 26.0, *) {
                Image(uiImage: badgeImage)
                    .accessibilityLabel("\(workspaceName), workspace menu")
            } else {
                Text(initial)
                    .font(.system(size: 15, weight: .semibold, design: .rounded))
                    .foregroundStyle(.primary)
                    .frame(width: 30, height: 30)
                    .background(
                        Circle()
                            .fill(Color(uiColor: .secondarySystemFill))
                            .overlay(Circle().stroke(Theme.cardStroke, lineWidth: 1))
                    )
                    .accessibilityLabel("\(workspaceName), workspace menu")
            }
        }
        .tint(.primary)
        .accessibilityLabel("\(workspaceName), workspace menu")
        .accessibilityIdentifier("workspace-menu-button")
    }
}

/// Top-right Search icon button present on every root tab.
struct SearchToolbarButton: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        Button {
            app.showingSearch = true
        } label: {
            Image(systemName: "magnifyingglass")
        }
        .accessibilityLabel("Search")
        .accessibilityIdentifier("search-button")
    }
}

/// Floating circular New button positioned at bottom-right above the tab bar on root tabs.
struct UniversalNewButton: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        Menu {
            Button {
                app.createNoteFromNewMenu()
            } label: {
                Label("Note", systemImage: "doc.text")
            }

            if app.isPluginEnabled("tasks") {
                Button {
                    app.showingQuickNewTask = true
                } label: {
                    Label("Task", systemImage: "checklist")
                }
            }

            if app.isPluginEnabled("calendar") {
                Button {
                    app.createEventFromNewMenu()
                } label: {
                    Label("Event", systemImage: "calendar")
                }
            }

            if app.isPluginEnabled("ai") {
                Button {
                    app.openNewChatFromNewMenu()
                } label: {
                    Label("Chat", systemImage: "bubble.left")
                }

                Button {
                    app.openNewOrbFromNewMenu()
                } label: {
                    Label("Orb", image: "OrbIcon")
                }
            }

            if app.isPluginEnabled("projects") {
                Button {
                    app.showingQuickNewProject = true
                } label: {
                    Label("Project", systemImage: "square.stack.3d.up")
                }
            }

            if app.selectedTab == .files {
                Divider()
                Button {
                    app.showingQuickNewFolder = true
                } label: {
                    Label("Folder", systemImage: "folder.badge.plus")
                }
            }
        } label: {
            buttonSurface
        }
        .menuOrder(.fixed)
        .tint(.primary)
        .accessibilityLabel("New")
        .accessibilityIdentifier("universal-new-button")
    }

    @ViewBuilder
    private var buttonSurface: some View {
        if #available(iOS 26.0, *) {
            Image(systemName: "square.and.pencil")
                .font(.system(size: 21, weight: .medium))
                .foregroundStyle(.primary)
                .frame(width: 54, height: 54)
                .contentShape(Circle())
                .glassEffect(.regular.interactive(), in: .circle)
        } else {
            Image(systemName: "square.and.pencil")
                .font(.system(size: 20, weight: .medium))
                .foregroundStyle(.primary)
                .frame(width: 54, height: 54)
                .background(.regularMaterial, in: Circle())
                .overlay(Circle().stroke(Theme.cardStroke, lineWidth: 1))
                .shadow(color: Color.black.opacity(0.14), radius: 10, x: 0, y: 4)
        }
    }
}

private struct HidesUniversalNewButtonModifier: ViewModifier {
    @Environment(AppModel.self) private var app
    @State private var token = UUID()

    func body(content: Content) -> some View {
        content
            .onAppear { app.activeDetailScreens.insert(token) }
            .onDisappear { app.activeDetailScreens.remove(token) }
    }
}

extension View {
    /// Hides the floating Universal New button while this pushed detail screen is visible.
    func hidesUniversalNewButton() -> some View {
        modifier(HidesUniversalNewButtonModifier())
    }
}

/// Wraps a single plugin screen in its own NavigationStack for a bottom tab.
struct PluginTabRootView: View {
    @Environment(AppModel.self) private var app
    let plugin: PluginInfo

    var body: some View {
        NavigationStack {
            content
                .appDestinations()
        }
        .environment(\.showsRootChrome, true)
    }

    @ViewBuilder
    private var content: some View {
        if let route = PluginRoute(rawValue: plugin.id) {
            PluginHostView(route: route)
        } else if let page = app.pluginPages.first(where: { $0.pluginID == plugin.id }) {
            PluginPageScreen(pageID: page.pageID)
        } else {
            ContentUnavailableView(
                "\(plugin.name) isn't running",
                systemImage: plugin.symbol,
                description: Text("Turn it on in Settings > Plugins.")
            )
            .navigationTitle(plugin.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
                ToolbarItem(placement: .topBarTrailing) {
                    SearchToolbarButton()
                }
            }
        }
    }
}

/// Sheet presenting Search from any tab.
struct SearchSheetView: View {
    var body: some View {
        SearchView(isSheet: true)
    }
}

/// Sheet presenting Settings from the workspace menu or deep links.
struct SettingsSheetView: View {
    var body: some View {
        SettingsView(showsDoneButton: true)
    }
}

/// Sheet presenting a plugin opened from a deep link or Search when not pinned to the tab bar.
struct PluginModalView: View {
    @Environment(\.dismiss) private var dismiss
    let route: PluginRoute

    var body: some View {
        NavigationStack {
            PluginHostView(route: route)
                .appDestinations()
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Done") { dismiss() }
                    }
                }
        }
        .environment(\.showsRootChrome, false)
    }
}

/// Sheet for switching or creating workspaces from the top-left workspace menu.
struct WorkspaceSwitcherSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var showingNewWorkspace = false
    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            List {
                Section {
                    ForEach(app.workspaces) { workspace in
                        Button {
                            select(workspace)
                        } label: {
                            HStack(spacing: 12) {
                                PluginIconTile(
                                    symbol: workspace.kind == .demo ? "doc.text.fill" : "folder.fill",
                                    tint: Theme.brand,
                                    size: 30
                                )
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
                }

                Section {
                    Button {
                        showingNewWorkspace = true
                    } label: {
                        Label("New workspace", systemImage: "plus")
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle("Workspaces")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                }
            }
            .sheet(isPresented: $showingNewWorkspace) {
                NameEntrySheet(title: "New Workspace", placeholder: "Workspace name", confirmLabel: "Create", initialValue: "") { name in
                    _ = try await app.createWorkspace(name: name)
                    dismiss()
                }
            }
            .errorAlert($errorMessage)
        }
        .presentationDetents([.medium, .large])
    }

    private func select(_ workspace: WorkspaceSummary) {
        guard workspace.id != app.currentWorkspace?.id else {
            dismiss()
            return
        }
        Task {
            do {
                try await app.selectWorkspace(id: workspace.id)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

/// Sheet for Upgrade: shows real plan/billing controls when signed in with a plan,
/// or Sync & Account so the user can sign in first.
struct UpgradeSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Group {
                if case .signedIn(let signedIn) = app.account.phase, let plan = signedIn.plan {
                    List {
                        Section("Plan") {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(plan.name)
                                    .font(.headline)
                                if !plan.usage.isEmpty {
                                    Text(plan.usage)
                                        .font(.subheadline)
                                        .foregroundStyle(plan.pastDue ? .red : .secondary)
                                }
                            }
                            .padding(.vertical, 4)

                            Button("Upgrade") {
                                Task { await app.performAccount(.upgrade) }
                            }
                            .disabled(app.account.busy)

                            Button("Manage billing") {
                                Task { await app.performAccount(.manageBilling) }
                            }
                            .disabled(app.account.busy)
                        }

                        Section {
                            NavigationLink("Sync & account") {
                                SyncSettingsView()
                            }
                        }
                    }
                    .listStyle(.insetGrouped)
                    .navigationTitle("Plan")
                    .navigationBarTitleDisplayMode(.inline)
                } else {
                    SyncSettingsView()
                }
            }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                }
            }
        }
    }
}
