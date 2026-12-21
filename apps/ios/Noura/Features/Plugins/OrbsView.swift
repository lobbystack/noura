import SwiftUI

/// Orbs Home: where a run starts, the runs under way, schedules, suggestions
/// and the week's finished runs. It projects `orbsHome()` and refreshes from
/// the kernel.
struct OrbsHomeScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome
    @State private var draft = ""
    @State private var selectedOrbID: String?
    @State private var selectedRunID: String?
    @State private var showingNewOrb = false
    @State private var showingCapabilitiesFor: OrbSummaryView?
    @State private var review: OrbReviewView?
    @State private var showingReview = false
    @State private var errorMessage: String?
    @State private var isSending = false
    @State private var showingProviders = false
    @FocusState private var isComposerFocused: Bool

    private static let defaultOrbID = "orb_00000000000000000000000000"

    private var home: OrbsHomeView? { app.orbsHome }

    private var customOrbs: [OrbSummaryView] {
        app.orbs.filter { $0.id != Self.defaultOrbID }
    }

    private var isEmpty: Bool {
        guard let home else { return customOrbs.isEmpty }
        return customOrbs.isEmpty
            && app.waitingToolApprovals.isEmpty
            && home.running.isEmpty
            && home.scheduled.isEmpty
            && home.suggested.isEmpty
            && home.done.isEmpty
    }

    private var remotePlaces: [OrbPlaceView] {
        (home?.places ?? []).filter { $0.id != "this-device" }
    }

    private var isSynced: Bool {
        switch app.sync.phase {
        case .on, .paused, .unreachable:
            return true
        case .unavailable, .off, .notConnected, .accountLost:
            return false
        }
    }

    private var runnerStatusText: String {
        if !remotePlaces.isEmpty {
            return remotePlaces.map(\.name).joined(separator: ", ")
        }
        return isSynced ? "No computer online" : "Not synced"
    }

    private var runnerStatusColor: Color {
        remotePlaces.isEmpty ? Color.secondary.opacity(0.6) : Theme.tint(named: "green")
    }

    private var selectedOrb: OrbSummaryView? {
        if let selectedOrbID, let orb = customOrbs.first(where: { $0.id == selectedOrbID }) {
            return orb
        }
        return customOrbs.first
    }

    var body: some View {
        Group {
            if isEmpty {
                ContentUnavailableView {
                    Label {
                        Text("Create your first Orb")
                    } icon: {
                        Image("OrbIcon")
                            .renderingMode(.template)
                            .resizable()
                            .scaledToFit()
                            .frame(width: 44, height: 44)
                            .foregroundStyle(.secondary)
                    }
                } description: {
                    Text("Orbs run on a paired computer or runner.")
                } actions: {
                    Button {
                        showingNewOrb = true
                    } label: {
                        Label("New Orb", systemImage: "plus")
                    }
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("orbs-new-button")
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Theme.groupedBackground)
            } else {
                List {
                    if let home {
                        if !customOrbs.isEmpty {
                            composerSection(home)
                        } else {
                            Section {
                                HStack(spacing: 8) {
                                    Circle()
                                        .fill(runnerStatusColor)
                                        .frame(width: 8, height: 8)
                                        .accessibilityHidden(true)
                                    Text(runnerStatusText)
                                        .font(.subheadline)
                                        .foregroundStyle(.secondary)
                                }
                                .accessibilityIdentifier("orb-runner-status")
                            }
                        }

                        if !app.waitingToolApprovals.isEmpty {
                            Section("Waiting for approval") {
                                ForEach(app.waitingToolApprovals) { approval in
                                    OrbToolApprovalCard(approval: approval) { decision in
                                        answerApproval(approval, decision: decision)
                                    }
                                }
                            }
                        }

                        if !home.running.isEmpty {
                            Section("Running") {
                                ForEach(home.running) { row in
                                    Button {
                                        selectedRunID = row.id
                                    } label: {
                                        OrbRunRowLabel(row: row)
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }

                        if let problem = home.suggestionProblem {
                            Section {
                                Text(problem)
                                    .font(.footnote)
                                    .foregroundStyle(Theme.tint(named: "orange"))
                            }
                        }

                        if !home.scheduled.isEmpty {
                            Section("Scheduled") {
                                ForEach(home.scheduled) { row in
                                    VStack(alignment: .leading, spacing: 3) {
                                        HStack {
                                            Text(row.words)
                                                .font(.subheadline.weight(.medium))
                                            if row.paused {
                                                Text("Paused")
                                                    .font(.caption)
                                                    .foregroundStyle(.secondary)
                                            }
                                        }
                                        Text("Next \(row.nextDay) \(row.next)")
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                    }
                                }
                            }
                        }

                        if !home.suggested.isEmpty {
                            Section("Suggested") {
                                ForEach(home.suggested) { suggestion in
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(suggestion.title).font(.subheadline.weight(.medium))
                                        if !suggestion.reason.isEmpty {
                                            Text(suggestion.reason)
                                                .font(.caption)
                                                .foregroundStyle(.secondary)
                                        }
                                    }
                                }
                            }
                        }

                        if !home.done.isEmpty {
                            Section("Done") {
                                ForEach(home.done) { row in
                                    Button {
                                        selectedRunID = row.id
                                    } label: {
                                        OrbRunRowLabel(row: row)
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }
                    }

                    orbsSection
                }
                .listStyle(.insetGrouped)
            }
        }
        .navigationTitle("Orbs")
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
                ToolbarItem(placement: .topBarTrailing) {
                    SearchToolbarButton()
                }
            }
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
            if app.pendingFocusOrbComposer {
                app.pendingFocusOrbComposer = false
                isComposerFocused = true
            }
        }
        .onChange(of: app.pendingFocusOrbComposer) { _, shouldFocus in
            if shouldFocus {
                app.pendingFocusOrbComposer = false
                isComposerFocused = true
            }
        }
        .sheet(isPresented: $showingNewOrb) {
            NameEntrySheet(
                title: "New Orb",
                placeholder: "Orb name",
                confirmLabel: "Create",
                initialValue: ""
            ) { name in
                _ = try await app.createOrb(title: name)
            }
        }
        .sheet(item: $showingCapabilitiesFor) { orb in
            OrbCapabilitiesSheet(orb: orb)
        }
        .sheet(isPresented: $showingReview) {
            if let review {
                OrbReviewSheet(review: review)
            }
        }
        .sheet(isPresented: $showingProviders) {
            AiProviderSheet()
        }
        .errorAlert($errorMessage)
    }

    private func composerSection(_ home: OrbsHomeView) -> some View {
        let canSend = !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !isSending && isSynced
        return Section {
            if customOrbs.count > 1 {
                Picker(
                    "Orb",
                    selection: Binding(
                        get: { selectedOrb?.id ?? customOrbs.first?.id ?? "" },
                        set: { selectedOrbID = $0 }
                    )
                ) {
                    ForEach(customOrbs) { orb in
                        Text(orb.title).tag(orb.id)
                    }
                }
                .pickerStyle(.menu)
            }
            TextField("Ask an Orb", text: $draft, axis: .vertical)
                .lineLimit(2...5)
                .focused($isComposerFocused)
            HStack(spacing: 8) {
                Circle()
                    .fill(runnerStatusColor)
                    .frame(width: 8, height: 8)
                    .accessibilityHidden(true)
                Text(runnerStatusText)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .accessibilityIdentifier("orb-runner-status")
                Spacer()
                Button {
                    send(home)
                } label: {
                    if isSending {
                        ProgressView().controlSize(.small)
                    } else {
                        Image(systemName: "arrow.up.circle.fill")
                            .font(.system(size: 28, weight: .regular))
                            .foregroundStyle(canSend ? Theme.brand : Color.secondary.opacity(0.4))
                    }
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Send")
                .disabled(!canSend)
                .accessibilityIdentifier("orb-composer-send")
            }
        }
    }

    private var orbsSection: some View {
        Section {
            ForEach(customOrbs) { orb in
                Button {
                    if orb.state == "review" {
                        openReview(orb)
                    } else {
                        showingCapabilitiesFor = orb
                    }
                } label: {
                    HStack(spacing: 10) {
                        OrbAvatarView(text: orb.avatar ?? orb.title, color: orb.color)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(orb.title)
                                .font(.body)
                                .foregroundStyle(.primary)
                            Text(orbSubtitle(orb))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer(minLength: 8)
                        if orb.state == "review" {
                            Text("Review")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(Theme.brand)
                        } else {
                            Image(systemName: "chevron.right")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.tertiary)
                        }
                    }
                }
                .buttonStyle(.plain)
            }
        } header: {
            HStack(alignment: .firstTextBaseline) {
                Text("Your Orbs")
                Spacer()
                Button {
                    showingNewOrb = true
                } label: {
                    Label("New Orb", systemImage: "plus")
                        .font(.subheadline.weight(.medium))
                }
                .textCase(nil)
                .accessibilityIdentifier("orbs-new-button")
            }
        } footer: {
            Text("Orbs run on a paired computer or runner.")
        }
    }

    private func orbSubtitle(_ orb: OrbSummaryView) -> String {
        if let problem = orb.problem { return problem }
        switch orb.state {
        case "working": return "Working"
        case "paused": return "Paused"
        case "held": return "Held until you return"
        case "problem": return "Needs attention"
        case "review": return "Waits for your review"
        default:
            if let model = orb.model, !model.isEmpty { return model }
            return "Ready"
        }
    }

    private func send(_ home: OrbsHomeView) {
        let trimmed = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let orb = selectedOrb ?? customOrbs.first else { return }
        isSending = true
        Task { @MainActor in
            do {
                try await app.sendOrbMessage(orbID: orb.id, message: trimmed)
                draft = ""
                if let next = app.orbsHome?.running.first(where: { $0.orb == orb.id }) ?? app.orbsHome?.running.first {
                    selectedRunID = next.id
                }
            } catch {
                errorMessage = error.localizedDescription
            }
            isSending = false
        }
    }

    private func openReview(_ orb: OrbSummaryView) {
        Task { @MainActor in
            do {
                try await app.reviewOrb(orbID: orb.id)
                if let sheet = await app.orbReview() {
                    review = sheet
                    showingReview = true
                }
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
            } catch {
                errorMessage = error.localizedDescription
            }
        }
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
                Button("Allow once") {
                    answer(.once)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
                .accessibilityIdentifier("orb-approval-allow-once-\(approval.callID)")

                Button("Allow for run") {
                    answer(.run)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .accessibilityIdentifier("orb-approval-allow-run-\(approval.callID)")

                Button("Deny", role: .destructive) {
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

private struct OrbAvatarView: View {
    let text: String?
    let color: String?

    var body: some View {
        let tint = color.map { Theme.tint(named: $0) } ?? Theme.brand
        ZStack {
            Circle().fill(tint.opacity(0.18))
            if let text, let first = text.first {
                Text(String(first).uppercased())
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(tint)
            } else {
                Image("OrbIcon")
                    .renderingMode(.template)
                    .resizable()
                    .scaledToFit()
                    .frame(width: 17, height: 17)
                    .foregroundStyle(tint)
            }
        }
        .frame(width: 32, height: 32)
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
                                    Label("Stop", systemImage: "stop.circle")
                                }
                                .disabled(busy)
                                .accessibilityIdentifier("orb-run-stop")
                            }
                            if view.canUndo && !view.undone {
                                Button {
                                    runAction { try await app.undoRun(runID: runID) }
                                } label: {
                                    Label("Undo run", systemImage: "arrow.uturn.backward")
                                }
                                .disabled(busy)
                            }
                            Spacer()
                            if view.canContinue {
                                Button {
                                    runAction { try await app.continueRun(runID: runID) }
                                } label: {
                                    Label("Continue", systemImage: "play.circle")
                                }
                                .disabled(busy)
                            }
                        }
                    }
                }

                let runApprovals = app.waitingToolApprovals.filter { $0.runID == runID }
                if !runApprovals.isEmpty {
                    Section("Waiting for approval") {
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
                    Section("Plan") {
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
                    Section("Thread") {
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
                    Section("Files") {
                        ForEach(Array(view.files.enumerated()), id: \.offset) { _, file in
                            Label(file.path, systemImage: fileSymbol(file.kind))
                                .foregroundStyle(.primary)
                        }
                    }
                }

                if !view.sources.isEmpty {
                    Section("Sources") {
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
                    Section("Kept") {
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
        .navigationTitle("Run")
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
                        OrbAvatarView(text: orb.avatar ?? orb.title, color: orb.color)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(orb.title).font(.headline)
                            if let model = orb.model, !model.isEmpty {
                                Text(model).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                }
                if let capabilities {
                    Section("Runs on") {
                        ForEach(capabilities.runsOn) { place in
                            HStack {
                                Text(place.name)
                                Spacer()
                                if place.current {
                                    Text("Current").font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                    Section("Changes") {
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
                    Section("Tools") {
                        ForEach(orb.tools, id: \.self) { tool in
                            Text(tool).font(.subheadline)
                        }
                    }
                }
                if !orb.triggers.isEmpty {
                    Section("Triggers") {
                        ForEach(orb.triggers, id: \.self) { trigger in
                            Text(trigger).font(.subheadline)
                        }
                    }
                }
            }
            .navigationTitle("Orb")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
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
                    Section("What it asks for") {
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
            .navigationTitle("Review Orb")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Keep paused") {
                        answer(approve: false)
                    }
                    .disabled(busy)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Approve") {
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
                Section("Providers") {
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
                                    Text("Connected")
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
                        Text("The key is kept in this device's keychain and never written to your workspace.")
                    }
                }
            }
            .navigationTitle("Choose a Provider")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { dismiss() }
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
                Button("OK", role: .cancel) { errorMessage = nil }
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
