//! Metal (`CAMetalLayer` + `wgpu`) and `UITextInput` bridge for `editor-egui`.
//!
//! `MobileEditorSurface` owns an `egui::Context`, an `editor_egui::Editor`,
//! and (once attached on Apple platforms) a `wgpu` Metal surface +
//! `egui_wgpu::Renderer` + `glyphon` callback resources.
//!
//! All text, selection, and marked-text indices exposed across UniFFI use
//! UTF-16 code unit offsets matching UIKit's `UITextInput`, translated cleanly
//! to and from `editor-core`'s `Grapheme` and `Byte` offsets via `UnicodeSegs`.

use std::collections::VecDeque;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context as TaskContext, Poll, Wake, Waker};
use std::time::Instant;

use editor_core::commands::Format;
use editor_core::offset_types::{Byte, Grapheme, RangeExt as _};
use editor_core::unicode_segs::UnicodeSegs;
use editor_egui::input::{Advance, Event, Increment, Location, Region};
use editor_egui::{Editor, MdConfig};
use egui::{
    Color32, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect,
    TouchDeviceId, TouchId, TouchPhase, Vec2, ViewportId, ViewportInfo, Visuals,
};
use glyphon::FontSystem;

use crate::types::MobileError;

/// Configuration for creating a [`MobileEditorSurface`].
#[derive(Debug, Clone, uniffi::Record)]
pub struct EditorSurfaceConfig {
    pub note_id: String,
    pub initial_text: String,
    /// File extension (`"md"` for Markdown live preview, `"txt"` for source).
    pub ext: String,
    pub readonly: bool,
    pub dark_mode: bool,
}

/// Rectangle in view point coordinates.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct EditorRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A UTF-16 code unit range (`start <= end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct EditorTextRange {
    pub start: u32,
    pub end: u32,
}

/// Selection endpoints in UTF-16 code units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct EditorSelectionState {
    pub anchor: u32,
    pub caret: u32,
}

/// UIKit touch phases mapped to `egui::TouchPhase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EditorTouchPhase {
    Began,
    Moved,
    Ended,
    Cancelled,
}

/// Hardware keyboard modifiers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, uniffi::Record)]
pub struct EditorKeyModifiers {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub command: bool,
}

/// Formatting actions triggered from the keyboard accessory bar or shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EditorFormatKind {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Code,
    Link,
    BulletList,
    NumberedList,
    CheckList,
    BlockQuote,
    Heading { level: u8 },
    ToggleTaskLine,
    Indent,
    Outdent,
}

/// A link tapped inside the note.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EditorOpenedLink {
    pub url: String,
    pub wikilink: bool,
    pub new_tab: bool,
}

/// Summary returned after rendering or stepping one editor frame.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EditorFrameResult {
    pub rendered: bool,
    pub text_updated: bool,
    pub selection_updated: bool,
    pub scroll_updated: bool,
    pub needs_repaint: bool,
    pub selection: EditorSelectionState,
    pub marked: Option<EditorTextRange>,
    pub opened_links: Vec<EditorOpenedLink>,
}

#[cfg(target_vendor = "apple")]
struct MetalGpuState {
    // Drop order is critical: release the egui renderer and wgpu surface
    // before the queue, device, and instance, and before Swift releases the
    // underlying CAMetalLayer.
    renderer: egui_wgpu::Renderer,
    surface: wgpu::Surface<'static>,
    queue: wgpu::Queue,
    device: wgpu::Device,
    _instance: wgpu::Instance,
    config: wgpu::SurfaceConfiguration,
    pending_free_textures: Vec<egui::TextureId>,
}

struct SurfaceInner {
    ctx: egui::Context,
    font_system: Arc<Mutex<FontSystem>>,
    editor: Editor,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
    dark_mode: bool,
    focused: bool,
    started_at: Instant,
    pending_events: VecDeque<egui::Event>,
    current_modifiers: Modifiers,
    needs_repaint: bool,
    /// Where the last frame drew links and other things that take a touch.
    /// A touch finds them a frame later.
    drawn_targets: Vec<Rect>,
    #[cfg(target_vendor = "apple")]
    gpu: Option<MetalGpuState>,
}

impl SurfaceInner {
    fn sync_visuals(&mut self) {
        let want_dark = self.dark_mode;
        if self.ctx.global_style().visuals.dark_mode != want_dark {
            self.ctx.set_visuals(if want_dark {
                Visuals::dark()
            } else {
                Visuals::light()
            });
        }
    }

    fn sync_selection_reveal(&mut self) {
        let id = self.editor.id();
        if self.focused && !self.editor.focused(&self.ctx) {
            self.editor.focus(&self.ctx);
        } else if !self.focused && self.editor.focused(&self.ctx) {
            self.editor.surrender_focus(&self.ctx);
        }
        let want_reveal = (!self.editor.edit.renderer.readonly
            && self.ctx.memory(|m| m.has_focus(id)))
        .then_some(self.editor.selection());
        if self.editor.edit.renderer.reveal_selection != want_reveal {
            self.editor.edit.renderer.reveal_selection = want_reveal;
            self.editor.edit.renderer.bump_reveal_seq();
        }
    }

    fn build_raw_input(&mut self) -> RawInput {
        let w = self.width_pt.max(1.0);
        let h = self.height_pt.max(1.0);
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
            time: Some(self.started_at.elapsed().as_secs_f64()),
            focused: self.focused,
            events: self.pending_events.drain(..).collect(),
            ..Default::default()
        };
        let mut raw = raw;
        raw.viewports.insert(
            ViewportId::ROOT,
            ViewportInfo {
                native_pixels_per_point: Some(self.scale.max(1.0)),
                ..Default::default()
            },
        );
        raw
    }

    fn run_ui_pass(&mut self) -> (egui::FullOutput, editor_egui::Response) {
        self.sync_visuals();
        self.sync_selection_reveal();
        self.ctx.set_pixels_per_point(self.scale.max(1.0));
        let raw_input = self.build_raw_input();
        let mut editor_resp = editor_egui::Response::default();
        let output = self.ctx.run_ui(raw_input, |ui| {
            let max_rect = ui.max_rect();
            ui.painter()
                .rect_filled(max_rect, 0.0, self.editor.edit.renderer.theme.neutral_bg());
            editor_resp = self.editor.show(ui);
        });
        (output, editor_resp)
    }

    /// Runs an egui layout pass immediately after a synchronous `UITextInput`
    /// mutation so `caretRect` and `selectionRects` see up-to-date fragments
    /// before the next `CADisplayLink` tick, without dropping texture deltas.
    fn sync_layout_now(&mut self) {
        if self.width_pt <= 0.0 || self.height_pt <= 0.0 {
            return;
        }
        let (mut output, _) = self.run_ui_pass();
        #[cfg(target_vendor = "apple")]
        if let Some(gpu) = self.gpu.as_mut() {
            for (id, deltas) in &output.textures_delta.set {
                for delta in deltas {
                    gpu.renderer
                        .update_texture(&gpu.device, &gpu.queue, *id, delta);
                }
            }
            gpu.pending_free_textures
                .extend(output.textures_delta.free.iter().copied());
            // Dropping deltas that aren't cleared panics in a debug build.
            output.textures_delta.clear();
        } else {
            output.drop_without_applying_deltas();
        }
        #[cfg(not(target_vendor = "apple"))]
        {
            output.drop_without_applying_deltas();
        }
        self.needs_repaint = true;
    }

    fn current_selection_utf16(&self) -> EditorSelectionState {
        let text = self.editor.text();
        let segs = &self.editor.edit.renderer.buffer.current.segs;
        let (anchor, caret) = self.editor.selection();
        EditorSelectionState {
            anchor: grapheme_to_utf16(text, segs, anchor),
            caret: grapheme_to_utf16(text, segs, caret),
        }
    }

    fn current_marked_utf16(&self) -> Option<EditorTextRange> {
        let range = self.editor.edit.renderer.platform_marked?;
        let text = self.editor.text();
        let segs = &self.editor.edit.renderer.buffer.current.segs;
        let start = grapheme_to_utf16(text, segs, range.start());
        let end = grapheme_to_utf16(text, segs, range.end());
        Some(EditorTextRange { start, end })
    }
}

/// Hosts `editor-egui` on an iOS `CAMetalLayer` via `wgpu` + `egui-wgpu` and
/// bridges UIKit touch and `UITextInput` events.
#[derive(uniffi::Object)]
pub struct MobileEditorSurface {
    inner: Mutex<SurfaceInner>,
}

#[uniffi::export]
impl MobileEditorSurface {
    /// Creates an editor surface for a note. Metal is not initialized until
    /// [`Self::attach_metal_layer`] is called, so text and layout queries work
    /// even in headless tests or before the view enters a window.
    #[uniffi::constructor]
    pub fn new(config: EditorSurfaceConfig) -> Arc<Self> {
        let ctx = egui::Context::default();
        ctx.set_os(egui::os::OperatingSystem::IOS);
        ctx.set_visuals(if config.dark_mode {
            Visuals::dark()
        } else {
            Visuals::light()
        });
        // The note sits on the screen's own background, which is black in the
        // dark appearance.
        editor_egui::set_theme(
            &ctx,
            editor_egui::EditorTheme {
                background: Color32::BLACK,
                ..editor_egui::EditorTheme::dark()
            },
        );
        let font_system = Arc::new(Mutex::new(crate::fonts::font_system()));
        editor_egui::install_font_system(&ctx, Arc::clone(&font_system));
        let md_config = MdConfig {
            readonly: config.readonly,
            ext: if config.ext.trim().is_empty() {
                "md".to_owned()
            } else {
                config.ext
            },
            toolbar: false,
            label: "Note text".to_owned(),
            mac_keys: Some(true),
            frontmatter: true,
        };
        let editor = Editor::new(&ctx, &config.initial_text, md_config);
        Arc::new(Self {
            inner: Mutex::new(SurfaceInner {
                ctx,
                font_system,
                editor,
                width_pt: 0.0,
                height_pt: 0.0,
                scale: 1.0,
                dark_mode: config.dark_mode,
                focused: false,
                started_at: Instant::now(),
                pending_events: VecDeque::new(),
                current_modifiers: Modifiers::default(),
                needs_repaint: true,
                drawn_targets: Vec::new(),
                #[cfg(target_vendor = "apple")]
                gpu: None,
            }),
        })
    }

    /// Draws and follows the note's links as `links` answers them.
    pub fn set_links(&self, links: Arc<crate::MobileNoteLinks>) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .editor
            .set_link_resolver(Box::new(crate::note_links::EditorLinks(links)));
        inner.needs_repaint = true;
    }

    /// Attaches a `CAMetalLayer` pointer to `wgpu` Metal and `egui_wgpu`.
    ///
    /// Returns `Ok(true)` if Metal initialized, or `Ok(false)` when Metal is
    /// unavailable (e.g. headless CI) so the host can fall back cleanly.
    ///
    /// # Safety contract for `metal_layer_ptr`
    ///
    /// `metal_layer_ptr` must be `0` (returns `InvalidInput`) or a valid,
    /// non-null Objective-C `CAMetalLayer *` retained by the caller until
    /// [`Self::detach`] returns or this object is dropped.
    pub fn attach_metal_layer(
        &self,
        metal_layer_ptr: u64,
        width_pt: f32,
        height_pt: f32,
        scale: f32,
    ) -> Result<bool, MobileError> {
        if metal_layer_ptr == 0 {
            return Err(MobileError::InvalidInput {
                message: "metal_layer_ptr must be non-null.".to_owned(),
            });
        }
        if !width_pt.is_finite()
            || !height_pt.is_finite()
            || !scale.is_finite()
            || width_pt <= 0.0
            || height_pt <= 0.0
            || scale <= 0.0
        {
            return Err(MobileError::InvalidInput {
                message: "Editor surface dimensions and scale must be positive.".to_owned(),
            });
        }

        #[cfg(target_vendor = "apple")]
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            // Tear down any previous GPU state before creating a new surface.
            inner.gpu = None;
            inner.width_pt = width_pt;
            inner.height_pt = height_pt;
            inner.scale = scale;

            match create_metal_gpu_state(
                metal_layer_ptr,
                width_pt,
                height_pt,
                scale,
                Arc::clone(&inner.font_system),
            ) {
                Some(gpu) => {
                    inner.gpu = Some(gpu);
                    inner.needs_repaint = true;
                    Ok(true)
                }
                None => Ok(false),
            }
        }

        #[cfg(not(target_vendor = "apple"))]
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.width_pt = width_pt;
            inner.height_pt = height_pt;
            inner.scale = scale;
            Ok(false)
        }
    }

    /// Returns whether a Metal `wgpu` surface is currently attached.
    pub fn is_metal_attached(&self) -> bool {
        #[cfg(target_vendor = "apple")]
        {
            self.inner
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .gpu
                .is_some()
        }
        #[cfg(not(target_vendor = "apple"))]
        {
            false
        }
    }

    /// Tears down the `wgpu` Metal surface and renderer before the caller
    /// releases its `CAMetalLayer`.
    pub fn detach(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(target_vendor = "apple")]
        {
            inner.gpu = None;
        }
        inner.pending_events.clear();
    }

    /// Updates the surface size in points and display scale factor.
    pub fn resize(&self, width_pt: f32, height_pt: f32, scale: f32) {
        if !width_pt.is_finite()
            || !height_pt.is_finite()
            || !scale.is_finite()
            || width_pt <= 0.0
            || height_pt <= 0.0
            || scale <= 0.0
        {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.width_pt = width_pt;
        inner.height_pt = height_pt;
        inner.scale = scale;
        inner.ctx.set_pixels_per_point(scale);
        #[cfg(target_vendor = "apple")]
        if let Some(gpu) = inner.gpu.as_mut() {
            let px_w = ((width_pt * scale).round() as u32).max(1);
            let px_h = ((height_pt * scale).round() as u32).max(1);
            if gpu.config.width != px_w || gpu.config.height != px_h {
                gpu.config.width = px_w;
                gpu.config.height = px_h;
                gpu.surface.configure(&gpu.device, &gpu.config);
            }
        }
        inner.needs_repaint = true;
    }

    /// Runs one `editor-egui` frame and, when Metal is attached, draws and
    /// presents it to the `CAMetalLayer`.
    pub fn render_frame(&self) -> EditorFrameResult {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.width_pt <= 0.0 || inner.height_pt <= 0.0 {
            return EditorFrameResult {
                rendered: false,
                text_updated: false,
                selection_updated: false,
                scroll_updated: false,
                needs_repaint: false,
                selection: inner.current_selection_utf16(),
                marked: inner.current_marked_utf16(),
                opened_links: Vec::new(),
            };
        }

        let (output, editor_resp) = inner.run_ui_pass();
        let mut rendered = false;
        let mut missed_frame = false;
        let scroll_active = inner.editor.edit.scroll_area_velocity.abs().max_elem() > 0.0;
        let platform_repaint =
            !output.platform_output.requested_discard() && inner.ctx.has_requested_repaint();

        #[cfg(target_vendor = "apple")]
        if inner.gpu.is_some() {
            let shapes = output.shapes;
            let mut textures_delta = output.textures_delta;
            let ppp = output.pixels_per_point;
            let primitives = inner.ctx.tessellate(shapes, ppp);
            let bg = inner.editor.edit.renderer.theme.neutral_bg();

            if let Some(gpu) = inner.gpu.as_mut() {
                for (id, deltas) in &textures_delta.set {
                    for delta in deltas {
                        gpu.renderer
                            .update_texture(&gpu.device, &gpu.queue, *id, delta);
                    }
                }

                let mut reconfigure_after = false;
                let frame = match gpu.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(frame) => Some(frame),
                    wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                        reconfigure_after = true;
                        Some(frame)
                    }
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        gpu.surface.configure(&gpu.device, &gpu.config);
                        None
                    }
                    wgpu::CurrentSurfaceTexture::Timeout
                    | wgpu::CurrentSurfaceTexture::Occluded
                    | wgpu::CurrentSurfaceTexture::Validation => None,
                };

                missed_frame = frame.is_none();
                if let Some(frame) = frame {
                    let view = frame
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor::default());
                    let screen = egui_wgpu::ScreenDescriptor {
                        size_in_pixels: [gpu.config.width, gpu.config.height],
                        pixels_per_point: ppp,
                    };
                    let mut encoder =
                        gpu.device
                            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                label: Some("noura-editor-metal-encoder"),
                            });
                    let callbacks = gpu.renderer.update_buffers(
                        &gpu.device,
                        &gpu.queue,
                        &mut encoder,
                        &primitives,
                        &screen,
                    );
                    let clear_color = wgpu::Color {
                        r: f64::from(bg.r()) / 255.0,
                        g: f64::from(bg.g()) / 255.0,
                        b: f64::from(bg.b()) / 255.0,
                        a: 1.0,
                    };
                    {
                        let mut pass = encoder
                            .begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("noura-editor-metal-pass"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &view,
                                    resolve_target: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(clear_color),
                                        store: wgpu::StoreOp::Store,
                                    },
                                    depth_slice: None,
                                })],
                                ..Default::default()
                            })
                            .forget_lifetime();
                        gpu.renderer.render(&mut pass, &primitives, &screen);
                    }
                    gpu.queue
                        .submit(callbacks.into_iter().chain([encoder.finish()]));
                    gpu.queue.present(frame);
                    rendered = true;
                    if reconfigure_after {
                        gpu.surface.configure(&gpu.device, &gpu.config);
                    }
                }

                for id in gpu.pending_free_textures.drain(..) {
                    gpu.renderer.free_texture(&id);
                }
                for id in &textures_delta.free {
                    gpu.renderer.free_texture(id);
                }
            }
            textures_delta.clear();
        } else {
            output.drop_without_applying_deltas();
        }

        #[cfg(not(target_vendor = "apple"))]
        {
            output.drop_without_applying_deltas();
        }

        let drawn_targets = inner.editor.edit.renderer.drawn_targets();
        let targets_moved = drawn_targets != inner.drawn_targets;
        inner.drawn_targets = drawn_targets;

        let needs_repaint = scroll_active
            || targets_moved
            || missed_frame
            || platform_repaint
            || editor_resp.text_updated
            || editor_resp.selection_updated
            || editor_resp.scroll_updated;
        inner.needs_repaint = needs_repaint;

        let opened_links = editor_resp
            .opened_links
            .into_iter()
            .map(|link| EditorOpenedLink {
                url: link.target,
                wikilink: link.wikilink,
                new_tab: link.new_tab,
            })
            .collect();

        EditorFrameResult {
            rendered,
            text_updated: editor_resp.text_updated,
            selection_updated: editor_resp.selection_updated,
            scroll_updated: editor_resp.scroll_updated,
            needs_repaint,
            selection: inner.current_selection_utf16(),
            marked: inner.current_marked_utf16(),
            opened_links,
        }
    }

    pub fn set_dark_mode(&self, dark_mode: bool) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.dark_mode != dark_mode {
            inner.dark_mode = dark_mode;
            inner.needs_repaint = true;
        }
    }

    pub fn set_focused(&self, focused: bool) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.focused != focused {
            inner.focused = focused;
            inner.sync_selection_reveal();
            inner.needs_repaint = true;
        }
    }

    pub fn set_readonly(&self, readonly: bool) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.readonly != readonly {
            inner.editor.edit.renderer.readonly = readonly;
            inner.sync_selection_reveal();
            inner.needs_repaint = true;
        }
    }

    pub fn set_text_size(&self, points: f32) {
        if !points.is_finite() {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.editor.set_text_size(points.clamp(12.0, 34.0));
        inner.needs_repaint = true;
    }

    pub fn text_size(&self) -> f32 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .editor
            .edit
            .renderer
            .layout
            .row_height
    }

    /// Forwards a UIKit touch (and matching primary pointer events for egui
    /// widgets/scrolling).
    pub fn touch_event(
        &self,
        touch_id: u64,
        phase: EditorTouchPhase,
        x: f32,
        y: f32,
        is_primary: bool,
    ) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let pos = Pos2::new(x, y);
        let egui_phase = match phase {
            EditorTouchPhase::Began => TouchPhase::Start,
            EditorTouchPhase::Moved => TouchPhase::Move,
            EditorTouchPhase::Ended => TouchPhase::End,
            EditorTouchPhase::Cancelled => TouchPhase::Cancel,
        };
        inner.pending_events.push_back(egui::Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(touch_id),
            phase: egui_phase,
            pos,
            force: None,
        });
        if is_primary {
            let modifiers = inner.current_modifiers;
            match phase {
                EditorTouchPhase::Began => {
                    inner
                        .pending_events
                        .push_back(egui::Event::PointerMoved(pos));
                    inner.pending_events.push_back(egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers,
                    });
                }
                EditorTouchPhase::Moved => {
                    inner
                        .pending_events
                        .push_back(egui::Event::PointerMoved(pos));
                }
                EditorTouchPhase::Ended => {
                    inner
                        .pending_events
                        .push_back(egui::Event::PointerMoved(pos));
                    inner.pending_events.push_back(egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers,
                    });
                    inner.pending_events.push_back(egui::Event::PointerGone);
                }
                EditorTouchPhase::Cancelled => {
                    inner.pending_events.push_back(egui::Event::PointerGone);
                }
            }
        }
        inner.needs_repaint = true;
    }

    /// Forwards a wheel/trackpad scroll delta in points.
    pub fn scroll_delta(&self, dx: f32, dy: f32) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let modifiers = inner.current_modifiers;
        inner.pending_events.push_back(egui::Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(dx, dy),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Trackpad,
            modifiers,
        });
        inner.needs_repaint = true;
    }

    /// Returns whether `editor-egui` owns the touch at `(x, y)` (checkbox,
    /// link, scrollbar, momentum scroll in flight, or armed list reorder).
    pub fn will_consume_touch(&self, x: f32, y: f32) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .editor
            .will_consume_touch(Pos2::new(x, y))
    }

    /// Returns whether `(x, y)` hits an interactive Markdown element.
    pub fn touches_interactive_element(&self, x: f32, y: f32) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .editor
            .touches_interactive_element(Pos2::new(x, y))
    }

    // --- Text & selection state ---

    /// Exact note text in UTF-8. Unchanged notes remain byte-for-byte identical.
    pub fn text(&self) -> String {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .editor
            .text()
            .to_owned()
    }

    pub fn has_text(&self) -> bool {
        !self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .editor
            .text()
            .is_empty()
    }

    pub fn utf16_length(&self) -> u32 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        u32::try_from(inner.editor.text().encode_utf16().count()).unwrap_or(u32::MAX)
    }

    /// Replaces the buffer text when `text` differs from the current contents.
    /// Returns `true` when the text actually changed.
    pub fn set_text(&self, text: String) -> bool {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.text() == text {
            return false;
        }
        inner.editor.edit.renderer.platform_marked = None;
        inner.editor.edit.set_text(&text);
        inner.sync_layout_now();
        true
    }

    /// Merges an external/disk/collab version of the note into the live buffer.
    pub fn apply_external_text(&self, text: String) -> bool {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.text() == text {
            return false;
        }
        inner.editor.edit.renderer.platform_marked = None;
        inner.editor.apply_disk_version(text);
        inner.editor.edit.renderer.parse();
        inner.sync_layout_now();
        true
    }

    // --- UITextInput synchronous bridge ---

    pub fn text_in_utf16_range(&self, start: u32, end: u32) -> String {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let text = inner.editor.text();
        let (lo, hi) = (start.min(end) as usize, start.max(end) as usize);
        let lo_byte = utf16_to_byte(text, lo);
        let hi_byte = utf16_to_byte(text, hi);
        text[lo_byte..hi_byte].to_owned()
    }

    pub fn replace_utf16_range(&self, start: u32, end: u32, text: String) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.readonly {
            return;
        }
        let (start_g, end_g) = {
            let current = inner.editor.text();
            let segs = &inner.editor.edit.renderer.buffer.current.segs;
            (
                utf16_to_grapheme(current, segs, start.min(end) as usize),
                utf16_to_grapheme(current, segs, start.max(end) as usize),
            )
        };
        inner.editor.edit.renderer.platform_marked = None;
        inner.editor.edit.apply_platform_event(Event::Replace {
            region: Region::BetweenLocations {
                start: Location::Grapheme(start_g),
                end: Location::Grapheme(end_g),
            },
            text,
            advance_cursor: true,
        });
        inner.sync_layout_now();
    }

    pub fn insert_text(&self, text: String) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.readonly {
            return;
        }
        if let Some(marked) = inner.editor.edit.renderer.platform_marked.take() {
            inner.editor.edit.apply_platform_event(Event::Replace {
                region: Region::BetweenLocations {
                    start: Location::Grapheme(marked.start()),
                    end: Location::Grapheme(marked.end()),
                },
                text,
                advance_cursor: true,
            });
        } else if text == "\n" {
            inner
                .editor
                .edit
                .apply_platform_event(Event::Newline { shift: false });
        } else {
            inner.editor.edit.apply_platform_event(Event::Replace {
                region: Region::Selection,
                text,
                advance_cursor: true,
            });
        }
        inner.sync_layout_now();
    }

    pub fn insert_newline(&self, shift: bool) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.readonly {
            return;
        }
        inner.editor.edit.renderer.platform_marked = None;
        inner
            .editor
            .edit
            .apply_platform_event(Event::Newline { shift });
        inner.sync_layout_now();
    }

    pub fn delete_backward(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.readonly {
            return;
        }
        let had_marked = inner.editor.edit.renderer.platform_marked;
        inner.editor.edit.apply_platform_event(Event::Delete {
            region: Region::SelectionOrAdvance {
                advance: Advance::By(Increment::Char),
                backwards: true,
            },
        });
        if let Some((ms, me)) = had_marked {
            let last = inner
                .editor
                .edit
                .renderer
                .buffer
                .current
                .segs
                .last_cursor_position();
            let new_end = me.0.saturating_sub(1).min(last.0);
            if new_end <= ms.0 {
                inner.editor.edit.renderer.platform_marked = None;
            } else {
                inner.editor.edit.renderer.platform_marked = Some((ms, Grapheme(new_end)));
            }
        }
        inner.sync_layout_now();
    }

    pub fn set_marked_text(
        &self,
        marked_text: String,
        selected_start_utf16: u32,
        selected_length_utf16: u32,
    ) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.readonly {
            return;
        }
        let (target_start, target_end) =
            if let Some(marked) = inner.editor.edit.renderer.platform_marked {
                (marked.start(), marked.end())
            } else {
                let sel = inner.editor.selection();
                (sel.start(), sel.end())
            };

        let target_start_utf16 = {
            let current = inner.editor.text();
            let segs = &inner.editor.edit.renderer.buffer.current.segs;
            grapheme_to_utf16(current, segs, target_start) as usize
        };

        inner.editor.edit.apply_platform_event(Event::Replace {
            region: Region::BetweenLocations {
                start: Location::Grapheme(target_start),
                end: Location::Grapheme(target_end),
            },
            text: marked_text.clone(),
            advance_cursor: false,
        });

        if marked_text.is_empty() {
            inner.editor.edit.renderer.platform_marked = None;
            inner.editor.edit.apply_platform_event(Event::Select {
                region: Region::Location(Location::Grapheme(target_start)),
            });
        } else {
            let marked_utf16_len = marked_text.encode_utf16().count();
            let marked_end_utf16 = target_start_utf16 + marked_utf16_len;
            let sel_s_utf16 =
                target_start_utf16 + (selected_start_utf16 as usize).min(marked_utf16_len);
            let sel_e_utf16 = target_start_utf16
                + ((selected_start_utf16 as usize) + (selected_length_utf16 as usize))
                    .min(marked_utf16_len);

            let (marked_end_g, sel_s_g, sel_e_g) = {
                let current = inner.editor.text();
                let segs = &inner.editor.edit.renderer.buffer.current.segs;
                (
                    utf16_to_grapheme(current, segs, marked_end_utf16),
                    utf16_to_grapheme(current, segs, sel_s_utf16),
                    utf16_to_grapheme(current, segs, sel_e_utf16),
                )
            };

            inner.editor.edit.renderer.platform_marked = Some((target_start, marked_end_g));
            inner.editor.edit.apply_platform_event(Event::Select {
                region: Region::BetweenLocations {
                    start: Location::Grapheme(sel_s_g),
                    end: Location::Grapheme(sel_e_g),
                },
            });
        }
        inner.sync_layout_now();
    }

    pub fn unmark_text(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.platform_marked.take().is_some() {
            inner.sync_layout_now();
        }
    }

    pub fn marked_range_utf16(&self) -> Option<EditorTextRange> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_marked_utf16()
    }

    pub fn selected_range_utf16(&self) -> EditorSelectionState {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_selection_utf16()
    }

    pub fn set_selected_range_utf16(&self, anchor: u32, caret: u32, reveal: bool) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (anchor_g, caret_g) = {
            let current = inner.editor.text();
            let segs = &inner.editor.edit.renderer.buffer.current.segs;
            (
                utf16_to_grapheme(current, segs, anchor as usize),
                utf16_to_grapheme(current, segs, caret as usize),
            )
        };
        inner.editor.edit.apply_platform(
            Event::Select {
                region: Region::BetweenLocations {
                    start: Location::Grapheme(anchor_g),
                    end: Location::Grapheme(caret_g),
                },
            },
            reveal,
        );
        inner.sync_layout_now();
    }

    pub fn caret_rect_utf16(&self, utf16_offset: u32) -> EditorRect {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let g = {
            let text = inner.editor.text();
            let segs = &inner.editor.edit.renderer.buffer.current.segs;
            utf16_to_grapheme(text, segs, utf16_offset as usize)
        };
        if let Some([top, bottom]) = inner.editor.edit.cursor_line(g) {
            EditorRect {
                x: top.x,
                y: top.y,
                width: 2.0,
                height: (bottom.y - top.y).max(16.0),
            }
        } else {
            let layout = &inner.editor.edit.renderer.layout;
            EditorRect {
                x: layout.margin,
                y: layout.margin,
                width: 2.0,
                height: layout.row_height.max(16.0),
            }
        }
    }

    pub fn selection_rects_utf16(&self, start: u32, end: u32) -> Vec<EditorRect> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (start_g, end_g) = {
            let text = inner.editor.text();
            let segs = &inner.editor.edit.renderer.buffer.current.segs;
            (
                utf16_to_grapheme(text, segs, start.min(end) as usize),
                utf16_to_grapheme(text, segs, start.max(end) as usize),
            )
        };
        inner
            .editor
            .edit
            .selection_rects((start_g, end_g))
            .into_iter()
            .map(|r| EditorRect {
                x: r.min.x,
                y: r.min.y,
                width: r.width(),
                height: r.height(),
            })
            .collect()
    }

    pub fn closest_position_utf16(&self, x: f32, y: f32) -> u32 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let g = inner
            .editor
            .edit
            .renderer
            .text_layout()
            .pos_to_char_offset(Pos2::new(x, y));
        let text = inner.editor.text();
        let segs = &inner.editor.edit.renderer.buffer.current.segs;
        grapheme_to_utf16(text, segs, g)
    }

    pub fn move_lines_utf16(&self, utf16_offset: u32, lines: u32, backwards: bool) -> u32 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let text = inner.editor.text();
        let segs = &inner.editor.edit.renderer.buffer.current.segs;
        let g = utf16_to_grapheme(text, segs, utf16_offset as usize);
        let moved = inner.editor.edit.lines_from(g, lines as usize, backwards);
        grapheme_to_utf16(text, segs, moved)
    }

    pub fn apply_format(&self, format: EditorFormatKind) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let event = match format {
            EditorFormatKind::Bold => Event::Format(Format::Bold),
            EditorFormatKind::Italic => Event::Format(Format::Italic),
            EditorFormatKind::Underline => Event::Format(Format::Underline),
            EditorFormatKind::Strikethrough => Event::Format(Format::Strikethrough),
            EditorFormatKind::Code => Event::Format(Format::Code),
            EditorFormatKind::Link => Event::Format(Format::Link),
            EditorFormatKind::BulletList => Event::Format(Format::BulletList),
            EditorFormatKind::NumberedList => Event::Format(Format::NumberedList),
            EditorFormatKind::CheckList => Event::Format(Format::CheckList),
            EditorFormatKind::BlockQuote => Event::Format(Format::BlockQuote),
            EditorFormatKind::Heading { level } => Event::Format(Format::Heading(level)),
            EditorFormatKind::ToggleTaskLine => Event::ToggleTaskLine,
            EditorFormatKind::Indent => Event::Indent { deindent: false },
            EditorFormatKind::Outdent => Event::Indent { deindent: true },
        };
        inner.editor.edit.apply_platform_event(event);
        inner.sync_layout_now();
    }

    pub fn undo(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.editor.edit.renderer.platform_marked = None;
        inner.editor.edit.apply_platform_event(Event::Undo);
        inner.sync_layout_now();
    }

    pub fn redo(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.editor.edit.renderer.platform_marked = None;
        inner.editor.edit.apply_platform_event(Event::Redo);
        inner.sync_layout_now();
    }

    pub fn paste_text(&self, text: String) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.editor.edit.renderer.readonly {
            return;
        }
        inner.editor.edit.renderer.platform_marked = None;
        if let Some(event) = inner.editor.edit.paste_event(text) {
            inner.editor.edit.apply_platform_event(event);
            inner.sync_layout_now();
        }
    }

    pub fn key_event(&self, key_name: String, modifiers: EditorKeyModifiers) -> bool {
        let Some(key) = map_key_name(&key_name) else {
            return false;
        };
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mods = Modifiers {
            alt: modifiers.alt,
            ctrl: modifiers.ctrl,
            shift: modifiers.shift,
            mac_cmd: modifiers.command,
            command: modifiers.command,
        };
        let egui_event = egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: mods,
        };
        let ast = inner.editor.edit.renderer.take_ast();
        let translated = ast.with_root(|root| {
            inner
                .editor
                .edit
                .translate_egui_keyboard_event(egui_event, root)
        });
        inner.editor.edit.renderer.put_ast(ast);

        if let Some(edit_event) = translated {
            inner.editor.edit.apply_platform_event(edit_event);
            inner.sync_layout_now();
            true
        } else if key == Key::Enter && !inner.editor.edit.renderer.readonly {
            inner.editor.edit.apply_platform_event(Event::Newline {
                shift: modifiers.shift,
            });
            inner.sync_layout_now();
            true
        } else {
            false
        }
    }
}

impl Drop for MobileEditorSurface {
    fn drop(&mut self) {
        if let Ok(mut inner) = self.inner.lock() {
            #[cfg(target_vendor = "apple")]
            {
                inner.gpu = None;
            }
            inner.pending_events.clear();
        }
    }
}

#[cfg(target_vendor = "apple")]
fn create_metal_gpu_state(
    metal_layer_ptr: u64,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
    font_system: Arc<Mutex<FontSystem>>,
) -> Option<MetalGpuState> {
    if !wgpu::Instance::enabled_backend_features().contains(wgpu::Backends::METAL) {
        return None;
    }

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::METAL,
        flags: wgpu::InstanceFlags::from_build_config(),
        backend_options: wgpu::BackendOptions::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        display: None,
    });

    let layer_ptr = metal_layer_ptr as *mut std::ffi::c_void;
    // Safety: `metal_layer_ptr` was validated non-zero and is a retained
    // `CAMetalLayer *` kept alive by the Swift host until `detach()` drops
    // `MetalGpuState`.
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer_ptr))
    }
    .ok()?;

    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .ok()?;

    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("noura-editor-metal"),
        required_features: wgpu::Features::empty(),
        required_limits:
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
    }))
    .ok()?;

    let caps = surface.get_capabilities(&adapter);
    // Prefer non-sRGB Bgra8Unorm to match glyphon ColorMode::Web and egui-wgpu
    // gamma-space blending.
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| *f == wgpu::TextureFormat::Bgra8Unorm)
        .or_else(|| caps.formats.iter().copied().find(|f| !f.is_srgb()))
        .or_else(|| caps.formats.first().copied())?;

    let alpha_mode = caps
        .alpha_modes
        .first()
        .copied()
        .unwrap_or(wgpu::CompositeAlphaMode::Opaque);

    let width_px = ((width_pt * scale).round() as u32).max(1);
    let height_px = ((height_pt * scale).round() as u32).max(1);
    let default_config = surface.get_default_config(&adapter, width_px, height_px)?;
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode,
        view_formats: Vec::new(),
        desired_maximum_frame_latency: 2,
        ..default_config
    };
    surface.configure(&device, &config);

    let mut renderer = egui_wgpu::Renderer::new(
        &device,
        format,
        egui_wgpu::RendererOptions {
            msaa_samples: 1,
            ..Default::default()
        },
    );
    editor_egui::register_render_callback_resources(
        &device,
        &queue,
        format,
        &mut renderer,
        font_system,
        1,
    );
    if let Some(emoji) = crate::emoji::Emoji::new(&crate::fonts::database()) {
        editor_egui::draw_with_system(&mut renderer, Arc::new(emoji));
    }

    Some(MetalGpuState {
        renderer,
        surface,
        queue,
        device,
        _instance: instance,
        config,
        pending_free_textures: Vec::new(),
    })
}

#[cfg(target_vendor = "apple")]
struct ThreadWaker(std::thread::Thread);

#[cfg(target_vendor = "apple")]
impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

#[cfg(target_vendor = "apple")]
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut cx = TaskContext::from_waker(&waker);
    let mut pinned = pin!(future);
    loop {
        match pinned.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::park(),
        }
    }
}

fn utf16_to_byte(text: &str, utf16_offset: usize) -> usize {
    let mut seen = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        let len = ch.len_utf16();
        if seen + len > utf16_offset {
            return byte_idx;
        }
        seen += len;
        if seen == utf16_offset {
            return byte_idx + ch.len_utf8();
        }
    }
    text.len()
}

fn utf16_to_grapheme(text: &str, segs: &UnicodeSegs, utf16_offset: usize) -> Grapheme {
    let byte = utf16_to_byte(text, utf16_offset);
    segs.byte_to_char_floor(Byte(byte))
}

fn grapheme_to_utf16(text: &str, segs: &UnicodeSegs, grapheme: Grapheme) -> u32 {
    let clamped = grapheme.min(segs.last_cursor_position());
    let byte = segs.offset_to_byte(clamped).0;
    u32::try_from(text[..byte].encode_utf16().count()).unwrap_or(u32::MAX)
}

fn map_key_name(name: &str) -> Option<Key> {
    Some(match name {
        "ArrowUp" => Key::ArrowUp,
        "ArrowDown" => Key::ArrowDown,
        "ArrowLeft" => Key::ArrowLeft,
        "ArrowRight" => Key::ArrowRight,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Tab" => Key::Tab,
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "b" | "B" => Key::B,
        "c" | "C" => Key::C,
        "f" | "F" => Key::F,
        "i" | "I" => Key::I,
        "k" | "K" => Key::K,
        "q" | "Q" => Key::Q,
        "u" | "U" => Key::U,
        "x" | "X" => Key::X,
        "y" | "Y" => Key::Y,
        "z" | "Z" => Key::Z,
        "0" => Key::Num0,
        "1" => Key::Num1,
        "2" => Key::Num2,
        "3" => Key::Num3,
        "7" => Key::Num7,
        "8" => Key::Num8,
        "9" => Key::Num9,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_surface(text: &str) -> Arc<MobileEditorSurface> {
        let surface = MobileEditorSurface::new(EditorSurfaceConfig {
            note_id: "note-1".to_owned(),
            initial_text: text.to_owned(),
            ext: "md".to_owned(),
            readonly: false,
            dark_mode: false,
        });
        surface.resize(390.0, 700.0, 3.0);
        surface.set_focused(true);
        let _ = surface.render_frame();
        surface
    }

    #[test]
    fn unchanged_note_remains_byte_identical() {
        let raw = "# Heading\r\n\r\nBody with  trailing spaces  \nand emoji 👋.\n";
        let surface = make_surface(raw);
        assert_eq!(surface.text(), raw);
        assert!(!surface.set_text(raw.to_owned()));
        let frame = surface.render_frame();
        assert!(!frame.text_updated);
        assert_eq!(surface.text(), raw);
    }

    #[test]
    fn null_metal_layer_is_rejected_safely() {
        let surface = make_surface("hello");
        let err = surface
            .attach_metal_layer(0, 390.0, 700.0, 3.0)
            .expect_err("null layer pointer must fail");
        assert!(matches!(err, MobileError::InvalidInput { .. }));
        assert!(!surface.is_metal_attached());
    }

    #[test]
    fn utf16_selection_and_emoji_offsets_round_trip() {
        // 👋 is 4 UTF-8 bytes, 2 UTF-16 code units, 1 grapheme cluster.
        let surface = make_surface("hi 👋 world");
        assert_eq!(surface.utf16_length(), 11);
        surface.set_selected_range_utf16(3, 5, true);
        let sel = surface.selected_range_utf16();
        assert_eq!(
            sel,
            EditorSelectionState {
                anchor: 3,
                caret: 5
            }
        );
        assert_eq!(surface.text_in_utf16_range(3, 5), "👋");

        surface.insert_text("✨".to_owned());
        assert_eq!(surface.text(), "hi ✨ world");
        assert_eq!(
            surface.selected_range_utf16(),
            EditorSelectionState {
                anchor: 4,
                caret: 4
            }
        );
    }

    #[test]
    fn marked_text_composes_and_commits_cleanly() {
        let surface = make_surface("hello world");
        surface.set_selected_range_utf16(6, 6, true);
        surface.set_marked_text("ni".to_owned(), 2, 0);
        assert_eq!(surface.text(), "hello niworld");
        assert_eq!(
            surface.marked_range_utf16(),
            Some(EditorTextRange { start: 6, end: 8 })
        );

        surface.set_marked_text("你".to_owned(), 1, 0);
        assert_eq!(surface.text(), "hello 你world");
        assert_eq!(
            surface.marked_range_utf16(),
            Some(EditorTextRange { start: 6, end: 7 })
        );

        let caret = surface.caret_rect_utf16(7);
        assert!(caret.height > 0.0);

        surface.unmark_text();
        assert_eq!(surface.marked_range_utf16(), None);
        assert_eq!(surface.text(), "hello 你world");
    }

    #[test]
    fn formatting_newline_and_undo_redo_work_through_editor_core() {
        let surface = make_surface("- first");
        surface.set_selected_range_utf16(7, 7, true);
        surface.insert_newline(false);
        assert_eq!(surface.text(), "- first\n- ");

        surface.insert_text("second".to_owned());
        assert_eq!(surface.text(), "- first\n- second");

        surface.set_selected_range_utf16(10, 16, true);
        surface.apply_format(EditorFormatKind::Bold);
        assert_eq!(surface.text(), "- first\n- **second**");

        surface.undo();
        assert_ne!(surface.text(), "- first\n- **second**");
        surface.redo();
        assert_eq!(surface.text(), "- first\n- **second**");
    }

    #[test]
    fn geometry_queries_produce_valid_rects_and_positions() {
        let surface = make_surface("Alpha\nBeta");
        let rects = surface.selection_rects_utf16(0, 5);
        assert!(!rects.is_empty());
        let first = rects[0];
        let pos = surface.closest_position_utf16(first.x + 1.0, first.y + first.height / 2.0);
        assert!(pos <= 5);
        let next_line = surface.move_lines_utf16(0, 1, false);
        assert!(next_line >= 6);
    }

    /// Draws until the surface asks for no more frames, as the display link does.
    fn draw_until_still(surface: &MobileEditorSurface) {
        for _ in 0..50 {
            if !surface.render_frame().needs_repaint {
                return;
            }
        }
        panic!("the note never stops drawing");
    }

    /// Whether a touch somewhere on the first line belongs to a link.
    fn first_line_takes_touches(surface: &MobileEditorSurface) -> bool {
        (0..60).any(|y| surface.will_consume_touch(40.0, y as f32))
    }

    #[test]
    fn a_link_takes_a_touch_once_the_note_stops_drawing() {
        let surface = make_surface("[[Target]]\n\nMore text.");
        draw_until_still(&surface);
        // Leaving the note draws the link again in place of its source.
        surface.set_focused(false);
        draw_until_still(&surface);
        assert!(
            first_line_takes_touches(&surface),
            "after the keyboard left"
        );

        // A resize, as when the keyboard leaves, and a new text move it.
        surface.resize(500.0, 900.0, 3.0);
        draw_until_still(&surface);
        assert!(first_line_takes_touches(&surface), "after a resize");
        surface.set_text("Plain.".to_owned());
        draw_until_still(&surface);
        surface.set_text("[[Other]]".to_owned());
        draw_until_still(&surface);
        assert!(first_line_takes_touches(&surface), "after a new text");
    }

    #[test]
    fn a_tap_on_a_link_opens_it_before_the_note_stops_drawing() {
        let surface = make_surface("[[Target]]\n\nMore text.");
        surface.set_focused(false);
        draw_until_still(&surface);
        let y = (0..60)
            .find(|y| surface.will_consume_touch(40.0, *y as f32))
            .expect("the link takes a touch") as f32
            + 4.0;
        surface.touch_event(1, EditorTouchPhase::Began, 40.0, y, true);
        surface.render_frame();
        surface.render_frame();
        surface.touch_event(1, EditorTouchPhase::Ended, 40.0, y, true);
        let mut opened = Vec::new();
        for _ in 0..50 {
            let frame = surface.render_frame();
            opened.extend(frame.opened_links.into_iter().map(|link| link.url));
            if !frame.needs_repaint {
                break;
            }
        }
        assert_eq!(opened, ["Target"]);
    }

    #[test]
    fn touch_and_detach_degrade_cleanly_without_gpu() {
        let surface = make_surface("- [ ] task");
        surface.touch_event(1, EditorTouchPhase::Began, 40.0, 40.0, true);
        surface.touch_event(1, EditorTouchPhase::Cancelled, 40.0, 40.0, true);
        let frame = surface.render_frame();
        assert!(!frame.rendered);
        surface.detach();
    }
}
