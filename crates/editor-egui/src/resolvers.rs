//! Lookups the embedding app answers: links, through `editor-core`'s
//! [`LinkResolver`], and embedded images, through [`EmbedResolver`].

use egui::{CornerRadius, Rect, Ui, Vec2};

pub use editor_core::resolvers::{
    EmbeddedNote, LinkResolver, LinkState, LinkSuggestion, NotFound, OpenedLink, ResolvedLink,
    Sections,
};

/// What the embedding app knows about the content a URL names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EmbedState {
    /// Still loading. The editor reserves this size, in points, and `show`
    /// paints a placeholder in it.
    Loading(Vec2),
    /// Loaded, showing at this size in points at its own size. Points
    /// keep an image's size beside the text when the zoom or the screen's
    /// density changes.
    Loaded(Vec2),
    /// A document's page, at this size in points. A page no taller than
    /// an A4 page for its width lays out as an image of that size does. A
    /// taller one lays out as wide as an A4 page would, and its height
    /// follows its shape past the bottom of the view, so a web page saved
    /// as one long page reads at the width of a paper one.
    Page(Vec2),
    /// Nothing to show: the URL names nothing the app has, or loading it
    /// failed. The editor draws a broken-image marker in its place and
    /// never asks `show` to paint it.
    NotFound,
    /// A remote image nobody asked for yet. The editor draws a Load image
    /// button in its place, and asks [`EmbedResolver::load`] when it's
    /// pressed. Nothing loads before that.
    NotLoaded,
    /// A remote image whose load failed. The editor draws a button that
    /// tries again through [`EmbedResolver::load`].
    Failed,
}

/// Loads and paints embedded content such as images. The editor asks by the
/// URL written in the note; the embedding app decides what it names and
/// whether to load it. It is `Send` so an editor can live in a window that
/// draws on its own schedule.
pub trait EmbedResolver: Send {
    /// What the app knows about the content at `url`.
    fn state(&self, url: &str) -> EmbedState;

    /// Shows the content in the provided Ui at the provided Rect, with the
    /// given corner rounding.
    fn show(&self, ui: &mut Ui, url: &str, rect: Rect, rounding: CornerRadius);

    /// Called each frame while content may be shown soon, so loading can
    /// start before it is time to show it. Remote images never load here.
    fn prefetch(&self, url: &str);

    /// Load the remote image at `url`, as its Load image button asks.
    fn load(&self, _url: &str) {}

    /// Changes whenever any return value could change.
    fn seq(&self) -> u64;
}

/// Finds nothing: every embed draws as not found.
impl EmbedResolver for () {
    fn state(&self, _url: &str) -> EmbedState {
        EmbedState::NotFound
    }
    fn show(&self, _ui: &mut Ui, _url: &str, _rect: Rect, _rounding: CornerRadius) {}
    fn prefetch(&self, _url: &str) {}
    fn seq(&self) -> u64 {
        0
    }
}

/// Metrics of a typeset mathematical formula, in logical points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathMetrics {
    /// Total width in points.
    pub width: f32,
    /// Height above the mathematical baseline in points.
    pub ascent: f32,
    /// Depth below the mathematical baseline in points.
    pub descent: f32,
}

impl MathMetrics {
    /// Total height (`ascent + descent`) in points.
    pub fn height(self) -> f32 {
        self.ascent + self.descent
    }
}

/// Measures and draws LaTeX formulas for `$...$` and `$$...$$` nodes when
/// the caret is outside the formula. Implementations live outside
/// `editor-egui` so the editor stays decoupled from rendering backends.
pub trait MathRenderer: Send {
    /// Lay out `latex` at `font_size` points and return its bounding metrics.
    /// Returns `None` when rendering is disabled, still running in the
    /// background, or rejected/failed, in which case the editor draws the raw
    /// source.
    fn measure(&self, latex: &str, display: bool, font_size: f32) -> Option<MathMetrics>;

    /// Draw `latex` into `rect` with `color`.
    fn show(
        &self,
        ui: &mut Ui,
        latex: &str,
        display: bool,
        font_size: f32,
        color: egui::Color32,
        rect: Rect,
    );

    /// Changes whenever a formula finishes rendering or becomes invalid so
    /// the editor refreshes its layout cache.
    fn seq(&self) -> u64 {
        0
    }
}

/// Renders no formulas: every math node falls back to its raw LaTeX source.
impl MathRenderer for () {
    fn measure(&self, _latex: &str, _display: bool, _font_size: f32) -> Option<MathMetrics> {
        None
    }

    fn show(
        &self,
        _ui: &mut Ui,
        _latex: &str,
        _display: bool,
        _font_size: f32,
        _color: egui::Color32,
        _rect: Rect,
    ) {
    }
}

/// Logical size of a rendered diagram, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiagramMetrics {
    /// Width in logical points.
    pub width: f32,
    /// Height in logical points.
    pub height: f32,
}

/// Measures and draws fenced diagrams (such as `mermaid` code blocks) when
/// the caret is outside the block. Implementations live outside `editor-egui`
/// so the editor stays decoupled from rendering backends.
pub trait DiagramRenderer: Send {
    /// Lay out `source` for `dark_mode` and return its natural size in points.
    /// Returns `None` when rendering is disabled, still running in the
    /// background, or rejected/failed, in which case the editor shows the raw
    /// fenced code block.
    fn measure(&self, source: &str, dark_mode: bool) -> Option<DiagramMetrics>;

    /// Draw `source` into `rect` for `dark_mode`.
    fn show(&self, ui: &mut Ui, source: &str, dark_mode: bool, rect: Rect);

    /// Changes whenever a diagram finishes rendering or becomes invalid so
    /// the editor refreshes its layout cache.
    fn seq(&self) -> u64 {
        0
    }
}

/// Renders nothing: every diagram stays as its raw fenced code block.
impl DiagramRenderer for () {
    fn measure(&self, _source: &str, _dark_mode: bool) -> Option<DiagramMetrics> {
        None
    }

    fn show(&self, _ui: &mut Ui, _source: &str, _dark_mode: bool, _rect: Rect) {}
}
