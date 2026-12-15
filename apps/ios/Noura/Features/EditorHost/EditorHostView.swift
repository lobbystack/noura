import SwiftUI

/// The editing surface inside `NoteEditorView`.
///
/// The native `MarkdownTextView` is the default. If the Rust bridge registers
/// an editor-egui host with `EditorHostRegistry` (see `RustEditorHost.swift`
/// and `README.md` in this folder), the same screen renders the shared Rust
/// editor instead. The surrounding note chrome, autosave, properties, and
/// keyboard commands stay in SwiftUI either way.
struct EditorHostView: View {
    @Binding var text: String
    let noteID: String
    let controller: MarkdownEditorController

    @State private var useRustHost = EditorHostRegistry.shared.isAvailable

    var body: some View {
        Group {
            if useRustHost, let host = EditorHostRegistry.shared.makeHost(noteID: noteID, text: $text) {
                host
            } else {
                MarkdownTextView(text: $text, controller: controller)
            }
        }
        .onAppear {
            useRustHost = EditorHostRegistry.shared.isAvailable
        }
    }
}
