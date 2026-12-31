//! LaTeX formula rendering backed by RaTeX (`ratex-parser`, `ratex-layout`,
//! `ratex-svg`) with embedded OFL-1.1 KaTeX fonts, rasterized off the UI thread
//! through `app-ui`'s existing `resvg`/`tiny-skia` pipeline into bounded caches.

use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
#[cfg(test)]
use std::time::{Duration, Instant};

use editor_egui::{MathMetrics, MathRenderer};
use egui::{
    Color32, ColorImage, Context, FontId, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use ratex_layout::LayoutOptions;
use ratex_svg::{SvgColorSyntax, SvgOptions};
use ratex_types::color::Color as RatexColor;
use ratex_types::display_item::DisplayList;
use ratex_types::math_style::MathStyle;
use resvg::{tiny_skia, usvg};

/// Maximum raw LaTeX source accepted from a note before falling back to source.
const MAX_FORMULA_BYTES: usize = 4_096;
/// Maximum logical formula span in em units accepted from layout.
const MAX_FORMULA_EM: f64 = 200.0;
/// Maximum SVG byte length handed to `usvg`.
const MAX_SVG_BYTES: usize = 2 * 1024 * 1024;
/// Maximum cached entries per renderer table.
const MAX_CACHE_ENTRIES: usize = 256;
/// Maximum queued background jobs across all open note editors.
const MAX_PENDING_JOBS: usize = 128;
/// Maximum width or height (in physical pixels) of a rasterized formula.
const MAX_TEXTURE_DIM: u32 = 4_096;
/// Maximum pixel count of a rasterized formula (~16 MiB RGBA).
const MAX_TEXTURE_PIXELS: u64 = 4_000_000;
/// Gamma curve applied to bright ink alpha on dark backgrounds so thin serif
/// strokes match prose contrast.
const DARK_MODE_ALPHA_GAMMA: f32 = 0.58;

/// TeX commands rejected before parsing to block user-defined macro expansions,
/// expansion primitives, file access, and HTML/link attributes inside notes.
const DISALLOWED_COMMANDS: &[&str] = &[
    "def",
    "gdef",
    "edef",
    "xdef",
    "let",
    "futurelet",
    "newcommand",
    "renewcommand",
    "providecommand",
    "DeclareMathOperator",
    "DeclareRobustCommand",
    "csname",
    "endcsname",
    "expandafter",
    "noexpand",
    "catcode",
    "global",
    "long",
    "outer",
    "loop",
    "repeat",
    "input",
    "include",
    "openin",
    "openout",
    "read",
    "write",
    "href",
    "url",
    "htmlId",
    "htmlClass",
    "htmlStyle",
    "htmlData",
    "includegraphics",
    "textdef",
];

fn contains_disallowed_command(src: &str) -> bool {
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'\\' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if i > start {
                    let cmd = &src[start..i];
                    if cmd == "verb" {
                        return true;
                    }
                    if DISALLOWED_COMMANDS.contains(&cmd) {
                        return true;
                    }
                } else if i < bytes.len() {
                    // Single non-letter control symbol such as `\\`, `\%`, `\{`.
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    false
}

fn scan_top_level_breaks(src: &str) -> (bool, bool) {
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut brace_depth = 0usize;
    let mut env_depth = 0usize;
    let mut has_cr = false;
    let mut has_amp = false;

    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'{' => {
                brace_depth += 1;
                i += 1;
            }
            b'}' => {
                brace_depth = brace_depth.saturating_sub(1);
                i += 1;
            }
            b'&' => {
                if brace_depth == 0 && env_depth == 0 {
                    has_amp = true;
                }
                i += 1;
            }
            b'\\' => {
                if bytes.get(i + 1) == Some(&b'\\') {
                    if brace_depth == 0 && env_depth == 0 {
                        has_cr = true;
                    }
                    i += 2;
                } else if bytes[i..].starts_with(b"\\begin{") {
                    env_depth += 1;
                    i = bytes[i + 7..]
                        .iter()
                        .position(|&b| b == b'}')
                        .map_or(bytes.len(), |end| i + 7 + end + 1);
                } else if bytes[i..].starts_with(b"\\end{") {
                    env_depth = env_depth.saturating_sub(1);
                    i = bytes[i + 5..]
                        .iter()
                        .position(|&b| b == b'}')
                        .map_or(bytes.len(), |end| i + 5 + end + 1);
                } else if bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) {
                    i += 2;
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                } else if i + 1 < bytes.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }

    (has_cr, has_amp)
}

fn ratex_color(color: Color32) -> RatexColor {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    RatexColor::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        f32::from(a) / 255.0,
    )
}

fn is_valid_input(latex: &str, font_size: f32) -> bool {
    let trimmed = latex.trim();
    !trimmed.is_empty()
        && trimmed.len() <= MAX_FORMULA_BYTES
        && font_size.is_finite()
        && font_size > 0.0
        && font_size <= 256.0
        && !contains_disallowed_command(trimmed)
}

fn parse_and_layout(latex: &str, display: bool, color: Color32) -> Option<DisplayList> {
    let trimmed = latex.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_FORMULA_BYTES {
        return None;
    }
    if contains_disallowed_command(trimmed) {
        return None;
    }

    let ast = match ratex_parser::parse(trimmed) {
        Ok(ast) => ast,
        Err(_) if display => {
            let (has_cr, has_amp) = scan_top_level_breaks(trimmed);
            if !has_cr && !has_amp {
                return None;
            }
            let env = if has_amp { "aligned" } else { "gathered" };
            let wrapped = format!("\\begin{{{env}}}\n{trimmed}\n\\end{{{env}}}");
            match ratex_parser::parse(&wrapped) {
                Ok(ast) => ast,
                Err(_) => {
                    let body = trimmed.trim_end().strip_suffix(r"\\")?.trim_end();
                    let wrapped = format!("\\begin{{{env}}}\n{body}\n\\end{{{env}}}");
                    ratex_parser::parse(&wrapped).ok()?
                }
            }
        }
        Err(_) => return None,
    };

    let options = LayoutOptions::default()
        .with_style(if display {
            MathStyle::Display
        } else {
            MathStyle::Text
        })
        .with_color(ratex_color(color));
    let layout_box = ratex_layout::layout(&ast, &options);
    ratex_layout::validate_layout(&layout_box).ok()?;
    let list = ratex_layout::to_display_list(&layout_box);

    if !list.width.is_finite()
        || !list.height.is_finite()
        || !list.depth.is_finite()
        || list.width <= 0.0
        || list.height < 0.0
        || list.depth < 0.0
        || list.total_height() <= 0.0
        || list.width > MAX_FORMULA_EM
        || list.total_height() > MAX_FORMULA_EM
    {
        return None;
    }

    Some(list)
}

fn metrics_from_list(list: &DisplayList, font_size: f32) -> Option<MathMetrics> {
    let width = (list.width * f64::from(font_size)) as f32;
    let ascent = (list.height * f64::from(font_size)) as f32;
    let descent = (list.depth * f64::from(font_size)) as f32;
    if !width.is_finite()
        || !ascent.is_finite()
        || !descent.is_finite()
        || width <= 0.0
        || (ascent + descent) <= 0.0
    {
        return None;
    }
    Some(MathMetrics {
        width,
        ascent,
        descent,
    })
}

struct Rasterized {
    pixmap: tiny_skia::Pixmap,
    width: u32,
    height: u32,
}

fn rasterize_list(list: &DisplayList, font_size: f32, ppi: f32) -> Option<Rasterized> {
    if !ppi.is_finite() || ppi <= 0.0 {
        return None;
    }
    let scale = f64::from(font_size * ppi);
    let target_w = (list.width * scale).round();
    let target_h = (list.total_height() * scale).round();
    if !target_w.is_finite() || !target_h.is_finite() || target_w < 1.0 || target_h < 1.0 {
        return None;
    }
    if target_w > f64::from(MAX_TEXTURE_DIM) || target_h > f64::from(MAX_TEXTURE_DIM) {
        return None;
    }
    let target_w = target_w as u32;
    let target_h = target_h as u32;
    if u64::from(target_w) * u64::from(target_h) > MAX_TEXTURE_PIXELS {
        return None;
    }

    let svg_opts = SvgOptions {
        font_size: f64::from(font_size),
        padding: 0.0,
        stroke_width: (f64::from(font_size) * 0.04).max(0.5),
        embed_glyphs: true,
        font_dir: String::new(),
    };
    let svg = ratex_svg::render_to_svg_with_color_syntax(list, &svg_opts, SvgColorSyntax::Rgb);
    if svg.len() > MAX_SVG_BYTES {
        return None;
    }
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let source = tree.size();
    if !source.width().is_finite()
        || !source.height().is_finite()
        || source.width() <= 0.0
        || source.height() <= 0.0
    {
        return None;
    }

    let mut pixmap = tiny_skia::Pixmap::new(target_w, target_h)?;
    let scale_x = target_w as f32 / source.width();
    let scale_y = target_h as f32 / source.height();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale_x, scale_y),
        &mut pixmap.as_mut(),
    );
    boost_light_ink_alpha(&mut pixmap);
    Some(Rasterized {
        pixmap,
        width: target_w,
        height: target_h,
    })
}

/// Lift coverage alpha for bright glyphs on dark backgrounds so thin serif
/// strokes stay as crisp and bright as prose text.
fn boost_light_ink_alpha(pixmap: &mut tiny_skia::Pixmap) {
    for px in pixmap.data_mut().as_chunks_mut::<4>().0 {
        let a_u8 = px[3];
        if a_u8 == 0 || a_u8 == 255 {
            continue;
        }
        let a = f32::from(a_u8) / 255.0;
        let r = (f32::from(px[0]) / f32::from(a_u8)).min(1.0);
        let g = (f32::from(px[1]) / f32::from(a_u8)).min(1.0);
        let b = (f32::from(px[2]) / f32::from(a_u8)).min(1.0);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if luma <= 0.5 {
            continue;
        }
        let strength = ((luma - 0.5) / 0.25).clamp(0.0, 1.0);
        let boosted_a = a + strength * (a.powf(DARK_MODE_ALPHA_GAMMA) - a);
        let new_a = (boosted_a * 255.0).round().clamp(0.0, 255.0) as u8;
        let scale = f32::from(new_a);
        px[0] = (r * scale).round().clamp(0.0, scale) as u8;
        px[1] = (g * scale).round().clamp(0.0, scale) as u8;
        px[2] = (b * scale).round().clamp(0.0, scale) as u8;
        px[3] = new_a;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct MeasureKey {
    latex: String,
    display: bool,
    font_size_bits: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct RasterKey {
    latex: String,
    display: bool,
    color: [u8; 4],
    font_size_bits: u32,
    ppi_bits: u32,
}

enum MeasureSlot {
    Pending,
    Ready(Option<MathMetrics>),
}

enum RasterSlot {
    Pending,
    Ready(Option<Rasterized>),
}

struct BoundedMap<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
    cap: usize,
}

impl<K: Eq + std::hash::Hash + Clone, V> BoundedMap<K, V> {
    fn new(cap: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            cap,
        }
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    fn insert(&mut self, key: K, value: V) {
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.map.entry(key.clone())
        {
            entry.insert(value);
            return;
        }
        while self.map.len() >= self.cap {
            if let Some(evicted) = self.order.pop_front() {
                self.map.remove(&evicted);
            } else {
                self.map.clear();
                break;
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }

    fn remove(&mut self, key: &K) -> Option<V> {
        let val = self.map.remove(key);
        if val.is_some() {
            self.order.retain(|k| k != key);
        }
        val
    }
}

struct RendererState {
    measures: BoundedMap<MeasureKey, MeasureSlot>,
    rasters: BoundedMap<RasterKey, RasterSlot>,
    default_color: Color32,
    last_ppi: f32,
    in_flight: usize,
}

struct Shared {
    state: Mutex<RendererState>,
    idle: Condvar,
    seq: AtomicU64,
    ctx: Context,
}

struct RenderJob {
    target: Weak<Shared>,
    latex: String,
    display: bool,
    font_size: f32,
    color: Color32,
    ppi: f32,
    update_measure: bool,
}

struct MathWorker {
    queue: Mutex<VecDeque<RenderJob>>,
    available: Condvar,
}

fn worker() -> &'static MathWorker {
    static WORKER: OnceLock<Arc<MathWorker>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let state = Arc::new(MathWorker {
            queue: Mutex::new(VecDeque::new()),
            available: Condvar::new(),
        });
        let worker_state = Arc::clone(&state);
        let _ = std::thread::Builder::new()
            .name("noura-math".into())
            .spawn(move || worker_loop(worker_state));
        state
    })
}

fn worker_loop(w: Arc<MathWorker>) {
    loop {
        let job = {
            let mut queue = w.queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(job) = queue.pop_front() {
                    break job;
                }
                queue = w.available.wait(queue).unwrap_or_else(|e| e.into_inner());
            }
        };

        let Some(shared) = job.target.upgrade() else {
            continue;
        };

        let computed = catch_unwind(AssertUnwindSafe(|| {
            let list = parse_and_layout(&job.latex, job.display, job.color)?;
            let metrics = metrics_from_list(&list, job.font_size)?;
            let raster = rasterize_list(&list, job.font_size, job.ppi)?;
            Some((metrics, raster))
        }))
        .ok()
        .flatten();

        let (metrics, raster) = match computed {
            Some((m, r)) => (Some(m), Some(r)),
            None => (None, None),
        };

        let measure_key = MeasureKey {
            latex: job.latex.clone(),
            display: job.display,
            font_size_bits: job.font_size.to_bits(),
        };
        let raster_key = RasterKey {
            latex: job.latex,
            display: job.display,
            color: job.color.to_srgba_unmultiplied(),
            font_size_bits: job.font_size.to_bits(),
            ppi_bits: job.ppi.to_bits(),
        };

        {
            let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            if job.update_measure {
                st.measures.insert(measure_key, MeasureSlot::Ready(metrics));
            }
            st.rasters.insert(raster_key, RasterSlot::Ready(raster));
            st.in_flight = st.in_flight.saturating_sub(1);
            if st.in_flight == 0 {
                shared.idle.notify_all();
            }
        }
        shared.seq.fetch_add(1, Ordering::Release);
        shared.ctx.request_repaint();
    }
}

fn enqueue_job(job: RenderJob) -> bool {
    let w = worker();
    let mut queue = w.queue.lock().unwrap_or_else(|e| e.into_inner());
    if queue.len() >= MAX_PENDING_JOBS {
        return false;
    }
    queue.push_back(job);
    w.available.notify_one();
    true
}

/// Renders RaTeX SVG artwork off the UI thread via `resvg`/`tiny-skia` into
/// bounded caches and egui textures.
pub struct SvgMathRenderer {
    shared: Arc<Shared>,
    textures: Mutex<BoundedMap<RasterKey, TextureHandle>>,
}

impl SvgMathRenderer {
    pub fn new(ctx: Context) -> Self {
        let default_color = crate::theme::Palette::of(&ctx).foreground;
        let last_ppi = ctx.pixels_per_point().max(1.0);
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(RendererState {
                    measures: BoundedMap::new(MAX_CACHE_ENTRIES),
                    rasters: BoundedMap::new(MAX_CACHE_ENTRIES),
                    default_color,
                    last_ppi,
                    in_flight: 0,
                }),
                idle: Condvar::new(),
                seq: AtomicU64::new(0),
                ctx,
            }),
            textures: Mutex::new(BoundedMap::new(MAX_CACHE_ENTRIES)),
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.in_flight > 0 {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            let (next, wait) = self
                .shared
                .idle
                .wait_timeout(st, remaining)
                .unwrap_or_else(|e| e.into_inner());
            st = next;
            if wait.timed_out() && st.in_flight > 0 {
                return false;
            }
        }
        true
    }
}

fn draw_source_fallback(ui: &mut Ui, latex: &str, font_size: f32, color: Color32, rect: Rect) {
    let text_size = (font_size * 0.78).clamp(9.0, 20.0);
    let galley = ui
        .painter()
        .layout_no_wrap(latex.to_owned(), FontId::monospace(text_size), color);
    let pos = pos2(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, color);
}

impl MathRenderer for SvgMathRenderer {
    fn measure(&self, latex: &str, display: bool, font_size: f32) -> Option<MathMetrics> {
        if !font_size.is_finite() || font_size <= 0.0 {
            return None;
        }
        let mkey = MeasureKey {
            latex: latex.to_owned(),
            display,
            font_size_bits: font_size.to_bits(),
        };

        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        match st.measures.get(&mkey) {
            Some(MeasureSlot::Ready(metrics)) => return *metrics,
            Some(MeasureSlot::Pending) => return None,
            None => {}
        }

        if !is_valid_input(latex, font_size) {
            st.measures.insert(mkey, MeasureSlot::Ready(None));
            return None;
        }

        let color = st.default_color;
        let ppi = st.last_ppi;
        let rkey = RasterKey {
            latex: latex.to_owned(),
            display,
            color: color.to_srgba_unmultiplied(),
            font_size_bits: font_size.to_bits(),
            ppi_bits: ppi.to_bits(),
        };
        st.measures.insert(mkey.clone(), MeasureSlot::Pending);
        st.rasters.insert(rkey.clone(), RasterSlot::Pending);
        st.in_flight += 1;
        let job = RenderJob {
            target: Arc::downgrade(&self.shared),
            latex: latex.to_owned(),
            display,
            font_size,
            color,
            ppi,
            update_measure: true,
        };
        if !enqueue_job(job) {
            st.measures.remove(&mkey);
            st.rasters.remove(&rkey);
            st.in_flight = st.in_flight.saturating_sub(1);
        }
        None
    }

    fn show(
        &self,
        ui: &mut Ui,
        latex: &str,
        display: bool,
        font_size: f32,
        color: Color32,
        rect: Rect,
    ) {
        let ppi = ui.ctx().pixels_per_point().max(1.0);
        let key = RasterKey {
            latex: latex.to_owned(),
            display,
            color: color.to_srgba_unmultiplied(),
            font_size_bits: font_size.to_bits(),
            ppi_bits: ppi.to_bits(),
        };

        let existing = {
            let textures = self.textures.lock().unwrap_or_else(|e| e.into_inner());
            textures.get(&key).cloned()
        };

        let texture = if let Some(tex) = existing {
            Some(tex)
        } else {
            let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            st.default_color = color;
            st.last_ppi = ppi;
            let ready = match st.rasters.get(&key) {
                Some(RasterSlot::Ready(Some(_))) => match st.rasters.remove(&key) {
                    Some(RasterSlot::Ready(Some(raster))) => Some(raster),
                    _ => None,
                },
                Some(RasterSlot::Ready(None)) | Some(RasterSlot::Pending) => None,
                None => {
                    if is_valid_input(latex, font_size) {
                        st.rasters.insert(key.clone(), RasterSlot::Pending);
                        st.in_flight += 1;
                        let job = RenderJob {
                            target: Arc::downgrade(&self.shared),
                            latex: latex.to_owned(),
                            display,
                            font_size,
                            color,
                            ppi,
                            update_measure: false,
                        };
                        if !enqueue_job(job) {
                            st.rasters.remove(&key);
                            st.in_flight = st.in_flight.saturating_sub(1);
                        }
                    }
                    None
                }
            };
            drop(st);
            ready.map(|raster| {
                let image = ColorImage::from_rgba_premultiplied(
                    [raster.width as usize, raster.height as usize],
                    raster.pixmap.data(),
                );
                let handle = ui
                    .ctx()
                    .load_texture("noura_math_svg", image, TextureOptions::LINEAR);
                let mut textures = self.textures.lock().unwrap_or_else(|e| e.into_inner());
                textures.insert(key, handle.clone());
                handle
            })
        };

        if let Some(texture) = texture {
            let [tw, th] = texture.size();
            let tex_size = vec2(tw as f32 / ppi, th as f32 / ppi);
            let paint_rect = if (rect.width() - tex_size.x).abs() <= 1.5
                && (rect.height() - tex_size.y).abs() <= 1.5
            {
                let origin = pos2(
                    (rect.min.x * ppi).round() / ppi,
                    (rect.min.y * ppi).round() / ppi,
                );
                Rect::from_min_size(origin, tex_size)
            } else {
                rect
            };
            ui.painter().image(
                texture.id(),
                paint_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            draw_source_fallback(ui, latex, font_size, color, rect);
        }
    }

    fn seq(&self) -> u64 {
        self.shared.seq.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMULAS: [(&str, bool); 9] = [
        ("x^2 + y^2 = z^2", false),
        ("e^{i\\pi} + 1 = 0", false),
        ("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", true),
        (
            "\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}",
            true,
        ),
        (
            "\\sum_{n=1}^\\infty \\frac{1}{n^2} = \\frac{\\pi^2}{6}",
            true,
        ),
        ("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}", true),
        (
            "\\begin{cases} x & x \\ge 0 \\\\ -x & x < 0 \\end{cases}",
            true,
        ),
        (
            "\\mathbf{v} \\in \\mathbb{R}^3, \\hat{x}, \\vec{y}, \\text{norm}",
            false,
        ),
        (
            "\\begin{align} f(x) &= x^2 + 2x + 1 \\\\ &= (x + 1)^2 \\end{align}",
            true,
        ),
    ];

    fn measure_blocking(
        renderer: &SvgMathRenderer,
        latex: &str,
        display: bool,
        size: f32,
    ) -> Option<MathMetrics> {
        let _ = renderer.measure(latex, display, size);
        assert!(
            renderer.wait_idle(Duration::from_secs(10)),
            "worker timed out for {latex:?}"
        );
        renderer.measure(latex, display, size)
    }

    #[test]
    fn measures_valid_formulas_and_rejects_invalid_latex() {
        let renderer = SvgMathRenderer::new(Context::default());
        for (latex, display) in FORMULAS {
            let metrics = measure_blocking(&renderer, latex, display, 16.0)
                .unwrap_or_else(|| panic!("expected metrics for {latex:?}"));
            assert!(metrics.width > 0.0 && metrics.height() > 0.0, "{latex}");
        }
        for bad in ["", "   ", "\\frac{1", "\\unknowncmd{x}"] {
            assert_eq!(
                measure_blocking(&renderer, bad, false, 14.0),
                None,
                "{bad:?}"
            );
        }
    }

    #[test]
    fn rejects_oversized_and_macro_attack_formulas() {
        let renderer = SvgMathRenderer::new(Context::default());
        let huge = "x+".repeat(MAX_FORMULA_BYTES);
        assert_eq!(measure_blocking(&renderer, &huge, false, 14.0), None);

        let attacks = [
            r"\def\a{x}\a",
            r"\gdef\a{x}\a",
            r"\edef\a{x}\a",
            r"\newcommand{\a}{bb}\newcommand{\b}{\a\a}\b",
            r"\renewcommand{\frac}{x}",
            r"\providecommand{\foo}{bar}",
            r"\let\a=\b",
            r"\csname def\endcsname",
            r"\expandafter\a\b",
            r"\input{/etc/passwd}",
            r"\href{https://example.com}{click}",
            r"\url{https://example.com}",
            r"\verb|x|",
            &"{".repeat(128),
        ];
        for attack in attacks {
            assert_eq!(
                measure_blocking(&renderer, attack, true, 16.0),
                None,
                "expected rejection for {attack:?}"
            );
        }

        // Prefixed legitimate commands must not trip the macro filter.
        assert!(!contains_disallowed_command(r"\default + \letter"));
        assert!(!contains_disallowed_command(r"a \\def"));
        assert!(!contains_disallowed_command("x % \\def\n + y"));
    }

    #[test]
    fn multiline_and_align_environments_render() {
        let renderer = SvgMathRenderer::new(Context::default());
        let cases = [
            "\\begin{align}\na &= b \\\\\nc &= d\n\\end{align}",
            "\\begin{align*}\nf(x) &= x^2 + 2x + 1 \\\\\n&= (x + 1)^2\n\\end{align*}",
            "\\begin{aligned}\nx &= 1 \\\\\ny &= 2\n\\end{aligned}",
            "\\begin{gather}\na = b \\\\\nc = d\n\\end{gather}",
            "\\begin{cases}\nx & x \\ge 0 \\\\\n-x & x < 0\n\\end{cases}",
            "a = b \\\\\nc = d",
            "a &= b \\\\\nc &= d",
            "a = b \\\\\nc = d \\\\",
        ];
        for latex in cases {
            let metrics = measure_blocking(&renderer, latex, true, 16.0)
                .unwrap_or_else(|| panic!("measure failed for {latex:?}"));
            assert!(metrics.width > 0.0 && metrics.height() > 0.0, "{latex:?}");
            let list = parse_and_layout(latex, true, Color32::from_rgb(246, 247, 244))
                .unwrap_or_else(|| panic!("layout failed for {latex:?}"));
            assert!(
                rasterize_list(&list, 16.0, 2.0).is_some(),
                "rasterize failed for {latex:?}"
            );
        }

        assert_eq!(scan_top_level_breaks(r"a \& b"), (false, false));
        assert_eq!(scan_top_level_breaks(r"\{x\}"), (false, false));
        assert_eq!(scan_top_level_breaks("x % \\\\ &\ny"), (false, false));
        assert_eq!(
            scan_top_level_breaks(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}"),
            (false, false)
        );
        assert_eq!(scan_top_level_breaks("a = b \\\\\nc = d"), (true, false));
        assert_eq!(scan_top_level_breaks("a &= b \\\\\nc &= d"), (true, true));
    }

    #[test]
    fn light_ink_alpha_boost_brightens_dark_mode_edges_only() {
        let mut pixmap = tiny_skia::Pixmap::new(4, 1).unwrap();
        let pixels = [
            [0, 0, 0, 0],
            [246, 247, 244, 255],
            [123, 124, 122, 128],
            [17, 15, 15, 128],
        ];
        pixmap.data_mut().copy_from_slice(pixels.as_flattened());
        boost_light_ink_alpha(&mut pixmap);
        let out = pixmap.data().as_chunks::<4>().0;
        assert_eq!(out[0], [0, 0, 0, 0]);
        assert_eq!(out[1], [246, 247, 244, 255]);
        assert!(
            out[2][3] > 155,
            "expected light edge boost, got {:?}",
            out[2]
        );
        assert!(out[2][0] <= out[2][3] && out[2][1] <= out[2][3] && out[2][2] <= out[2][3]);
        assert_eq!(out[3], [17, 15, 15, 128]);
    }

    #[test]
    fn renders_without_panicking_in_light_and_dark_mode() {
        let ctx = Context::default();
        let renderer = SvgMathRenderer::new(ctx.clone());
        for (latex, display) in FORMULAS {
            let _ = renderer.measure(latex, display, 16.0);
        }
        assert!(renderer.wait_idle(Duration::from_secs(10)));
        for color in [
            Color32::from_rgb(33, 29, 29),
            Color32::from_rgb(246, 247, 244),
        ] {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for (latex, display) in FORMULAS {
                    let metrics = renderer.measure(latex, display, 16.0).unwrap();
                    let rect =
                        Rect::from_min_size(pos2(0.0, 0.0), vec2(metrics.width, metrics.height()));
                    renderer.show(ui, latex, display, 16.0, color, rect);
                }
            });
            output.textures_delta.clear();
            assert!(renderer.wait_idle(Duration::from_secs(10)));
        }
    }

    #[test]
    fn unicode_and_rtl_adjacent_math_do_not_panic() {
        let renderer = SvgMathRenderer::new(Context::default());
        for expr in [r"\text{مرحبا } x^2", r"\text{שלום } y", r"x + \text{😀}"] {
            let _ = measure_blocking(&renderer, expr, false, 16.0);
        }
    }

    #[test]
    fn rasterized_formulas_contain_expected_ink_in_light_and_dark_mode() {
        for (fg, expect_dark_ink) in [
            (Color32::from_rgb(33, 29, 29), true),
            (Color32::from_rgb(246, 247, 244), false),
        ] {
            for (latex, display) in FORMULAS {
                let list = parse_and_layout(latex, display, fg).expect("layout");
                let r = rasterize_list(&list, 20.0, 2.0).expect("rasterize");
                let ink = r
                    .pixmap
                    .data()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|px| px[3] > 200)
                    .collect::<Vec<_>>();
                assert!(!ink.is_empty(), "expected opaque ink pixels for {latex:?}");
                let has_expected_luma = ink.iter().any(|px| {
                    let a = f32::from(px[3]);
                    let luma = (0.2126 * f32::from(px[0])
                        + 0.7152 * f32::from(px[1])
                        + 0.0722 * f32::from(px[2]))
                        / a;
                    if expect_dark_ink {
                        luma < 0.35
                    } else {
                        luma > 0.75
                    }
                });
                assert!(
                    has_expected_luma,
                    "unexpected ink luminance for {latex:?} (dark={expect_dark_ink})"
                );
            }
        }
    }

    #[test]
    fn adversarial_and_deeply_nested_formulas_finish_safely() {
        let renderer = SvgMathRenderer::new(Context::default());
        let nested_frac = format!("{}1{}", r"\frac{1}{".repeat(40), "}".repeat(40));
        let nested_sqrt = format!("{}x{}", r"\sqrt{".repeat(40), "}".repeat(40));
        let nested_sup = format!("x{}", "^{x".repeat(40)) + &"}".repeat(40);
        let wide_matrix = format!(
            "\\begin{{matrix}} {} \\end{{matrix}}",
            (0..25)
                .map(|_| "a & b & c & d")
                .collect::<Vec<_>>()
                .join(" \\\\ ")
        );
        let long_valid = "x+".repeat(2000) + "x";
        let inputs = [
            nested_frac.as_str(),
            nested_sqrt.as_str(),
            nested_sup.as_str(),
            wide_matrix.as_str(),
            long_valid.as_str(),
            "\\begin{align}\\begin{cases} a",
            "\\\\",
            "x\0y",
            "\\left(\\right)",
            "$$x$$",
            "\\color{red}{\\frac{1}{2}}",
        ];
        for input in inputs {
            let _ = measure_blocking(&renderer, input, true, 16.0);
        }
    }
}
