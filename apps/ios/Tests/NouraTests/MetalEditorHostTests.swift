#if MOBILE_FFI_ENABLED
import QuartzCore
import UIKit
import XCTest
@testable import Noura

@MainActor
final class MetalEditorHostTests: XCTestCase {
    func testMetalSurfaceAttachRenderUITextInputAndDetach() throws {
        guard MTLCreateSystemDefaultDevice() != nil else {
            throw XCTSkip("No Metal device on this host")
        }

        let view = EditorMetalSurfaceView(frame: CGRect(x: 0, y: 0, width: 390, height: 700))
        let controller = MarkdownEditorController()
        controller.metalTarget = view
        let engine = MetalEditorEngine(
            noteID: "test-note",
            initialText: "Hello",
            darkMode: false
        )
        view.textBridge = engine
        view.setAccessoryInputView(controller.makeAccessoryBar())
        view.updateDrawableSize()
        engine.attach(
            to: view.metalLayer,
            size: view.bounds.size,
            scale: 3.0,
            noteID: "test-note",
            initialText: "Hello"
        )
        XCTAssertTrue(engine.metalAttached, "Metal surface should attach on simulator")

        let firstFrame = engine.frameWithSummary()
        XCTAssertTrue(firstFrame.rendered)

        // UITextInput typing, marked text, selection, and geometry queries.
        view.selectedTextRange = MetalEditorTextRange(NSRange(location: 5, length: 0))
        view.insertText(" world")
        XCTAssertEqual(engine.currentText(), "Hello world")
        XCTAssertEqual(view.accessibilityValue, "Hello world")

        view.setMarkedText("ni", selectedRange: NSRange(location: 2, length: 0))
        XCTAssertEqual(engine.currentText(), "Hello worldni")
        XCTAssertNotNil(view.markedTextRange)
        view.setMarkedText("你", selectedRange: NSRange(location: 1, length: 0))
        XCTAssertEqual(engine.currentText(), "Hello world你")
        view.unmarkText()
        XCTAssertNil(view.markedTextRange)

        let docRange = view.textRange(from: view.beginningOfDocument, to: view.endOfDocument)
        XCTAssertEqual(docRange.flatMap { view.text(in: $0) }, "Hello world你")

        let caret = view.caretRect(for: view.endOfDocument)
        XCTAssertGreaterThan(caret.height, 0)

        view.deleteBackward()
        XCTAssertEqual(engine.currentText(), "Hello world")

        // Controller formatting commands route through editor-core on Metal target.
        view.selectedTextRange = MetalEditorTextRange(NSRange(location: 6, length: 5))
        controller.wrapSelection(prefix: "**", suffix: "**", placeholder: "bold text")
        XCTAssertEqual(engine.currentText(), "Hello **world**")

        controller.undo()
        XCTAssertNotEqual(engine.currentText(), "Hello **world**")
        controller.redo()
        XCTAssertEqual(engine.currentText(), "Hello **world**")

        controller.insertLink(title: "Target Note")
        XCTAssertTrue(engine.currentText().contains("[[Target Note]]"))

        // Touch forwarding & resize.
        engine.sendTouch(id: 1, phase: .began, point: CGPoint(x: 40, y: 40), isPrimary: true)
        engine.sendTouch(id: 1, phase: .cancelled, point: CGPoint(x: 40, y: 40), isPrimary: true)
        engine.resize(to: CGSize(width: 430, height: 800), scale: 3.0)
        let secondFrame = engine.frameWithSummary()
        XCTAssertTrue(secondFrame.rendered)

        // Detach before layer release must be clean and idempotent.
        engine.detach()
        XCTAssertFalse(engine.metalAttached)
        engine.detach()
    }

    func testInvalidLayerSizeDegradesWithoutCrashing() {
        let view = EditorMetalSurfaceView(frame: .zero)
        let engine = MetalEditorEngine(
            noteID: "fallback-note",
            initialText: "Body",
            darkMode: false
        )
        engine.attach(
            to: view.metalLayer,
            size: .zero,
            scale: 0,
            noteID: "fallback-note",
            initialText: "Body"
        )
        XCTAssertFalse(engine.metalAttached)
        XCTAssertEqual(engine.currentText(), "Body")
    }
}
#endif
