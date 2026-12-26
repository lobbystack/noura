import UIKit

/// Target interface implemented by the active Markdown editor surface
/// (`EditorMetalSurfaceView` when Metal is active).
@MainActor
protocol MarkdownEditorTarget: AnyObject {
    var selectedRangeUTF16: NSRange { get }
    func focusEditor()
    func dismissEditorKeyboard()
    func undoEdit()
    func redoEdit()
    func toggleBold()
    func toggleItalic()
    func toggleChecklist()
    func setHeading(level: UInt8)
    func insertWikiLink(title: String)
    func insertMarkdownAttachment(name: String, path: String, isImage: Bool)
}

/// Owns the active Markdown editor surface for a note: formatting commands
/// that respect the current selection, placeholder insertion, undo/redo, and the
/// keyboard accessory bar (headings, bold, italic, checklist, link, attach,
/// undo/redo, dismiss).
@MainActor
final class MarkdownEditorController {
    weak var textView: UITextView?
    weak var metalTarget: (any MarkdownEditorTarget)?
    var onRequestLink: (() -> Void)?
    var onRequestAttach: (() -> Void)?
    /// Where the note's links lead, for the editor to draw them.
    var links: (any NoteLinkLookup)?
    var onOpenLink: ((String) -> Void)?

    var selectedRange: NSRange? {
        metalTarget?.selectedRangeUTF16 ?? textView?.selectedRange
    }

    // MARK: - Focus and undo

    func focus() {
        if let metalTarget {
            metalTarget.focusEditor()
        } else {
            textView?.becomeFirstResponder()
        }
    }

    func dismissKeyboard() {
        if let metalTarget {
            metalTarget.dismissEditorKeyboard()
        } else {
            textView?.resignFirstResponder()
        }
    }

    func undo() {
        if let metalTarget {
            metalTarget.undoEdit()
        } else {
            textView?.undoManager?.undo()
        }
    }

    func redo() {
        if let metalTarget {
            metalTarget.redoEdit()
        } else {
            textView?.undoManager?.redo()
        }
    }

    // MARK: - Formatting commands

    /// Wraps the selection with Markdown markers, or inserts a selected
    /// placeholder so the next keystrokes replace it.
    func wrapSelection(prefix: String, suffix: String, placeholder: String) {
        if let metalTarget {
            if prefix == "**" && suffix == "**" {
                metalTarget.toggleBold()
            } else if prefix == "*" && suffix == "*" {
                metalTarget.toggleItalic()
            }
            return
        }
        guard let textView, textView.markedTextRange == nil else { return }
        let ns = (textView.text ?? "") as NSString
        let range = textView.selectedRange
        let selected = ns.substring(with: range)
        if selected.isEmpty {
            let insert = prefix + placeholder + suffix
            let newText = ns.replacingCharacters(in: range, with: insert)
            let placeholderRange = NSRange(
                location: range.location + (prefix as NSString).length,
                length: (placeholder as NSString).length
            )
            replaceText(newText, selection: placeholderRange)
        } else {
            let insert = prefix + selected + suffix
            let newText = ns.replacingCharacters(in: range, with: insert)
            let innerRange = NSRange(
                location: range.location + (prefix as NSString).length,
                length: (selected as NSString).length
            )
            replaceText(newText, selection: innerRange)
        }
    }

    func toggleChecklist() {
        if let metalTarget {
            metalTarget.toggleChecklist()
            return
        }
        guard let textView, textView.markedTextRange == nil else { return }
        let ns = (textView.text ?? "") as NSString
        let range = textView.selectedRange
        let lineRange = ns.lineRange(for: NSRange(location: range.location, length: 0))
        let line = ns.substring(with: lineRange)
        let unchecked = "- [ ] "
        let checked = "- [x] "

        if line.hasPrefix(unchecked) {
            let newLine = String(line.dropFirst(unchecked.count))
            let newText = ns.replacingCharacters(in: lineRange, with: newLine)
            let location = max(lineRange.location, range.location - unchecked.count)
            replaceText(newText, selection: NSRange(location: location, length: 0))
        } else if line.hasPrefix(checked) || line.hasPrefix("- [X] ") {
            let newLine = String(line.dropFirst(6))
            let newText = ns.replacingCharacters(in: lineRange, with: newLine)
            let location = max(lineRange.location, range.location - 6)
            replaceText(newText, selection: NSRange(location: location, length: 0))
        } else {
            let newLine = unchecked + line
            let newText = ns.replacingCharacters(in: lineRange, with: newLine)
            replaceText(newText, selection: NSRange(location: range.location + unchecked.count, length: 0))
        }
    }

    /// Replaces any Markdown heading marker on the current line with `prefix`.
    /// Pass an empty string to return the line to body text.
    func setHeadingPrefix(_ prefix: String) {
        if let metalTarget {
            let level: UInt8
            switch prefix {
            case "# ": level = 1
            case "## ": level = 2
            case "### ": level = 3
            default: level = 0
            }
            metalTarget.setHeading(level: level)
            return
        }
        guard let textView, textView.markedTextRange == nil else { return }
        let ns = (textView.text ?? "") as NSString
        let range = textView.selectedRange
        let lineRange = ns.lineRange(for: NSRange(location: range.location, length: 0))
        let line = ns.substring(with: lineRange)
        let stripped = Self.strippingHeading(from: line)
        let removedLength = (line as NSString).length - (stripped as NSString).length
        let newLine = prefix + stripped
        let delta = (prefix as NSString).length - removedLength
        let newText = ns.replacingCharacters(in: lineRange, with: newLine)
        let location = max(lineRange.location, range.location + delta)
        replaceText(newText, selection: NSRange(location: location, length: 0))
    }

    func insertLink(title: String) {
        if let metalTarget {
            metalTarget.insertWikiLink(title: title)
            return
        }
        guard let textView, textView.markedTextRange == nil else { return }
        let ns = (textView.text ?? "") as NSString
        let range = textView.selectedRange
        let insert = "[[\(title)]]"
        let newText = ns.replacingCharacters(in: range, with: insert)
        let cursor = range.location + (insert as NSString).length
        replaceText(newText, selection: NSRange(location: cursor, length: 0))
    }

    /// Inserts a Markdown image or link pointing at a workspace attachment.
    func insertAttachment(name: String, path: String, isImage: Bool) {
        if let metalTarget {
            metalTarget.insertMarkdownAttachment(name: name, path: path, isImage: isImage)
            return
        }
        guard let textView, textView.markedTextRange == nil else { return }
        let ns = (textView.text ?? "") as NSString
        let range = textView.selectedRange
        let escaped = path.replacingOccurrences(of: " ", with: "%20")
        let label = name.replacingOccurrences(of: "]", with: "\\]")
        let insert = isImage ? "![\(label)](\(escaped))\n" : "[\(label)](\(escaped))\n"
        let newText = ns.replacingCharacters(in: range, with: insert)
        let cursor = range.location + (insert as NSString).length
        replaceText(newText, selection: NSRange(location: cursor, length: 0))
    }

    private static func strippingHeading(from line: String) -> String {
        for marker in ["### ", "## ", "# "] where line.hasPrefix(marker) {
            return String(line.dropFirst(marker.count))
        }
        return line
    }

    private func replaceText(_ newText: String, selection: NSRange) {
        guard let textView else { return }
        let oldText = textView.text ?? ""
        let oldSelection = textView.selectedRange
        let undo = textView.undoManager
        undo?.registerUndo(withTarget: self) { target in
            target.replaceText(oldText, selection: oldSelection)
        }
        undo?.setActionName("Formatting")

        textView.text = newText
        let length = (newText as NSString).length
        let location = min(max(0, selection.location), length)
        let selectedLength = min(max(0, selection.length), length - location)
        textView.selectedRange = NSRange(location: location, length: selectedLength)
        textView.delegate?.textViewDidChange?(textView)
    }

    // MARK: - Keyboard accessory bar

    func makeAccessoryBar() -> UIView {
        MarkdownAccessoryBar(controller: self)
    }
}

/// Native keyboard accessory bar. It lays out its subviews with frames so
/// UIKit's input accessory host can resize it freely without Auto Layout
/// feedback. The formatting row scrolls horizontally while the dismiss key
/// stays pinned on the trailing edge.
final class MarkdownAccessoryBar: UIView {
    private let blur = UIVisualEffectView(effect: UIBlurEffect(style: .systemChromeMaterial))
    private let topSeparator = UIView()
    private let trailingSeparator = UIView()
    private let scrollView = UIScrollView()
    private let stack = UIStackView()
    private let dismissButton: UIButton

    static let barHeight: CGFloat = 48

    init(controller: MarkdownEditorController) {
        dismissButton = Self.makeButton(symbol: "keyboard.chevron.compact.down", label: L10n.tr("Dismiss keyboard")) { [weak controller] in
            controller?.dismissKeyboard()
        }
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: Self.barHeight))
        autoresizingMask = [.flexibleWidth]
        backgroundColor = .clear

        blur.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(blur)

        topSeparator.backgroundColor = .separator
        blur.contentView.addSubview(topSeparator)

        scrollView.showsHorizontalScrollIndicator = false
        scrollView.alwaysBounceHorizontal = true
        scrollView.backgroundColor = .clear
        blur.contentView.addSubview(scrollView)

        stack.axis = .horizontal
        stack.alignment = .center
        stack.spacing = 0
        scrollView.addSubview(stack)

        let heading = Self.makeMenuButton(symbol: "textformat.size", label: L10n.tr("Heading"))
        heading.menu = UIMenu(title: L10n.tr("Heading"), children: [
            UIAction(title: L10n.tr("Title"), image: UIImage(systemName: "textformat.size.larger")) { [weak controller] _ in
                controller?.setHeadingPrefix("# ")
            },
            UIAction(title: L10n.tr("Heading"), image: UIImage(systemName: "textformat.size")) { [weak controller] _ in
                controller?.setHeadingPrefix("## ")
            },
            UIAction(title: L10n.tr("Subheading"), image: UIImage(systemName: "textformat.size.smaller")) { [weak controller] _ in
                controller?.setHeadingPrefix("### ")
            },
            UIAction(title: L10n.tr("Body"), image: UIImage(systemName: "text.alignleft")) { [weak controller] _ in
                controller?.setHeadingPrefix("")
            }
        ])
        heading.showsMenuAsPrimaryAction = true

        let bold = Self.makeButton(symbol: "bold", label: L10n.tr("Bold")) { [weak controller] in
            controller?.wrapSelection(prefix: "**", suffix: "**", placeholder: L10n.tr("bold text"))
        }
        let italic = Self.makeButton(symbol: "italic", label: L10n.tr("Italic")) { [weak controller] in
            controller?.wrapSelection(prefix: "*", suffix: "*", placeholder: L10n.tr("italic text"))
        }
        let checklist = Self.makeButton(symbol: "checklist", label: L10n.tr("Checklist")) { [weak controller] in
            controller?.toggleChecklist()
        }
        let link = Self.makeButton(symbol: "link", label: L10n.tr("Link to note")) { [weak controller] in
            controller?.onRequestLink?()
        }
        let attach = Self.makeButton(symbol: "paperclip", label: L10n.tr("Attach file")) { [weak controller] in
            controller?.onRequestAttach?()
        }
        let undoButton = Self.makeButton(symbol: "arrow.uturn.backward", label: L10n.tr("Undo")) { [weak controller] in
            controller?.undo()
        }
        let redoButton = Self.makeButton(symbol: "arrow.uturn.forward", label: L10n.tr("Redo")) { [weak controller] in
            controller?.redo()
        }

        let views: [UIView] = [
            heading, bold, italic, checklist, link, attach,
            AccessoryDivider(), undoButton, redoButton
        ]
        for view in views {
            stack.addArrangedSubview(view)
        }

        trailingSeparator.backgroundColor = .separator
        blur.contentView.addSubview(trailingSeparator)
        blur.contentView.addSubview(dismissButton)
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override var intrinsicContentSize: CGSize {
        CGSize(width: UIView.noIntrinsicMetric, height: Self.barHeight)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let width = bounds.width
        let height = bounds.height
        let hairline = 1.0 / max(UIScreen.main.scale, 1)

        blur.frame = bounds
        topSeparator.frame = CGRect(x: 0, y: 0, width: width, height: hairline)

        let dismissSize = CGSize(width: 42, height: 40)
        dismissButton.frame = CGRect(
            x: width - 6 - dismissSize.width,
            y: (height - dismissSize.height) / 2,
            width: dismissSize.width,
            height: dismissSize.height
        )
        trailingSeparator.frame = CGRect(
            x: dismissButton.frame.minX - 4 - hairline,
            y: 10,
            width: hairline,
            height: max(0, height - 20)
        )

        let scrollWidth = max(0, trailingSeparator.frame.minX - 4)
        scrollView.frame = CGRect(x: 0, y: 0, width: scrollWidth, height: height)

        let fitted = stack.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
        let rowHeight = min(height, max(44, fitted.height))
        stack.frame = CGRect(x: 8, y: (height - rowHeight) / 2, width: fitted.width, height: rowHeight)
        scrollView.contentSize = CGSize(width: fitted.width + 16, height: height)
    }

    private static func makeButton(symbol: String, label: String, action: @escaping () -> Void) -> UIButton {
        var configuration = UIButton.Configuration.plain()
        configuration.image = UIImage(
            systemName: symbol,
            withConfiguration: UIImage.SymbolConfiguration(pointSize: 16, weight: .medium)
        )
        configuration.baseForegroundColor = .label
        configuration.contentInsets = NSDirectionalEdgeInsets(top: 8, leading: 8, bottom: 8, trailing: 8)
        let button = UIButton(configuration: configuration)
        button.accessibilityLabel = label
        button.addAction(UIAction { _ in action() }, for: .touchUpInside)
        return button
    }

    private static func makeMenuButton(symbol: String, label: String) -> UIButton {
        var configuration = UIButton.Configuration.plain()
        configuration.image = UIImage(
            systemName: symbol,
            withConfiguration: UIImage.SymbolConfiguration(pointSize: 16, weight: .medium)
        )
        configuration.baseForegroundColor = .label
        configuration.contentInsets = NSDirectionalEdgeInsets(top: 8, leading: 8, bottom: 8, trailing: 8)
        let button = UIButton(configuration: configuration)
        button.accessibilityLabel = label
        return button
    }
}

private final class AccessoryDivider: UIView {
    private let line = UIView()

    init() {
        super.init(frame: CGRect(x: 0, y: 0, width: 13, height: 40))
        line.backgroundColor = .separator
        addSubview(line)
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override var intrinsicContentSize: CGSize {
        CGSize(width: 13, height: 40)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let hairline = 1.0 / max(UIScreen.main.scale, 1)
        line.frame = CGRect(
            x: (bounds.width - hairline) / 2,
            y: (bounds.height - 20) / 2,
            width: hairline,
            height: 20
        )
    }
}
