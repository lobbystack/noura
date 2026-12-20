use std::collections::HashMap;
use std::sync::{Arc, RwLock};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GlyphonCacheKey {
    pub spans: Vec<GlyphonCacheSpan>,
    pub font_size_bits: u32,
    pub line_height_bits: u32,
    pub width_bits: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GlyphonCacheSpan {
    pub text: String,
    pub family: GlyphonFontFamily,
    pub bold: bool,
    pub italic: bool,
    pub color: Option<[u8; 4]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum GlyphonFontFamily {
    SansSerif,
    Serif,
    Monospace,
    Named(String),
}

impl GlyphonCacheKey {
    #[allow(clippy::too_many_arguments)]
    pub fn single(
        text: impl Into<String>,
        family: GlyphonFontFamily,
        bold: bool,
        italic: bool,
        color: Option<[u8; 4]>,
        font_size_bits: u32,
        line_height_bits: u32,
        width_bits: u32,
    ) -> Self {
        Self {
            spans: vec![GlyphonCacheSpan {
                text: text.into(),
                family,
                bold,
                italic,
                color,
            }],
            font_size_bits,
            line_height_bits,
            width_bits,
        }
    }
}

/// The window and pass a shape request comes from. Each window (egui
/// viewport) counts its own passes, so the cache ages an entry by the
/// passes of the window that last used it, and an idle window keeps its
/// buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheStamp {
    pub viewport: egui::ViewportId,
    pub pass: u64,
}

impl CacheStamp {
    pub fn of(ctx: &egui::Context) -> Self {
        Self {
            viewport: ctx.viewport_id(),
            pass: ctx.cumulative_pass_nr(),
        }
    }
}

/// Passes of its window an entry survives without a use. Text that
/// leaves the screen, a word mid-typing or an old window width falls
/// out after this many passes.
const KEEP_PASSES: u64 = 120;

/// Passes across all windows an entry survives without a use. Catches
/// entries of a window that closed, whose own pass count stops.
const KEEP_TICKS: u64 = 20_000;

/// Passes across all windows between two sweeps.
const SWEEP_EVERY: u64 = 30;

struct Entry {
    buffer: Arc<RwLock<glyphon::Buffer>>,
    viewport: egui::ViewportId,
    pass: u64,
    tick: u64,
}

/// Shaped glyphon buffers shared by every editor in an egui context.
/// Entries unused for [`KEEP_PASSES`] passes of their window are
/// dropped, so typing, resizing, zooming and theme changes don't grow
/// the cache without bound.
pub struct GlyphonCache {
    entries: HashMap<GlyphonCacheKey, Entry>,
    /// The latest pass seen for each window.
    passes: HashMap<egui::ViewportId, u64>,
    stamp: CacheStamp,
    /// Passes seen across all windows.
    tick: u64,
    last_sweep: u64,
}

impl Default for GlyphonCache {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphonCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            passes: HashMap::new(),
            stamp: CacheStamp {
                viewport: egui::ViewportId::ROOT,
                pass: 0,
            },
            tick: 0,
            last_sweep: 0,
        }
    }

    /// Records the window and pass the next requests come from, and
    /// drops stale entries when enough passes have gone by.
    pub fn observe(&mut self, stamp: CacheStamp) {
        self.stamp = stamp;
        let seen = self.passes.insert(stamp.viewport, stamp.pass);
        if seen == Some(stamp.pass) {
            return;
        }
        self.tick += 1;
        if self.tick - self.last_sweep >= SWEEP_EVERY {
            self.sweep();
        }
    }

    fn sweep(&mut self) {
        self.last_sweep = self.tick;
        let passes = &self.passes;
        let tick = self.tick;
        self.entries.retain(|_, entry| {
            let now = passes.get(&entry.viewport).copied().unwrap_or(entry.pass);
            now.saturating_sub(entry.pass) <= KEEP_PASSES
                && tick.saturating_sub(entry.tick) <= KEEP_TICKS
        });
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get_or_shape(
        &mut self,
        key: GlyphonCacheKey,
        shape_fn: impl FnOnce() -> glyphon::Buffer,
    ) -> Arc<RwLock<glyphon::Buffer>> {
        let CacheStamp { viewport, pass } = self.stamp;
        let tick = self.tick;
        let entry = self.entries.entry(key).or_insert_with(|| Entry {
            buffer: Arc::new(RwLock::new(shape_fn())),
            viewport,
            pass,
            tick,
        });
        entry.viewport = viewport;
        entry.pass = pass;
        entry.tick = tick;
        entry.buffer.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str, width: u32) -> GlyphonCacheKey {
        GlyphonCacheKey::single(
            text,
            GlyphonFontFamily::SansSerif,
            false,
            false,
            None,
            16,
            16,
            width,
        )
    }

    fn shape(
        cache: &mut GlyphonCache,
        fs: &mut glyphon::FontSystem,
        text: &str,
        width: u32,
    ) -> Arc<RwLock<glyphon::Buffer>> {
        cache.get_or_shape(key(text, width), || {
            glyphon::Buffer::new(fs, glyphon::Metrics::new(16.0, 16.0))
        })
    }

    fn font_system() -> glyphon::FontSystem {
        glyphon::FontSystem::new_with_locale_and_db(
            "en-US".into(),
            crate::fonts::default_font_database(),
        )
    }

    #[test]
    fn reuses_a_buffer_within_its_lifetime() {
        let mut fs = font_system();
        let mut cache = GlyphonCache::new();
        let root = egui::ViewportId::ROOT;
        cache.observe(CacheStamp {
            viewport: root,
            pass: 1,
        });
        let first = shape(&mut cache, &mut fs, "hello", 100);
        for pass in 2..(KEEP_PASSES * 3) {
            cache.observe(CacheStamp {
                viewport: root,
                pass,
            });
            let again = shape(&mut cache, &mut fs, "hello", 100);
            assert!(Arc::ptr_eq(&first, &again));
        }
    }

    #[test]
    fn stays_bounded_across_edits_and_resizes() {
        let mut fs = font_system();
        let mut cache = GlyphonCache::new();
        let root = egui::ViewportId::ROOT;
        let mut most = 0;
        for pass in 1..5_000u64 {
            cache.observe(CacheStamp {
                viewport: root,
                pass,
            });
            // A word that grows as it's typed, a window that resizes,
            // and a paragraph that stays put.
            shape(&mut cache, &mut fs, &"x".repeat(pass as usize % 300), 100);
            shape(&mut cache, &mut fs, "steady", 100 + pass as u32);
            shape(&mut cache, &mut fs, "steady paragraph", 100);
            most = most.max(cache.len());
        }
        let bound = 2 * (KEEP_PASSES + SWEEP_EVERY) as usize + 1;
        assert!(most <= bound, "cache grew to {most}, bound {bound}");
    }

    #[test]
    fn an_idle_window_keeps_its_buffers() {
        let mut fs = font_system();
        let mut cache = GlyphonCache::new();
        let idle = egui::ViewportId::from_hash_of("idle");
        let busy = egui::ViewportId::ROOT;
        cache.observe(CacheStamp {
            viewport: idle,
            pass: 1,
        });
        let kept = shape(&mut cache, &mut fs, "idle window", 100);
        for pass in 1..(KEEP_PASSES * 10) {
            cache.observe(CacheStamp {
                viewport: busy,
                pass,
            });
            shape(&mut cache, &mut fs, &format!("typing {pass}"), 100);
        }
        cache.observe(CacheStamp {
            viewport: idle,
            pass: 2,
        });
        let again = shape(&mut cache, &mut fs, "idle window", 100);
        assert!(Arc::ptr_eq(&kept, &again));
    }

    #[test]
    fn a_closed_window_loses_its_buffers() {
        let mut fs = font_system();
        let mut cache = GlyphonCache::new();
        let closed = egui::ViewportId::from_hash_of("closed");
        cache.observe(CacheStamp {
            viewport: closed,
            pass: 1,
        });
        shape(&mut cache, &mut fs, "closed window", 100);
        for pass in 1..(KEEP_TICKS + 2 * SWEEP_EVERY) {
            cache.observe(CacheStamp {
                viewport: egui::ViewportId::ROOT,
                pass,
            });
        }
        assert!(cache.is_empty());
    }
}
