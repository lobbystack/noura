import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

extension PluginViewNode {
    var conversation: PluginViewNode? {
        children.first { if case .conversation = $0.kind { return true } else { return false } }
    }

    var composer: PluginViewNode? {
        guard let last = children.last, case .composer = last.kind else { return nil }
        return last
    }

    /// Whether a run works in the conversation, so it changes on its own.
    var isWorking: Bool {
        guard case .composer(_, _, _, let stop)? = conversation?.composer?.kind else { return false }
        return stop != nil
    }
}

/// A plugin page that holds a conversation: what the page shows above it, the
/// messages, and the message box fixed at the bottom.
struct PluginConversationView: View {
    @Environment(AppModel.self) private var app
    let root: PluginViewNode
    let conversation: PluginViewNode
    let pluginID: String
    let onEvent: (PluginEvent) -> Void
    var loadRows: ((String, Int, Int) async -> PluginRowsResult)?
    var hiddenNodeIDs: Set<String> = []

    @State private var showingProviders = false

    private var above: [PluginViewNode] {
        root.children.filter { node in
            switch node.kind {
            // The navigation bar holds the title, and a sheet the side panel.
            case .conversation, .heading, .sidePanel: return false
            default: return !hiddenNodeIDs.contains(node.id)
            }
        }
    }

    private var messages: [PluginViewNode] {
        conversation.children.filter {
            if case .composer = $0.kind { return false }
            return true
        }
    }

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    ForEach(messages) { node in
                        if node.id == "no-providers" {
                            connectProvider(node)
                        } else {
                            nodeView(node)
                        }
                    }
                    Color.clear.frame(height: 1).id("bottom")
                }
                .padding(16)
                .frame(maxWidth: 760)
                .frame(maxWidth: .infinity)
            }
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: messages.count) { _, _ in
                withAnimation(.easeOut(duration: 0.2)) { proxy.scrollTo("bottom", anchor: .bottom) }
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(above) { nodeView($0) }
            }
            .padding(.horizontal, 16)
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if let composer = conversation.composer {
                PluginComposerView(node: composer, pluginID: pluginID, onEvent: onEvent)
                    .id(composer.id)
                    .frame(maxWidth: 760)
                    .padding(.horizontal, 12)
                    .padding(.bottom, 8)
            }
        }
        .background(Theme.groupedBackground)
        .opensWikiLinks(in: app)
        .sheet(isPresented: $showingProviders) { AiProviderSheet() }
    }

    private func nodeView(_ node: PluginViewNode) -> some View {
        PluginNodeView(node: node, onEvent: onEvent, loadRows: loadRows, hiddenNodeIDs: hiddenNodeIDs)
    }

    /// iOS connects providers with a key, in a sheet of its own.
    private func connectProvider(_ node: PluginViewNode) -> some View {
        VStack(spacing: 14) {
            if case .empty(let title, _, _) = node.kind {
                Text(title).font(.headline)
            }
            Button(L10n.tr("Choose a provider")) { showingProviders = true }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("chat-choose-provider")
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 48)
    }
}

/// A message: yours in a bubble, and an answer as plain text with its sources,
/// Copy and details under it.
struct PluginMessageView: View {
    let node: PluginViewNode
    let isYou: Bool
    let label: String
    let text: String
    let detail: String?
    let warning: String?

    @State private var copied = false

    private var sources: [String] {
        node.children.compactMap { if case .markdown(let text) = $0.kind { return text } else { return nil } }
    }

    private var details: String? {
        node.children.compactMap { if case .text(let text) = $0.kind { return text } else { return nil } }.last
    }

    var body: some View {
        if isYou {
            VStack(alignment: .trailing, spacing: 4) {
                Text(MarkdownBlock.inline(text))
                    .foregroundStyle(.white)
                    .tint(.white)
                    .textSelection(.enabled)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Theme.brand))
                    .opacity(detail == nil ? 1 : 0.6)
                notes
            }
            .padding(.leading, 44)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .accessibilityElement(children: .combine)
            .accessibilityLabel("\(label): \(text)")
        } else {
            VStack(alignment: .leading, spacing: 10) {
                if !text.isEmpty { MarkdownText(markdown: text) }
                ForEach(Array(sources.enumerated()), id: \.offset) { _, source in
                    MarkdownText(markdown: source).font(.footnote)
                }
                notes
                if let details {
                    HStack(spacing: 10) {
                        Button {
                            UIPasteboard.general.string = text
                            copied = true
                        } label: {
                            Image(systemName: copied ? "checkmark" : "doc.on.doc")
                                .frame(width: 32, height: 32)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(copied ? L10n.tr("Copied") : L10n.tr("Copy"))
                        Text(details).lineLimit(2)
                    }
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .task(id: copied) {
                        guard copied, (try? await Task.sleep(nanoseconds: 1_500_000_000)) != nil else { return }
                        copied = false
                    }
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
        }
    }

    @ViewBuilder
    private var notes: some View {
        if let detail { Text(detail).font(.caption).foregroundStyle(.secondary) }
        if let warning { Text(warning).font(.caption).foregroundStyle(Theme.tint(named: "orange")) }
    }
}

/// One line for what a run did, which opens on its details.
struct PluginActivityView<Details: View>: View {
    let title: String
    let state: String
    let hasDetails: Bool
    @ViewBuilder let details: () -> Details

    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Button {
                withAnimation(.easeOut(duration: 0.15)) { isOpen.toggle() }
            } label: {
                HStack(spacing: 8) {
                    mark
                    Text(words)
                        .font(.subheadline)
                        .multilineTextAlignment(.leading)
                    if hasDetails {
                        Image(systemName: "chevron.right")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.tertiary)
                            .rotationEffect(.degrees(isOpen ? 90 : 0))
                    }
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 28)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(!hasDetails)
            .accessibilityLabel(title)
            .accessibilityValue(stateName)
            if isOpen, hasDetails {
                VStack(alignment: .leading, spacing: 8) { details() }
                    .font(.footnote)
                    .padding(.leading, 14)
            }
        }
    }

    @ViewBuilder
    private var mark: some View {
        switch state {
        case "running": ProgressView().controlSize(.mini)
        case "waiting", "failed", "denied", "stopped":
            Image(systemName: PluginIcon.activitySymbol(state))
                .font(.caption)
                .foregroundStyle(PluginIcon.activityTint(state))
        default: EmptyView()
        }
    }

    /// An en space parts what the step did from what it did it to, up to the
    /// next middle dot, and the second part reads stronger.
    private var words: AttributedString {
        var result = AttributedString()
        for (index, part) in title.components(separatedBy: " · ").enumerated() {
            if index > 0 { result += styled(" · ", .secondary) }
            let halves = part.split(separator: "\u{2002}", maxSplits: 1).map(String.init)
            result += styled(halves.first ?? part, .secondary)
            if halves.count == 2 { result += styled(" " + halves[1], .primary) }
        }
        return result
    }

    private func styled(_ text: String, _ color: Color) -> AttributedString {
        var piece = AttributedString(text)
        piece.foregroundColor = color
        return piece
    }

    private var stateName: String {
        switch state {
        case "running": return L10n.tr("Running")
        case "waiting": return L10n.tr("Waiting for you")
        case "failed": return L10n.tr("Failed")
        case "denied": return L10n.tr("Denied")
        case "stopped": return L10n.tr("Stopped")
        default: return ""
        }
    }
}

/// The message box: attached files, the text, and a row with its choices, Stop
/// and Send. It also sends while a run works, and the message joins that run.
struct PluginComposerView: View {
    @Environment(AppModel.self) private var app
    let node: PluginViewNode
    let pluginID: String
    let onEvent: (PluginEvent) -> Void

    @State private var text = ""
    @State private var attachesTo: String?
    @State private var files: [ChatAttachmentView] = []
    @State private var photos: [PhotosPickerItem] = []
    @State private var showingPhotos = false
    @State private var showingFiles = false
    @State private var isAttaching = false
    @FocusState private var isFocused: Bool

    private struct Content {
        var label = ""
        var value = ""
        var send = ""
        var stop: String?
    }

    private var content: Content {
        guard case .composer(let label, let value, let send, let stop) = node.kind else { return Content() }
        return Content(label: label, value: value, send: send, stop: stop)
    }

    private var hasMessage: Bool {
        !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !files.isEmpty
    }

    var body: some View {
        let content = content
        VStack(alignment: .leading, spacing: 8) {
            if !files.isEmpty || isAttaching { attachedFiles }
            TextField(content.label, text: $text, axis: .vertical)
                .lineLimit(1...6)
                .focused($isFocused)
                .padding(.horizontal, 4)
                .accessibilityIdentifier("plugin-composer")
            HStack(spacing: 6) {
                if attachesTo != nil { attachMenu }
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(node.children) { control($0) }
                    }
                }
                if let stop = content.stop {
                    Button {
                        onEvent(.pressed(node: node.id))
                    } label: {
                        Image(systemName: "stop.circle.fill").font(.system(size: 32))
                    }
                    .foregroundStyle(.primary)
                    .accessibilityLabel(stop)
                    .accessibilityIdentifier("plugin-composer-stop")
                }
                if content.stop == nil || hasMessage {
                    Button(action: send) {
                        Image(systemName: "arrow.up.circle.fill").font(.system(size: 32))
                    }
                    .foregroundStyle(hasMessage ? Theme.brand : Color.secondary.opacity(0.4))
                    .disabled(!hasMessage || isAttaching)
                    .accessibilityLabel(content.send)
                    .accessibilityIdentifier("plugin-composer-send")
                }
            }
        }
        .padding(12)
        .background(RoundedRectangle(cornerRadius: 22, style: .continuous).fill(Theme.cardBackground))
        .overlay(
            RoundedRectangle(cornerRadius: 22, style: .continuous).stroke(Theme.cardStroke, lineWidth: 1)
        )
        .onAppear { if text.isEmpty { text = content.value } }
        // A message that didn't go out comes back to an empty box.
        .onChange(of: content.value) { _, value in if text.isEmpty { text = value } }
        .task(id: app.refreshGeneration) { await reloadFiles() }
        .photosPicker(
            isPresented: $showingPhotos,
            selection: $photos,
            maxSelectionCount: 20,
            matching: .images,
            preferredItemEncoding: .compatible
        )
        .onChange(of: photos) { _, picked in
            guard !picked.isEmpty else { return }
            photos = []
            attach { await attachPhotos(picked) }
        }
        .fileImporter(isPresented: $showingFiles, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
            switch result {
            case .success(let urls): attach { await attachFiles(urls) }
            case .failure(let error): app.report(error.localizedDescription)
            }
        }
    }

    private var attachMenu: some View {
        Menu {
            Button { showingPhotos = true } label: { Label(L10n.tr("Photos"), systemImage: "photo") }
            Button { showingFiles = true } label: { Label(L10n.tr("Files"), systemImage: "folder") }
        } label: {
            Image(systemName: "plus")
                .font(.system(size: 17, weight: .medium))
                .frame(width: 32, height: 32)
                .contentShape(Rectangle())
        }
        .foregroundStyle(.secondary)
        .accessibilityLabel(L10n.tr("Attach"))
        .accessibilityIdentifier("plugin-composer-attach")
    }

    private var attachedFiles: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(files) { file in
                    HStack(spacing: 6) {
                        Image(systemName: file.isImage ? "photo" : "doc")
                        Text(file.name).lineLimit(1).frame(maxWidth: 160)
                        Button {
                            Task {
                                await app.store.removeChatAttachment(pluginID: pluginID, id: file.id)
                                await reloadFiles()
                            }
                        } label: {
                            Image(systemName: "xmark")
                                .font(.caption2.weight(.bold))
                                .frame(width: 28, height: 28)
                                .contentShape(Rectangle())
                        }
                        .accessibilityLabel(L10n.format("Remove %@", file.name))
                    }
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .padding(.leading, 10)
                    .background(Capsule(style: .continuous).fill(Theme.subtleFill))
                }
                if isAttaching { ProgressView().controlSize(.small) }
            }
        }
    }

    @ViewBuilder
    private func control(_ child: PluginViewNode) -> some View {
        switch child.kind {
        case .host(.orbCapabilities(let orbID)):
            AccessMenu(orbID: orbID)
        case .groupedPicker(let label, let search, let sections, let chosen):
            ComposerModelPicker(
                node: child, label: label, search: search, sections: sections, chosen: chosen, onEvent: onEvent
            )
        case .input(let label, let value, let choices) where value.kind == "choice":
            Menu {
                ForEach(choices) { choice in
                    Button {
                        onEvent(.changed(node: child.id, value: .choice(choice.id)))
                    } label: {
                        if choice.id == value.choice {
                            Label(choice.label, systemImage: "checkmark")
                        } else {
                            Text(choice.label)
                        }
                    }
                }
            } label: {
                ComposerControlLabel(text: choices.first { $0.id == value.choice }?.label ?? label)
            }
            .accessibilityLabel(label)
        case .button(let label):
            Button { onEvent(.pressed(node: child.id)) } label: { ComposerControlLabel(text: label, opens: false) }
        case .host(let kind):
            PluginHostNodeView(kind: kind)
        default:
            EmptyView()
        }
    }

    private func send() {
        guard hasMessage else { return }
        var fields = [PluginFieldValue(node: node.id, value: .multiline(text))]
        func add(_ children: [PluginViewNode]) {
            for child in children {
                if case .input(_, let value, _) = child.kind { fields.append(PluginFieldValue(node: child.id, value: value)) }
                add(child.children)
            }
        }
        add(node.children)
        onEvent(.submitted(node: node.id, fields: fields))
        text = ""
    }

    private func reloadFiles() async {
        attachesTo = await app.store.composerAttachesTo(pluginID: pluginID, composer: node.id)
        guard let attachesTo else {
            files = []
            return
        }
        files = await app.store.chatAttachments(pluginID: pluginID, to: attachesTo)
    }

    private func attach(_ work: @escaping () async -> Void) {
        isAttaching = true
        Task { @MainActor in
            await work()
            await reloadFiles()
            isAttaching = false
        }
    }

    private func attachPhotos(_ picked: [PhotosPickerItem]) async {
        guard let attachesTo else { return }
        for item in picked {
            do {
                guard let data = try await item.loadTransferable(type: Data.self) else {
                    app.report(L10n.tr("Noura couldn't read that photo."))
                    continue
                }
                let type = item.supportedContentTypes.first
                await add(data, name: L10n.tr("Photo"), type: type, to: attachesTo)
            } catch {
                app.report(L10n.tr("Noura couldn't read that photo."))
            }
        }
    }

    private func attachFiles(_ urls: [URL]) async {
        guard let attachesTo else { return }
        for url in urls {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            let read = await Task.detached { try? Data(contentsOf: url, options: .mappedIfSafe) }.value
            guard let data = read else {
                app.report(L10n.format("Noura couldn't read “%@”.", url.lastPathComponent))
                continue
            }
            let name = url.deletingPathExtension().lastPathComponent
            await add(data, name: name, type: UTType(filenameExtension: url.pathExtension), to: attachesTo,
                      fileExtension: url.pathExtension)
        }
    }

    /// Models read JPEG, PNG, GIF and WebP, so a photo in any other format,
    /// such as HEIC, goes as a JPEG.
    private func add(_ data: Data, name: String, type: UTType?, to: String, fileExtension: String? = nil) async {
        var data = data
        var ending = fileExtension ?? type?.preferredFilenameExtension ?? "jpg"
        let known: [UTType] = [.jpeg, .png, .gif, .webP]
        if let type, type.conforms(to: .image), !type.conforms(to: .svg), !known.contains(where: type.conforms(to:)) {
            let original = data
            let jpeg = await Task.detached { UIImage(data: original)?.jpegData(compressionQuality: 0.9) }.value
            if let jpeg {
                data = jpeg
                ending = "jpg"
            }
        }
        let file = ending.isEmpty ? name : "\(name).\(ending)"
        await app.attachToChat(pluginID: pluginID, to: to, name: file, data: data)
    }
}

private struct ComposerControlLabel: View {
    let text: String
    var quiet: String? = nil
    var opens = true

    var body: some View {
        HStack(spacing: 5) {
            Text(text).lineLimit(1)
            if let quiet { Text(quiet).foregroundStyle(.tertiary).lineLimit(1) }
            if opens { Image(systemName: "chevron.down").font(.caption2.weight(.semibold)) }
        }
        .font(.subheadline)
        .foregroundStyle(.secondary)
        .padding(.horizontal, 6)
        .frame(minHeight: 32)
        .contentShape(Rectangle())
    }
}

/// How far Chat or an Orb goes before it asks. Noura answers it, not the plugin.
struct AccessMenu: View {
    @Environment(AppModel.self) private var app
    let orbID: String

    @State private var access: AccessLevelView?

    var body: some View {
        Menu {
            ForEach(AccessLevelView.allCases) { level in
                Button {
                    Task {
                        await app.chooseAccess(orbID: orbID, access: level)
                        await reload()
                    }
                } label: {
                    if level == access { Image(systemName: "checkmark") }
                    Text(level.title)
                    Text(level.detail)
                }
            }
        } label: {
            ComposerControlLabel(text: access?.title ?? L10n.tr("Access"))
        }
        .accessibilityLabel(L10n.tr("Access"))
        .accessibilityValue(access?.title ?? "")
        .accessibilityIdentifier("access-menu")
        .task(id: app.refreshGeneration) { await reload() }
    }

    private func reload() async {
        access = await app.orbCapabilities(orbID: orbID)?.access ?? access
    }
}

/// The model and its effort, as one button that opens a searchable list.
private struct ComposerModelPicker: View {
    let node: PluginViewNode
    let label: String
    let search: String
    let sections: [PluginGroupedPickerSectionView]
    let chosen: String?
    let onEvent: (PluginEvent) -> Void

    @State private var isOpen = false
    @State private var query = ""

    private var effort: (id: String, label: String, value: String?, choices: [PluginChoiceView])? {
        guard let child = node.children.first, case .input(let label, let value, let choices) = child.kind else { return nil }
        return (child.id, label, value.choice, choices)
    }

    private var name: String {
        sections.lazy.flatMap(\.options).first { $0.id == chosen }?.label ?? label
    }

    var body: some View {
        Button { isOpen = true } label: {
            ComposerControlLabel(
                text: name,
                quiet: effort.flatMap { effort in effort.choices.first { $0.id == effort.value }?.label }
            )
        }
        .accessibilityLabel(label)
        .accessibilityValue(name)
        .accessibilityIdentifier("model-picker")
        .sheet(isPresented: $isOpen) { sheet }
    }

    private var sheet: some View {
        NavigationStack {
            List {
                if let effort, query.isEmpty {
                    Picker(effort.label, selection: Binding(
                        get: { effort.value ?? "" },
                        set: { onEvent(.changed(node: effort.id, value: .choice($0))) }
                    )) {
                        ForEach(effort.choices) { Text($0.label).tag($0.id) }
                    }
                }
                ForEach(sections) { section in
                    let options = section.options.filter { query.isEmpty || $0.label.localizedCaseInsensitiveContains(query) }
                    if !options.isEmpty {
                        Section(section.heading) {
                            ForEach(options) { option in
                                Button {
                                    onEvent(.changed(node: node.id, value: .choice(option.id)))
                                } label: {
                                    HStack {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(option.label).foregroundStyle(.primary)
                                            if let detail = option.detail {
                                                Text(detail).font(.caption).foregroundStyle(.secondary)
                                            }
                                        }
                                        Spacer(minLength: 8)
                                        if option.id == chosen {
                                            Image(systemName: "checkmark").foregroundStyle(Theme.brand)
                                        }
                                    }
                                }
                                .accessibilityAddTraits(option.id == chosen ? .isSelected : [])
                            }
                        }
                    }
                }
            }
            .searchable(text: $query, prompt: search)
            .navigationTitle(label)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Done")) { isOpen = false }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}

/// The parts of a plugin's view that Noura draws and answers itself.
struct PluginHostNodeView: View {
    @Environment(AppModel.self) private var app
    let kind: PluginHostKindView

    @State private var capabilities: OrbCapabilitiesView?
    @State private var place: String?
    @State private var proposals: [ProposalView] = []

    var body: some View {
        Group {
            switch kind {
            case .waiting:
                VStack(alignment: .leading, spacing: 10) {
                    ForEach(app.waitingToolApprovals) { approval in
                        OrbToolApprovalCard(approval: approval) { decision in
                            Task { @MainActor in
                                do {
                                    try await app.answerToolApproval(
                                        runID: approval.runID, callID: approval.callID, decision: decision
                                    )
                                } catch {
                                    app.report(error.localizedDescription)
                                }
                            }
                        }
                        .padding(14)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(Theme.cardBackground))
                    }
                    ForEach(proposals) { proposal in
                        ProposalCard(proposal: proposal) { approved in
                            Task { @MainActor in
                                do {
                                    if approved {
                                        try await app.approveProposal(id: proposal.id)
                                    } else {
                                        try await app.discardProposal(id: proposal.id)
                                    }
                                } catch {
                                    app.report(error.localizedDescription)
                                }
                                proposals = await app.proposals()
                            }
                        }
                    }
                }
            case .orbCapabilities(let orbID):
                VStack(alignment: .leading, spacing: 4) {
                    LabeledContent(L10n.tr("Access")) { AccessMenu(orbID: orbID) }
                    if let capabilities, !capabilities.runsOn.isEmpty {
                        LabeledContent(L10n.tr("Runs on")) {
                            Picker(L10n.tr("Runs on"), selection: Binding(
                                get: { capabilities.runsOn.first(where: \.current)?.id ?? "" },
                                set: { id in
                                    Task {
                                        await app.chooseRunsOn(orbID: orbID, placeID: id)
                                        await reload()
                                    }
                                }
                            )) {
                                ForEach(capabilities.runsOn, id: \.id) { Text($0.name).tag($0.id) }
                            }
                            .labelsHidden()
                        }
                    }
                }
            case .runLocation:
                if let place {
                    Label(place, systemImage: "desktopcomputer")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            case .composerLocation:
                if let place = app.orbsHome?.composerPlace.name {
                    ComposerControlLabel(text: place, opens: false)
                }
            // The browser a run drives lives on the computer that runs it.
            case .browserPane:
                EmptyView()
            }
        }
        .task(id: app.refreshGeneration) { await reload() }
    }

    private func reload() async {
        switch kind {
        case .waiting: proposals = await app.proposals()
        case .orbCapabilities(let orbID): capabilities = await app.orbCapabilities(orbID: orbID) ?? capabilities
        case .runLocation(let runID): place = await app.runView(runID: runID)?.row.place?.name
        case .browserPane, .composerLocation: break
        }
    }
}

/// A change to the workspace that Chat proposes and you decide on.
struct ProposalCard: View {
    let proposal: ProposalView
    let answer: (Bool) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(proposal.path).font(.subheadline.weight(.semibold)).lineLimit(1)
            if !proposal.diff.isEmpty {
                ScrollView([.horizontal, .vertical], showsIndicators: false) {
                    Text(proposal.diff)
                        .font(.caption.monospaced())
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                }
                .frame(maxHeight: 140)
            }
            HStack(spacing: 8) {
                Button(L10n.tr("Approve")) { answer(true) }
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("proposal-approve-\(proposal.id)")
                Button(L10n.tr("Discard")) { answer(false) }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier("proposal-discard-\(proposal.id)")
            }
            .controlSize(.small)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(Theme.cardBackground))
        .accessibilityIdentifier("proposal-card-\(proposal.id)")
    }
}
