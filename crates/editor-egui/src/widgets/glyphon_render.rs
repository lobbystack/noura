use std::ops::DerefMut as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use egui::Rect;
use egui_wgpu::wgpu::{self, Device, MultisampleState, Queue, TextureFormat};
use egui_wgpu::{self, Renderer, ScreenDescriptor};
use glyphon::{
    Buffer, Color, ColorMode, ContentType, CustomGlyph, FontSystem, RasterizeCustomGlyphRequest,
    RasterizedCustomGlyph, Resolution, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer,
    Viewport, fontdb,
};

use super::glyphon_cache::GlyphonCache;

/// Whether the editor has the fonts it shapes text with in `ctx`, so an
/// app can skip building a font database it would throw away.
pub fn has_font_system(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Arc<Mutex<FontSystem>>>(egui::Id::NULL))
        .is_some()
}

/// Gives the editor the fonts it shapes text with. The embedding app
/// chooses them; [`crate::fonts::default_font_database`] offers egui's
/// bundled fonts.
pub fn register_font_system(ctx: &egui::Context, db: fontdb::Database) -> Arc<Mutex<FontSystem>> {
    // Idempotent: callers (app start, test harness per-frame) may invoke
    // this repeatedly. Reusing the existing FontSystem + GlyphonCache
    // preserves the shaped-buffer cache across frames.
    if let Some(font_system) = ctx.data(|d| d.get_temp::<Arc<Mutex<FontSystem>>>(egui::Id::NULL)) {
        return font_system;
    }

    let font_system = Arc::new(Mutex::new(FontSystem::new_with_locale_and_db(
        "en-US".into(),
        db,
    )));
    install_font_system(ctx, Arc::clone(&font_system));
    font_system
}

/// Gives the editor a font system an app already built, for an app that
/// must hand the same font system to [`register_render_callback_resources`]
/// before its egui context exists.
pub fn install_font_system(ctx: &egui::Context, font_system: Arc<Mutex<FontSystem>>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, font_system));
    let glyphon_cache = Arc::new(Mutex::new(GlyphonCache::new()));
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, glyphon_cache));
}

/// Gives eframe's wgpu renderer the resources the editor's paint callback
/// draws text with. `font_system` must be the one the editor shapes with.
pub fn register_render_callback_resources(
    device: &Device,
    queue: &Queue,
    texture_format: TextureFormat,
    renderer: &mut Renderer,
    font_system: Arc<Mutex<FontSystem>>,
    msaa_samples: u32,
) {
    let swash_cache = SwashCache::new();
    let gcache = glyphon::Cache::new(device);
    let viewport = Viewport::new(device, &gcache);
    let text_atlas =
        TextAtlas::with_color_mode(device, queue, &gcache, texture_format, ColorMode::Web);

    renderer
        .callback_resources
        .insert(GlyphonRenderCallbackResources {
            font_system: Arc::clone(&font_system),
            swash_cache,
            viewport,
            text_atlas,
            msaa_samples,
            system_glyphs: None,
            layers: Vec::new(),
            next_layer: 0,
            frame_reset: true,
            pending_resolution: Resolution {
                width: 0,
                height: 0,
            },
        });
}

/// The glyphs of a font that only the system's text engine draws, such as
/// Apple's emoji.
pub trait SystemGlyphs: Send + Sync {
    /// The font, in the database the editor shapes with.
    fn font(&self) -> fontdb::ID;

    /// The left, top, width and height of the picture of `glyph` at a font
    /// size of 1, from where the glyph starts on its baseline, with down as
    /// positive. None when it has no picture.
    fn bounds(&self, glyph: u16) -> Option<[f32; 4]>;

    /// The picture of `glyph`, `width` by `height` pixels in RGBA, row by row
    /// from the top. The colors aren't multiplied by their opacity.
    fn draw(&self, glyph: u16, width: u16, height: u16) -> Vec<u8>;
}

/// Has `glyphs` draw its font's glyphs in every note `renderer` draws, once
/// [`register_render_callback_resources`] prepared it.
pub fn draw_with_system(renderer: &mut Renderer, glyphs: Arc<dyn SystemGlyphs>) {
    if let Some(resources) = renderer
        .callback_resources
        .get_mut::<GlyphonRenderCallbackResources>()
    {
        resources.system_glyphs = Some(glyphs);
    }
}

/// The pictures of `area`'s glyphs that `system` draws, in the lines that
/// show.
fn system_pictures(
    system: &dyn SystemGlyphs,
    area: &TextBufferArea,
    buffer: &Buffer,
) -> Vec<CustomGlyph> {
    let font = system.font();
    let mut pictures = Vec::new();
    for run in buffer.layout_runs() {
        let top = area.rect.top() + run.line_top;
        if top > area.clip_rect.bottom() {
            break;
        }
        if top + run.line_height < area.clip_rect.top() {
            continue;
        }
        for glyph in run.glyphs.iter().filter(|glyph| glyph.font_id == font) {
            let Some([left, top, width, height]) = system.bounds(glyph.glyph_id) else {
                continue;
            };
            let size = glyph.font_size;
            pictures.push(CustomGlyph {
                id: glyph.glyph_id,
                left: glyph.x + (glyph.x_offset + left) * size,
                top: run.line_y + glyph.y + (top - glyph.y_offset) * size,
                width: width * size,
                height: height * size,
                color: None,
                snap_to_physical_pixel: true,
                metadata: glyph.metadata,
            });
        }
    }
    pictures
}

struct GlyphonLayer {
    renderer: TextRenderer,
    pending: Vec<TextBufferArea>,
}

pub struct GlyphonRenderCallbackResources {
    pub font_system: Arc<Mutex<FontSystem>>,
    pub swash_cache: SwashCache,
    pub text_atlas: TextAtlas,
    pub viewport: Viewport,
    msaa_samples: u32,
    system_glyphs: Option<Arc<dyn SystemGlyphs>>,
    layers: Vec<GlyphonLayer>,
    next_layer: usize,
    frame_reset: bool,
    pub pending_resolution: Resolution,
}

impl GlyphonRenderCallbackResources {
    fn ensure_layer(&mut self, idx: usize, device: &wgpu::Device) {
        if self.layers.len() <= idx {
            let renderer = TextRenderer::new(
                &mut self.text_atlas,
                device,
                MultisampleState {
                    count: self.msaa_samples,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                None,
            );
            self.layers.push(GlyphonLayer {
                renderer,
                pending: Vec::new(),
            });
        }
    }
}

pub struct GlyphonRendererCallback {
    pub buffers: Vec<TextBufferArea>,
    layer: AtomicUsize,
}

impl GlyphonRendererCallback {
    pub fn new(buffers: Vec<TextBufferArea>) -> Self {
        Self {
            buffers,
            layer: AtomicUsize::new(0),
        }
    }
}

#[derive(Clone)]
pub struct TextBufferArea {
    pub buffer: Arc<RwLock<Buffer>>,
    pub rect: Rect,
    pub clip_rect: Rect,
    pub default_color: Color,
}

impl TextBufferArea {
    pub fn new(
        buffer: Arc<RwLock<Buffer>>,
        rect: Rect,
        default_color: Color,
        ctx: &egui::Context,
        clip_rect: egui::Rect,
    ) -> Self {
        let ppi = ctx.pixels_per_point();
        let rect = rect * ppi;
        let clip_rect = clip_rect * ppi;
        TextBufferArea {
            buffer,
            rect,
            clip_rect,
            default_color,
        }
    }
}

impl egui_wgpu::CallbackTrait for GlyphonRendererCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let r: &mut GlyphonRenderCallbackResources = resources.get_mut().unwrap();
        r.pending_resolution = Resolution {
            width: screen_descriptor.size_in_pixels[0],
            height: screen_descriptor.size_in_pixels[1],
        };
        if r.frame_reset {
            r.layers.truncate(r.next_layer);
            r.next_layer = 0;
            r.frame_reset = false;
        }
        let idx = r.next_layer;
        r.next_layer += 1;
        self.layer.store(idx, Ordering::Relaxed);
        r.ensure_layer(idx, device);
        r.layers[idx].pending.extend(self.buffers.iter().cloned());
        Vec::new()
    }

    fn finish_prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _egui_encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let r: &mut GlyphonRenderCallbackResources = resources.get_mut().unwrap();
        let idx = self.layer.load(Ordering::Relaxed);

        if idx + 1 == r.next_layer {
            r.frame_reset = true;
        }

        let pending: Vec<_> = std::mem::take(&mut r.layers[idx].pending);
        if pending.is_empty() {
            return Vec::new();
        }

        let resolution = r.pending_resolution;
        let bufrefs: Vec<_> = pending.iter().map(|b| b.buffer.read().unwrap()).collect();
        let system = r.system_glyphs.clone();
        let pictures: Vec<Vec<CustomGlyph>> = pending
            .iter()
            .zip(&bufrefs)
            .map(|(area, buffer)| {
                system.as_ref().map_or_else(Vec::new, |system| {
                    system_pictures(system.as_ref(), area, buffer)
                })
            })
            .collect();
        let text_areas: Vec<_> = pending
            .iter()
            .enumerate()
            .map(|(i, b)| TextArea {
                custom_glyphs: &pictures[i],
                buffer: bufrefs.get(i).unwrap(),
                left: b.rect.left(),
                top: b.rect.top(),
                scale: 1.0,
                bounds: TextBounds {
                    left: b.clip_rect.left() as i32,
                    top: b.clip_rect.top() as i32,
                    right: b.clip_rect.right() as i32,
                    bottom: b.clip_rect.bottom() as i32,
                },
                default_color: b.default_color,
            })
            .collect();

        if idx == 0 {
            r.text_atlas.trim();
            r.viewport.update(queue, resolution);
        }

        let layer = r.layers.get_mut(idx).unwrap();
        layer
            .renderer
            .prepare_with_custom(
                device,
                queue,
                r.font_system.lock().unwrap().deref_mut(),
                &mut r.text_atlas,
                &r.viewport,
                text_areas,
                &mut r.swash_cache,
                |asked: RasterizeCustomGlyphRequest| {
                    let data = system.as_ref()?.draw(asked.id, asked.width, asked.height);
                    Some(RasterizedCustomGlyph {
                        data,
                        content_type: ContentType::Color,
                    })
                },
            )
            .unwrap();

        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        render_pass.set_viewport(
            0.0,
            0.0,
            info.screen_size_px[0] as f32,
            info.screen_size_px[1] as f32,
            0.0,
            1.0,
        );
        let r: &GlyphonRenderCallbackResources = resources.get().unwrap();
        let idx = self.layer.load(Ordering::Relaxed);
        if let Some(layer) = r.layers.get(idx) {
            layer
                .renderer
                .render(&r.text_atlas, &r.viewport, render_pass)
                .unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_context_has_a_font_system_once_one_registers() {
        let ctx = egui::Context::default();
        assert!(!super::has_font_system(&ctx));
        super::register_font_system(&ctx, glyphon::fontdb::Database::new());
        assert!(super::has_font_system(&ctx));
    }
}
