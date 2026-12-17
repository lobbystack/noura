import SwiftUI

/// The editing surface inside `NoteEditorView`.
///
/// Uses the Metal `editor-egui` host when `mobile-ffi` and Metal are
/// available, and falls back gracefully to the native `MarkdownTextView`
/// when Metal is unavailable (e.g. headless CI) or disabled for fallback testing.
struct EditorHostView: View {
    @Binding var text: String
    let noteID: String
    let controller: MarkdownEditorController

    @State private var useRustHost: Bool
    @State private var metalUnavailable = false

    init(text: Binding<String>, noteID: String, controller: MarkdownEditorController) {
        self._text = text
        self.noteID = noteID
        self.controller = controller
        #if MOBILE_FFI_ENABLED
        MetalEditorHostBootstrap.registerIfAvailable()
        #endif
        _useRustHost = State(initialValue: EditorHostRegistry.shared.isAvailable)
    }

    var body: some View {
        Group {
            if useRustHost,
               !metalUnavailable,
               let host = EditorHostRegistry.shared.makeHost(
                   noteID: noteID,
                   text: $text,
                   controller: controller,
                   onUnavailable: {
                       metalUnavailable = true
                   }
               ) {
                host
            } else {
                MarkdownTextView(text: $text, controller: controller)
            }
        }
        .onAppear {
            #if MOBILE_FFI_ENABLED
            MetalEditorHostBootstrap.registerIfAvailable()
            #endif
            useRustHost = EditorHostRegistry.shared.isAvailable
        }
    }
}
