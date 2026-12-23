import SwiftUI
import UIKit
import UniformTypeIdentifiers

@objc(ShareViewController)
final class ShareViewController: UIViewController {
    private var hostingController: UIHostingController<ShareCaptureView>?

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemGroupedBackground

        let loader = ShareItemLoader()
        let rootView = ShareCaptureView(
            loader: loader,
            onCancel: { [weak self] in
                self?.cancelShare()
            },
            onSave: { [weak self] input in
                try self?.saveCapture(input)
                self?.finishShare()
            }
        )

        let host = UIHostingController(rootView: rootView)
        addChild(host)
        host.view.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.topAnchor.constraint(equalTo: view.topAnchor),
            host.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            host.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            host.view.trailingAnchor.constraint(equalTo: view.trailingAnchor)
        ])
        host.didMove(toParent: self)
        hostingController = host

        let items = extensionContext?.inputItems.compactMap { $0 as? NSExtensionItem } ?? []
        Task {
            await loader.load(items: items)
        }
    }

    private func saveCapture(_ input: QuickCaptureInput) throws {
        guard let inboxURL = NouraAppGroup.sharedInboxDirectoryURL() else {
            throw QuickCaptureError.appGroupUnavailable
        }
        try QuickCaptureWriter.writeCapture(
            input,
            toInboxDirectory: inboxURL,
            coordinateWithFileCoordinator: true
        )
    }

    private func finishShare() {
        extensionContext?.completeRequest(returningItems: nil)
    }

    private func cancelShare() {
        let error = NSError(domain: NSCocoaErrorDomain, code: NSUserCancelledError)
        extensionContext?.cancelRequest(withError: error)
    }
}

@MainActor
private final class ShareItemLoader: ObservableObject {
    @Published var title: String = ""
    @Published var bodyText: String = ""
    @Published var sharedURL: URL?
    @Published var attachments: [QuickCaptureAttachment] = []
    /// How many shared items this extension couldn't read.
    @Published var unreadable = 0
    @Published var isLoading = true

    func load(items: [NSExtensionItem]) async {
        defer { isLoading = false }

        var collectedText: [String] = []
        var collectedURL: URL?
        var collectedTitle: String?
        var collectedAttachments: [QuickCaptureAttachment] = []
        var skipped = 0

        for item in items {
            if let attrTitle = item.attributedTitle?.string.trimmingCharacters(in: .whitespacesAndNewlines),
               !attrTitle.isEmpty,
               collectedTitle == nil {
                collectedTitle = attrTitle
            }
            if let attrContent = item.attributedContentText?.string.trimmingCharacters(in: .whitespacesAndNewlines),
               !attrContent.isEmpty {
                collectedText.append(attrContent)
            }

            let providers = item.attachments ?? []
            for provider in providers {
                var handled = false
                let found = collectedText.count + collectedAttachments.count
                defer {
                    if !handled, collectedText.count + collectedAttachments.count == found {
                        skipped += 1
                    }
                }
                if provider.hasItemConformingToTypeIdentifier(UTType.propertyList.identifier),
                   let jsResult = await loadPropertyList(from: provider),
                   let results = jsResult[NSExtensionJavaScriptPreprocessingResultsKey] as? [String: Any] {
                    handled = true
                    if let pageTitle = results["title"] as? String, !pageTitle.isEmpty, collectedTitle == nil {
                        collectedTitle = pageTitle
                    }
                    if let pageURLString = results["URL"] as? String,
                       let pageURL = URL(string: pageURLString),
                       collectedURL == nil {
                        collectedURL = pageURL
                    }
                    if let selection = results["selection"] as? String,
                       !selection.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        collectedText.append(selection)
                    }
                    continue
                }

                if provider.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
                    if let loadedURL = await loadURL(from: provider) {
                        if loadedURL.isFileURL {
                            if let attachment = loadAttachment(fromFileURL: loadedURL, suggestedName: provider.suggestedName) {
                                collectedAttachments.append(attachment)
                            }
                        } else {
                            handled = true
                            if collectedURL == nil {
                                collectedURL = loadedURL
                            } else if collectedURL != loadedURL {
                                collectedText.append(loadedURL.absoluteString)
                            }
                        }
                        continue
                    }
                }

                if provider.hasItemConformingToTypeIdentifier(UTType.image.identifier) {
                    if let attachment = await loadImageAttachment(from: provider) {
                        collectedAttachments.append(attachment)
                        continue
                    }
                }

                if provider.hasItemConformingToTypeIdentifier(UTType.pdf.identifier) {
                    if let attachment = await loadDataAttachment(
                        from: provider,
                        typeIdentifier: UTType.pdf.identifier,
                        defaultExtension: "pdf",
                        isImage: false
                    ) {
                        collectedAttachments.append(attachment)
                        continue
                    }
                }

                if provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
                    if let text = await loadText(from: provider) {
                        handled = true
                        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
                        if !trimmed.isEmpty {
                            if collectedURL == nil,
                               let parsed = URL(string: trimmed),
                               let scheme = parsed.scheme?.lowercased(),
                               scheme == "http" || scheme == "https" {
                                collectedURL = parsed
                            } else {
                                collectedText.append(trimmed)
                            }
                        }
                        continue
                    }
                }

                if provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier),
                   let fileURL = await loadFileURL(from: provider),
                   let attachment = loadAttachment(fromFileURL: fileURL, suggestedName: provider.suggestedName) {
                    collectedAttachments.append(attachment)
                    continue
                }

                if provider.hasItemConformingToTypeIdentifier(UTType.data.identifier),
                   let attachment = await loadDataAttachment(
                    from: provider,
                    typeIdentifier: UTType.data.identifier,
                    defaultExtension: "bin",
                    isImage: false
                   ) {
                    collectedAttachments.append(attachment)
                }
            }
        }

        if let collectedTitle {
            title = collectedTitle
        } else if let host = collectedURL?.host, !host.isEmpty {
            title = L10n.format("Link from %@", host)
        } else if let firstAttachment = collectedAttachments.first {
            title = (firstAttachment.filename as NSString).deletingPathExtension
        }

        sharedURL = collectedURL
        bodyText = deduplicatedText(collectedText).joined(separator: "\n\n")
        attachments = collectedAttachments
        unreadable = skipped
    }

    private func deduplicatedText(_ lines: [String]) -> [String] {
        var seen = Set<String>()
        var result: [String] = []
        for line in lines where !line.isEmpty {
            if seen.insert(line).inserted {
                result.append(line)
            }
        }
        return result
    }

    private func loadPropertyList(from provider: NSItemProvider) async -> [String: Any]? {
        await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: UTType.propertyList.identifier, options: nil) { item, _ in
                continuation.resume(returning: item as? [String: Any])
            }
        }
    }

    private func loadURL(from provider: NSItemProvider) async -> URL? {
        await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: UTType.url.identifier, options: nil) { item, _ in
                if let url = item as? URL {
                    continuation.resume(returning: url)
                } else if let string = item as? String {
                    continuation.resume(returning: URL(string: string))
                } else if let data = item as? Data, let string = String(data: data, encoding: .utf8) {
                    continuation.resume(returning: URL(string: string.trimmingCharacters(in: .whitespacesAndNewlines)))
                } else {
                    continuation.resume(returning: nil)
                }
            }
        }
    }

    private func loadFileURL(from provider: NSItemProvider) async -> URL? {
        await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: UTType.fileURL.identifier, options: nil) { item, _ in
                continuation.resume(returning: item as? URL)
            }
        }
    }

    private func loadText(from provider: NSItemProvider) async -> String? {
        await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: UTType.plainText.identifier, options: nil) { item, _ in
                if let string = item as? String {
                    continuation.resume(returning: string)
                } else if let attributed = item as? NSAttributedString {
                    continuation.resume(returning: attributed.string)
                } else if let data = item as? Data {
                    continuation.resume(returning: String(data: data, encoding: .utf8))
                } else {
                    continuation.resume(returning: nil)
                }
            }
        }
    }

    private func loadImageAttachment(from provider: NSItemProvider) async -> QuickCaptureAttachment? {
        await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: UTType.image.identifier, options: nil) { item, _ in
                let suggested = provider.suggestedName
                if let url = item as? URL,
                   let data = try? Data(contentsOf: url) {
                    let filename = url.lastPathComponent.isEmpty ? (suggested ?? "image.png") : url.lastPathComponent
                    continuation.resume(returning: QuickCaptureAttachment(filename: filename, data: data, isImage: true))
                } else if let image = item as? UIImage,
                          let data = image.pngData() ?? image.jpegData(compressionQuality: 0.9) {
                    let base = suggested?.isEmpty == false ? suggested! : "image"
                    let filename = (base as NSString).pathExtension.isEmpty ? "\(base).png" : base
                    continuation.resume(returning: QuickCaptureAttachment(filename: filename, data: data, isImage: true))
                } else if let data = item as? Data {
                    let base = suggested?.isEmpty == false ? suggested! : "image"
                    let filename = (base as NSString).pathExtension.isEmpty ? "\(base).png" : base
                    continuation.resume(returning: QuickCaptureAttachment(filename: filename, data: data, isImage: true))
                } else {
                    continuation.resume(returning: nil)
                }
            }
        }
    }

    private func loadDataAttachment(
        from provider: NSItemProvider,
        typeIdentifier: String,
        defaultExtension: String,
        isImage: Bool
    ) async -> QuickCaptureAttachment? {
        await withCheckedContinuation { continuation in
            provider.loadItem(forTypeIdentifier: typeIdentifier, options: nil) { item, _ in
                let suggested = provider.suggestedName
                if let url = item as? URL,
                   let data = try? Data(contentsOf: url) {
                    let filename = url.lastPathComponent.isEmpty
                        ? "\(suggested ?? "attachment").\(defaultExtension)"
                        : url.lastPathComponent
                    continuation.resume(returning: QuickCaptureAttachment(filename: filename, data: data, isImage: isImage))
                } else if let data = item as? Data {
                    let base = suggested?.isEmpty == false ? suggested! : "attachment"
                    let filename = (base as NSString).pathExtension.isEmpty ? "\(base).\(defaultExtension)" : base
                    continuation.resume(returning: QuickCaptureAttachment(filename: filename, data: data, isImage: isImage))
                } else {
                    continuation.resume(returning: nil)
                }
            }
        }
    }

    private func loadAttachment(fromFileURL url: URL, suggestedName: String?) -> QuickCaptureAttachment? {
        let accessed = url.startAccessingSecurityScopedResource()
        defer {
            if accessed {
                url.stopAccessingSecurityScopedResource()
            }
        }
        guard let data = try? Data(contentsOf: url) else { return nil }
        let filename = url.lastPathComponent.isEmpty ? (suggestedName ?? "attachment") : url.lastPathComponent
        let ext = (filename as NSString).pathExtension.lowercased()
        let isImage = ["png", "jpg", "jpeg", "heic", "gif", "webp", "tif", "tiff"].contains(ext)
        return QuickCaptureAttachment(filename: filename, data: data, isImage: isImage)
    }
}

private struct ShareCaptureView: View {
    @ObservedObject var loader: ShareItemLoader
    let onCancel: () -> Void
    let onSave: (QuickCaptureInput) throws -> Void

    @State private var errorMessage: String?
    @State private var isSaving = false

    private var canSave: Bool {
        !loader.isLoading && !isSaving && (
            !loader.title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || !loader.bodyText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || loader.sharedURL != nil
            || !loader.attachments.isEmpty
        )
    }

    var body: some View {
        NavigationStack {
            Form {
                if loader.isLoading {
                    Section {
                        HStack(spacing: 12) {
                            ProgressView()
                            Text(L10n.tr("Loading"))
                                .foregroundStyle(.secondary)
                        }
                    }
                } else {
                    Section {
                        TextField(L10n.tr("Title"), text: $loader.title)
                        if let url = loader.sharedURL {
                            Label(url.absoluteString, systemImage: "link")
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                                .lineLimit(2)
                        }
                    }

                    Section {
                        TextEditor(text: $loader.bodyText)
                            .frame(minHeight: 140)
                    }

                    if !loader.attachments.isEmpty {
                        Section(L10n.tr("Attachments")) {
                            ForEach(Array(loader.attachments.enumerated()), id: \.offset) { _, attachment in
                                Label(
                                    attachment.filename,
                                    systemImage: attachment.isImage ? "photo" : "doc"
                                )
                                .font(.subheadline)
                            }
                        }
                    }
                }
            }
            .safeAreaInset(edge: .bottom) {
                if loader.unreadable > 0 {
                    Label(
                        loader.unreadable == 1
                            ? L10n.tr("1 item couldn't be read")
                            : L10n.format("%d items couldn't be read", loader.unreadable),
                        systemImage: "exclamationmark.triangle"
                    )
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .padding(.bottom, 12)
                }
            }
            .navigationTitle(L10n.tr("Save to Noura"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel"), action: onCancel)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Save")) {
                        save()
                    }
                    .disabled(!canSave)
                }
            }
            .alert(L10n.tr("Couldn't save"), isPresented: Binding(
                get: { errorMessage != nil },
                set: { if !$0 { errorMessage = nil } }
            )) {
                Button(L10n.tr("OK"), role: .cancel) {}
            } message: {
                Text(errorMessage ?? "")
            }
        }
    }

    private func save() {
        isSaving = true
        defer { isSaving = false }
        let input = QuickCaptureInput(
            title: loader.title,
            text: loader.bodyText,
            url: loader.sharedURL,
            source: "share-extension",
            attachments: loader.attachments
        )
        do {
            try onSave(input)
        } catch {
            errorMessage = error.localizedDescription
        }
    }
}
