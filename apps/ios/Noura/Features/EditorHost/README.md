# Editor host seam

The note screen uses the native Markdown editor by default: `MarkdownTextView`
wraps a `UITextView` and `MarkdownEditorController` adds the keyboard accessory
bar and Markdown formatting commands. That editor ships today and needs no Rust
code.

The files in this folder are the seam for the embedded `editor-egui` editor
described in the mobile spec §4.5. They compile now and stay dormant until the
Rust side registers a host. No crate in this branch exposes the C ABI below, so
the native editor remains the default and the Metal host is not enabled.

## What is already here

- `EditorHostRegistry.shared.register(factory:)` lets the bridge provide a
  SwiftUI host for a note. `EditorHostView` switches to it when a factory is
  registered, and falls back to the native editor otherwise.
- `EditorMetalSurfaceView` is a `UIView` whose `layerClass` is `CAMetalLayer`.
  It is driven by a `CADisplayLink` while in a window and keeps the drawable
  size in sync with bounds and screen scale.
- `RustEditorHostView` calls an `EditorEnguiEngine` on attach, resize, each
  frame, and detach. An adapter implements that protocol over the Rust C ABI.

## What `crates/mobile-ffi` needs to provide

The adapter needs functions with roughly this shape (names can change; keep
the calls behind one Swift adapter):

```c
// Create editor state for a note and bind wgpu to the CAMetalLayer pointer.
void *noura_editor_create(const char *note_id, const char *initial_text);
// Hand over the retained CAMetalLayer pointer and drawable size in points.
void noura_editor_attach(void *handle, void *metal_layer, float width, float height, float scale);
void noura_editor_resize(void *handle, float width, float height, float scale);
// One frame, called from CADisplayLink:
// ctx.run_ui(...) -> renderer.update_buffers(...) -> renderer.render(...)
void noura_editor_frame(void *handle);
// Text bridge. Rust writes back the note text after local edits.
void noura_editor_set_text(void *handle, const char *utf8);
const char *noura_editor_take_text(void *handle);
void noura_editor_destroy(void *handle);
```

The adapter registers its factory once at launch. `EditorHostRegistry` is
`@MainActor`; call `register` from the main thread after the engine can create
a surface for the simulator or device GPU.

## Contract details from the spec

- Build the standalone host crate with `wgpu = { version = "30",
  default-features = false, features = ["std", "metal", "wgsl"] }` and
  `egui` with `default_fonts`. `CoreAnimationLayer` and the font database are
  gated behind those features.
- Use `wgpu::SurfaceTargetUnsafe::CoreAnimationLayer` with the retained
  `CAMetalLayer` pointer and a non-sRGB `Bgra8Unorm` surface format, matching
  `glyphon`'s `ColorMode::Web`.
- Initialize with `register_font_system` and
  `register_render_callback_resources`, then drive frames through
  `ctx.run_ui(...)`, `renderer.update_buffers(...)`, and
  `renderer.render(...)`.
- Forward both `Pointer` and `Touch` events, including `TouchPhase::Cancel` when
  UIKit preempts a gesture, and use `will_consume_touch`,
  `touches_interactive_element`, and `reorder_armed` for gesture arbitration.
- Bridge `UITextInput` with `apply_platform_event`, `apply_platform(event, reveal)`,
  buffer-backed `platform_marked`, `cursor_line`, `selection_rects`,
  `pos_to_char_offset`, `lines_from`, `region_to_range`, and the
  `text_updated` / `selection_updated` / `scroll_updated` flags. `editor-egui`
  already suppresses its own caret and selection on iOS; UIKit draws the caret,
  loupe, and handles.
- Keep the SwiftUI chrome: navigation bar with title, save state, Properties,
  and Share, plus the keyboard accessory commands. The native accessory bar
  can call the same `EditorEnguiEngine` formatting commands once exposed.

## Wiring end to end

1. Build `crates/mobile-ffi` for `aarch64-apple-ios-sim` (and the device target).
2. Run `apps/ios/scripts/sync-mobile-ffi.sh` to copy the static library and
   generated bindings and enable `MOBILE_FFI_ENABLED`.
3. Add a Swift adapter file under this folder that conforms to
   `EditorEnguiEngine`, exposes the `UITextInput` responder view, and calls
   `EditorHostRegistry.shared.register { noteID, text in ... }` at launch.
4. Build the `Noura` scheme and open a note. `EditorHostView` mounts the Metal
   surface in place of the `UITextView`.
