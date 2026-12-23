import SwiftUI
import UIKit

struct RecoverKitSheet: View {
    @Environment(\.dismiss) private var dismiss
    let path: String
    let onRecover: (String) async -> Void

    @State private var secret = ""
    @State private var busy = false
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text((path as NSString).lastPathComponent)
                        .font(.subheadline.weight(.medium))
                    TextField(L10n.tr("Kit secret"), text: $secret)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .focused($focused)
                        .accessibilityIdentifier("kit-secret-field")
                } header: {
                    Text(L10n.tr("Recovery kit"))
                } footer: {
                    Text(L10n.tr("Type the secret that was shown when you exported the kit."))
                }
                Section {
                    Button {
                        let value = secret.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard !value.isEmpty else { return }
                        busy = true
                        Task { @MainActor in
                            await onRecover(value)
                            busy = false
                            dismiss()
                        }
                    } label: {
                        if busy {
                            ProgressView().frame(maxWidth: .infinity)
                        } else {
                            Text(L10n.tr("Recover account"))
                        }
                    }
                    .disabled(secret.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || busy)
                    .accessibilityIdentifier("kit-recover-button")
                }
            }
            .navigationTitle(L10n.tr("Recover Account"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
                }
            }
            .onAppear {
                Task { @MainActor in
                    try? await Task.sleep(nanoseconds: 250_000_000)
                    focused = true
                }
            }
        }
    }
}

/// Members and invitations of the synced workspace, backed by the account's
/// Members screen.
struct MembersScreen: View {
    @Environment(AppModel.self) private var app
    @State private var showingInvite = false
    @State private var inviteRole = "editor"
    @State private var inviteName = ""
    @State private var confirmingRemove: MemberSummaryView?
    @State private var confirmingTransfer: MemberSummaryView?
    @State private var confirmingLeave = false

    private var members: MembersView? { app.members }

    var body: some View {
        List {
            if let members {
                if let problem = members.problem {
                    Section {
                        Text(problem).font(.footnote).foregroundStyle(.red)
                    }
                }
                if let notice = members.notice {
                    Section {
                        Text(notice).font(.footnote).foregroundStyle(.secondary)
                    }
                }
                if let unavailable = members.unavailable {
                    Section {
                        ContentUnavailableView(
                            L10n.tr("Members aren't available"),
                            systemImage: "person.2",
                            description: Text(unavailable)
                        )
                        .listRowBackground(Color.clear)
                    }
                } else {
                    if let link = members.copyLink {
                        Section(L10n.tr("Invitation link")) {
                            Text(link)
                                .font(.caption.monospaced())
                                .textSelection(.enabled)
                            HStack {
                                Button {
                                    UIPasteboard.general.string = link
                                    Task { await app.performMembers(.copied) }
                                } label: {
                                    Label(L10n.tr("Copy link"), systemImage: "doc.on.doc")
                                }
                                ShareLink(item: link) {
                                    Label(L10n.tr("Share"), systemImage: "square.and.arrow.up")
                                }
                            }
                        }
                    }

                    if let you = members.you {
                        Section {
                            LabeledContent(L10n.tr("Your role"), value: L10n.tr(you.capitalized))
                        }
                    }

                    Section(L10n.tr("Members")) {
                        ForEach(members.members) { member in
                            MemberRow(
                                member: member,
                                onChangeRole: { role in
                                    Task { await app.performMembers(.setRole(account: member.account, role: role)) }
                                },
                                onRemove: { confirmingRemove = member },
                                onTransfer: { confirmingTransfer = member }
                            )
                        }
                        if members.mayLeave {
                            Button(role: .destructive) {
                                confirmingLeave = true
                            } label: {
                                Label(L10n.tr("Leave workspace"), systemImage: "rectangle.portrait.and.arrow.right")
                            }
                        }
                    }

                    if !members.invitations.isEmpty {
                        Section(L10n.tr("Invitations")) {
                            ForEach(members.invitations) { invitation in
                                VStack(alignment: .leading, spacing: 6) {
                                    HStack {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(invitation.label)
                                                .font(.subheadline.weight(.medium))
                                            Text(L10n.tr(invitation.role.capitalized) + " · " + L10n.tr(invitation.status.capitalized))
                                                .font(.caption)
                                                .foregroundStyle(.secondary)
                                            if let returning = invitation.returning {
                                                Text(returning)
                                                    .font(.caption)
                                                    .foregroundStyle(Theme.tint(named: "green"))
                                            }
                                        }
                                        Spacer()
                                        if invitation.status == "pending" {
                                            Button(L10n.tr("Revoke"), role: .destructive) {
                                                Task { await app.performMembers(.revoke(invitation: invitation.invitation)) }
                                            }
                                            .buttonStyle(.bordered)
                                        }
                                    }
                                    if invitation.sentHere || invitation.status == "pending" {
                                        Button {
                                            Task { await app.performMembers(.copyLink(invitation: invitation.invitation)) }
                                        } label: {
                                            Label(L10n.tr("Copy invite link"), systemImage: "link")
                                        }
                                        .font(.footnote)
                                    }
                                }
                            }
                        }
                    }

                    if !members.requests.isEmpty || members.approval != nil {
                        Section(L10n.tr("Requests")) {
                            ForEach(members.requests) { request in
                                VStack(alignment: .leading, spacing: 6) {
                                    HStack {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(request.label).font(.subheadline.weight(.medium))
                                            Text(shortFingerprint(request.fingerprint))
                                                .font(.caption2.monospaced())
                                                .foregroundStyle(.secondary)
                                            if let returning = request.returning {
                                                Text(returning).font(.caption).foregroundStyle(Theme.tint(named: "green"))
                                            }
                                        }
                                        Spacer()
                                        Button(L10n.tr("Approve")) {
                                            Task { await app.performMembers(.approve(commit: request.commit)) }
                                        }
                                        .buttonStyle(.bordered)
                                        .disabled(members.approval != nil)
                                    }
                                }
                            }
                            if let approval = members.approval {
                                VStack(alignment: .leading, spacing: 6) {
                                    Text(L10n.tr("Confirm the matching code on both devices."))
                                        .font(.footnote)
                                        .foregroundStyle(.secondary)
                                    if let code = approval.code {
                                        Text(code)
                                            .font(.system(.title3, design: .monospaced).weight(.semibold))
                                        Button(L10n.tr("Codes match")) {
                                            Task { await app.performMembers(.confirmApproval) }
                                        }
                                        .buttonStyle(.borderedProminent)
                                    } else {
                                        Text(L10n.tr("Waiting for the other device to show its code…"))
                                            .font(.footnote)
                                            .foregroundStyle(.secondary)
                                    }
                                    Button(L10n.tr("Cancel")) {
                                        Task { await app.performMembers(.cancelApproval) }
                                    }
                                    .buttonStyle(.bordered)
                                }
                            }
                        }
                    }

                    if !members.folders.isEmpty || members.mayRestrict {
                        Section(L10n.tr("Folder access")) {
                            if members.mayRestrict {
                                Text(L10n.tr("Restrict new folders by choosing who can open them."))
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            ForEach(members.folders) { folder in
                                FolderAccessRow(folder: folder) { command in
                                    Task { await app.performMembers(command) }
                                }
                            }
                        }
                    }

                    if !members.moves.isEmpty || !members.held.isEmpty || members.movedIn != nil {
                        Section(L10n.tr("Syncing folders")) {
                            if let movedIn = members.movedIn {
                                VStack(alignment: .leading, spacing: 6) {
                                    Text(movedIn).font(.footnote)
                                    Button(L10n.tr("OK")) {
                                        Task { await app.performMembers(.dismissMovedIn) }
                                    }
                                }
                            }
                            ForEach(members.moves) { move in
                                HStack {
                                    Text(move.label)
                                    Spacer()
                                    Button(L10n.tr("Confirm move")) {
                                        Task { await app.performMembers(.confirmMove(rid: move.rid)) }
                                    }
                                    .buttonStyle(.bordered)
                                }
                            }
                            ForEach(members.held) { held in
                                HStack {
                                    Text(held.label)
                                    Spacer()
                                    Button(L10n.tr("Confirm")) {
                                        Task { await app.performMembers(.confirmHeld(folder: held.folder)) }
                                    }
                                    .buttonStyle(.bordered)
                                }
                            }
                        }
                    }
                }
            } else {
                Section {
                    ProgressView().frame(maxWidth: .infinity).padding(.vertical, 20)
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(L10n.tr("Members"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    inviteName = app.profileName
                    inviteRole = app.members?.inviteRoles.first ?? "editor"
                    showingInvite = true
                } label: {
                    Image(systemName: "person.badge.plus")
                }
                .accessibilityLabel(L10n.tr("Invite member"))
                .disabled(members?.unavailable != nil || members == nil)
            }
        }
        .refreshable {
            await app.performMembers(.refresh)
        }
        .task {
            if app.members == nil {
                await app.performMembers(.refresh)
            } else if app.members?.members.isEmpty == true {
                await app.performMembers(.refresh)
            }
        }
        .sheet(isPresented: $showingInvite) {
            NavigationStack {
                Form {
                    if let roles = members?.inviteRoles, !roles.isEmpty {
                        Section(L10n.tr("Role")) {
                            Picker(L10n.tr("Role"), selection: $inviteRole) {
                                ForEach(roles, id: \.self) { role in
                                    Text(L10n.tr(role.capitalized)).tag(role)
                                }
                            }
                            .pickerStyle(.segmented)
                        }
                    }
                    Section(L10n.tr("Your name")) {
                        TextField(L10n.tr("Name"), text: $inviteName)
                    }
                }
                .navigationTitle(L10n.tr("Invite Member"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(L10n.tr("Cancel")) { showingInvite = false }
                    }
                    ToolbarItem(placement: .confirmationAction) {
                        Button(L10n.tr("Create link")) {
                            showingInvite = false
                            Task {
                                await app.performMembers(.invite(
                                    role: inviteRole,
                                    yourName: inviteName.trimmingCharacters(in: .whitespacesAndNewlines)
                                ))
                            }
                        }
                    }
                }
            }
            .presentationDetents([.medium])
        }
        .confirmationDialog(
            L10n.tr("Remove this member?"),
            isPresented: Binding(
                get: { confirmingRemove != nil },
                set: { if !$0 { confirmingRemove = nil } }
            ),
            presenting: confirmingRemove
        ) { member in
            Button(L10n.format("Remove %@", member.label), role: .destructive) {
                let account = member.account
                confirmingRemove = nil
                Task { await app.performMembers(.remove(account: account)) }
            }
            Button(L10n.tr("Cancel"), role: .cancel) { confirmingRemove = nil }
        } message: { member in
            Text(L10n.format("%@ loses access to this workspace.", member.label))
        }
        .confirmationDialog(
            L10n.tr("Make this member the owner?"),
            isPresented: Binding(
                get: { confirmingTransfer != nil },
                set: { if !$0 { confirmingTransfer = nil } }
            ),
            presenting: confirmingTransfer
        ) { member in
            Button(L10n.format("Transfer ownership to %@", member.label)) {
                let account = member.account
                confirmingTransfer = nil
                Task { await app.performMembers(.transferOwner(account: account)) }
            }
            Button(L10n.tr("Cancel"), role: .cancel) { confirmingTransfer = nil }
        } message: { member in
            Text(L10n.tr("You become an admin after the transfer."))
        }
        .confirmationDialog(
            L10n.tr("Leave this workspace?"),
            isPresented: $confirmingLeave
        ) {
            Button(L10n.tr("Leave workspace"), role: .destructive) {
                Task { await app.performMembers(.leave) }
            }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: {
            Text(L10n.tr("You lose access to its synced files on this device."))
        }
    }

    private func shortFingerprint(_ fingerprint: String) -> String {
        let compact = fingerprint.replacingOccurrences(of: " ", with: "")
        let short = String(compact.prefix(16))
        return stride(from: 0, to: short.count, by: 4).map { offset -> String in
            let start = short.index(short.startIndex, offsetBy: offset)
            let end = short.index(start, offsetBy: min(4, short.count - offset))
            return String(short[start..<end])
        }.joined(separator: " ")
    }
}

private struct MemberRow: View {
    let member: MemberSummaryView
    let onChangeRole: (String) -> Void
    let onRemove: () -> Void
    let onTransfer: () -> Void

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 5) {
                    Text(member.label).font(.body)
                    if member.you {
                        Text(L10n.tr("You"))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                Text(member.roles.map { L10n.tr($0.capitalized) }.joined(separator: ", "))
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer(minLength: 8)
            if member.roles.count > 1 {
                Menu(L10n.tr(member.role.capitalized)) {
                    ForEach(member.roles.filter { $0 != member.role }, id: \.self) { role in
                        Button(L10n.tr(role.capitalized)) {
                            onChangeRole(role)
                        }
                    }
                }
                .font(.subheadline)
            } else {
                Text(L10n.tr(member.role.capitalized))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            Menu {
                if member.transferable {
                    Button(L10n.tr("Transfer ownership"), action: onTransfer)
                }
                if member.removable {
                    Button(L10n.tr("Remove member"), role: .destructive, action: onRemove)
                }
            } label: {
                Image(systemName: "ellipsis.circle")
                    .foregroundStyle(.secondary)
            }
            .disabled(!member.removable && !member.transferable)
        }
    }
}

private struct FolderAccessRow: View {
    let folder: MemberFolderView
    let onCommand: (MembersCommand) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(folder.label).font(.subheadline.weight(.medium))
                Spacer()
                if folder.deletable {
                    Button(role: .destructive) {
                        onCommand(.deleteFolder(domain: folder.domain))
                    } label: {
                        Image(systemName: "trash")
                    }
                    .accessibilityLabel(L10n.format("Delete %@", folder.label))
                }
            }
            ForEach(folder.grants) { grant in
                HStack(spacing: 6) {
                    Image(systemName: "person.fill")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    Text(grant.label).font(.caption)
                    Spacer()
                    if grant.mayHandOff {
                        Button(L10n.tr("Hand off")) {
                            onCommand(.handOff(domain: folder.domain, account: grant.account))
                        }
                        .font(.caption)
                    }
                    if grant.removable {
                        Button(L10n.tr("Take off"), role: .destructive) {
                            onCommand(.takeOff(domain: folder.domain, account: grant.account))
                        }
                        .font(.caption)
                    }
                }
            }
            ForEach(folder.candidates) { candidate in
                Menu {
                    ForEach(["read", "write", "manage"], id: \.self) { level in
                        Button(level.capitalized) {
                            onCommand(.grant(
                                domain: folder.domain,
                                account: candidate.account,
                                level: level
                            ))
                        }
                    }
                } label: {
                    Label(L10n.format("Give %@ access", candidate.label), systemImage: "person.badge.plus")
                        .font(.caption)
                }
            }
        }
    }
}
