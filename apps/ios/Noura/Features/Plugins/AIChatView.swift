import SwiftUI

struct AIThreadsScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome

    @State private var openedThread: ChatThreadRoute?
    @State private var showingProviders = false

    private var needsProvider: Bool {
        app.orbsHome?.needsProvider ?? false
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
                                .disabled(needsProvider)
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
                            .modifier(PluginItemMenu(thread: .chat(thread.id)))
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
                .disabled(needsProvider)

                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .navigationDestination(item: $openedThread) { route in
            ChatThreadView(threadID: route.id)
        }
        .sheet(isPresented: $showingProviders) {
            AiProviderSheet()
        }
        .task {
            await app.refreshOrbs()
            await app.refreshContent()
        }
        .refreshable {
            await app.refreshOrbs()
            await app.refreshContent()
        }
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
        app.pendingChatThreadID = nil
        openedThread = ChatThreadRoute(id: id)
    }

    private func createThread() {
        openedThread = ChatThreadRoute(id: ChatThreadRoute.newChat)
    }
}

private struct ThreadRow: View {
    let thread: ChatThread
    let lastMessage: ChatMessage?

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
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
                    Text(Self.plain(lastMessage.text))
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

    /// The message without its Markdown marks.
    private static func plain(_ text: String) -> String {
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        return (try? AttributedString(markdown: text, options: options)).map { String($0.characters) } ?? text
    }
}

/// One chat, drawn by the Chat plugin as it is on the desktop.
struct ChatThreadView: View {
    let threadID: String
    @State private var title = L10n.tr("Chat")

    var body: some View {
        PluginThreadScreen(
            thread: .chat(threadID == ChatThreadRoute.newChat ? nil : threadID),
            title: $title
        )
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .hidesUniversalNewButton()
    }
}
