import SwiftUI
import UIKit

/// UIKit-backed Markdown text editor. Plain Markdown source in a `UITextView`
/// gives native keyboard handling, selection, IME marked text, undo, and
/// Dynamic Type while the formatting bar edits syntax around the selection.
struct MarkdownTextView: UIViewRepresentable {
    @Binding var text: String
    let controller: MarkdownEditorController

    func makeCoordinator() -> Coordinator {
        Coordinator(parent: self)
    }

    func makeUIView(context: Context) -> UITextView {
        let textView = UITextView()
        textView.delegate = context.coordinator
        textView.backgroundColor = .clear
        textView.textColor = .label
        textView.tintColor = UIColor(Theme.brand)
        textView.font = UIFontMetrics(forTextStyle: .body).scaledFont(
            for: UIFont.systemFont(ofSize: 17.5, weight: .regular),
            maximumPointSize: 34
        )
        textView.adjustsFontForContentSizeCategory = true
        textView.textContainerInset = UIEdgeInsets(top: 16, left: 16, bottom: 32, right: 16)
        textView.textContainer.lineFragmentPadding = 0
        textView.alwaysBounceVertical = true
        textView.keyboardDismissMode = .interactive
        textView.autocorrectionType = .yes
        textView.autocapitalizationType = .sentences
        textView.spellCheckingType = .yes
        textView.smartQuotesType = .no
        textView.smartDashesType = .no
        textView.smartInsertDeleteType = .no
        textView.text = text
        textView.inputAccessoryView = controller.makeAccessoryBar()
        controller.textView = textView
        return textView
    }

    func updateUIView(_ textView: UITextView, context: Context) {
        context.coordinator.parent = self
        if textView.inputAccessoryView == nil {
            textView.inputAccessoryView = controller.makeAccessoryBar()
        }
        controller.textView = textView
        // Never overwrite text while an input method has marked text; the
        // marked range belongs to UIKit until composition finishes.
        if textView.markedTextRange == nil, textView.text != text {
            let oldSelection = textView.selectedRange
            textView.text = text
            let length = (text as NSString).length
            let location = min(oldSelection.location, length)
            textView.selectedRange = NSRange(location: location, length: 0)
        }
    }

    final class Coordinator: NSObject, UITextViewDelegate {
        var parent: MarkdownTextView

        init(parent: MarkdownTextView) {
            self.parent = parent
        }

        func textViewDidChange(_ textView: UITextView) {
            if parent.text != textView.text {
                parent.text = textView.text
            }
        }
    }
}
