#if MOBILE_FFI_ENABLED
import Metal
import QuartzCore
import SwiftUI
import UIKit

/// Registers the `editor-egui` Metal host once at runtime when Metal is available.
@MainActor
enum MetalEditorHostBootstrap {
    private static var registered = false

    static func registerIfAvailable() {
        guard !registered else { return }
        if ProcessInfo.processInfo.environment["NOURA_DISABLE_METAL_EDITOR"] == "1" {
            return
        }
        // Check that Metal is available before switching away from MarkdownTextView.
        guard MTLCreateSystemDefaultDevice() != nil else {
            return
        }
        registered = true
        EditorHostRegistry.shared.register { noteID, text, controller, onUnavailable in
            AnyView(
                RustEditorHostView(
                    noteID: noteID,
                    text: text,
                    engine: MetalEditorEngine(
                        noteID: noteID,
                        initialText: text.wrappedValue,
                        darkMode: UITraitCollection.current.userInterfaceStyle == .dark
                    ),
                    controller: controller,
                    onUnavailable: onUnavailable
                )
            )
        }
    }
}

/// Swift adapter bridging `MobileEditorSurface` (UniFFI) to `EditorTextInputBridge`.
@MainActor
final class MetalEditorEngine: EditorTextInputBridge {
    private let surface: MobileEditorSurface
    private var attachedLayer: CAMetalLayer?
    private(set) var metalAttached = false

    init(noteID: String, initialText: String, ext: String = "md", readonly: Bool = false, darkMode: Bool) {
        self.surface = MobileEditorSurface(
            config: EditorSurfaceConfig(
                noteId: noteID,
                initialText: initialText,
                ext: ext,
                readonly: readonly,
                darkMode: darkMode
            )
        )
    }

    deinit {
        surface.detach()
    }

    func attach(to layer: CAMetalLayer, size: CGSize, scale: CGFloat, noteID: String, initialText: String) {
        _ = noteID
        _ = surface.setText(text: initialText)
        let ptr = UInt64(UInt(bitPattern: Unmanaged.passUnretained(layer).toOpaque()))
        do {
            let ok = try surface.attachMetalLayer(
                metalLayerPtr: ptr,
                widthPt: Float(size.width),
                heightPt: Float(size.height),
                scale: Float(scale)
            )
            if ok {
                attachedLayer = layer
                metalAttached = true
            } else {
                attachedLayer = nil
                metalAttached = false
            }
        } catch {
            attachedLayer = nil
            metalAttached = false
        }
    }

    func frame() {
        _ = surface.renderFrame()
    }

    func frameWithSummary() -> MetalFrameSummary {
        let res = surface.renderFrame()
        return MetalFrameSummary(
            rendered: res.rendered,
            textUpdated: res.textUpdated,
            selectionUpdated: res.selectionUpdated,
            scrollUpdated: res.scrollUpdated,
            needsRepaint: res.needsRepaint,
            openedLinks: res.openedLinks.map(\.url)
        )
    }

    func resize(to size: CGSize, scale: CGFloat) {
        surface.resize(widthPt: Float(size.width), heightPt: Float(size.height), scale: Float(scale))
    }

    func updateText(_ text: String) {
        _ = surface.setText(text: text)
    }

    func currentText() -> String {
        surface.text()
    }

    func setLinks(_ links: any NoteLinkLookup) {
        if let links = links as? MobileNoteLinks { surface.setLinks(links: links) }
    }

    func detach() {
        surface.detach()
        metalAttached = false
        attachedLayer = nil
    }

    // MARK: - Bridge methods

    var utf16Length: Int {
        Int(surface.utf16Length())
    }

    var selectedRangeUTF16: NSRange {
        let sel = surface.selectedRangeUtf16()
        let lo = Int(min(sel.anchor, sel.caret))
        let hi = Int(max(sel.anchor, sel.caret))
        return NSRange(location: lo, length: hi - lo)
    }

    var selectionAnchorUTF16: Int {
        Int(surface.selectedRangeUtf16().anchor)
    }

    var selectionCaretUTF16: Int {
        Int(surface.selectedRangeUtf16().caret)
    }

    var markedRangeUTF16: NSRange? {
        guard let range = surface.markedRangeUtf16() else { return nil }
        return NSRange(location: Int(range.start), length: Int(range.end - range.start))
    }

    var currentTextSize: CGFloat {
        CGFloat(surface.textSize())
    }

    func setDarkMode(_ darkMode: Bool) {
        surface.setDarkMode(darkMode: darkMode)
    }

    func setFocused(_ focused: Bool) {
        surface.setFocused(focused: focused)
    }

    func setTextSize(_ points: CGFloat) {
        surface.setTextSize(points: Float(points))
    }

    func sendTouch(id: UInt64, phase: MetalTouchPhase, point: CGPoint, isPrimary: Bool) {
        let ffiPhase: EditorTouchPhase
        switch phase {
        case .began: ffiPhase = .began
        case .moved: ffiPhase = .moved
        case .ended: ffiPhase = .ended
        case .cancelled: ffiPhase = .cancelled
        }
        surface.touchEvent(
            touchId: id,
            phase: ffiPhase,
            x: Float(point.x),
            y: Float(point.y),
            isPrimary: isPrimary
        )
    }

    func scrollDelta(dx: CGFloat, dy: CGFloat) {
        surface.scrollDelta(dx: Float(dx), dy: Float(dy))
    }

    func willConsumeTouch(at point: CGPoint) -> Bool {
        surface.willConsumeTouch(x: Float(point.x), y: Float(point.y))
    }

    func text(inUTF16Range range: NSRange) -> String {
        let start = UInt32(max(0, range.location))
        let end = UInt32(max(0, range.location + range.length))
        return surface.textInUtf16Range(start: start, end: end)
    }

    func replace(utf16Range range: NSRange, with text: String) {
        let start = UInt32(max(0, range.location))
        let end = UInt32(max(0, range.location + range.length))
        surface.replaceUtf16Range(start: start, end: end, text: text)
    }

    func insertText(_ text: String) {
        surface.insertText(text: text)
    }

    func insertNewline(shift: Bool) {
        surface.insertNewline(shift: shift)
    }

    func deleteBackward() {
        surface.deleteBackward()
    }

    func setMarkedText(_ text: String, selectedRange: NSRange) {
        let loc = UInt32(max(0, selectedRange.location))
        let len = UInt32(max(0, selectedRange.length))
        surface.setMarkedText(markedText: text, selectedStartUtf16: loc, selectedLengthUtf16: len)
    }

    func unmarkText() {
        surface.unmarkText()
    }

    func setSelectedRangeUTF16(anchor: Int, caret: Int, reveal: Bool) {
        surface.setSelectedRangeUtf16(
            anchor: UInt32(max(0, anchor)),
            caret: UInt32(max(0, caret)),
            reveal: reveal
        )
    }

    func caretRectUTF16(at offset: Int) -> CGRect {
        let r = surface.caretRectUtf16(utf16Offset: UInt32(max(0, offset)))
        return CGRect(x: CGFloat(r.x), y: CGFloat(r.y), width: CGFloat(r.width), height: CGFloat(r.height))
    }

    func selectionRectsUTF16(for range: NSRange) -> [CGRect] {
        let start = UInt32(max(0, range.location))
        let end = UInt32(max(0, range.location + range.length))
        return surface.selectionRectsUtf16(start: start, end: end).map { r in
            CGRect(x: CGFloat(r.x), y: CGFloat(r.y), width: CGFloat(r.width), height: CGFloat(r.height))
        }
    }

    func closestPositionUTF16(to point: CGPoint) -> Int {
        Int(surface.closestPositionUtf16(x: Float(point.x), y: Float(point.y)))
    }

    func moveLinesUTF16(from offset: Int, lines: Int, backwards: Bool) -> Int {
        Int(surface.moveLinesUtf16(utf16Offset: UInt32(max(0, offset)), lines: UInt32(max(0, lines)), backwards: backwards))
    }

    func applyFormat(_ action: MetalFormatAction) {
        let kind: EditorFormatKind
        switch action {
        case .bold: kind = .bold
        case .italic: kind = .italic
        case .underline: kind = .underline
        case .strikethrough: kind = .strikethrough
        case .code: kind = .code
        case .link: kind = .link
        case .bulletList: kind = .bulletList
        case .numberedList: kind = .numberedList
        case .checkList: kind = .checkList
        case .blockQuote: kind = .blockQuote
        case .heading(let level): kind = .heading(level: level)
        case .toggleTaskLine: kind = .toggleTaskLine
        case .indent: kind = .indent
        case .outdent: kind = .outdent
        }
        surface.applyFormat(format: kind)
    }

    func undo() {
        surface.undo()
    }

    func redo() {
        surface.redo()
    }

    func pasteText(_ text: String) {
        surface.pasteText(text: text)
    }
}
#endif
