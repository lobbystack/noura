import SwiftUI

/// Shown when Noura has no workspace to open. It says what failed, and every
/// way forward is a button the person presses.
struct StartupFailureView: View {
    let failure: StartupFailure
    let report: URL?
    let launcher: Launcher

    @State private var isNaming = false
    @State private var name = ""

    var body: some View {
        ScrollView {
            VStack(spacing: 28) {
                VStack(spacing: 14) {
                    Image(systemName: "exclamationmark.triangle")
                        .font(.system(size: 40, weight: .regular))
                        .foregroundStyle(.secondary)
                        .accessibilityHidden(true)
                    Text(failure.message)
                        .font(.title3.weight(.semibold))
                        .multilineTextAlignment(.center)
                        .accessibilityIdentifier("startup-failure-message")
                        .accessibilityAddTraits(.isHeader)
                }

                VStack(spacing: 12) {
                    Button {
                        Task { await launcher.tryAgain() }
                    } label: {
                        Text(L10n.tr("Try again")).frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("startup-try-again")

                    if let report {
                        ShareLink(item: report) {
                            Text(L10n.tr("Share log")).frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.bordered)
                        .accessibilityIdentifier("startup-share-log")
                    }
                }
                .controlSize(.large)

                if !failure.choices.isEmpty || failure.canCreate {
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(failure.choices) { choice in
                            row(L10n.format("Open “%@”", choice.name), symbol: "folder") {
                                Task { await launcher.open(choice) }
                            }
                            Divider()
                        }
                        if failure.canCreate {
                            row(L10n.tr("New workspace"), symbol: "plus") { isNaming = true }
                                .accessibilityIdentifier("startup-new-workspace")
                        }
                    }
                }
            }
            .frame(maxWidth: 380)
            .padding(.horizontal, 28)
            .padding(.vertical, 40)
            .frame(maxWidth: .infinity)
        }
        .defaultScrollAnchor(.center)
        .background(Theme.groupedBackground)
        .alert(L10n.tr("New workspace"), isPresented: $isNaming) {
            TextField(L10n.tr("Workspace name"), text: $name)
            Button(L10n.tr("Cancel"), role: .cancel) {}
            Button(L10n.tr("Create")) {
                let chosen = name
                name = ""
                Task { await launcher.createWorkspace(name: chosen) }
            }
        }
    }

    private func row(_ title: String, symbol: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label(title, systemImage: symbol)
                .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(Theme.brand)
    }
}
