import SwiftUI

struct AIThreadsScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome

    @State private var openedThread: ChatThread?
    @State private var isCreating = false
    @State private var showingProviders = false
    @State private var errorMessage: String?

    private var needsProvider: Bool {
        !app.store.isDemo && (app.orbsHome?.needsProvider ?? false)
    }

    var body: some View {
        Group {
            if app.threads.isEmpty {
                List {
                    if needsProvider {
                        Section {
                            providerCard
                        }
                    }
                    Section {
                        ContentUnavailableView {
                            Label(L10n.tr("No chats yet"), systemImage: "bubble.left")
                        } description: {
                            Text(L10n.tr("Ask about your notes, tasks, or schedule."))
                        } actions: {
                            Button(L10n.tr("New chat")) { createThread() }
                                .buttonStyle(.borderedProminent)
                                .disabled(isCreating || needsProvider)
                        }
                        .listRowBackground(Color.clear)
                    }
                }
                .listStyle(.insetGrouped)
            } else {
                List {
                    if needsProvider {
                        Section {
                            providerCard
                        }
                    }
                    Section {
                        ForEach(app.threads) { thread in
                            NavigationLink(value: ChatThreadRoute(id: thread.id)) {
                                ThreadRow(thread: thread, lastMessage: app.messagesByThread[thread.id]?.last)
                            }
                        }
                    }
                }
                .listStyle(.insetGrouped)
                .animation(.default, value: app.threads)
            }
        }
        .background(Theme.groupedBackground)
        .navigationTitle(L10n.tr("Chat"))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    createThread()
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel(L10n.tr("New chat"))
                .accessibilityIdentifier("chat-new-button")
                .disabled(isCreating || needsProvider)

                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .navigationDestination(item: $openedThread) { thread in
            ChatThreadView(threadID: thread.id)
        }
        .sheet(isPresented: $showingProviders) {
            AiProviderSheet()
        }
        .task {
            if !app.store.isDemo {
                await app.refreshOrbs()
            }
            await app.refreshContent()
        }
        .refreshable {
            if !app.store.isDemo {
                await app.refreshOrbs()
            }
            await app.refreshContent()
        }
        .errorAlert($errorMessage)
        .onAppear { consumePendingThread() }
        .onChange(of: app.pendingChatThreadID) { _, _ in consumePendingThread() }
    }

    private var providerCard: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(L10n.tr("Choose a model"))
                .font(.headline)
            Text(L10n.tr("Connect an AI provider to start chatting."))
                .font(.subheadline)
                .foregroundStyle(.secondary)
            Button {
                showingProviders = true
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: "key")
                    Text(L10n.tr("Choose a provider"))
                }
            }
            .buttonStyle(.borderedProminent)
            .padding(.top, 4)
        }
        .padding(.vertical, 4)
    }

    private func consumePendingThread() {
        guard let id = app.pendingChatThreadID else { return }
        if let thread = app.threads.first(where: { $0.id == id }) {
            app.pendingChatThreadID = nil
            openedThread = thread
        } else {
            Task { @MainActor in
                await app.refreshContent()
                if let thread = app.threads.first(where: { $0.id == id }) {
                    app.pendingChatThreadID = nil
                    openedThread = thread
                }
            }
        }
    }

    private func createThread() {
        guard !isCreating else { return }
        isCreating = true
        Task {
            defer { isCreating = false }
            do {
                let thread = try await app.createThread(title: "New chat")
                openedThread = thread
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

private struct ThreadRow: View {
    let thread: ChatThread
    let lastMessage: ChatMessage?

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            PluginIconTile(symbol: "bubble.left", tint: Theme.tint(named: "lavender"), size: 32)
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(thread.title)
                        .font(.body.weight(.medium))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                    Spacer(minLength: 8)
                    Text(DateText.relative(thread.updatedAt))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if let lastMessage {
                    Text(lastMessage.text)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                } else {
                    Text(L10n.tr("No messages yet"))
                        .font(.subheadline)
                        .foregroundStyle(.tertiary)
                }
            }
        }
        .padding(.vertical, 3)
    }
}

struct ChatThreadView: View {
    let threadID: String

    @Environment(AppModel.self) private var app
    @State private var draft = ""
    @State private var sendingText: String?
    @State private var proposals: [ProposalView] = []
    @State private var errorMessage: String?
    @FocusState private var isComposerFocused: Bool

    private var thread: ChatThread? {
        app.threads.first { $0.id == threadID }
    }

    private var messages: [ChatMessage] {
        app.messagesByThread[threadID] ?? []
    }

    private var canSend: Bool {
        sendingText == nil && !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    var body: some View {
        VStack(spacing: 0) {
            messagesView
            composerBar
        }
        .background(Theme.groupedBackground)
        .navigationTitle(thread?.title ?? "Chat")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .hidesUniversalNewButton()
        .task(id: threadID) {
            while !Task.isCancelled {
                let latest = await app.store.messages(threadID: threadID)
                if latest != app.messagesByThread[threadID] {
                    app.messagesByThread[threadID] = latest
                }
                let latestProposals = await app.proposals().filter { $0.chatID == threadID }
                if latestProposals != proposals {
                    proposals = latestProposals
                }
                let delay: UInt64 = sendingText != nil ? 400_000_000 : 1_200_000_000
                try? await Task.sleep(nanoseconds: delay)
            }
        }
        .errorAlert($errorMessage)
    }

    private var messagesView: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    if messages.isEmpty, sendingText == nil, proposals.isEmpty {
                        chatHint
                    }
                    ForEach(messages) { message in
                        MessageBubble(message: message)
                    }
                    ForEach(proposals) { proposal in
                        ProposalCard(
                            proposal: proposal,
                            onApprove: {
                                Task { @MainActor in
                                    do {
                                        try await app.approveProposal(id: proposal.id)
                                        proposals.removeAll { $0.id == proposal.id }
                                    } catch {
                                        errorMessage = error.localizedDescription
                                    }
                                }
                            },
                            onDiscard: {
                                Task { @MainActor in
                                    do {
                                        try await app.discardProposal(id: proposal.id)
                                        proposals.removeAll { $0.id == proposal.id }
                                    } catch {
                                        errorMessage = error.localizedDescription
                                    }
                                }
                            }
                        )
                    }
                    if let sendingText {
                        MessageBubble(message: ChatMessage(id: "pending-user", role: .user, text: sendingText, createdAt: Date()))
                        ReplyPendingBubble()
                    }
                    Color.clear
                        .frame(height: 1)
                        .id("bottom")
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 14)
            }
            .scrollDismissesKeyboard(.interactively)
            .onAppear {
                proxy.scrollTo("bottom", anchor: .bottom)
            }
            .onChange(of: messages.count) { _, _ in
                scrollToBottom(proxy)
            }
            .onChange(of: sendingText) { _, _ in
                scrollToBottom(proxy)
            }
        }
    }

    private var chatHint: some View {
        VStack(spacing: 8) {
            PluginIconTile(symbol: "bubble.left", tint: Theme.tint(named: "lavender"), size: 44)
            Text(L10n.tr("Ask about your day"))
                .font(.headline)
            Text(L10n.tr("Tasks, events, and notes are in reach."))
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 48)
    }

    private var composerBar: some View {
        VStack(spacing: 4) {
            HStack(alignment: .bottom, spacing: 8) {
                TextField(L10n.tr("Message"), text: $draft, axis: .vertical)
                    .lineLimit(1...5)
                    .focused($isComposerFocused)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background(
                        RoundedRectangle(cornerRadius: 20, style: .continuous)
                            .fill(Theme.cardBackground)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 20, style: .continuous)
                            .stroke(Theme.cardStroke, lineWidth: 1)
                    )
                Button {
                    send()
                } label: {
                    Image(systemName: "arrow.up.circle.fill")
                        .font(.system(size: 32, weight: .regular))
                        .foregroundStyle(canSend ? Theme.brand : Color.secondary.opacity(0.4))
                }
                .accessibilityLabel(L10n.tr("Send message"))
                .disabled(!canSend)
            }
            .padding(.horizontal, 12)
            .padding(.top, 8)
            if app.store.isDemo {
                Text(L10n.tr("Demo replies stay on this device."))
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
                    .padding(.bottom, 4)
            }
        }
        .background(.bar)
    }

    private func scrollToBottom(_ proxy: ScrollViewProxy) {
        withAnimation(.easeOut(duration: 0.2)) {
            proxy.scrollTo("bottom", anchor: .bottom)
        }
    }

    private func send() {
        let trimmed = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, sendingText == nil else { return }
        draft = ""
        sendingText = trimmed
        Task {
            do {
                _ = try await app.sendMessage(threadID: threadID, text: trimmed)
                sendingText = nil
            } catch {
                sendingText = nil
                errorMessage = error.localizedDescription
            }
        }
    }
}

private struct ProposalCard: View {
    let proposal: ProposalView
    let onApprove: () -> Void
    let onDiscard: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(proposal.path)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.primary)
                .lineLimit(1)
            if !proposal.diff.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    Text(proposal.diff)
                        .font(.caption.monospaced())
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                }
                .frame(maxHeight: 140)
            }
            HStack(spacing: 8) {
                Button(L10n.tr("Approve"), action: onApprove)
                    .buttonStyle(.borderedProminent)
                    .controlSize(.small)
                    .accessibilityIdentifier("proposal-approve-\(proposal.id)")
                Button(L10n.tr("Discard"), role: .destructive, action: onDiscard)
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .accessibilityIdentifier("proposal-discard-\(proposal.id)")
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .fill(Theme.cardBackground)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(Theme.cardStroke, lineWidth: 1)
        )
        .accessibilityIdentifier("proposal-card-\(proposal.id)")
    }
}

private struct MessageBubble: View {
    let message: ChatMessage

    private var isUser: Bool { message.role == .user }

    var body: some View {
        HStack(alignment: .bottom, spacing: 8) {
            if isUser { Spacer(minLength: 44) }
            VStack(alignment: isUser ? .trailing : .leading, spacing: 4) {
                if !isUser {
                    Text("Noura")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(Theme.tint(named: "lavender"))
                }
                Text(message.text)
                    .font(.body)
                    .foregroundStyle(isUser ? Color.white : Color.primary)
                    .textSelection(.enabled)
                    .padding(.horizontal, 13)
                    .padding(.vertical, 9)
                    .background(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .fill(isUser ? Theme.brand : Theme.cardBackground)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .stroke(isUser ? Color.clear : Theme.cardStroke, lineWidth: 1)
                    )
                Text(DateText.time(message.createdAt))
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
            }
            if !isUser { Spacer(minLength: 44) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(isUser ? "You" : "Noura"): \(message.text)")
    }
}

private struct ReplyPendingBubble: View {
    var body: some View {
        HStack(spacing: 8) {
            ProgressView()
                .controlSize(.small)
            Text(L10n.tr("Replying…"))
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 13)
        .padding(.vertical, 10)
        .background(
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .fill(Theme.cardBackground)
        )
        .accessibilityElement(children: .combine)
        .accessibilityLabel(L10n.tr("Noura is replying"))
    }
}
