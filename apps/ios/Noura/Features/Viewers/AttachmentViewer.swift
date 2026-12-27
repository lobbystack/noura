import SwiftUI
import PDFKit
import UIKit

/// Opens image and PDF attachments from the file tree. PDFs render with
/// PDFKit; images support pinch-to-zoom. Password handling for protected PDFs
/// belongs with the kernel viewer bridge and never logs passwords.
struct AttachmentViewerScreen: View {
    let fileID: String

    @Environment(AppModel.self) private var app
    @State private var data: Data?
    @State private var isLoaded = false

    private var node: FileNode? {
        app.file(id: fileID)
    }

    var body: some View {
        Group {
            if let data, let node {
                switch node.kind {
                case .image:
                    if let image = UIImage(data: data) {
                        ZoomableImageView(image: image)
                            .ignoresSafeArea(edges: .bottom)
                    } else {
                        unavailable
                    }
                case .pdf:
                    PDFDocumentView(data: data)
                        .ignoresSafeArea(edges: .bottom)
                case .text:
                    if let text = String(data: data, encoding: .utf8) {
                        PlainTextView(text: text)
                            .ignoresSafeArea(edges: .bottom)
                    } else {
                        unavailable
                    }
                default:
                    unavailable
                }
            } else if isLoaded, fileURL != nil {
                unavailable
            } else if isLoaded {
                ContentUnavailableView(
                    L10n.tr("File not available"),
                    systemImage: "doc",
                    description: Text(L10n.tr("It may have been removed from this workspace."))
                )
            } else {
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .navigationTitle(node?.title ?? L10n.tr("File"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .toolbar {
            if let fileURL {
                ToolbarItem(placement: .topBarTrailing) { ShareLink(item: fileURL) }
            }
        }
        .hidesUniversalNewButton()
        .task(id: fileID) {
            data = await app.fileData(id: fileID)
            isLoaded = true
        }
    }

    /// The file on this device, for other apps.
    private var fileURL: URL? {
        guard let node, let root = app.store.activeWorkspaceRootPath else { return nil }
        let url = URL(fileURLWithPath: root, isDirectory: true).appendingPathComponent(node.id)
        return FileManager.default.fileExists(atPath: url.path) ? url : nil
    }

    private var unavailable: some View {
        ContentUnavailableView {
            Label(L10n.tr("Noura can't show this file"), systemImage: "doc")
        } actions: {
            if let fileURL {
                ShareLink(item: fileURL) { Text(L10n.tr("Open in another app")) }
                    .buttonStyle(.borderedProminent)
            }
        }
    }
}

/// A text file, to read and copy from.
private struct PlainTextView: UIViewRepresentable {
    let text: String

    func makeUIView(context: Context) -> UITextView {
        let view = UITextView()
        view.isEditable = false
        view.alwaysBounceVertical = true
        view.backgroundColor = .systemBackground
        view.textContainerInset = UIEdgeInsets(top: 16, left: 12, bottom: 32, right: 12)
        view.font = UIFontMetrics(forTextStyle: .callout)
            .scaledFont(for: .monospacedSystemFont(ofSize: 15, weight: .regular))
        view.adjustsFontForContentSizeCategory = true
        view.text = text
        return view
    }

    func updateUIView(_ view: UITextView, context: Context) {
        if view.text != text { view.text = text }
    }
}

private struct ZoomableImageView: UIViewRepresentable {
    let image: UIImage

    func makeUIView(context: Context) -> ZoomingImageView {
        ZoomingImageView(image: image)
    }

    func updateUIView(_ uiView: ZoomingImageView, context: Context) {
        uiView.setImage(image)
    }
}

final class ZoomingImageView: UIScrollView, UIScrollViewDelegate {
    private let imageView = UIImageView()

    init(image: UIImage) {
        super.init(frame: .zero)
        delegate = self
        minimumZoomScale = 1
        maximumZoomScale = 4
        showsHorizontalScrollIndicator = false
        showsVerticalScrollIndicator = false
        backgroundColor = .systemBackground
        imageView.contentMode = .scaleAspectFit
        imageView.image = image
        addSubview(imageView)
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    func setImage(_ image: UIImage) {
        imageView.image = image
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if zoomScale == 1 {
            imageView.frame = bounds
            contentSize = bounds.size
        }
    }

    func viewForZooming(in scrollView: UIScrollView) -> UIView? {
        imageView
    }

    func scrollViewDidZoom(_ scrollView: UIScrollView) {
        let offsetX = max((bounds.width - contentSize.width) * 0.5, 0)
        let offsetY = max((bounds.height - contentSize.height) * 0.5, 0)
        imageView.center = CGPoint(
            x: contentSize.width * 0.5 + offsetX,
            y: contentSize.height * 0.5 + offsetY
        )
    }
}

private struct PDFDocumentView: UIViewRepresentable {
    let data: Data

    func makeUIView(context: Context) -> PDFView {
        let view = PDFView()
        view.autoScales = true
        view.displayMode = .singlePageContinuous
        view.displayDirection = .vertical
        view.backgroundColor = .systemBackground
        view.document = PDFDocument(data: data)
        return view
    }

    func updateUIView(_ uiView: PDFView, context: Context) {
        if uiView.document == nil {
            uiView.document = PDFDocument(data: data)
        }
    }
}
