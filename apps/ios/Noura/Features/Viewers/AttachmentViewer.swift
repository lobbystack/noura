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
                default:
                    unavailable
                }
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
        .hidesUniversalNewButton()
        .task(id: fileID) {
            data = await app.fileData(id: fileID)
            isLoaded = true
        }
    }

    private var unavailable: some View {
        ContentUnavailableView(
            L10n.tr("Can't open this file"),
            systemImage: "doc",
            description: Text(L10n.tr("This format isn't supported here."))
        )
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
