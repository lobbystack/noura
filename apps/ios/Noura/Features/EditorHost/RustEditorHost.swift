import SwiftUI
import UIKit
import QuartzCore

/// Registration point for the embedded `editor-egui` Metal host.
///
/// `MetalEditorHostBootstrap` calls `register(controllerFactory:)` when
/// `MOBILE_FFI_ENABLED` is active and Metal is available. Until then (or when
/// Metal fails to initialize in headless environments), `EditorHostView`
/// gracefully uses the native `MarkdownTextView`.
@MainActor
final class EditorHostRegistry {
    static let shared = EditorHostRegistry()

    private var factory: ((_ noteID: String, _ text: Binding<String>) -> AnyView)?
    private var controllerFactory: ((
        _ noteID: String,
        _ text: Binding<String>,
        _ controller: MarkdownEditorController,
        _ onUnavailable: @escaping () -> Void
    ) -> AnyView)?

    var isAvailable: Bool { controllerFactory != nil || factory != nil }

    func register(factory: @escaping (_ noteID: String, _ text: Binding<String>) -> AnyView) {
        self.factory = factory
    }

    func register(
        controllerFactory: @escaping (
            _ noteID: String,
            _ text: Binding<String>,
            _ controller: MarkdownEditorController,
            _ onUnavailable: @escaping () -> Void
        ) -> AnyView
    ) {
        self.controllerFactory = controllerFactory
    }

    func makeHost(noteID: String, text: Binding<String>) -> AnyView? {
        factory?(noteID, text)
    }

    func makeHost(
        noteID: String,
        text: Binding<String>,
        controller: MarkdownEditorController,
        onUnavailable: @escaping () -> Void
    ) -> AnyView? {
        if let controllerFactory {
            return controllerFactory(noteID, text, controller, onUnavailable)
        }
        return factory?(noteID, text)
    }
}

/// Touch phase forwarded from UIKit to `editor-egui`.
enum MetalTouchPhase {
    case began
    case moved
    case ended
    case cancelled
}

/// Formatting actions forwarded from `MarkdownAccessoryBar` or hardware keys.
enum MetalFormatAction {
    case bold
    case italic
    case underline
    case strikethrough
    case code
    case link
    case bulletList
    case numberedList
    case checkList
    case blockQuote
    case heading(level: UInt8)
    case toggleTaskLine
    case indent
    case outdent
}

/// Result returned by one `editor-egui` frame.
struct MetalFrameSummary {
    let rendered: Bool
    let textUpdated: Bool
    let selectionUpdated: Bool
    let scrollUpdated: Bool
    let needsRepaint: Bool
    /// The targets of the links a tap opened.
    let openedLinks: [String]
}

/// The engine side of the `editor-egui` host.
@MainActor
protocol EditorEnguiEngine: AnyObject {
    /// Creates or binds the Rust editor state to `layer` via
    /// `wgpu::SurfaceTargetUnsafe::CoreAnimationLayer`.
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

/// Bidirectional `UITextInput` + touch bridge implemented by `MetalEditorEngine`.
@MainActor
protocol EditorTextInputBridge: EditorEnguiEngine {
    var metalAttached: Bool { get }
    var utf16Length: Int { get }
    var selectedRangeUTF16: NSRange { get }
    var selectionAnchorUTF16: Int { get }
    var selectionCaretUTF16: Int { get }
    var markedRangeUTF16: NSRange? { get }
    var currentTextSize: CGFloat { get }

    func frameWithSummary() -> MetalFrameSummary
    func setLinks(_ links: any NoteLinkLookup)
    func setDarkMode(_ darkMode: Bool)
    func setFocused(_ focused: Bool)
    func setTextSize(_ points: CGFloat)

    func sendTouch(id: UInt64, phase: MetalTouchPhase, point: CGPoint, isPrimary: Bool)
    func scrollDelta(dx: CGFloat, dy: CGFloat)
    func willConsumeTouch(at point: CGPoint) -> Bool

    func text(inUTF16Range range: NSRange) -> String
    func replace(utf16Range range: NSRange, with text: String)
    func insertText(_ text: String)
    func insertNewline(shift: Bool)
    func deleteBackward()
    func setMarkedText(_ text: String, selectedRange: NSRange)
    func unmarkText()
    func setSelectedRangeUTF16(anchor: Int, caret: Int, reveal: Bool)
    func caretRectUTF16(at offset: Int) -> CGRect
    func selectionRectsUTF16(for range: NSRange) -> [CGRect]
    func closestPositionUTF16(to point: CGPoint) -> Int
    func moveLinesUTF16(from offset: Int, lines: Int, backwards: Bool) -> Int

    func applyFormat(_ action: MetalFormatAction)
    func undo()
    func redo()
    func pasteText(_ text: String)
}

// MARK: - UITextInput Positions, Ranges, and Selection Rects

final class MetalEditorTextPosition: UITextPosition {
    let offset: Int

    init(_ offset: Int) {
        self.offset = offset
        super.init()
    }
}

final class MetalEditorTextRange: UITextRange {
    let range: NSRange

    init(_ range: NSRange) {
        self.range = range
        super.init()
    }

    override var start: UITextPosition { MetalEditorTextPosition(range.location) }
    override var end: UITextPosition { MetalEditorTextPosition(range.location + range.length) }
    override var isEmpty: Bool { range.length == 0 }
}

final class MetalEditorSelectionRect: UITextSelectionRect {
    private let _rect: CGRect
    private let _writingDirection: NSWritingDirection
    private let _containsStart: Bool
    private let _containsEnd: Bool
    private let _isVertical: Bool

    init(
        rect: CGRect,
        writingDirection: NSWritingDirection = .leftToRight,
        containsStart: Bool,
        containsEnd: Bool,
        isVertical: Bool = false
    ) {
        self._rect = rect
        self._writingDirection = writingDirection
        self._containsStart = containsStart
        self._containsEnd = containsEnd
        self._isVertical = isVertical
        super.init()
    }

    override var rect: CGRect { _rect }
    override var writingDirection: NSWritingDirection { _writingDirection }
    override var containsStart: Bool { _containsStart }
    override var containsEnd: Bool { _containsEnd }
    override var isVertical: Bool { _isVertical }
}

// MARK: - CAMetalLayer + CADisplayLink + UITextInput View

/// A `CAMetalLayer`-backed `UIView` driven by `CADisplayLink` and implementing
/// `UITextInput` + `UITextInteraction` for `editor-egui`.
final class EditorMetalSurfaceView: UIView, UITextInput, UITextInputTraits, MarkdownEditorTarget {
    override class var layerClass: AnyClass { CAMetalLayer.self }

    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }

    /// Runs on every display frame while the view is active and needs redraw.
    var onFrame: ((CADisplayLink) -> Bool)?
    /// Called once the view has its size, which can come after SwiftUI's last
    /// update.
    var onLayout: (() -> Void)?
    /// Called when Rust text changes from typing, formatting, undo, or paste.
    var onTextChanged: ((String) -> Void)?
    /// Called when the user invokes Cmd+K or Link from shortcuts.
    var onRequestLink: (() -> Void)?

    weak var textBridge: (any EditorTextInputBridge)?
    private var accessoryInputView: UIView?

    private var displayLink: CADisplayLink?
    private var isBackgrounded = false
    private var isDirty = true
    private var primaryTouchID: UInt64?
    private var primaryTouchBeganPoint: CGPoint?
    private var pinchBaseFontSize: CGFloat = 16.0
    private var backgroundObservers: [NSObjectProtocol] = []
    private lazy var pinchGesture = UIPinchGestureRecognizer(target: self, action: #selector(handlePinch(_:)))

    // UITextInput properties
    weak var inputDelegate: (any UITextInputDelegate)?
    lazy var tokenizer: any UITextInputTokenizer = UITextInputStringTokenizer(textInput: self)
    var markedTextStyle: [NSAttributedString.Key: Any]?
    var selectionAffinity: UITextStorageDirection = .forward

    // UITextInputTraits
    var autocorrectionType: UITextAutocorrectionType = .yes
    var autocapitalizationType: UITextAutocapitalizationType = .sentences
    var spellCheckingType: UITextSpellCheckingType = .yes
    var smartQuotesType: UITextSmartQuotesType = .no
    var smartDashesType: UITextSmartDashesType = .no
    var smartInsertDeleteType: UITextSmartInsertDeleteType = .no
    var keyboardType: UIKeyboardType = .default
    var returnKeyType: UIReturnKeyType = .default

    private lazy var textInteraction: UITextInteraction = {
        let interaction = UITextInteraction(for: .editable)
        interaction.textInput = self
        return interaction
    }()

    override init(frame: CGRect) {
        super.init(frame: frame)
        configure()
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
        configure()
    }

    deinit {
        for observer in backgroundObservers {
            NotificationCenter.default.removeObserver(observer)
        }
        displayLink?.invalidate()
    }

    func setAccessoryInputView(_ view: UIView?) {
        accessoryInputView = view
    }

    override var inputAccessoryView: UIView? {
        accessoryInputView
    }

    override var canBecomeFirstResponder: Bool {
        true
    }

    private func configure() {
        isOpaque = true
        backgroundColor = .clear
        isMultipleTouchEnabled = true
        metalLayer.framebufferOnly = true
        metalLayer.contentsGravity = .topLeft
        metalLayer.pixelFormat = .bgra8Unorm

        // Accessibility surface for VoiceOver and XCUITest.
        isAccessibilityElement = true
        accessibilityLabel = L10n.tr("Note text")
        accessibilityIdentifier = "noura-metal-editor"

        addInteraction(textInteraction)
        addGestureRecognizer(pinchGesture)

        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: EditorMetalSurfaceView, _) in
            self.syncDarkMode()
        }

        let nc = NotificationCenter.default
        backgroundObservers.append(
            nc.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.isBackgrounded = true
                    self?.updateDisplayLinkPause()
                }
            }
        )
        backgroundObservers.append(
            nc.addObserver(forName: UIApplication.willEnterForegroundNotification, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.isBackgrounded = false
                    self?.markNeedsRender()
                }
            }
        )

        updateDrawableSize()
    }

    func syncDarkMode() {
        textBridge?.setDarkMode(traitCollection.userInterfaceStyle == .dark)
        markNeedsRender()
    }

    func markNeedsRender() {
        isDirty = true
        updateDisplayLinkPause()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil {
            stopDisplayLink()
        } else {
            syncDarkMode()
            updateDrawableSize()
            startDisplayLink()
            markNeedsRender()
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        updateDrawableSize()
        onLayout?()
        markNeedsRender()
    }

    override func becomeFirstResponder() -> Bool {
        let accepted = super.becomeFirstResponder()
        if accepted {
            textBridge?.setFocused(true)
            markNeedsRender()
        }
        return accepted
    }

    override func resignFirstResponder() -> Bool {
        let resigned = super.resignFirstResponder()
        if resigned {
            textBridge?.setFocused(false)
            markNeedsRender()
        }
        return resigned
    }

    func updateDrawableSize() {
        let scale = window?.screen.scale ?? traitCollection.displayScale
        let size = bounds.size
        guard size.width > 0, size.height > 0, scale > 0 else { return }
        metalLayer.contentsScale = scale
        metalLayer.drawableSize = CGSize(width: size.width * scale, height: size.height * scale)
    }

    private func startDisplayLink() {
        guard displayLink == nil else {
            updateDisplayLinkPause()
            return
        }
        let link = CADisplayLink(target: self, selector: #selector(step(_:)))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 120, preferred: 120)
        link.add(to: .main, forMode: .common)
        displayLink = link
        updateDisplayLinkPause()
    }

    private func stopDisplayLink() {
        displayLink?.invalidate()
        displayLink = nil
    }

    private func updateDisplayLinkPause() {
        let shouldPause = window == nil || isBackgrounded || !isDirty
        displayLink?.isPaused = shouldPause
    }

    @objc private func step(_ link: CADisplayLink) {
        guard window != nil, !isBackgrounded else {
            displayLink?.isPaused = true
            return
        }
        let keepRunning = onFrame?(link) ?? false
        isDirty = keepRunning
        updateDisplayLinkPause()
    }

    // MARK: - Accessibility value

    override var accessibilityValue: String? {
        get { textBridge?.currentText() ?? "" }
        set { _ = newValue }
    }

    // MARK: - Gesture Arbitration & Touch Forwarding

    override func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        if gestureRecognizer !== pinchGesture {
            let point = gestureRecognizer.location(in: self)
            if textBridge?.willConsumeTouch(at: point) == true {
                return false
            }
        }
        return super.gestureRecognizerShouldBegin(gestureRecognizer)
    }

    @objc private func handlePinch(_ recognizer: UIPinchGestureRecognizer) {
        guard let bridge = textBridge else { return }
        switch recognizer.state {
        case .began:
            pinchBaseFontSize = bridge.currentTextSize
        case .changed:
            let next = min(max(pinchBaseFontSize * recognizer.scale, 12.0), 34.0)
            bridge.setTextSize(next)
            markNeedsRender()
        default:
            break
        }
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardTouches(touches, phase: .began)
        super.touchesBegan(touches, with: event)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardTouches(touches, phase: .moved)
        super.touchesMoved(touches, with: event)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardTouches(touches, phase: .ended)
        super.touchesEnded(touches, with: event)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        forwardTouches(touches, phase: .cancelled)
        super.touchesCancelled(touches, with: event)
    }

    private func forwardTouches(_ touches: Set<UITouch>, phase: MetalTouchPhase) {
        guard let bridge = textBridge else { return }
        for touch in touches {
            let id = UInt64(bitPattern: Int64(ObjectIdentifier(touch).hashValue))
            if phase == .began && primaryTouchID == nil {
                primaryTouchID = id
                primaryTouchBeganPoint = touch.location(in: self)
            }
            let isPrimary = (primaryTouchID == id)
            let pt = touch.location(in: self)
            bridge.sendTouch(id: id, phase: phase, point: pt, isPrimary: isPrimary)
            if isPrimary && phase == .ended {
                if let began = primaryTouchBeganPoint {
                    let dx = pt.x - began.x
                    let dy = pt.y - began.y
                    if (dx * dx + dy * dy) < 100 && !bridge.willConsumeTouch(at: pt) && !isFirstResponder {
                        becomeFirstResponder()
                    }
                }
                primaryTouchID = nil
                primaryTouchBeganPoint = nil
            } else if isPrimary && phase == .cancelled {
                primaryTouchID = nil
                primaryTouchBeganPoint = nil
            }
        }
        markNeedsRender()
    }

    // MARK: - Hardware Keyboard Shortcuts & Standard Edit Actions

    override var keyCommands: [UIKeyCommand]? {
        [
            UIKeyCommand(input: "b", modifierFlags: .command, action: #selector(cmdBold)),
            UIKeyCommand(input: "i", modifierFlags: .command, action: #selector(cmdItalic)),
            UIKeyCommand(input: "u", modifierFlags: .command, action: #selector(cmdUnderline)),
            UIKeyCommand(input: "k", modifierFlags: .command, action: #selector(cmdLink)),
            UIKeyCommand(input: "z", modifierFlags: .command, action: #selector(cmdUndo)),
            UIKeyCommand(input: "z", modifierFlags: [.command, .shift], action: #selector(cmdRedo)),
            UIKeyCommand(input: "\r", modifierFlags: .command, action: #selector(cmdToggleTask)),
            UIKeyCommand(input: "1", modifierFlags: .command, action: #selector(cmdHeading1)),
            UIKeyCommand(input: "2", modifierFlags: .command, action: #selector(cmdHeading2)),
            UIKeyCommand(input: "3", modifierFlags: .command, action: #selector(cmdHeading3)),
            UIKeyCommand(input: "0", modifierFlags: .command, action: #selector(cmdHeading0)),
            UIKeyCommand(input: "\t", modifierFlags: [], action: #selector(cmdIndent)),
            UIKeyCommand(input: "\t", modifierFlags: .shift, action: #selector(cmdOutdent)),
        ]
    }

    @objc private func cmdBold() { toggleBold() }
    @objc private func cmdItalic() { toggleItalic() }
    @objc private func cmdUnderline() { runFormat(.underline) }
    @objc private func cmdLink() { onRequestLink?() }
    @objc private func cmdUndo() { undoEdit() }
    @objc private func cmdRedo() { redoEdit() }
    @objc private func cmdToggleTask() { toggleChecklist() }
    @objc private func cmdHeading1() { setHeading(level: 1) }
    @objc private func cmdHeading2() { setHeading(level: 2) }
    @objc private func cmdHeading3() { setHeading(level: 3) }
    @objc private func cmdHeading0() { setHeading(level: 0) }
    @objc private func cmdIndent() { runFormat(.indent) }
    @objc private func cmdOutdent() { runFormat(.outdent) }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        switch action {
        case #selector(copy(_:)), #selector(cut(_:)):
            return selectedRangeUTF16.length > 0
        case #selector(paste(_:)):
            return UIPasteboard.general.hasStrings
        case #selector(selectAll(_:)):
            return hasText
        default:
            return super.canPerformAction(action, withSender: sender)
        }
    }

    override func copy(_ sender: Any?) {
        let range = selectedRangeUTF16
        guard range.length > 0, let bridge = textBridge else { return }
        UIPasteboard.general.string = bridge.text(inUTF16Range: range)
    }

    override func cut(_ sender: Any?) {
        let range = selectedRangeUTF16
        guard range.length > 0, let bridge = textBridge else { return }
        UIPasteboard.general.string = bridge.text(inUTF16Range: range)
        performTextMutation {
            bridge.replace(utf16Range: range, with: "")
        }
    }

    override func paste(_ sender: Any?) {
        guard let str = UIPasteboard.general.string, let bridge = textBridge else { return }
        performTextMutation {
            bridge.pasteText(str)
        }
    }

    override func selectAll(_ sender: Any?) {
        guard let bridge = textBridge else { return }
        inputDelegate?.selectionWillChange(self)
        bridge.setSelectedRangeUTF16(anchor: 0, caret: bridge.utf16Length, reveal: false)
        inputDelegate?.selectionDidChange(self)
        markNeedsRender()
    }

    // MARK: - MarkdownEditorTarget

    var selectedRangeUTF16: NSRange {
        textBridge?.selectedRangeUTF16 ?? NSRange(location: 0, length: 0)
    }

    func focusEditor() {
        becomeFirstResponder()
    }

    func dismissEditorKeyboard() {
        resignFirstResponder()
    }

    func undoEdit() {
        guard let bridge = textBridge else { return }
        performTextMutation { bridge.undo() }
    }

    func redoEdit() {
        guard let bridge = textBridge else { return }
        performTextMutation { bridge.redo() }
    }

    func toggleBold() { runFormat(.bold) }
    func toggleItalic() { runFormat(.italic) }
    func toggleChecklist() { runFormat(.toggleTaskLine) }
    func setHeading(level: UInt8) { runFormat(.heading(level: level)) }

    func insertWikiLink(title: String) {
        insertText("[[\(title)]]")
    }

    func insertMarkdownAttachment(name: String, path: String, isImage: Bool) {
        let escaped = path.replacingOccurrences(of: " ", with: "%20")
        let label = name.replacingOccurrences(of: "]", with: "\\]")
        let insert = isImage ? "![\(label)](\(escaped))\n" : "[\(label)](\(escaped))\n"
        insertText(insert)
    }

    private func runFormat(_ action: MetalFormatAction) {
        guard let bridge = textBridge else { return }
        performTextMutation {
            bridge.applyFormat(action)
        }
    }

    private func performTextMutation(_ mutation: () -> Void) {
        guard let bridge = textBridge else { return }
        inputDelegate?.textWillChange(self)
        inputDelegate?.selectionWillChange(self)
        mutation()
        inputDelegate?.selectionDidChange(self)
        inputDelegate?.textDidChange(self)
        onTextChanged?(bridge.currentText())
        markNeedsRender()
    }

    // MARK: - UIKeyInput

    var hasText: Bool {
        (textBridge?.utf16Length ?? 0) > 0
    }

    func insertText(_ text: String) {
        guard let bridge = textBridge else { return }
        performTextMutation {
            bridge.insertText(text)
        }
    }

    func deleteBackward() {
        guard let bridge = textBridge else { return }
        performTextMutation {
            bridge.deleteBackward()
        }
    }

    // MARK: - UITextInput

    var beginningOfDocument: UITextPosition {
        MetalEditorTextPosition(0)
    }

    var endOfDocument: UITextPosition {
        MetalEditorTextPosition(textBridge?.utf16Length ?? 0)
    }

    var selectedTextRange: UITextRange? {
        get {
            guard let bridge = textBridge else { return MetalEditorTextRange(NSRange(location: 0, length: 0)) }
            return MetalEditorTextRange(bridge.selectedRangeUTF16)
        }
        set {
            guard let bridge = textBridge else { return }
            let targetRange = (newValue as? MetalEditorTextRange)?.range ?? NSRange(location: 0, length: 0)
            let isGestureActive = (gestureRecognizers ?? []).contains {
                $0 !== pinchGesture && ($0.state == .began || $0.state == .changed)
            }
            let anchor: Int
            let caret: Int
            if selectionAffinity == .backward {
                anchor = targetRange.location + targetRange.length
                caret = targetRange.location
            } else {
                anchor = targetRange.location
                caret = targetRange.location + targetRange.length
            }
            inputDelegate?.selectionWillChange(self)
            bridge.setSelectedRangeUTF16(anchor: anchor, caret: caret, reveal: !isGestureActive)
            inputDelegate?.selectionDidChange(self)
            markNeedsRender()
        }
    }

    var markedTextRange: UITextRange? {
        guard let range = textBridge?.markedRangeUTF16 else { return nil }
        return MetalEditorTextRange(range)
    }

    func setMarkedText(_ markedText: String?, selectedRange: NSRange) {
        guard let bridge = textBridge else { return }
        inputDelegate?.textWillChange(self)
        inputDelegate?.selectionWillChange(self)
        bridge.setMarkedText(markedText ?? "", selectedRange: selectedRange)
        inputDelegate?.selectionDidChange(self)
        inputDelegate?.textDidChange(self)
        onTextChanged?(bridge.currentText())
        markNeedsRender()
    }

    func unmarkText() {
        guard let bridge = textBridge else { return }
        inputDelegate?.textWillChange(self)
        bridge.unmarkText()
        inputDelegate?.textDidChange(self)
        onTextChanged?(bridge.currentText())
        markNeedsRender()
    }

    func text(in range: UITextRange) -> String? {
        guard let bridge = textBridge, let r = range as? MetalEditorTextRange else { return nil }
        return bridge.text(inUTF16Range: r.range)
    }

    func replace(_ range: UITextRange, withText text: String) {
        guard let bridge = textBridge, let r = range as? MetalEditorTextRange else { return }
        performTextMutation {
            bridge.replace(utf16Range: r.range, with: text)
        }
    }

    func textRange(from fromPosition: UITextPosition, to toPosition: UITextPosition) -> UITextRange? {
        guard let from = fromPosition as? MetalEditorTextPosition,
              let to = toPosition as? MetalEditorTextPosition else { return nil }
        let lo = min(from.offset, to.offset)
        let hi = max(from.offset, to.offset)
        return MetalEditorTextRange(NSRange(location: lo, length: hi - lo))
    }

    func position(from position: UITextPosition, offset: Int) -> UITextPosition? {
        guard let pos = position as? MetalEditorTextPosition else { return nil }
        let maxLen = textBridge?.utf16Length ?? 0
        let next = pos.offset + offset
        guard next >= 0 && next <= maxLen else { return nil }
        return MetalEditorTextPosition(next)
    }

    func position(from position: UITextPosition, in direction: UITextLayoutDirection, offset: Int) -> UITextPosition? {
        guard let pos = position as? MetalEditorTextPosition else { return nil }
        let maxLen = textBridge?.utf16Length ?? 0
        switch direction {
        case .left:
            let next = pos.offset - offset
            return next >= 0 ? MetalEditorTextPosition(min(next, maxLen)) : nil
        case .right:
            let next = pos.offset + offset
            return next <= maxLen ? MetalEditorTextPosition(max(0, next)) : nil
        case .up:
            guard let bridge = textBridge else { return nil }
            return MetalEditorTextPosition(bridge.moveLinesUTF16(from: pos.offset, lines: offset, backwards: true))
        case .down:
            guard let bridge = textBridge else { return nil }
            return MetalEditorTextPosition(bridge.moveLinesUTF16(from: pos.offset, lines: offset, backwards: false))
        @unknown default:
            return nil
        }
    }

    func compare(_ position: UITextPosition, to other: UITextPosition) -> ComparisonResult {
        guard let a = position as? MetalEditorTextPosition,
              let b = other as? MetalEditorTextPosition else { return .orderedSame }
        if a.offset < b.offset { return .orderedAscending }
        if a.offset > b.offset { return .orderedDescending }
        return .orderedSame
    }

    func offset(from: UITextPosition, to toPosition: UITextPosition) -> Int {
        guard let a = from as? MetalEditorTextPosition,
              let b = toPosition as? MetalEditorTextPosition else { return 0 }
        return b.offset - a.offset
    }

    func position(within range: UITextRange, farthestIn direction: UITextLayoutDirection) -> UITextPosition? {
        guard let r = range as? MetalEditorTextRange else { return nil }
        switch direction {
        case .left, .up:
            return MetalEditorTextPosition(r.range.location)
        case .right, .down:
            return MetalEditorTextPosition(r.range.location + r.range.length)
        @unknown default:
            return MetalEditorTextPosition(r.range.location)
        }
    }

    func characterRange(byExtending position: UITextPosition, in direction: UITextLayoutDirection) -> UITextRange? {
        guard let pos = position as? MetalEditorTextPosition else { return nil }
        let maxLen = textBridge?.utf16Length ?? 0
        switch direction {
        case .left, .up:
            return MetalEditorTextRange(NSRange(location: 0, length: pos.offset))
        case .right, .down:
            return MetalEditorTextRange(NSRange(location: pos.offset, length: max(0, maxLen - pos.offset)))
        @unknown default:
            return MetalEditorTextRange(NSRange(location: pos.offset, length: 0))
        }
    }

    func baseWritingDirection(for position: UITextPosition, in direction: UITextStorageDirection) -> NSWritingDirection {
        .leftToRight
    }

    func setBaseWritingDirection(_ writingDirection: NSWritingDirection, for range: UITextRange) {}

    func firstRect(for range: UITextRange) -> CGRect {
        guard let bridge = textBridge, let r = range as? MetalEditorTextRange else {
            return CGRect(x: 32, y: 32, width: 2, height: 20)
        }
        if r.range.length == 0 {
            return bridge.caretRectUTF16(at: r.range.location)
        }
        let rects = bridge.selectionRectsUTF16(for: r.range)
        return rects.first ?? bridge.caretRectUTF16(at: r.range.location)
    }

    func caretRect(for position: UITextPosition) -> CGRect {
        guard let bridge = textBridge, let pos = position as? MetalEditorTextPosition else {
            return CGRect(x: 32, y: 32, width: 2, height: 20)
        }
        return bridge.caretRectUTF16(at: pos.offset)
    }

    func selectionRects(for range: UITextRange) -> [UITextSelectionRect] {
        guard let bridge = textBridge, let r = range as? MetalEditorTextRange else { return [] }
        let rects = bridge.selectionRectsUTF16(for: r.range)
        return rects.enumerated().map { index, rect in
            MetalEditorSelectionRect(
                rect: rect,
                containsStart: index == 0,
                containsEnd: index == rects.count - 1
            )
        }
    }

    func closestPosition(to point: CGPoint) -> UITextPosition? {
        guard let bridge = textBridge else { return MetalEditorTextPosition(0) }
        return MetalEditorTextPosition(bridge.closestPositionUTF16(to: point))
    }

    func closestPosition(to point: CGPoint, within range: UITextRange) -> UITextPosition? {
        guard let bridge = textBridge, let r = range as? MetalEditorTextRange else { return nil }
        let offset = bridge.closestPositionUTF16(to: point)
        let clamped = min(max(offset, r.range.location), r.range.location + r.range.length)
        return MetalEditorTextPosition(clamped)
    }

    func characterRange(at point: CGPoint) -> UITextRange? {
        guard let pos = closestPosition(to: point) as? MetalEditorTextPosition else { return nil }
        return MetalEditorTextRange(NSRange(location: pos.offset, length: 0))
    }
}

// MARK: - SwiftUI Representable

/// Hosts an `EditorEnguiEngine` (or `EditorTextInputBridge`) in SwiftUI.
/// The engine is created once inside `makeCoordinator()` so SwiftUI body
/// re-evaluations never recreate or detach the active Metal surface.
struct RustEditorHostView: UIViewRepresentable {
    let noteID: String
    @Binding var text: String
    let makeEngine: () -> EditorEnguiEngine
    var controller: MarkdownEditorController?
    var onUnavailable: (() -> Void)?

    init(
        noteID: String,
        text: Binding<String>,
        engine: @autoclosure @escaping () -> EditorEnguiEngine,
        controller: MarkdownEditorController? = nil,
        onUnavailable: (() -> Void)? = nil
    ) {
        self.noteID = noteID
        self._text = text
        self.makeEngine = engine
        self.controller = controller
        self.onUnavailable = onUnavailable
    }

    func makeCoordinator() -> Coordinator {
        let coordinator = Coordinator()
        coordinator.engine = makeEngine()
        return coordinator
    }

    func makeUIView(context: Context) -> EditorMetalSurfaceView {
        let view = EditorMetalSurfaceView()
        let coordinator = context.coordinator
        let engine = coordinator.engine
        coordinator.parent = self
        view.textBridge = engine as? any EditorTextInputBridge
        if let links = controller?.links { view.textBridge?.setLinks(links) }
        view.setAccessoryInputView(controller?.makeAccessoryBar())
        controller?.metalTarget = view
        view.onRequestLink = { [weak controller] in
            controller?.onRequestLink?()
        }
        view.onTextChanged = { [weak coordinator] updated in
            guard let coordinator, let parent = coordinator.parent else { return }
            if parent.text != updated {
                parent.text = updated
            }
        }
        view.onLayout = { [weak view, weak coordinator] in
            guard let view, let coordinator else { return }
            coordinator.parent?.connect(view, coordinator)
        }
        view.onFrame = { [weak view, weak coordinator] _ in
            guard let coordinator, let engine = coordinator.engine else { return false }
            if let bridge = engine as? any EditorTextInputBridge {
                let summary = bridge.frameWithSummary()
                if summary.textUpdated, let view {
                    let latest = bridge.currentText()
                    if coordinator.parent?.text != latest {
                        coordinator.parent?.text = latest
                    }
                    view.inputDelegate?.textDidChange(view)
                }
                if summary.selectionUpdated, let view {
                    view.inputDelegate?.selectionDidChange(view)
                }
                for link in summary.openedLinks {
                    coordinator.parent?.controller?.onOpenLink?(link)
                }
                return summary.needsRepaint
            } else {
                engine.frame()
                return true
            }
        }
        return view
    }

    func updateUIView(_ uiView: EditorMetalSurfaceView, context: Context) {
        context.coordinator.parent = self
        connect(uiView, context.coordinator)
    }

    /// Attaches the engine once `uiView` has a size, and passes on a new size
    /// or text.
    private func connect(_ uiView: EditorMetalSurfaceView, _ coordinator: Coordinator) {
        guard let engine = coordinator.engine else { return }
        uiView.textBridge = engine as? any EditorTextInputBridge
        controller?.metalTarget = uiView
        if uiView.inputAccessoryView == nil, let accessory = controller?.makeAccessoryBar() {
            uiView.setAccessoryInputView(accessory)
        }

        let scale = uiView.window?.screen.scale ?? uiView.traitCollection.displayScale
        guard uiView.bounds.width > 0, uiView.bounds.height > 0, scale > 0 else { return }

        if !coordinator.attached {
            uiView.updateDrawableSize()
            engine.attach(
                to: uiView.metalLayer,
                size: uiView.bounds.size,
                scale: scale,
                noteID: noteID,
                initialText: text
            )
            if let bridge = engine as? any EditorTextInputBridge, !bridge.metalAttached {
                onUnavailable?()
                return
            }
            coordinator.attached = true
            coordinator.lastSize = uiView.bounds.size
            coordinator.lastScale = scale
            uiView.markNeedsRender()
        } else if coordinator.lastSize != uiView.bounds.size || coordinator.lastScale != scale {
            uiView.updateDrawableSize()
            engine.resize(to: uiView.bounds.size, scale: scale)
            coordinator.lastSize = uiView.bounds.size
            coordinator.lastScale = scale
            uiView.markNeedsRender()
        }

        // Never overwrite buffer text while UIKit holds active marked text.
        if uiView.markedTextRange == nil && engine.currentText() != text {
            uiView.inputDelegate?.textWillChange(uiView)
            engine.updateText(text)
            uiView.inputDelegate?.textDidChange(uiView)
            uiView.markNeedsRender()
        }
    }

    static func dismantleUIView(_ uiView: EditorMetalSurfaceView, coordinator: Coordinator) {
        uiView.onFrame = nil
        uiView.onLayout = nil
        uiView.onTextChanged = nil
        uiView.onRequestLink = nil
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
        var lastScale: CGFloat = 0
    }
}
