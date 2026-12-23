# The note editor on iOS

Notes on iOS open in `editor-egui`, the desktop app’s editor, drawn with Metal inside a UIKit view. This page explains which part does what, and when the app uses the native text view instead.

## How the parts fit together

One note on screen uses these parts:

- **`EditorHostView`**: picks the Metal editor, or `MarkdownTextView` when Metal isn’t available
- **`RustEditorHostView`**: the UIKit view with the `CAMetalLayer`. It draws on a `CADisplayLink`, passes on touches and keys, and implements `UITextInput` for the keyboard, selection, autocorrection and marked text
- **`MetalEditorEngine`**: calls `MobileEditorSurface` through the generated Swift bindings
- **`MobileEditorSurface`** in `crates/mobile-ffi/src/editor_surface.rs`: owns the egui context, the `editor-egui` editor and the `wgpu` surface
- **`MarkdownEditorController`**: the bar above the keyboard, which works with both editors

`MetalEditorHostBootstrap` registers the Metal editor when the first note opens. The bridge comes from UniFFI, so there is no C interface to keep in step by hand.

## When the native text view opens instead

`MarkdownTextView`, a `UITextView` that shows the note’s Markdown, opens in three cases:

- The app was built without the Rust bridge
- The device or simulator has no Metal device, or the surface can’t be created
- The environment variable `NOURA_DISABLE_METAL_EDITOR` is `1`, which tests use

Both editors read and write the same text binding, so autosave, live collaboration and undo work the same way.

## Rules for changes

Keep these rules when you edit this folder:

- Positions that cross to UIKit are UTF-16 offsets, because `UITextInput` counts that way
- Create the surface from the retained `CAMetalLayer` with a non-sRGB `Bgra8Unorm` format, which the text renderer expects
- Detach the surface before its layer goes away
- Note content and saving stay in `mobile-ffi`. The editor never reads or writes a file
