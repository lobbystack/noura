import SwiftUI
import UIKit
import QuartzCore

/// Registration point for the embedded editor-egui host.
///
/// The mobile-ffi bridge (or an editor-egui spike linked into the app) calls
/// `register(factory:)` once at launch after it has created its editor engine.
/// Until then `isAvailable` is false and `EditorHostView` uses the native
/// Markdown editor.
@MainActor
final class EditorHostRegistry {
    static let shared = EditorHostRegistry()

    private var factory: ((_ noteID: String, _ text: Binding<String>) -> AnyView)?

    var isAvailable: Bool { factory != nil }

    func register(factory: @escaping (_ noteID: String, _ text: Binding<String>) -> AnyView) {
        self.factory = factory
    }

    func makeHost(noteID: String, text: Binding<String>) -> AnyView? {
        factory?(noteID, text)
    }
}

/// The engine side of the editor-egui host. A Swift adapter around the Rust
/// C ABI implements this protocol and wraps it in `RustEditorHostView`.
@MainActor
protocol EditorEnguiEngine: AnyObject {
    /// Creates the Rust editor state for a note and binds wgpu to `layer`
    /// through `wgpu::SurfaceTargetUnsafe::CoreAnimationLayer`.
    func attach(to layer: CAMetalLayer, size: CGSize, scale: CGFloat, noteID: String, initialText: String)
    /// Runs one frame: `ctx.run_ui(...)` -> `renderer.update_buffers(...)` -> `renderer.render(...)`.
    func frame()
    func resize(to size: CGSize, scale: CGFloat)
    /// Called when SwiftUI changes the bound text from outside typing.
    func updateText(_ text: String)
    /// Returns the note text after Rust applied local edits.
    func currentText() -> String
    func detach()
}

/// A `CAMetalLayer`-backed `UIView` driven by `CADisplayLink`, matching the
/// editor-egui surface contract in the mobile spec §4.5. Keeping drawable
/// pacing on the display link avoids `MTKView` drawable contention.
final class EditorMetalSurfaceView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }

    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    /// Runs on every display frame while the view is in a window.
    var onFrame: ((CADisplayLink) -> Void)?

    private var displayLink: CADisplayLink?

    override init(frame: CGRect) {
        super.init(frame: frame)
        configure()
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
        configure()
    }

    private func configure() {
        isOpaque = true
        backgroundColor = .clear
        metalLayer.framebufferOnly = true
        metalLayer.contentsGravity = .resizeAspect
        updateDrawableSize()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil {
            stopDisplayLink()
        } else {
            startDisplayLink()
            updateDrawableSize()
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        updateDrawableSize()
    }

    func updateDrawableSize() {
        let scale = window?.screen.scale ?? traitCollection.displayScale
        let size = bounds.size
        guard size.width > 0, size.height > 0, scale > 0 else { return }
        metalLayer.contentsScale = scale
        metalLayer.drawableSize = CGSize(width: size.width * scale, height: size.height * scale)
    }

    private func startDisplayLink() {
        guard displayLink == nil else { return }
        let link = CADisplayLink(target: self, selector: #selector(step(_:)))
        link.add(to: .main, forMode: .common)
        displayLink = link
    }

    private func stopDisplayLink() {
        displayLink?.invalidate()
        displayLink = nil
    }

    @objc private func step(_ link: CADisplayLink) {
        onFrame?(link)
    }
}

/// Hosts an `EditorEnguiEngine` in SwiftUI. The Rust side owns text layout,
/// selection drawing, and touch handling; UIKit's `UITextInput` receives
/// keyboard, IME, and hardware-key events through the bridge described in the
/// README next to this file.
struct RustEditorHostView: UIViewRepresentable {
    let noteID: String
    @Binding var text: String
    let engine: EditorEnguiEngine

    func makeCoordinator() -> Coordinator {
        let coordinator = Coordinator()
        coordinator.engine = engine
        return coordinator
    }

    func makeUIView(context: Context) -> EditorMetalSurfaceView {
        let view = EditorMetalSurfaceView()
        let engine = self.engine
        view.onFrame = { _ in
            engine.frame()
        }
        return view
    }

    func updateUIView(_ uiView: EditorMetalSurfaceView, context: Context) {
        context.coordinator.parent = self
        let scale = uiView.window?.screen.scale ?? uiView.traitCollection.displayScale
        guard uiView.bounds.width > 0, uiView.bounds.height > 0 else { return }
        if !context.coordinator.attached {
            uiView.updateDrawableSize()
            engine.attach(
                to: uiView.metalLayer,
                size: uiView.bounds.size,
                scale: scale,
                noteID: noteID,
                initialText: text
            )
            context.coordinator.attached = true
            context.coordinator.lastSize = uiView.bounds.size
        } else if context.coordinator.lastSize != uiView.bounds.size {
            engine.resize(to: uiView.bounds.size, scale: scale)
            context.coordinator.lastSize = uiView.bounds.size
        }
    }

    static func dismantleUIView(_ uiView: EditorMetalSurfaceView, coordinator: Coordinator) {
        uiView.onFrame = nil
        if coordinator.attached {
            coordinator.engine?.detach()
            coordinator.attached = false
        }
    }

    final class Coordinator {
        var parent: RustEditorHostView?
        var engine: EditorEnguiEngine?
        var attached = false
        var lastSize: CGSize = .zero
    }
}
