import SwiftUI

/// Orbs Home: a clean, messaging-style list of Orbs inspired by Grok Bot.
/// Tapping any Orb opens its dedicated conversation screen.
struct OrbsHomeScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome
    @State private var selectedOrb: OrbSummaryView?
    @State private var selectedRunID: String?
    @State private var showingNewOrb = false
    @State private var showingPaused = false
    @State private var errorMessage: String?

    private static let defaultOrbID = "orb_00000000000000000000000000"

    private var customOrbs: [OrbSummaryView] {
        app.orbs
            .filter { $0.id != Self.defaultOrbID }
            .sorted { lhs, rhs in
                if lhs.hasPendingApproval != rhs.hasPendingApproval {
                    return lhs.hasPendingApproval && !rhs.hasPendingApproval
                }
                let lhsDate = Self.parseISO(lhs.lastActivityAt) ?? .distantPast
                let rhsDate = Self.parseISO(rhs.lastActivityAt) ?? .distantPast
                if lhsDate != rhsDate {
                    return lhsDate > rhsDate
                }
                return lhs.title.localizedCaseInsensitiveCompare(rhs.title) == .orderedAscending
            }
    }

    private var activeOrbs: [OrbSummaryView] {
        customOrbs.filter { $0.state != "paused" && $0.state != "held" }
    }

    private var pausedOrbs: [OrbSummaryView] {
        customOrbs.filter { $0.state == "paused" || $0.state == "held" }
    }

    var body: some View {
        Group {
            if customOrbs.isEmpty {
                ContentUnavailableView {
                    Label {
                        Text(L10n.tr("No Orbs"))
                    } icon: {
                        Image("OrbIcon")
                            .renderingMode(.template)
                            .resizable()
                            .scaledToFit()
                            .frame(width: 44, height: 44)
                            .foregroundStyle(.secondary)
                    }
                } description: {
                    Text(L10n.tr("Create an Orb to run tasks on your computer."))
                } actions: {
                    Button {
                        showingNewOrb = true
                    } label: {
                        Text(L10n.tr("New Orb"))
                    }
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("orbs-empty-new-button")
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color(uiColor: .systemBackground))
            } else {
                List {
                    ForEach(activeOrbs) { orb in
                        Button {
                            selectedOrb = orb
                        } label: {
                            OrbListRow(orb: orb, dateLabel: Self.shortDate(orb.lastActivityAt))
                        }
                        .buttonStyle(.plain)
                        .listRowBackground(Color(uiColor: .systemBackground))
                        .listRowInsets(EdgeInsets(top: 10, leading: 20, bottom: 10, trailing: 20))
                        .listRowSeparatorTint(Color(uiColor: .separator).opacity(0.35))
                        .alignmentGuide(.listRowSeparatorLeading) { _ in 76 }
                        .accessibilityIdentifier("orb-row-\(orb.id)")
                    }

                    if !pausedOrbs.isEmpty {
                        Button {
                            withAnimation(.easeInOut(duration: 0.2)) {
                                showingPaused.toggle()
                            }
                        } label: {
                            HStack(spacing: 6) {
                                Text(L10n.tr("Paused Orbs"))
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                                Image(systemName: showingPaused ? "chevron.down" : "chevron.right")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(.tertiary)
                                Text("\(pausedOrbs.count)")
                                    .font(.subheadline)
                                    .foregroundStyle(.tertiary)
                                Spacer()
                            }
                            .padding(.vertical, 6)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .listRowBackground(Color(uiColor: .systemBackground))
                        .listRowInsets(EdgeInsets(top: 6, leading: 20, bottom: 6, trailing: 20))
                        .listRowSeparator(.hidden)
                        .accessibilityIdentifier("orbs-paused-toggle")

                        if showingPaused {
                            ForEach(pausedOrbs) { orb in
                                Button {
                                    selectedOrb = orb
                                } label: {
                                    OrbListRow(orb: orb, dateLabel: Self.shortDate(orb.lastActivityAt))
                                        .opacity(0.75)
                                }
                                .buttonStyle(.plain)
                                .listRowBackground(Color(uiColor: .systemBackground))
                                .listRowInsets(EdgeInsets(top: 10, leading: 20, bottom: 10, trailing: 20))
                                .listRowSeparatorTint(Color(uiColor: .separator).opacity(0.35))
                                .alignmentGuide(.listRowSeparatorLeading) { _ in 76 }
                            }
                        }
                    }
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
                .background(Color(uiColor: .systemBackground))
            }
        }
        .background(Color(uiColor: .systemBackground))
        .navigationTitle(L10n.tr("Orbs"))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    showingNewOrb = true
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel(L10n.tr("New Orb"))
                .accessibilityIdentifier("orbs-new-button")

                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .navigationDestination(item: $selectedOrb) { orb in
            OrbThreadScreen(orbID: orb.id, initialOrb: orb)
        }
        .navigationDestination(item: $selectedRunID) { runID in
            OrbRunScreen(runID: runID)
        }
        .refreshable {
            await app.refreshOrbs()
        }
        .task {
            await app.refreshOrbs()
            if let pending = app.pendingRunID {
                app.pendingRunID = nil
                selectedRunID = pending
            }
            consumePendingOrb()
        }
        .onChange(of: app.pendingOrbID) { _, _ in
            consumePendingOrb()
        }
        .sheet(isPresented: $showingNewOrb) {
            NewOrbSheet { name, template in
                let created = try await app.createOrb(title: name, template: template)
                selectedOrb = created
            }
        }
        .errorAlert($errorMessage)
    }

    private func consumePendingOrb() {
        guard let targetID = app.pendingOrbID else { return }
        if let match = app.orbs.first(where: { $0.id == targetID }) {
            app.pendingOrbID = nil
            selectedOrb = match
        } else {
            Task { @MainActor in
                await app.refreshOrbs()
                if let match = app.orbs.first(where: { $0.id == targetID }) {
                    app.pendingOrbID = nil
                    selectedOrb = match
                }
            }
        }
    }

    static func parseISO(_ value: String?) -> Date? {
        guard let value, !value.isEmpty else { return nil }
        let fractional = ISO8601DateFormatter()
        fractional.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let date = fractional.date(from: value) { return date }
        return ISO8601DateFormatter().date(from: value)
    }

    static func shortDate(_ value: String?) -> String {
        guard let date = parseISO(value) else { return "" }
        let calendar = Calendar.current
        let now = Date()
        let seconds = now.timeIntervalSince(date)
        if seconds >= 0 && seconds < 60 { return L10n.tr("Now") }
        if seconds >= 0 && seconds < 3600 { return "\(max(1, Int(seconds / 60)))m" }
        if calendar.isDateInToday(date) {
            return DateText.time(date)
        }
        if calendar.isDateInYesterday(date) { return L10n.tr("Yesterday") }
        if seconds >= 0 && seconds < 7 * 86_400 {
            return date.formatted(Date.FormatStyle().weekday(.wide).locale(L10n.locale))
        }
        return date.formatted(Date.FormatStyle().month(.abbreviated).day().locale(L10n.locale))
    }
}

private struct OrbListRow: View {
    let orb: OrbSummaryView
    let dateLabel: String

    private var previewText: String {
        if orb.hasPendingApproval { return L10n.tr("Waiting for approval") }
        if orb.activeRunStatus == "queued" { return L10n.tr("Queued for your computer") }
        if orb.activeRunStatus == "running" { return L10n.tr("Running…") }
        if let preview = orb.lastMessagePreview, !preview.isEmpty { return preview }
        if orb.state == "review" { return L10n.tr("Needs review") }
        if orb.state == "paused" { return L10n.tr("Paused") }
        if orb.state == "held" { return L10n.tr("Held") }
        return L10n.tr("No messages yet")
    }

    private var attentionColor: Color? {
        if orb.hasPendingApproval || orb.state == "review" {
            return Theme.tint(named: "orange")
        }
        if orb.activeRunStatus == "queued" || orb.activeRunStatus == "running" {
            return Theme.brand
        }
        return nil
    }

    var body: some View {
        HStack(alignment: .center, spacing: 14) {
            OrbAvatarView(id: orb.id, color: orb.color, size: 44)
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(orb.title)
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                    Spacer(minLength: 8)
                    if !dateLabel.isEmpty {
                        Text(dateLabel)
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                }
                HStack(alignment: .center, spacing: 8) {
                    Text(previewText)
                        .font(.system(size: 15))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                    Spacer(minLength: 4)
                    if let attentionColor {
                        Circle()
                            .fill(attentionColor)
                            .frame(width: 8, height: 8)
                            .accessibilityHidden(true)
                    }
                }
            }
        }
        .contentShape(Rectangle())
    }
}

/// Dedicated conversation screen pushed when tapping an Orb row.
struct OrbThreadScreen: View {
    @Environment(AppModel.self) private var app
    let orbID: String
    let initialOrb: OrbSummaryView

    @State private var draft = ""
    @State private var messages: [ChatMessage] = []
    @State private var runs: [OrbRunSummaryView] = []
    @State private var isSending = false
    @State private var showingCapabilities = false
    @State private var review: OrbReviewView?
    @State private var showingReview = false
    @State private var selectedRunID: String?
    @State private var errorMessage: String?
    @FocusState private var isComposerFocused: Bool

    private var orb: OrbSummaryView {
        app.orbs.first(where: { $0.id == orbID }) ?? initialOrb
    }

    private var remotePlaces: [OrbPlaceView] {
        (app.orbsHome?.places ?? []).filter { $0.id != "this-device" }
    }

    private var isSynced: Bool {
        switch app.sync.phase {
        case .on, .paused, .unreachable:
            return true
        case .unavailable, .off, .notConnected, .accountLost:
            return false
        }
    }

    private var statusText: String {
        if let first = remotePlaces.first {
            return remotePlaces.count > 1 ? "\(first.name) +\(remotePlaces.count - 1)" : first.name
        }
        return isSynced ? L10n.tr("Offline") : L10n.tr("Not synced")
    }

    private var statusColor: Color {
        remotePlaces.isEmpty ? Color.secondary.opacity(0.65) : Theme.tint(named: "green")
    }

    private var visibleRuns: [OrbRunSummaryView] {
        runs.filter { !$0.quiet }
    }

    private var activeRun: OrbRunSummaryView? {
        runs.first(where: { $0.status == "queued" || $0.status == "running" || $0.status == "waiting" })
    }

    private var pendingApprovals: [ToolApprovalView] {
        app.waitingToolApprovals.filter { approval in
            if let thread = orb.thread, approval.chatID == thread { return true }
            return approval.orb == orb.title || approval.orb == orb.id
        }
    }

    private var canSend: Bool {
        !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !isSending && isSynced
    }

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 12) {
                    if !pendingApprovals.isEmpty {
                        ForEach(pendingApprovals) { approval in
                            OrbToolApprovalCard(approval: approval) { decision in
                                answerApproval(approval, decision: decision)
                            }
                            .padding(14)
                            .background(
                                RoundedRectangle(cornerRadius: 16, style: .continuous)
                                    .fill(Theme.cardBackground)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 16, style: .continuous)
                                    .stroke(Theme.cardStroke, lineWidth: 1)
                            )
                        }
                    }

                    if let activeRun {
                        activeRunStrip(activeRun)
                    }

                    if messages.isEmpty && visibleRuns.isEmpty && pendingApprovals.isEmpty {
                        VStack(spacing: 12) {
                            OrbAvatarView(id: orb.id, color: orb.color, size: 56)
                            Text(orb.title)
                                .font(.title3.weight(.semibold))
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.top, 72)
                    } else if !messages.isEmpty {
                        ForEach(messages) { message in
                            OrbConversationBubble(message: message)
                        }
                    } else {
                        ForEach(visibleRuns) { run in
                            Button {
                                selectedRunID = run.id
                            } label: {
                                OrbThreadRunCard(run: run)
                            }
                            .buttonStyle(.plain)
                        }
                    }

                    Color.clear
                        .frame(height: 1)
                        .id("bottom")
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 14)
            }
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: messages.count) { _, _ in
                withAnimation(.easeOut(duration: 0.2)) {
                    proxy.scrollTo("bottom", anchor: .bottom)
                }
            }
        }
        .background(Color(uiColor: .systemBackground))
        .navigationTitle(orb.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) {
                VStack(spacing: 1) {
                    Text(orb.title)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(1)
                    HStack(spacing: 4) {
                        Circle()
                            .fill(statusColor)
                            .frame(width: 6, height: 6)
                            .accessibilityHidden(true)
                        Text(statusText)
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                    .accessibilityIdentifier("orb-thread-status")
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    if orb.state == "review" {
                        Button {
                            openReview()
                        } label: {
                            Label(L10n.tr("Review changes"), systemImage: "checkmark.shield")
                        }
                    }
                    Button {
                        showingCapabilities = true
                    } label: {
                        Label(L10n.tr("Orb details"), systemImage: "slider.horizontal.3")
                    }
                    if let latest = runs.first {
                        Button {
                            selectedRunID = latest.id
                        } label: {
                            Label(L10n.tr("Latest run"), systemImage: "clock.arrow.circlepath")
                        }
                    }
                } label: {
                    Image(systemName: "ellipsis")
                }
                .accessibilityLabel(L10n.tr("Orb menu"))
                .accessibilityIdentifier("orb-thread-menu")
            }
        }
        .toolbar(.hidden, for: .tabBar)
        .hidesUniversalNewButton()
        .safeAreaInset(edge: .bottom, spacing: 0) {
            composerBar
        }
        .navigationDestination(item: $selectedRunID) { runID in
            OrbRunScreen(runID: runID)
        }
        .sheet(isPresented: $showingCapabilities) {
            OrbCapabilitiesSheet(orb: orb)
        }
        .sheet(isPresented: $showingReview) {
            if let review {
                OrbReviewSheet(review: review)
            }
        }
        .task(id: orbID) {
            while !Task.isCancelled {
                await reload()
                try? await Task.sleep(nanoseconds: activeRun != nil ? 900_000_000 : 2_000_000_000)
            }
        }
        .errorAlert($errorMessage)
    }

    private func activeRunStrip(_ run: OrbRunSummaryView) -> some View {
        HStack(spacing: 10) {
            Image(systemName: orbRunSymbol(run.status))
                .foregroundStyle(orbRunTint(run.status))
            VStack(alignment: .leading, spacing: 1) {
                Text(run.statusLabel.isEmpty ? run.status.capitalized : run.statusLabel)
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(.primary)
                if let place = run.place {
                    Text(place.name)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            Spacer()
            Button(L10n.tr("Stop"), role: .destructive) {
                stopRun(run.id)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .accessibilityIdentifier("orb-thread-stop")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(Theme.cardBackground)
        )
    }

    private var composerBar: some View {
        VStack(spacing: 4) {
            if !isSynced {
                Text(L10n.tr("Sign in to Sync to send messages."))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
            HStack(alignment: .bottom, spacing: 8) {
                TextField(L10n.format("Message %@", orb.title), text: $draft, axis: .vertical)
                    .lineLimit(1...5)
                    .focused($isComposerFocused)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                    .background(
                        RoundedRectangle(cornerRadius: 22, style: .continuous)
                            .fill(Color(uiColor: .secondarySystemBackground))
                    )
                    .accessibilityIdentifier("orb-thread-composer")

                Button {
                    send()
                } label: {
                    if isSending {
                        ProgressView()
                            .frame(width: 34, height: 34)
                    } else {
                        Image(systemName: "arrow.up.circle.fill")
                            .font(.system(size: 34, weight: .regular))
                            .foregroundStyle(canSend ? Theme.brand : Color.secondary.opacity(0.35))
                    }
                }
                .buttonStyle(.plain)
                .accessibilityLabel(L10n.tr("Send"))
                .disabled(!canSend)
                .accessibilityIdentifier("orb-thread-send")
            }
            .padding(.horizontal, 14)
            .padding(.top, 8)
            .padding(.bottom, 8)
        }
        .background(Color(uiColor: .systemBackground).opacity(0.96))
        .overlay(alignment: .top) {
            Divider().opacity(0.5)
        }
    }

    private func reload() async {
        await app.refreshOrbs()
        runs = await app.orbRuns(orbID: orbID, limit: 20)
        if let threadID = orb.thread {
            messages = await app.store.messages(threadID: threadID)
        } else {
            messages = []
        }
    }

    private func send() {
        let trimmed = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, isSynced else { return }
        draft = ""
        isSending = true
        Task { @MainActor in
            do {
                try await app.sendOrbMessage(orbID: orbID, message: trimmed)
                await reload()
            } catch {
                draft = trimmed
                errorMessage = error.localizedDescription
            }
            isSending = false
        }
    }

    private func stopRun(_ runID: String) {
        Task { @MainActor in
            do {
                try await app.stopRun(runID: runID)
                await reload()
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func answerApproval(_ approval: ToolApprovalView, decision: ToolApprovalDecisionView) {
        Task { @MainActor in
            do {
                try await app.answerToolApproval(
                    runID: approval.runID,
                    callID: approval.callID,
                    decision: decision
                )
                await reload()
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    private func openReview() {
        Task { @MainActor in
            do {
                try await app.reviewOrb(orbID: orbID)
                if let sheet = await app.orbReview() {
                    review = sheet
                    showingReview = true
                }
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

private struct OrbConversationBubble: View {
    let message: ChatMessage

    private var isUser: Bool { message.role == .user }

    var body: some View {
        HStack {
            if isUser { Spacer(minLength: 48) }
            Text(message.text)
                .font(.body)
                .foregroundStyle(isUser ? Color.white : Color.primary)
                .textSelection(.enabled)
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .fill(isUser ? Theme.brand : Color(uiColor: .secondarySystemBackground))
                )
            if !isUser { Spacer(minLength: 48) }
        }
    }
}

private struct OrbThreadRunCard: View {
    let run: OrbRunSummaryView

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: orbRunSymbol(run.status))
                .foregroundStyle(orbRunTint(run.status))
                .frame(width: 22)
            VStack(alignment: .leading, spacing: 2) {
                Text(run.title ?? "Run")
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(.primary)
                    .lineLimit(2)
                Text(run.statusLabel.isEmpty ? run.status.capitalized : run.statusLabel)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            Image(systemName: "chevron.right")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.tertiary)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .fill(Color(uiColor: .secondarySystemBackground))
        )
    }
}

private struct OrbToolApprovalCard: View {
    let approval: ToolApprovalView
    let answer: (ToolApprovalDecisionView) -> Void

    private var heading: String {
        approval.heading.isEmpty ? approval.title : approval.heading
    }

    private var subtitle: String {
        var parts: [String] = []
        if let orb = approval.orb, !orb.isEmpty { parts.append(orb) }
        if !approval.runTitle.isEmpty { parts.append(approval.runTitle) }
        if parts.isEmpty, !approval.pluginName.isEmpty { parts.append(approval.pluginName) }
        return parts.joined(separator: " · ")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(heading)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.primary)
                if !subtitle.isEmpty {
                    Text(subtitle)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            if !approval.detailLines.isEmpty {
                VStack(alignment: .leading, spacing: 3) {
                    ForEach(Array(approval.detailLines.enumerated()), id: \.offset) { _, line in
                        Text(line)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .textSelection(.enabled)
                    }
                }
            }
            HStack(spacing: 8) {
                Button(L10n.tr("Allow once")) {
                    answer(.once)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
                .accessibilityIdentifier("orb-approval-allow-once-\(approval.callID)")

                Button(L10n.tr("Allow for run")) {
                    answer(.run)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .accessibilityIdentifier("orb-approval-allow-run-\(approval.callID)")

                Button(L10n.tr("Deny"), role: .destructive) {
                    answer(.deny)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .accessibilityIdentifier("orb-approval-deny-\(approval.callID)")
            }
            .padding(.top, 2)
        }
        .padding(.vertical, 4)
    }
}

private struct OrbRunRowLabel: View {
    let row: OrbRunRowView

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            Image(systemName: orbRunSymbol(row.status))
                .foregroundStyle(orbRunTint(row.status))
                .frame(width: 22)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.title)
                    .font(.body)
                    .foregroundStyle(.primary)
                    .multilineTextAlignment(.leading)
                if !row.shortDetail.isEmpty {
                    Text(row.shortDetail)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else if !row.statusLabel.isEmpty {
                    Text(row.statusLabel)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 8)
            Image(systemName: "chevron.right")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.tertiary)
        }
        .contentShape(Rectangle())
    }
}

/// Minimal native creation sheet for a new Orb with Blank or Daily briefing starter.
private struct NewOrbSheet: View {
    @Environment(\.dismiss) private var dismiss
    let onCreate: (String, OrbTemplateKindView) async throws -> Void

    @State private var name = ""
    @State private var template: OrbTemplateKindView = .blank
    @State private var saving = false
    @State private var errorMessage: String?
    @FocusState private var focused: Bool

    private var trimmedName: String {
        name.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(L10n.tr("Orb name"), text: $name)
                        .focused($focused)
                        .submitLabel(.done)
                        .onSubmit { create() }
                        .accessibilityIdentifier("new-orb-name-field")
                }
                Section(L10n.tr("Starter")) {
                    Picker(L10n.tr("Starter"), selection: $template) {
                        ForEach(OrbTemplateKindView.allCases) { option in
                            Text(option.label).tag(option)
                        }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    .accessibilityIdentifier("new-orb-template-picker")
                }
                if let errorMessage {
                    Section {
                        Text(errorMessage)
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle(L10n.tr("New Orb"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Create")) { create() }
                        .disabled(trimmedName.isEmpty || saving)
                        .accessibilityIdentifier("new-orb-create-button")
                }
            }
            .onAppear { focused = true }
        }
        .presentationDetents([.medium])
    }

    private func create() {
        guard !trimmedName.isEmpty, !saving else { return }
        saving = true
        errorMessage = nil
        Task { @MainActor in
            do {
                try await onCreate(trimmedName, template)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
                saving = false
            }
        }
    }
}

/// Noura's specular Orb mark tinted per Orb.
private struct OrbAvatarView: View {
    let id: String
    let color: String?
    var size: CGFloat = 44

    private static let palette: [Color] = [
        Color(red: 0.42, green: 0.41, blue: 0.86),
        Color(red: 0.23, green: 0.62, blue: 0.56),
        Color(red: 0.86, green: 0.37, blue: 0.39),
        Color(red: 0.85, green: 0.56, blue: 0.24),
        Color(red: 0.36, green: 0.54, blue: 0.84),
        Color(red: 0.62, green: 0.44, blue: 0.78),
        Color(red: 0.46, green: 0.52, blue: 0.58)
    ]

    private var baseTint: Color {
        if let color, !color.isEmpty {
            return Theme.tint(named: color)
        }
        let hash = id.unicodeScalars.reduce(0) { ($0 &* 31) &+ Int($1.value) }
        return Self.palette[abs(hash) % Self.palette.count]
    }

    var body: some View {
        // OrbIconFilled draws r=9 inside a 24x24 viewBox, so scale by 24/18 to match `size`.
        let glyphSize = size * (24.0 / 18.0)
        Image("OrbIconFilled")
            .renderingMode(.template)
            .resizable()
            .scaledToFit()
            .frame(width: glyphSize, height: glyphSize)
            .foregroundStyle(baseTint)
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

struct OrbRunScreen: View {
    @Environment(AppModel.self) private var app
    let runID: String

    @State private var view: OrbRunViewState?
    @State private var errorMessage: String?
    @State private var busy = false

    var body: some View {
        List {
            if let view {
                Section {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(view.row.title)
                            .font(.headline)
                        HStack(spacing: 8) {
                            Label(view.row.statusLabel.isEmpty ? view.row.status : view.row.statusLabel, systemImage: orbRunSymbol(view.row.status))
                                .foregroundStyle(orbRunTint(view.row.status))
                            if let place = view.row.place {
                                Label(place.name, systemImage: "mappin.and.ellipse")
                                    .foregroundStyle(.secondary)
                            }
                        }
                        .font(.caption)
                        if !view.row.duration.isEmpty {
                            Text(view.row.duration)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        if let step = view.row.step, !step.isEmpty {
                            Text(step).font(.subheadline).foregroundStyle(.secondary)
                        }
                    }
                    .padding(.vertical, 2)
                    if view.canStop || (view.canUndo && !view.undone) || view.canContinue {
                        HStack(spacing: 12) {
                            if view.canStop {
                                Button(role: .destructive) {
                                    runAction { try await app.stopRun(runID: runID) }
                                } label: {
                                    Label(L10n.tr("Stop"), systemImage: "stop.circle")
                                }
                                .disabled(busy)
                                .accessibilityIdentifier("orb-run-stop")
                            }
                            if view.canUndo && !view.undone {
                                Button {
                                    runAction { try await app.undoRun(runID: runID) }
                                } label: {
                                    Label(L10n.tr("Undo run"), systemImage: "arrow.uturn.backward")
                                }
                                .disabled(busy)
                            }
                            Spacer()
                            if view.canContinue {
                                Button {
                                    runAction { try await app.continueRun(runID: runID) }
                                } label: {
                                    Label(L10n.tr("Continue"), systemImage: "play.circle")
                                }
                                .disabled(busy)
                            }
                        }
                    }
                }

                let runApprovals = app.waitingToolApprovals.filter { $0.runID == runID }
                if !runApprovals.isEmpty {
                    Section(L10n.tr("Waiting for approval")) {
                        ForEach(runApprovals) { approval in
                            OrbToolApprovalCard(approval: approval) { decision in
                                runAction {
                                    try await app.answerToolApproval(
                                        runID: approval.runID,
                                        callID: approval.callID,
                                        decision: decision
                                    )
                                }
                            }
                            .disabled(busy)
                        }
                    }
                }

                if !view.plan.isEmpty {
                    Section(L10n.tr("Plan")) {
                        ForEach(Array(view.plan.enumerated()), id: \.offset) { _, item in
                            HStack(alignment: .top, spacing: 8) {
                                Image(systemName: planSymbol(item.state))
                                    .foregroundStyle(planTint(item.state))
                                Text(item.text)
                                    .strikethrough(item.state == "done")
                                    .foregroundStyle(item.state == "now" ? .primary : .secondary)
                            }
                        }
                    }
                }

                if !view.thread.isEmpty {
                    Section(L10n.tr("Thread")) {
                        ForEach(Array(view.thread.enumerated()), id: \.offset) { _, item in
                            switch item {
                            case .message(let message):
                                RunMessageBubble(message: message)
                            case .step(let step):
                                RunStepRow(step: step)
                            case .line(let text):
                                Text(text)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            case .runCard(let row):
                                Button {
                                    // Nested run card opens its own run in the same list context is not needed;
                                    // show its summary inline.
                                } label: {
                                    OrbRunRowLabel(row: row)
                                }
                                .buttonStyle(.plain)
                                .disabled(true)
                            }
                        }
                    }
                }

                if !view.files.isEmpty {
                    Section(L10n.tr("Files")) {
                        ForEach(Array(view.files.enumerated()), id: \.offset) { _, file in
                            Label(file.path, systemImage: fileSymbol(file.kind))
                                .foregroundStyle(.primary)
                        }
                    }
                }

                if !view.sources.isEmpty {
                    Section(L10n.tr("Sources")) {
                        ForEach(Array(view.sources.enumerated()), id: \.offset) { _, source in
                            if let url = URL(string: source.url) {
                                Link(destination: url) {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(source.title).foregroundStyle(Theme.brand)
                                        Text(source.host).font(.caption).foregroundStyle(.secondary)
                                    }
                                }
                            } else {
                                Text(source.title)
                            }
                        }
                    }
                }

                if !view.kept.isEmpty {
                    Section(L10n.tr("Kept")) {
                        ForEach(view.kept, id: \.self) { entry in
                            Text(entry).font(.subheadline)
                        }
                    }
                }
            } else {
                Section {
                    ProgressView()
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 24)
                }
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(L10n.tr("Run"))
        .navigationBarTitleDisplayMode(.inline)
        .hidesUniversalNewButton()
        .refreshable {
            view = await app.runView(runID: runID)
        }
        .task(id: runID) {
            while !Task.isCancelled {
                let next = await app.runView(runID: runID)
                if let next {
                    view = next
                } else if view == nil {
                    view = OrbRunViewState(
                        row: OrbRunRowView(
                            id: runID,
                            orb: "",
                            thread: "",
                            title: "Run",
                            status: "failed",
                            statusLabel: "Run not found",
                            step: nil,
                            place: nil,
                            started: "",
                            finished: nil,
                            changedFiles: 0,
                            sources: 0,
                            duration: "",
                            undone: false
                        ),
                        thread: [],
                        canStop: false,
                        canContinue: false,
                        plan: [],
                        planPath: nil,
                        hasBrowser: false,
                        files: [],
                        sources: [],
                        canUndo: false,
                        undone: false,
                        kept: []
                    )
                }
                try? await Task.sleep(nanoseconds: view?.canStop == true ? 600_000_000 : 1_500_000_000)
                if view?.canStop == true {
                    await app.refreshOrbs()
                }
            }
        }
        .errorAlert($errorMessage)
    }

    private func runAction(_ action: @escaping () async throws -> Void) {
        busy = true
        Task { @MainActor in
            do {
                try await action()
                view = await app.runView(runID: runID)
                await app.refreshOrbs()
            } catch {
                errorMessage = error.localizedDescription
            }
            busy = false
        }
    }
}

private struct RunMessageBubble: View {
    let message: RunMessageView

    var body: some View {
        let isYou = message.author == "you"
        HStack(alignment: .top) {
            if isYou { Spacer(minLength: 32) }
            VStack(alignment: .leading, spacing: 3) {
                Text(message.text)
                    .font(.body)
                    .textSelection(.enabled)
                if let detail = message.detail {
                    Text(detail).font(.caption).foregroundStyle(.secondary)
                }
                if let warning = message.warning {
                    Text(warning).font(.caption).foregroundStyle(Theme.tint(named: "orange"))
                }
            }
            .padding(10)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(isYou ? Theme.brand.opacity(0.14) : Theme.cardBackground)
            )
            if !isYou { Spacer(minLength: 32) }
        }
    }
}

private struct RunStepRow: View {
    let step: RunStepView

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 8) {
                Image(systemName: stepSymbol(step.state))
                    .foregroundStyle(planTint(step.state))
                Text(step.words.isEmpty ? step.icon : step.words)
                    .font(.subheadline)
                Spacer(minLength: 4)
                if step.web {
                    Image(systemName: "globe")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            if !step.input.isEmpty && step.input != step.words {
                Text(step.input)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(3)
            }
            if let output = step.output, !output.isEmpty {
                Text(output)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(4)
            }
            if let note = step.note, !note.isEmpty {
                Text(note)
                    .font(.caption)
                    .foregroundStyle(Theme.tint(named: "orange"))
            }
        }
        .padding(.vertical, 2)
    }
}

private struct OrbCapabilitiesSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    let orb: OrbSummaryView

    @State private var capabilities: OrbCapabilitiesView?

    var body: some View {
        NavigationStack {
            List {
                Section {
                    HStack(spacing: 10) {
                        OrbAvatarView(id: orb.id, color: orb.color, size: 36)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(orb.title).font(.headline)
                            if let model = orb.model, !model.isEmpty {
                                Text(model).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                }
                if let capabilities {
                    Section(L10n.tr("Runs on")) {
                        ForEach(capabilities.runsOn) { place in
                            HStack {
                                Text(place.name)
                                Spacer()
                                if place.current {
                                    Text(L10n.tr("Current")).font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                    Section(L10n.tr("Changes")) {
                        LabeledContent(
                            "Ask before changes",
                            value: capabilities.askBeforeChanges ? "On" : "Off"
                        )
                        LabeledContent(
                            "Full access",
                            value: capabilities.fullAccess ? "On" : "Off"
                        )
                    }
                } else {
                    Section {
                        ProgressView().frame(maxWidth: .infinity)
                    }
                }
                if let problem = orb.problem {
                    Section {
                        Text(problem).font(.footnote).foregroundStyle(.red)
                    }
                }
                if !orb.tools.isEmpty {
                    Section(L10n.tr("Tools")) {
                        ForEach(orb.tools, id: \.self) { tool in
                            Text(tool).font(.subheadline)
                        }
                    }
                }
                if !orb.triggers.isEmpty {
                    Section(L10n.tr("Triggers")) {
                        ForEach(orb.triggers, id: \.self) { trigger in
                            Text(trigger).font(.subheadline)
                        }
                    }
                }
            }
            .navigationTitle(L10n.tr("Orb"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Done")) { dismiss() }
                }
            }
            .task {
                capabilities = await app.orbCapabilities(orbID: orb.id)
            }
        }
    }
}

private struct OrbReviewSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    let review: OrbReviewView

    @State private var errorMessage: String?
    @State private var busy = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Text(review.title).font(.headline)
                    if !review.because.isEmpty {
                        Text(review.because).font(.subheadline).foregroundStyle(.secondary)
                    }
                }
                if !review.changes.isEmpty {
                    Section(L10n.tr("What it asks for")) {
                        ForEach(Array(review.changes.enumerated()), id: \.offset) { _, change in
                            HStack(alignment: .top, spacing: 8) {
                                Image(systemName: change.added ? "plus.circle.fill" : "minus.circle")
                                    .foregroundStyle(change.added ? Theme.tint(named: "green") : .secondary)
                                Text(change.words)
                            }
                        }
                    }
                }
            }
            .navigationTitle(L10n.tr("Review Orb"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Keep paused")) {
                        answer(approve: false)
                    }
                    .disabled(busy)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Approve")) {
                        answer(approve: true)
                    }
                    .disabled(busy)
                }
            }
            .errorAlert($errorMessage)
        }
    }

    private func answer(approve: Bool) {
        busy = true
        Task { @MainActor in
            do {
                try await app.answerOrbReview(orbID: review.orbID, approve: approve)
                await app.refreshOrbs()
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
            }
            busy = false
        }
    }
}

private func orbRunSymbol(_ status: String) -> String {
    switch status {
    case "queued": return "clock"
    case "running", "waiting": return "ellipsis.circle"
    case "succeeded": return "checkmark.circle.fill"
    case "failed": return "exclamationmark.triangle.fill"
    case "interrupted": return "pause.circle"
    case "cancelled": return "stop.circle"
    default: return "circle"
    }
}

private func orbRunTint(_ status: String) -> Color {
    switch status {
    case "queued": return Theme.tint(named: "orange")
    case "succeeded": return Theme.tint(named: "green")
    case "failed": return Theme.tint(named: "orange")
    case "running", "waiting": return Theme.brand
    default: return .secondary
    }
}

private func planSymbol(_ state: String) -> String {
    switch state {
    case "done": return "checkmark.circle.fill"
    case "now": return "circle.inset.filled"
    default: return "circle"
    }
}

private func planTint(_ state: String) -> Color {
    switch state {
    case "done": return Theme.tint(named: "green")
    case "now": return Theme.brand
    case "failed": return Theme.tint(named: "orange")
    default: return .secondary
    }
}

private func stepSymbol(_ state: String) -> String {
    switch state {
    case "running": return "ellipsis.circle"
    case "done": return "checkmark.circle"
    case "failed", "denied": return "exclamationmark.triangle"
    case "stopped": return "stop.circle"
    case "waiting": return "hourglass"
    default: return "circle"
    }
}

private func fileSymbol(_ kind: String) -> String {
    switch kind {
    case "new": return "doc.badge.plus"
    case "deleted": return "trash"
    default: return "doc.text"
    }
}


struct AiProviderSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    @State private var choices: [AiProviderChoiceView] = []
    @State private var selectedID: String?
    @State private var key = ""
    @State private var busy = false
    @State private var errorMessage: String?

    private var selected: AiProviderChoiceView? {
        choices.first { $0.id == selectedID }
    }

    var body: some View {
        NavigationStack {
            List {
                Section(L10n.tr("Providers")) {
                    ForEach(choices) { choice in
                        Button {
                            selectedID = choice.id
                        } label: {
                            HStack(spacing: 10) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(choice.name).foregroundStyle(.primary)
                                    Text(choice.defaultModel)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer(minLength: 8)
                                if choice.connected {
                                    Text(L10n.tr("Connected"))
                                        .font(.caption)
                                        .foregroundStyle(Theme.tint(named: "green"))
                                }
                                if selectedID == choice.id {
                                    Image(systemName: "checkmark")
                                        .foregroundStyle(Theme.brand)
                                }
                            }
                        }
                        .buttonStyle(.plain)
                    }
                }
                if let selected {
                    Section {
                        SecureField("API key", text: $key)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .accessibilityIdentifier("ai-provider-key-field")
                        Button {
                            connect(selected)
                        } label: {
                            if busy {
                                ProgressView().frame(maxWidth: .infinity)
                            } else {
                                Text(selected.connected ? "Update key" : "Connect \(selected.name)")
                            }
                        }
                        .disabled(key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || busy)
                        .accessibilityIdentifier("ai-provider-connect-button")
                    } header: {
                        Text(selected.name)
                    } footer: {
                        Text(L10n.tr("The key is kept in this device's keychain and never written to your workspace."))
                    }
                }
            }
            .navigationTitle(L10n.tr("Choose a Provider"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Done")) { dismiss() }
                }
            }
            .task {
                choices = await app.aiProviderChoices()
                if selectedID == nil {
                    selectedID = choices.first(where: { $0.featured && !$0.connected })?.id
                        ?? choices.first(where: { !$0.connected })?.id
                        ?? choices.first?.id
                }
            }
            .alert("Couldn't connect provider", isPresented: Binding(
                get: { errorMessage != nil },
                set: { if !$0 { errorMessage = nil } }
            )) {
                Button(L10n.tr("OK"), role: .cancel) { errorMessage = nil }
            } message: {
                Text(errorMessage ?? "")
            }
        }
    }

    private func connect(_ choice: AiProviderChoiceView) {
        busy = true
        Task { @MainActor in
            do {
                try await app.connectAiProvider(id: choice.id, key: key.trimmingCharacters(in: .whitespacesAndNewlines))
                key = ""
                choices = await app.aiProviderChoices()
                await app.refreshOrbs()
                if app.orbsHome?.needsProvider == false {
                    dismiss()
                }
            } catch {
                errorMessage = error.localizedDescription
            }
            busy = false
        }
    }
}
