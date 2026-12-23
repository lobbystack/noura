//! PDF files in tabs and in notes. hayro parses a PDF, unlocks it with its
//! password and draws its pages; a device of Noura's own collects the text
//! of each page for search and selection, and `pdf_links` reads each
//! page's links, which a click follows. Each PDF tab has a thread of its
//! own that holds the parsed document, so opening, drawing, searching,
//! reading text and unlocking never hold up the thread that draws the
//! window. Bytes come through
//! `local-core`'s checks. Noura logs, saves and shows a password nowhere,
//! and wipes its own copy once hayro has tried it. Copies that hayro makes
//! while it tries one, or that a client's text field leaves behind, are
//! freed without being wiped.
//!
//! A tab lays its pages out one under the other, and its client scrolls
//! through them and says which part shows. The tab draws the pages near
//! that part in tiles of at most [`TILE_WIDTH`] by [`TILE_HEIGHT`] pixels,
//! at the pixels per point of the client's screen, and forgets the tiles
//! far from it. A page of any height draws as sharp as a short one, and a
//! PDF of any length holds about as many tiles as fill a few screens.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    ops::{Range, RangeInclusive},
    panic::AssertUnwindSafe,
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    time::{Duration, Instant, SystemTime},
};

use hayro::{
    PixmapSettings, RenderCache, RenderSettings,
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, InterpreterSettings, SoftMask, TransformExt,
        font::{Glyph, GlyphRun},
        hayro_cmap::BfString,
        hayro_syntax::{
            DecryptionError, LoadPdfError, Pdf,
            object::{Dict, Name, Stream},
            page::Page,
        },
        interpret_page,
    },
    kurbo::{Affine, BezPath, Point, Rect},
    vello_cpu::{self, Pixmap, RenderContext, color::palette::css::WHITE},
};
use local_core::WorkspaceEngine;
use unicode_normalization::char::{decompose_compatible, is_combining_mark};
use zeroize::Zeroizing;

use crate::{
    AppError,
    error::Access,
    pdf_links::{
        Destinations, PdfDestination, PdfLink, PdfLinkTarget, PdfOutlineItem, PdfPageStep,
    },
    pdf_selection::{self, Caret, Unit},
};

/// The largest PDF Noura opens, in bytes. hayro reads the whole file.
pub const MAX_PDF_BYTES: u64 = 512 * 1024 * 1024;

/// The zoom levels Zoom in and Zoom out step through, as scales of the
/// page's own size. A pinch zooms anywhere from the first to the last.
pub const ZOOM_STEPS: [f32; 16] = [
    0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0,
];

/// How long after a pinch last zoomed the pages the tab asks for tiles at
/// their new size. Until then, the tiles it has stretch.
pub(crate) const PINCH_SETTLE: Duration = Duration::from_millis(150);

/// The smallest and largest a tab draws its pages, as scales of their own
/// size.
const SMALLEST: f32 = ZOOM_STEPS[0];
const LARGEST: f32 = ZOOM_STEPS[ZOOM_STEPS.len() - 1];

/// How wide a thumbnail draws a page, in points.
pub const THUMBNAIL_WIDTH: f32 = 100.0;

/// How tall a thumbnail draws a page at most, in points. A taller page's
/// thumbnail narrows to keep its shape.
pub const THUMBNAIL_MAX_HEIGHT: f32 = 2.0 * THUMBNAIL_WIDTH;

/// The space above each page of a tab and below the last, in points.
pub const PAGE_GAP: f32 = 12.0;

/// The widest a tile of a page is, in pixels. A page wider than this at
/// its zoom draws in columns of tiles.
pub const TILE_WIDTH: u32 = 2048;

/// The tallest a tile of a page is, in pixels.
pub const TILE_HEIGHT: u32 = 1024;

/// How many tiles, one under the other, a tab's thread draws in one pass,
/// which reads the page once for all of them.
const TILES_PER_PASS: usize = 4;

/// How far past each side of the view a tab draws its pages before they
/// show, in heights and widths of the view.
pub(crate) const DRAW_AHEAD: f32 = 1.0;

/// How far past each side of the view a tab keeps the tiles it drew, in
/// heights and widths of the view.
pub(crate) const KEEP_AHEAD: f32 = 2.0;

/// The most bytes of tiles a tab keeps beside the tiles that show.
pub const MAX_TILE_BYTES: usize = 256 * 1024 * 1024;

/// The most tiles a tab asks its thread for at once.
pub(crate) const MAX_ASKED_TILES: usize = 256;

/// The share of a tab's density at which a page that shows with nothing
/// drawn for it draws first, whole and blurred, before its sharp tiles.
/// A scanned page draws so in about a quarter of the time.
pub(crate) const PREVIEW_SHARE: f32 = 0.25;

/// How many pixels an image must hold for its page to draw a preview
/// first. A page of text and lines takes about as long to draw blurred as
/// sharp, so it draws sharp at once; a page that shows a large image, as
/// a scan does, draws blurred in a fraction of the time.
const PREVIEW_IMAGE_PIXELS: u64 = 1_000_000;

/// The most thumbnails a tab keeps.
pub const MAX_THUMBNAILS: usize = 240;

/// The widest or tallest Noura draws a thumbnail, in pixels.
const MAX_SIDE: f32 = 4096.0;

/// The most pixels a tab draws a page on a side, at any zoom.
const MAX_PAGE_PIXELS: f64 = 4_194_304.0;

/// The message for a PDF with no pages.
const NO_PAGES: &str = "This PDF has no pages.";

/// How wide an embed in a note lays out its page, in pixels: as wide as
/// an image this many pixels wide, so 600 points on a screen with two
/// pixels a point, or narrower to fit the note.
pub const EMBED_WIDTH: f32 = 1200.0;

/// How a PDF tab stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfState {
    /// The PDF is being read on its own thread.
    Opening,
    /// The PDF asks for its password. `wrong` says the last one you gave
    /// didn't open it.
    Locked {
        wrong: bool,
    },
    /// The password you gave is being tried.
    Unlocking,
    Ready,
    /// The PDF couldn't open, for the reason `message` gives.
    Failed {
        message: String,
    },
}

/// How large a PDF tab draws its pages. The interface zoom leaves them
/// alone: at a scale of 1, a page shows its own size on the screen, as it
/// would print, at any interface zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PdfZoom {
    /// The widest page as wide as the tab.
    FitWidth,
    /// At this scale of the page's own size, from the first of
    /// [`ZOOM_STEPS`] to the last.
    Scale(f32),
}

/// A page, or a part of one, drawn to pixels on a white background.
#[derive(Clone)]
pub struct PdfPicture {
    /// The page's number, from 1.
    pub page: usize,
    pub width: u32,
    pub height: u32,
    /// The pixels, row by row, as premultiplied RGBA. Every pixel is
    /// opaque.
    pub rgba: Arc<[u8]>,
    /// Differs for every picture Noura draws, so a client knows when to
    /// upload one again.
    pub generation: u64,
}

/// Two pictures are the same when they are one drawing.
impl PartialEq for PdfPicture {
    fn eq(&self, other: &Self) -> bool {
        self.generation == other.generation
    }
}

impl std::fmt::Debug for PdfPicture {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PdfPicture")
            .field("page", &self.page)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

/// Which tile of a page a drawing is: the page, the pixels per point the
/// page draws at, and the tile's column and row in the page's grid of
/// [`TILE_WIDTH`] by [`TILE_HEIGHT`] tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PdfTileKey {
    /// The page's number, from 1.
    pub page: usize,
    density: u32,
    pub column: u32,
    pub row: u32,
}

impl PdfTileKey {
    pub(crate) fn new(page: usize, density: f32, column: u32, row: u32) -> Self {
        Self {
            page,
            density: density.to_bits(),
            column,
            row,
        }
    }

    /// The pixels per point the tile draws its page at.
    pub fn density(&self) -> f32 {
        f32::from_bits(self.density)
    }

    /// Every key of the page `page`, in key order.
    pub(crate) fn of_page(page: usize) -> RangeInclusive<Self> {
        let first = Self {
            page,
            density: 0,
            column: 0,
            row: 0,
        };
        first..=Self {
            density: u32::MAX,
            column: u32::MAX,
            row: u32::MAX,
            ..first
        }
    }
}

/// A tile of a page, drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfTile {
    pub key: PdfTileKey,
    /// Where the tile's top-left pixel lies in the whole page drawn at the
    /// key's density: pixels across, then down.
    pub x: u32,
    pub y: u32,
    pub picture: PdfPicture,
}

/// The part of a PDF tab's pages that shows, in points from the top-left
/// corner of the pages as [`PdfView::page_rect`] lays them out.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PdfArea {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// The [`PdfJump::seq`] of the newest jump the client made, 0 for none.
    pub jump: u64,
}

impl PdfArea {
    /// The area with a finite place and at least a point each way.
    fn sanitized(self) -> Self {
        let finite = |value: f32, otherwise: f32| {
            if value.is_finite() { value } else { otherwise }
        };
        Self {
            left: finite(self.left, 0.0).max(0.0),
            top: finite(self.top, 0.0).max(0.0),
            width: finite(self.width, 1.0).max(1.0),
            height: finite(self.height, 1.0).max(1.0),
            jump: self.jump,
        }
    }
}

/// Where a PDF tab's client scrolls its pages to, once: to a page you
/// picked or a link named, to a match, or to keep what shows in place as
/// the zoom changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfJump {
    /// Differs for each jump. The client hands back the newest it made in
    /// [`PdfArea::jump`].
    pub seq: u64,
    /// How far to scroll down from the top of the pages, in points.
    pub top: f32,
    /// How far to scroll across from their left, in points, or `None` to
    /// leave the scroll across alone.
    pub left: Option<f32>,
}

/// Where a PDF tab is, as its view state keeps it across launches: the
/// page at the top of the view, from 1, how far down that page the view's
/// top is, in the page's own points, and the zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PdfPlace {
    pub(crate) page: usize,
    pub(crate) down: f32,
    pub(crate) zoom: PdfZoom,
}

/// A place in a tab's pages for a jump to bring into view.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Anchor {
    page: usize,
    /// How far down the page the place is, in the page's own points.
    down: f32,
    /// How far below the view's top the place lands, in points.
    at: f32,
    /// How far across the page the place is, in the page's own points
    /// from its left, and how far right of the view's left it lands, in
    /// points. `None` leaves the scroll across alone.
    across: Option<(f32, f32)>,
    /// The page's top stays in view when the place is near it.
    keep_top: bool,
}

impl Anchor {
    /// The top of the page `page`, a gap below the view's top.
    fn top_of(page: usize) -> Self {
        Self {
            page,
            down: 0.0,
            at: PAGE_GAP,
            across: None,
            keep_top: true,
        }
    }
}

/// A rectangle of a tab's laid-out pages, in points from their top-left
/// corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Zone {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl Zone {
    /// `area`, grown by `margin` times its width on each side and its
    /// height above and below.
    pub(crate) fn around(area: &PdfArea, margin: f32) -> Self {
        let (across, down) = (area.width * margin, area.height * margin);
        Self {
            left: area.left - across,
            top: area.top - down,
            right: area.left + area.width + across,
            bottom: area.top + area.height + down,
        }
    }

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    /// How far `other` lies from this zone's middle, in points.
    pub(crate) fn distance_from_middle(&self, other: &Self) -> f32 {
        let x = (self.left + self.right) / 2.0;
        let y = (self.top + self.bottom) / 2.0;
        let across = (other.left - x).max(x - other.right).max(0.0);
        let down = (other.top - y).max(y - other.bottom).max(0.0);
        across.hypot(down)
    }
}

/// One place a search found its text.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfMatch {
    /// The page's number, from 1.
    pub page: usize,
    /// The line the match is on.
    pub snippet: String,
    /// How far down the page that line's text starts, in the page's own
    /// points.
    pub top: f32,
    /// Where the matched text lies, one rectangle for each line it runs
    /// across: left, top, width and height in the page's own points from
    /// its top-left corner, as it draws.
    pub rects: Vec<[f32; 4]>,
}

/// Part of a match on a page as the tab lays it out: a match that runs
/// across two lines has two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfHighlight {
    /// The match's index in [`PdfSearch::matches`].
    pub index: usize,
    /// The match is the search's current one.
    pub current: bool,
    /// Left, top, width and height in the client's points, from the
    /// top-left corner of the page as it lays out at the zoom.
    pub rect: [f32; 4],
}

/// A PDF tab's search.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfSearch {
    /// What you searched for.
    pub query: String,
    /// What the search found, in page order.
    pub matches: Vec<PdfMatch>,
    /// The match that shows, as an index into `matches`.
    pub current: Option<usize>,
    /// The search runs on the PDF's thread.
    pub searching: bool,
}

/// What a PDF tab shows: the PDF's pages laid out one under the other,
/// where you are in them, how large they draw and the tiles drawn so far,
/// its thumbnails and its search.
#[derive(Debug, Clone)]
pub struct PdfView {
    path: String,
    state: PdfState,
    /// When the PDF last started opening or unlocking.
    waiting_since: Instant,
    /// Each page's size in points, as it draws, rotation included.
    pages: Vec<[f32; 2]>,
    /// The heights of the pages before each page, added up, and of every
    /// page last.
    heights: Vec<f64>,
    /// The widest page's width, in points.
    widest: f32,
    page: usize,
    /// The page at the top of the view, from 1.
    top_page: usize,
    zoom: PdfZoom,
    /// How wide the tab draws its pages at most, in points, as its client
    /// said.
    width: Option<f32>,
    /// The pixels per point of the client's screen.
    pixels_per_point: f32,
    /// The interface zoom the client draws at, which leaves the pages'
    /// size on the screen alone.
    interface_zoom: f32,
    /// When a pinch last zoomed the pages.
    pinched: Option<Instant>,
    /// What the client showed last.
    area: Option<PdfArea>,
    thumbnails_shown: bool,
    tiles: BTreeMap<PdfTileKey, PdfTile>,
    /// How many bytes of pixels `tiles` holds.
    tile_bytes: usize,
    /// The tiles whose newest drawing failed.
    undrawn: BTreeSet<PdfTileKey>,
    thumbnails: HashMap<usize, PdfPicture>,
    search: PdfSearch,
    /// The jump the client hasn't made yet, and its number.
    jump: Option<(u64, Anchor)>,
    /// The view's top where the last jump landed. Its page stays the one
    /// that shows until you scroll away from there, as when the end of
    /// the pages keeps a short last page from reaching the view's top.
    landed: Option<f32>,
    /// The text of the pages the PDF's thread read so far, by page.
    texts: HashMap<usize, Arc<Vec<Line>>>,
    /// The text you selected, from where you started to where you went.
    selection: Option<Selection>,
    /// The links of the pages the PDF's thread read so far, by page.
    links: HashMap<usize, Arc<Vec<PdfLink>>>,
    /// The PDF's outline, once the thread read it.
    outline: Arc<Vec<PdfOutlineItem>>,
    outline_shown: bool,
    /// The outline's entries whose entries show under them.
    outline_open: HashSet<usize>,
}

/// An entry of a PDF's outline that shows in its panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfOutlineRow {
    /// Its index in [`PdfView::outline`].
    pub index: usize,
    /// Whether the entries under it show, or `None` when it has none.
    pub expanded: Option<bool>,
}

/// Selected text: from the caret where you started selecting to the one
/// you moved to, which may come before it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Selection {
    anchor: Caret,
    focus: Caret,
}

impl Selection {
    /// The text from `anchor` to `focus`, or `None` when they meet.
    fn new(anchor: Caret, focus: Caret) -> Option<Self> {
        (anchor != focus).then_some(Self { anchor, focus })
    }

    /// The selection's first caret and its last.
    fn ordered(&self) -> (Caret, Caret) {
        (self.anchor.min(self.focus), self.anchor.max(self.focus))
    }
}

/// How long after a press another press counts as the next click of a
/// double- or triple-click.
const MULTI_CLICK: Duration = Duration::from_millis(500);

/// How far from a press, in the client's points, another press counts as
/// the next click of a double- or triple-click.
const MULTI_CLICK_SLOP: f32 = 4.0;

/// A selection you're making by dragging: what the press selected, which
/// the selection always holds, and how far each move reaches.
#[derive(Debug, Clone, Copy)]
struct Gesture {
    anchor: (Caret, Caret),
    unit: Unit,
}

/// A press on a page: where on the page, in its own points, how many
/// clicks in a row it made, and whether it extends the selection.
#[derive(Debug, Clone, Copy)]
struct Press {
    page: usize,
    at: [f32; 2],
    clicks: u8,
    extend: bool,
}

impl PdfView {
    fn new(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            state: PdfState::Opening,
            waiting_since: Instant::now(),
            pages: Vec::new(),
            heights: vec![0.0],
            widest: 0.0,
            page: 1,
            top_page: 1,
            zoom: PdfZoom::FitWidth,
            width: None,
            pixels_per_point: 1.0,
            interface_zoom: 1.0,
            pinched: None,
            area: None,
            thumbnails_shown: false,
            tiles: BTreeMap::new(),
            tile_bytes: 0,
            undrawn: BTreeSet::new(),
            thumbnails: HashMap::new(),
            search: PdfSearch::default(),
            jump: None,
            landed: None,
            texts: HashMap::new(),
            selection: None,
            links: HashMap::new(),
            outline: Arc::default(),
            outline_shown: false,
            outline_open: HashSet::new(),
        }
    }

    fn set_pages(&mut self, pages: Vec<[f32; 2]>) {
        let mut total = 0.0;
        self.heights = std::iter::once(0.0)
            .chain(pages.iter().map(|[_, height]| {
                total += f64::from(height.max(0.0));
                total
            }))
            .collect();
        self.widest = pages.iter().map(|[width, _]| *width).fold(0.0, f32::max);
        self.pages = pages;
    }

    /// The PDF's workspace path.
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn state(&self) -> &PdfState {
        &self.state
    }

    /// How long the PDF has been opening, or unlocking with a password,
    /// while it is. Most PDFs open within a frame or two, so a client
    /// shows that it's waiting only once this grows.
    pub fn waiting_for(&self) -> Option<Duration> {
        matches!(self.state, PdfState::Opening | PdfState::Unlocking)
            .then(|| self.waiting_since.elapsed())
    }

    /// How many pages the PDF has, once it's open.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The page that shows, from 1: the one at the middle of the view, or
    /// the one you last went to until you scroll.
    pub fn page(&self) -> usize {
        self.page
    }

    /// The page at the top of the view, from 1, as the toolbar shows it: the
    /// one whose top, or the gap above it, the view's top lies on or past.
    /// After you go to a page or a link's destination, that page until you
    /// scroll, as when the end of the pages keeps the last from reaching
    /// the view's top.
    pub fn page_at_top(&self) -> usize {
        self.top_page
    }

    /// The size of the page `page` in points, across then down, as it
    /// draws.
    pub fn page_size(&self, page: usize) -> Option<[f32; 2]> {
        page.checked_sub(1)
            .and_then(|index| self.pages.get(index))
            .copied()
    }

    pub fn zoom(&self) -> PdfZoom {
        self.zoom
    }

    /// How large the pages show on the screen against their own size: the
    /// zoom's scale, or for Fit width, what fits the widest page to the
    /// tab. The toolbar shows it.
    pub fn magnification(&self) -> f32 {
        match self.zoom {
            PdfZoom::Scale(scale) => scale,
            PdfZoom::FitWidth => match self.width {
                Some(width) if self.widest > 0.0 => {
                    (width * self.interface_zoom / self.widest).clamp(SMALLEST, LARGEST)
                }
                _ => 1.0,
            },
        }
    }

    /// The client's points per point of a page: the magnification, less
    /// the interface zoom the client's points carry.
    pub fn scale(&self) -> f32 {
        self.magnification() / self.interface_zoom
    }

    /// How long until the pinch under way settles and the tab asks for
    /// tiles at the pages' new size. The client draws again then.
    pub fn settles_in(&self) -> Option<Duration> {
        let left = PINCH_SETTLE.checked_sub(self.pinched?.elapsed())?;
        (!left.is_zero()).then_some(left)
    }

    /// The pixels per point of the client's screen, as it said.
    pub fn pixels_per_point(&self) -> f32 {
        self.pixels_per_point
    }

    /// The pixels per point the tab draws its pages at: the scale times
    /// the screen's pixels per point, so a page draws a pixel for each of
    /// the screen's.
    pub fn density(&self) -> f32 {
        // The screen's own pixels per point, before the interface zoom,
        // so the density stays the same across interface zooms.
        density_of(
            self.magnification(),
            self.pixels_per_point / self.interface_zoom,
        )
    }

    /// The size of the laid-out pages in points: as wide as the widest
    /// page or the tab, with a gap each side, and as tall as the pages
    /// with a gap above each and below the last.
    pub fn content_size(&self) -> [f32; 2] {
        let gaps = f64::from(PAGE_GAP) * (self.pages.len() as f64 + 1.0);
        let pages = self.heights.last().copied().unwrap_or(0.0) * f64::from(self.scale());
        [self.column_width(), (gaps + pages) as f32]
    }

    fn column_width(&self) -> f32 {
        let pages = self.widest * self.scale() + 2.0 * PAGE_GAP;
        self.width
            .map_or(pages, |width| pages.max(width + 2.0 * PAGE_GAP))
    }

    /// How far down the laid-out pages the page `page` starts, in points.
    fn page_top(&self, page: usize) -> f64 {
        let index = page.saturating_sub(1).min(self.pages.len());
        let above = self.heights.get(index).copied().unwrap_or(0.0);
        f64::from(PAGE_GAP) * (index as f64 + 1.0) + above * f64::from(self.scale())
    }

    fn page_bottom(&self, page: usize) -> f64 {
        let height = self.page_size(page).map_or(0.0, |size| size[1]);
        self.page_top(page) + f64::from(height * self.scale())
    }

    /// Where the page `page` lays out, in points from the top-left corner
    /// of the pages: its left, top, width and height at the zoom. Pages
    /// line up on the middle of the widest.
    pub fn page_rect(&self, page: usize) -> Option<[f32; 4]> {
        let [width, height] = self.page_size(page)?;
        let scale = self.scale();
        Some([
            self.page_left(page),
            self.page_top(page) as f32,
            width * scale,
            height * scale,
        ])
    }

    /// The pages that lie wholly or in part between `top` and `bottom`
    /// points down the laid-out pages, by number.
    pub fn pages_between(&self, top: f32, bottom: f32) -> Range<usize> {
        let count = self.pages.len();
        let first = partition(count, |index| self.page_bottom(index + 1) <= f64::from(top));
        let end = partition(count, |index| self.page_top(index + 1) < f64::from(bottom));
        first + 1..end.max(first) + 1
    }

    /// The page at `down` points down the laid-out pages. Each page takes
    /// half the gap above it and half the gap below.
    fn page_at(&self, down: f32) -> usize {
        let half = f64::from(PAGE_GAP / 2.0);
        let index = partition(self.pages.len(), |index| {
            self.page_bottom(index + 1) + half <= f64::from(down)
        });
        (index + 1).min(self.pages.len().max(1))
    }

    /// The tiles of the page `page` the tab keeps, in key order. Those
    /// drawn at another density, for another zoom or screen, stay until
    /// the tiles at the newest one cover the part of the page that shows.
    pub fn tiles(&self, page: usize) -> impl Iterator<Item = &PdfTile> {
        self.tiles
            .range(PdfTileKey::of_page(page))
            .map(|(_, tile)| tile)
    }

    /// The tile `key`, while the tab keeps it.
    pub fn tile(&self, key: &PdfTileKey) -> Option<&PdfTile> {
        self.tiles.get(key)
    }

    /// How many tiles the tab keeps.
    #[cfg(feature = "test-hooks")]
    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    /// How many bytes of pixels the tab's tiles hold.
    pub fn tile_bytes(&self) -> usize {
        self.tile_bytes
    }

    /// Whether the newest drawing of a tile of the page `page`, at the
    /// newest density, failed.
    pub fn page_failed(&self, page: usize) -> bool {
        let density = self.density().to_bits();
        self.undrawn
            .range(PdfTileKey::of_page(page))
            .any(|key| key.density == density)
    }

    /// Where the client should scroll to, until it says it did.
    pub fn jump(&self) -> Option<PdfJump> {
        let (seq, anchor) = self.jump?;
        let page = anchor.page.clamp(1, self.pages.len().max(1));
        let page_top = self.page_top(page);
        let mut top =
            page_top + f64::from(anchor.down) * f64::from(self.scale()) - f64::from(anchor.at);
        if anchor.keep_top {
            top = top.max(page_top - f64::from(PAGE_GAP));
        }
        let page_left = self.page_left(page);
        let left = anchor
            .across
            .map(|(across, at)| (page_left + across * self.scale() - at).max(0.0));
        Some(PdfJump {
            seq,
            top: top.max(0.0) as f32,
            left,
        })
    }

    /// The place at the middle of the view, to keep there across a change
    /// of zoom.
    fn middle(&self) -> Option<Anchor> {
        let area = self.area?;
        self.place_at([area.width / 2.0, area.height / 2.0])
    }

    /// The place `at` points right of and below the view's top-left
    /// corner, to keep there across a change of zoom.
    fn place_at(&self, at: [f32; 2]) -> Option<Anchor> {
        let area = self.area?;
        if self.pages.is_empty() {
            return None;
        }
        let [x, y] = at.map(|side| if side.is_finite() { side } else { 0.0 });
        let down = area.top + y;
        let page = self.page_at(down);
        let scale = f64::from(self.scale());
        let below = (f64::from(down) - self.page_top(page)) / scale;
        let across = (f64::from(area.left + x) - f64::from(self.page_left(page))) / scale;
        Some(Anchor {
            page,
            down: below as f32,
            at: y,
            across: Some((across as f32, x)),
            keep_top: false,
        })
    }

    /// How far from the pages' left the page `page` starts, in points.
    /// Each page lies in the middle of the column.
    fn page_left(&self, page: usize) -> f32 {
        let width = self.page_size(page).map_or(0.0, |size| size[0]);
        (self.column_width() - width * self.scale()) / 2.0
    }

    pub fn thumbnails_shown(&self) -> bool {
        self.thumbnails_shown
    }

    /// The PDF's outline, its table of contents, entry by entry in reading
    /// order: empty while the thread reads it, and for a PDF without one.
    pub fn outline(&self) -> &[PdfOutlineItem] {
        &self.outline
    }

    /// Whether the outline panel shows, which it does only for a PDF with
    /// an outline.
    pub fn outline_shown(&self) -> bool {
        self.outline_shown && !self.outline.is_empty()
    }

    /// The outline's entries that show: those under no collapsed entry.
    pub fn outline_rows(&self) -> Vec<PdfOutlineRow> {
        let mut rows = Vec::new();
        // The depth of the collapsed entry whose entries are hidden.
        let mut hidden_below: Option<usize> = None;
        for (index, item) in self.outline.iter().enumerate() {
            match hidden_below {
                Some(depth) if item.depth > depth => continue,
                _ => hidden_below = None,
            }
            let has_children = self
                .outline
                .get(index + 1)
                .is_some_and(|next| next.depth > item.depth);
            let expanded = has_children.then(|| self.outline_open.contains(&index));
            if expanded == Some(false) {
                hidden_below = Some(item.depth);
            }
            rows.push(PdfOutlineRow { index, expanded });
        }
        rows
    }

    /// The pages the thumbnails panel lists, one each.
    #[cfg(feature = "test-hooks")]
    pub fn thumbnail_pages(&self) -> impl Iterator<Item = usize> + use<> {
        1..=self.pages.len()
    }

    /// The thumbnail of the page `page`, once it's drawn.
    pub fn thumbnail(&self, page: usize) -> Option<&PdfPicture> {
        self.thumbnails.get(&page)
    }

    pub fn search(&self) -> &PdfSearch {
        &self.search
    }

    /// Where the search's matches lie on the page `page`, for the client
    /// to mark, in the order they come.
    pub fn highlights(&self, page: usize) -> Vec<PdfHighlight> {
        let matches = &self.search.matches;
        let from = matches.partition_point(|found| found.page < page);
        let to = matches.partition_point(|found| found.page <= page);
        let scale = self.scale();
        matches[from..to.max(from)]
            .iter()
            .enumerate()
            .flat_map(|(offset, found)| {
                let index = from + offset;
                let current = self.search.current == Some(index);
                found.rects.iter().map(move |rect| PdfHighlight {
                    index,
                    current,
                    rect: rect.map(|side| side * scale),
                })
            })
            .collect()
    }

    /// Whether any text is selected.
    pub fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    /// Where the selected text lies on the page `page`, one rectangle for
    /// each line: left, top, width and height in the client's points from
    /// the top-left corner of the page as it lays out at the zoom.
    pub fn selection_rects(&self, page: usize) -> Vec<[f32; 4]> {
        let (Some(selection), Some(lines)) = (self.selection, self.texts.get(&page)) else {
            return Vec::new();
        };
        let (start, end) = selection.ordered();
        let scale = self.scale();
        pdf_selection::rects(lines, page, start, end)
            .into_iter()
            .map(|rect| rect.map(|side| side * scale))
            .collect()
    }

    /// The selected text, line by line, or `None` when nothing is
    /// selected or the text of a page it runs across is still being read.
    pub fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selection?.ordered();
        let last = end.page.min(self.pages.len());
        let mut pieces = Vec::new();
        for page in start.page..=last {
            pieces.extend(pdf_selection::pieces(
                self.texts.get(&page)?,
                page,
                start,
                end,
            ));
        }
        Some(pieces.join("\n"))
    }

    /// The selected text on the page `page`, line by line, or `None` when
    /// none of it is there.
    pub fn selected_text_on(&self, page: usize) -> Option<String> {
        let (start, end) = self.selection?.ordered();
        let pieces = pdf_selection::pieces(self.texts.get(&page)?, page, start, end);
        (!pieces.is_empty()).then(|| pieces.join("\n"))
    }

    /// Whether the point `at`, in points from the top-left corner of the
    /// laid-out pages, lies over a page's text.
    pub fn over_text(&self, at: [f32; 2]) -> bool {
        self.locate(at).is_some_and(|(page, point)| {
            self.texts
                .get(&page)
                .is_some_and(|lines| pdf_selection::over_text(lines, point))
        })
    }

    /// The links on the page `page`, once the PDF's thread read them, in
    /// the order the page lists them. Their rectangles are in the page's
    /// own points; the client scales them by [`Self::scale`].
    pub fn links(&self, page: usize) -> &[PdfLink] {
        self.links.get(&page).map_or(&[], |links| links.as_slice())
    }

    /// The link at the point `at`, in points from the top-left corner of
    /// the laid-out pages: the one the page lists last, which lies over
    /// the others.
    pub fn link_at(&self, at: [f32; 2]) -> Option<&PdfLink> {
        let (page, point) = self.locate(at)?;
        let [width, height] = self.page_size(page)?;
        if !(0.0..=width).contains(&point[0]) || !(0.0..=height).contains(&point[1]) {
            return None;
        }
        self.links(page)
            .iter()
            .rev()
            .find(|link| link.contains(point))
    }

    /// The page nearest the point `at`, in points from the top-left corner
    /// of the laid-out pages, and the point in that page's own points from
    /// its top-left corner.
    fn locate(&self, at: [f32; 2]) -> Option<(usize, [f32; 2])> {
        if self.pages.is_empty() || !at.iter().all(|side| side.is_finite()) {
            return None;
        }
        let page = self.page_at(at[1]);
        let scale = f64::from(self.scale());
        let across = (f64::from(at[0]) - f64::from(self.page_left(page))) / scale;
        let down = (f64::from(at[1]) - self.page_top(page)) / scale;
        Some((page, [across as f32, down as f32]))
    }

    /// Where the tab is, once its PDF is open, shows and made its last
    /// jump. The place on the page is rounded to a tenth of a point.
    pub(crate) fn place(&self) -> Option<PdfPlace> {
        if self.state != PdfState::Ready || self.jump.is_some() {
            return None;
        }
        let area = self.area?;
        let page = self.top_page.clamp(1, self.pages.len().max(1));
        let down = (f64::from(area.top) - self.page_top(page)) / f64::from(self.scale());
        let down = ((down.max(0.0) * 10.0).round() / 10.0) as f32;
        Some(PdfPlace {
            page,
            down: if down.is_finite() { down } else { 0.0 },
            zoom: self.zoom,
        })
    }

    /// The pixels per point the thumbnail of the page `page` draws at on
    /// a screen with `pixels_per_point`: [`THUMBNAIL_WIDTH`] wide, or
    /// [`THUMBNAIL_MAX_HEIGHT`] tall for a tall page, within [`MAX_SIDE`].
    fn thumbnail_density(&self, page: usize, pixels_per_point: f32) -> f32 {
        let [width, height] = self.page_size(page).unwrap_or([1.0, 1.0]);
        let scale = (THUMBNAIL_WIDTH / width.max(1.0)).min(THUMBNAIL_MAX_HEIGHT / height.max(1.0));
        let largest = MAX_SIDE / width.max(height).max(1.0);
        (scale * pixels_per_point).min(largest).max(0.01)
    }

    /// The pixels per point a page draws at first, blurred, while its
    /// sharp tiles draw.
    fn preview_density(&self) -> f32 {
        self.density() * PREVIEW_SHARE
    }

    /// Every tile of the page `page` at the preview density: one for most
    /// pages.
    fn preview_keys(&self, page: usize) -> Vec<PdfTileKey> {
        let Some(size) = self.page_size(page) else {
            return Vec::new();
        };
        let density = self.preview_density();
        let [width, height] = page_pixels(size, density);
        (0..height.div_ceil(TILE_HEIGHT))
            .flat_map(|row| {
                (0..width.div_ceil(TILE_WIDTH))
                    .map(move |column| PdfTileKey::new(page, density, column, row))
            })
            .collect()
    }

    /// Whether the tab keeps tiles drawn at the density `density`, as bits:
    /// its own, or its preview's.
    fn takes_density(&self, density: u32) -> bool {
        density == self.density().to_bits() || density == self.preview_density().to_bits()
    }

    /// Where the tile `key` lays out, in points from the top-left corner
    /// of the pages, at the zoom. `None` past its page.
    fn key_zone(&self, key: &PdfTileKey) -> Option<Zone> {
        let size = self.page_size(key.page)?;
        let [left, top, _, _] = self.page_rect(key.page)?;
        let [x, y, width, height] =
            tile_pixels(page_pixels(size, key.density()), key.column, key.row)?;
        let points = self.scale() / key.density();
        Some(Zone {
            left: left + x as f32 * points,
            top: top + y as f32 * points,
            right: left + (x + width) as f32 * points,
            bottom: top + (y + height) as f32 * points,
        })
    }

    /// The tiles of the page `page`, at the newest density, that cover
    /// `zone`, row by row.
    fn tiles_over(&self, page: usize, zone: &Zone) -> Vec<PdfTileKey> {
        let (Some(size), Some([left, top, _, _])) = (self.page_size(page), self.page_rect(page))
        else {
            return Vec::new();
        };
        let density = self.density();
        let pixels = page_pixels(size, density);
        let per_point = density / self.scale();
        let span = |from: f32, to: f32, origin: f32, tile: u32, count: u32| {
            let clamp = |value: f32| {
                if value.is_nan() {
                    0
                } else {
                    value.clamp(0.0, count as f32) as u32
                }
            };
            let first = ((from - origin) * per_point / tile as f32).floor();
            let end = ((to - origin) * per_point / tile as f32).ceil();
            clamp(first)..clamp(end)
        };
        let columns = span(
            zone.left,
            zone.right,
            left,
            TILE_WIDTH,
            pixels[0].div_ceil(TILE_WIDTH),
        );
        let rows = span(
            zone.top,
            zone.bottom,
            top,
            TILE_HEIGHT,
            pixels[1].div_ceil(TILE_HEIGHT),
        );
        rows.flat_map(|row| {
            columns
                .clone()
                .map(move |column| PdfTileKey::new(page, density, column, row))
        })
        .collect()
    }
}

/// How many of the indices below `count` come before the first for which
/// `before` fails, for a `before` that holds for the first few and for
/// none after.
fn partition(count: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if before(middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// The pixels per point that draw a page at `scale` on a screen with
/// `pixels_per_point`, within a sane range.
pub(crate) fn density_of(scale: f32, pixels_per_point: f32) -> f32 {
    let density = scale * pixels_per_point;
    if density.is_finite() && density > 0.0 {
        density.clamp(1.0 / 64.0, 64.0)
    } else {
        1.0
    }
}

/// The size in pixels of a page `size` points large drawn at `density`
/// pixels per point: at least a pixel on each side. A side a hair past a
/// whole number of pixels, from rounding, takes that number.
pub(crate) fn page_pixels(size: [f32; 2], density: f32) -> [u32; 2] {
    size.map(|side| {
        (f64::from(side.max(0.0)) * f64::from(density) - 1e-3)
            .ceil()
            .clamp(1.0, MAX_PAGE_PIXELS) as u32
    })
}

/// The pixels the tile at `column` and `row` covers in a page `pixels`
/// large: its left, top, width and height. `None` past the page.
pub(crate) fn tile_pixels(pixels: [u32; 2], column: u32, row: u32) -> Option<[u32; 4]> {
    let x = column.checked_mul(TILE_WIDTH)?;
    let y = row.checked_mul(TILE_HEIGHT)?;
    (x < pixels[0] && y < pixels[1]).then(|| {
        [
            x,
            y,
            (pixels[0] - x).min(TILE_WIDTH),
            (pixels[1] - y).min(TILE_HEIGHT),
        ]
    })
}

/// The page a link's or an embed's `#page=` fragment names, as written:
/// `None` when it names none or names one that isn't a whole number from 1.
/// A number too large to hold names the largest page there could be, which
/// is past the end of any PDF.
pub(crate) fn page_in_link(target: &str) -> Option<u32> {
    let target = target.split('|').next().unwrap_or(target);
    let (_, fragment) = target.split_once('#')?;
    fragment
        .split('&')
        .find_map(|part| part.strip_prefix("page="))
        .filter(|page| !page.is_empty() && page.bytes().all(|byte| byte.is_ascii_digit()))
        // Only digits are left, so a number that doesn't parse is too large.
        .map(|page| page.parse::<u32>().unwrap_or(u32::MAX))
        .filter(|page| *page > 0)
}

/// The page that opens for a link naming `asked` in a PDF of `count`
/// pages: page 1 for none, the last page for one past the end.
pub(crate) fn page_to_open(asked: Option<u32>, count: usize) -> usize {
    let asked = asked.map_or(1, |page| usize::try_from(page).unwrap_or(usize::MAX));
    asked.clamp(1, count.max(1))
}

/// Whether the workspace path `path` names a PDF.
pub(crate) fn is_pdf(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .is_some_and(|(stem, extension)| !stem.is_empty() && extension.eq_ignore_ascii_case("pdf"))
}

/// Holds every PDF thread before it draws, or makes each drawing fail, so
/// tests can watch the window keep drawing while a page renders and see
/// what a page that can't be drawn shows.
#[derive(Clone, Default)]
pub(crate) struct RenderGate(Arc<Gate>);

#[derive(Default)]
pub(crate) struct Gate {
    held: Mutex<Holds>,
    changed: Condvar,
    failing: AtomicBool,
}

/// What a test holds back: every drawing, or only the sharp tiles.
#[derive(Default)]
struct Holds {
    all: bool,
    tiles: bool,
}

impl RenderGate {
    fn wait(&self) {
        self.wait_while(|holds| holds.all);
    }

    /// Wait before drawing sharp tiles, which a test can hold on their own
    /// so a preview drawn beside them shows first.
    fn wait_for_tiles(&self) {
        self.wait_while(|holds| holds.all || holds.tiles);
    }

    fn wait_while(&self, holding: impl Fn(&Holds) -> bool) {
        let mut held = self.0.held.lock().unwrap_or_else(PoisonError::into_inner);
        while holding(&held) {
            held = self
                .0
                .changed
                .wait(held)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn failing(&self) -> bool {
        self.0.failing.load(Ordering::SeqCst)
    }

    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub(crate) fn set(&self, hold: bool) {
        self.0
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .all = hold;
        self.0.changed.notify_all();
    }

    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    pub(crate) fn set_tiles(&self, hold: bool) {
        self.0
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .tiles = hold;
        self.0.changed.notify_all();
    }

    #[cfg_attr(not(any(test, feature = "test-hooks")), allow(dead_code))]
    pub(crate) fn fail(&self, fail: bool) {
        self.0.failing.store(fail, Ordering::SeqCst);
    }
}

/// Holds every PDF thread before it draws, until dropped.
#[cfg(feature = "test-hooks")]
pub struct PdfRenderHold(pub(crate) RenderGate);

#[cfg(feature = "test-hooks")]
impl Drop for PdfRenderHold {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/// Holds the sharp tiles of every PDF before they draw, until dropped.
/// Previews and thumbnails still draw.
#[cfg(feature = "test-hooks")]
pub struct PdfTileHold(pub(crate) RenderGate);

#[cfg(feature = "test-hooks")]
impl Drop for PdfTileHold {
    fn drop(&mut self) {
        self.0.set_tiles(false);
    }
}

/// Makes every drawing of a page or thumbnail fail, until dropped.
#[cfg(feature = "test-hooks")]
pub struct PdfDrawFailure(pub(crate) RenderGate);

#[cfg(feature = "test-hooks")]
impl Drop for PdfDrawFailure {
    fn drop(&mut self) {
        self.0.fail(false);
    }
}

pub(crate) enum Request {
    Unlock(Zeroizing<String>),
    /// Draw these tiles, most wanted first, in place of those asked for
    /// before.
    Tiles(Vec<PdfTileKey>),
    /// Draw these previews of whole pages, each beside the next tiles, in
    /// place of those asked for before, or say a page draws fast enough
    /// without.
    Previews(Vec<PdfTileKey>),
    Thumbnail {
        page: usize,
        density: f32,
    },
    Search {
        generation: u64,
        query: String,
    },
    /// Read the text of this page, from 1.
    Text(usize),
    /// Read the links of this page, from 1.
    Links(usize),
    /// The files changed: read the PDF again if it did.
    Check,
    /// Try to read a PDF that couldn't open again.
    Retry,
    /// The PDF moved to this path.
    Moved(String),
}

pub(crate) enum Answer {
    Opened {
        pages: Vec<[f32; 2]>,
    },
    Locked {
        wrong: bool,
    },
    Failed {
        message: String,
    },
    Tile(PdfTile),
    /// The tile couldn't be drawn.
    TileFailed(PdfTileKey),
    /// The preview isn't worth drawing: its page draws sharp about as
    /// fast.
    PreviewSkipped(PdfTileKey),
    Thumbnail(PdfPicture),
    Searched {
        generation: u64,
        matches: Vec<PdfMatch>,
    },
    /// The text of the page `page`, from 1, line by line.
    Text {
        page: usize,
        lines: Arc<Vec<Line>>,
    },
    /// The links of the page `page`, from 1.
    Links {
        page: usize,
        links: Arc<Vec<PdfLink>>,
    },
    /// The PDF's outline.
    Outline(Arc<Vec<PdfOutlineItem>>),
}

/// Counts the pictures drawn so far.
static PICTURES: AtomicU64 = AtomicU64::new(0);

fn next_generation() -> u64 {
    PICTURES.fetch_add(1, Ordering::Relaxed)
}

/// One PDF tab: what it shows, and its thread.
pub(crate) struct PdfSession {
    view: PdfView,
    requests: Sender<Request>,
    answers: Receiver<Answer>,
    /// The tiles in the newest list the thread took that it hasn't drawn.
    asked: HashSet<PdfTileKey>,
    /// That list, the most wanted first, for tests.
    #[cfg(feature = "test-hooks")]
    asked_order: Vec<PdfTileKey>,
    asked_thumbnails: HashSet<usize>,
    /// When the thumbnails panel last wanted each thumbnail, as a count of
    /// wants.
    thumbnail_wants: HashMap<usize, u64>,
    wants: u64,
    search_generation: u64,
    /// Counts the jumps so far.
    jumps: u64,
    /// The page a link asked for before the page count was known.
    pending_page: Option<Option<u32>>,
    /// The place the tab had when Noura last quit, for once the PDF
    /// opens.
    pending_place: Option<PdfPlace>,
    /// The place [`Self::take_place_change`] last reported.
    reported_place: Option<PdfPlace>,
    /// The pages whose text the thread is reading.
    asked_texts: HashSet<usize>,
    /// The selection you're making by dragging, since you pressed.
    gesture: Option<Gesture>,
    /// The last press on the pages: when, where, and how many clicks in a
    /// row it made.
    last_press: Option<(Instant, [f32; 2], u8)>,
    /// A press, and the newest place a drag reached, on pages whose text
    /// the thread is still reading. They take effect once it's read.
    waiting_press: Option<Press>,
    waiting_drag: Option<(usize, [f32; 2])>,
    /// Copy asked for the selection before the thread read the text of
    /// every page it runs across.
    copy_pending: bool,
    /// The pages whose links the thread is reading.
    asked_links: HashSet<usize>,
    /// Where the link the last press landed on leads, for the click it
    /// may end as.
    pressed_link: Option<PdfLinkTarget>,
    /// What another thread needs, should this one stop.
    engine: Arc<WorkspaceEngine>,
    wake: Arc<dyn Fn() + Send + Sync>,
    gate: RenderGate,
}

impl PdfSession {
    /// Open the PDF at `path` on a thread of its own. `wake` runs whenever
    /// the thread has an answer for [`Self::poll`].
    pub(crate) fn open(
        engine: Arc<WorkspaceEngine>,
        path: &str,
        wake: Arc<dyn Fn() + Send + Sync>,
        gate: RenderGate,
    ) -> Self {
        let (requests, answers) = (channel().0, channel().1);
        let mut session = Self {
            view: PdfView::new(path),
            requests,
            answers,
            asked: HashSet::new(),
            #[cfg(feature = "test-hooks")]
            asked_order: Vec::new(),
            asked_thumbnails: HashSet::new(),
            thumbnail_wants: HashMap::new(),
            wants: 0,
            search_generation: 0,
            jumps: 0,
            pending_page: None,
            pending_place: None,
            reported_place: None,
            asked_texts: HashSet::new(),
            gesture: None,
            last_press: None,
            waiting_press: None,
            waiting_drag: None,
            copy_pending: false,
            asked_links: HashSet::new(),
            pressed_link: None,
            engine,
            wake,
            gate,
        };
        session.start();
        session
    }

    /// Start the tab's thread, which reads the PDF again. When it can't
    /// start, the tab fails, and Try again starts it again.
    fn start(&mut self) {
        self.asked.clear();
        self.asked_thumbnails.clear();
        self.asked_texts.clear();
        self.asked_links.clear();
        match start_worker(&self.engine, &self.view.path, &self.wake, &self.gate) {
            Ok((requests, answers)) => {
                self.requests = requests;
                self.answers = answers;
            }
            Err(error) => {
                tracing::error!(%error, "could not start a PDF thread");
                self.view.state = PdfState::Failed {
                    message: "Noura couldn't open this PDF.".to_owned(),
                };
            }
        }
    }

    pub(crate) fn view(&self) -> &PdfView {
        &self.view
    }

    fn send(&self, request: Request) {
        // A thread that stopped has answered why, or the session fails
        // in `poll`.
        let _ = self.requests.send(request);
    }

    /// Take in what the thread answered. Returns whether the view changed.
    pub(crate) fn poll(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.answers.try_recv() {
                Ok(answer) => {
                    self.apply(answer);
                    changed = true;
                }
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => {
                    if !matches!(self.view.state, PdfState::Failed { .. }) {
                        tracing::error!("a PDF thread stopped");
                        self.view.state = PdfState::Failed { message: damaged() };
                        changed = true;
                    }
                    return changed;
                }
            }
        }
    }

    /// Forget every drawing, as when the file changes or locks.
    fn forget_drawings(&mut self) {
        self.view.tiles.clear();
        self.view.tile_bytes = 0;
        self.view.undrawn.clear();
        self.view.thumbnails.clear();
        self.asked.clear();
        self.asked_thumbnails.clear();
        self.thumbnail_wants.clear();
    }

    /// Forget the pages' text and links and the selection, as when the
    /// file changes or locks.
    fn forget_text(&mut self) {
        self.view.texts.clear();
        self.asked_texts.clear();
        self.view.links.clear();
        self.asked_links.clear();
        self.pressed_link = None;
        self.clear_selection();
    }

    fn apply(&mut self, answer: Answer) {
        match answer {
            Answer::Opened { pages } => {
                let count = pages.len();
                self.view.set_pages(pages);
                self.view.state = PdfState::Ready;
                // The new file's outline comes next.
                self.view.outline = Arc::default();
                self.view.outline_open.clear();
                // A new file draws again from scratch.
                self.forget_drawings();
                self.forget_text();
                self.view.landed = None;
                // A link's page wins over where the tab was.
                match (self.pending_page.take(), self.pending_place.take()) {
                    (Some(asked), _) => {
                        self.go_to(page_to_open(asked, count));
                    }
                    (None, Some(place)) => self.go_to_place(place),
                    (None, None) => {
                        self.view.page = self.view.page.clamp(1, count.max(1));
                        self.view.top_page = self.view.top_page.clamp(1, count.max(1));
                    }
                }
                let query = std::mem::take(&mut self.view.search.query);
                self.search(&query);
            }
            Answer::Locked { wrong } => {
                self.view.state = PdfState::Locked { wrong };
                self.forget_drawings();
                self.forget_text();
            }
            Answer::Failed { message } => {
                self.view.state = PdfState::Failed { message };
                self.forget_drawings();
                self.forget_text();
            }
            Answer::Text { page, lines } => {
                self.asked_texts.remove(&page);
                if self.view.page_size(page).is_some() {
                    self.view.texts.insert(page, lines);
                    self.text_read(page);
                }
            }
            Answer::Outline(outline) => {
                self.view.outline_open = outline
                    .iter()
                    .enumerate()
                    .filter_map(|(index, item)| item.open.then_some(index))
                    .collect();
                self.view.outline = outline;
            }
            Answer::Links { page, links } => {
                self.asked_links.remove(&page);
                if self.view.page_size(page).is_some() {
                    self.view.links.insert(page, links);
                }
            }
            Answer::Tile(tile) => {
                self.asked.remove(&tile.key);
                // A tile drawn for an older zoom, or for a place you
                // scrolled far from since, is too late to help.
                let near = self.view.area.is_none_or(|area| {
                    self.view
                        .key_zone(&tile.key)
                        .is_some_and(|zone| Zone::around(&area, KEEP_AHEAD).overlaps(&zone))
                });
                if near && self.view.takes_density(tile.key.density) {
                    self.view.undrawn.remove(&tile.key);
                    self.view.tile_bytes += tile.picture.rgba.len();
                    if let Some(old) = self.view.tiles.insert(tile.key, tile) {
                        self.view.tile_bytes -= old.picture.rgba.len();
                    }
                }
            }
            // A skipped preview isn't asked for again, as a tile that
            // couldn't be drawn isn't.
            Answer::TileFailed(key) | Answer::PreviewSkipped(key) => {
                self.asked.remove(&key);
                if self.view.takes_density(key.density) {
                    self.view.undrawn.insert(key);
                }
            }
            Answer::Thumbnail(picture) => {
                self.view.thumbnails.insert(picture.page, picture);
                self.trim_thumbnails();
            }
            Answer::Searched {
                generation,
                matches,
            } if generation == self.search_generation => {
                self.view.search.searching = false;
                self.view.search.current = (!matches.is_empty()).then_some(0);
                if let Some(first) = matches.first() {
                    self.show_match(&first.clone());
                }
                self.view.search.matches = matches;
            }
            Answer::Searched { .. } => {}
        }
    }

    /// Have the client scroll so `anchor` shows.
    fn jump_to(&mut self, anchor: Anchor) {
        self.jumps += 1;
        self.view.jump = Some((self.jumps, anchor));
        self.view.landed = None;
    }

    /// Scroll to the top of the page `page`, or of the nearest page there
    /// is.
    pub(crate) fn go_to(&mut self, page: usize) -> bool {
        if self.view.state != PdfState::Ready {
            return false;
        }
        let page = page.clamp(1, self.view.page_count().max(1));
        self.view.page = page;
        self.view.top_page = page;
        self.jump_to(Anchor::top_of(page));
        true
    }

    /// Go back to `place`, where the tab was when Noura last quit, once the
    /// PDF opens: its zoom, and its page, or the last page of a PDF that
    /// has fewer now.
    pub(crate) fn restore_place(&mut self, place: PdfPlace) {
        if self.view.state == PdfState::Ready {
            self.go_to_place(place);
        } else {
            self.pending_place = Some(place);
        }
    }

    fn go_to_place(&mut self, place: PdfPlace) {
        let zoom = match place.zoom {
            PdfZoom::Scale(scale) if scale.is_finite() => {
                PdfZoom::Scale(scale.clamp(SMALLEST, LARGEST))
            }
            _ => PdfZoom::FitWidth,
        };
        self.view.zoom = zoom;
        let page = place.page.clamp(1, self.view.page_count().max(1));
        self.view.page = page;
        self.view.top_page = page;
        let height = self.view.page_size(page).map_or(0.0, |size| size[1]);
        let down = if place.down.is_finite() {
            place.down.clamp(0.0, height)
        } else {
            0.0
        };
        self.jump_to(if down > 0.0 {
            Anchor {
                page,
                down,
                at: 0.0,
                across: None,
                keep_top: false,
            }
        } else {
            Anchor::top_of(page)
        });
    }

    /// Whether the tab's place moved since this last said: `None` when it
    /// didn't, `Some(true)` when the page at the top or the zoom changed,
    /// and `Some(false)` when only the place on the page did.
    pub(crate) fn take_place_change(&mut self) -> Option<bool> {
        let place = self.view.place()?;
        if self.reported_place == Some(place) {
            return None;
        }
        let large = self
            .reported_place
            .is_none_or(|old| old.page != place.page || old.zoom != place.zoom);
        self.reported_place = Some(place);
        Some(large)
    }

    /// Where the tab is, for its view state.
    pub(crate) fn place(&self) -> Option<PdfPlace> {
        self.reported_place.or(self.pending_place)
    }

    /// Scroll to the page a link named, once the page count is known.
    pub(crate) fn go_to_link_page(&mut self, asked: Option<u32>) {
        if self.view.state == PdfState::Ready {
            self.go_to(page_to_open(asked, self.view.page_count()));
        } else {
            self.pending_page = Some(asked);
        }
    }

    /// Scroll to the line with `found`, a third of the way down the view,
    /// or to its page's top when the line is near it. When the match lies
    /// left or right of the view, as on a page zoomed wider than the tab,
    /// the view scrolls across to put it in the middle.
    fn show_match(&mut self, found: &PdfMatch) {
        let at = self
            .view
            .area
            .map_or(PAGE_GAP, |area| (area.height / 3.0).max(PAGE_GAP));
        self.view.page = found.page;
        let across = self
            .view
            .area
            .zip(found.rects.first())
            .and_then(|(area, rect)| {
                let scale = self.view.scale();
                let left = self.view.page_left(found.page) + rect[0] * scale;
                let width = rect[2] * scale;
                let shows = left >= area.left && left + width <= area.left + area.width;
                (!shows).then(|| (rect[0], ((area.width - width) / 2.0).max(PAGE_GAP)))
            });
        self.jump_to(Anchor {
            page: found.page,
            down: found.top,
            at,
            across,
            keep_top: true,
        });
    }

    /// Change the zoom to `zoom`, keeping what shows at the middle of the
    /// view there.
    fn set_zoom(&mut self, zoom: PdfZoom) -> bool {
        if zoom == self.view.zoom {
            return false;
        }
        // A jump the client hasn't made yet keeps its place instead.
        let anchor = self
            .view
            .jump
            .map(|(_, anchor)| anchor)
            .or_else(|| self.view.middle());
        self.view.zoom = zoom;
        if let Some(anchor) = anchor {
            self.view.page = anchor.page;
            self.jump_to(anchor);
        }
        true
    }

    /// Zoom one step in or out from the size the pages show at.
    pub(crate) fn zoom(&mut self, zoom_in: bool) -> bool {
        let current = self.view.magnification();
        let next = if zoom_in {
            ZOOM_STEPS
                .iter()
                .copied()
                .find(|step| *step > current + 0.001)
                .unwrap_or(ZOOM_STEPS[ZOOM_STEPS.len() - 1])
        } else {
            ZOOM_STEPS
                .iter()
                .rev()
                .copied()
                .find(|step| *step < current - 0.001)
                .unwrap_or(ZOOM_STEPS[0])
        };
        self.set_zoom(PdfZoom::Scale(next))
    }

    pub(crate) fn fit_width(&mut self) -> bool {
        self.set_zoom(PdfZoom::FitWidth)
    }

    /// The tiles asked for that the thread hasn't drawn yet, the most
    /// wanted first.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn asked_for_testing(&self) -> Vec<PdfTileKey> {
        self.asked_order
            .iter()
            .filter(|key| self.asked.contains(key))
            .copied()
            .collect()
    }

    /// Show the pages at their own size.
    pub(crate) fn actual_size(&mut self) -> bool {
        self.set_zoom(PdfZoom::Scale(1.0))
    }

    /// A pinch: show the pages `factor` times as large, within the
    /// smallest and largest of [`ZOOM_STEPS`], keeping the place `at`
    /// points right of and below the view's top-left corner where it is.
    /// The tab asks for tiles at the new size once the pinch settles.
    pub(crate) fn zoom_by(&mut self, factor: f32, at: [f32; 2]) -> bool {
        if self.view.state != PdfState::Ready || !factor.is_finite() || factor <= 0.0 {
            return false;
        }
        let current = self.view.magnification();
        let next = (current * factor).clamp(SMALLEST, LARGEST);
        if next == current {
            return false;
        }
        // A jump the client hasn't made yet keeps its place instead.
        let anchor = self
            .view
            .jump
            .map(|(_, anchor)| anchor)
            .or_else(|| self.view.place_at(at));
        self.view.zoom = PdfZoom::Scale(next);
        self.view.pinched = Some(Instant::now());
        // The thread stops drawing tiles for the old size.
        if !self.asked.is_empty() {
            self.send(Request::Previews(Vec::new()));
            self.send(Request::Tiles(Vec::new()));
            self.asked.clear();
        }
        if let Some(anchor) = anchor {
            self.view.page = anchor.page;
            self.jump_to(anchor);
        }
        true
    }

    /// The tab draws its pages `width` points wide at most, on a screen
    /// with `pixels_per_point`, at the interface zoom `interface_zoom`.
    /// When the pages' scale in points changes, as at Fit width for a new
    /// width or for a new interface zoom, what shows at the middle of the
    /// view stays there.
    pub(crate) fn size(&mut self, width: f32, pixels_per_point: f32, interface_zoom: f32) {
        let before = self.view.scale();
        let anchor = self
            .view
            .jump
            .map(|(_, anchor)| anchor)
            .or_else(|| self.view.middle());
        if width.is_finite() && width > 0.0 {
            self.view.width = Some(width);
        }
        if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
            self.view.pixels_per_point = pixels_per_point;
        }
        if interface_zoom.is_finite() && interface_zoom > 0.0 {
            self.view.interface_zoom = interface_zoom;
        }
        if self.view.scale() != before
            && let Some(anchor) = anchor
        {
            self.jump_to(anchor);
        }
    }

    /// The client shows `area` of the pages: follow the page that shows,
    /// draw the tiles that show and those near them, and forget those far
    /// from them.
    pub(crate) fn show_area(&mut self, area: PdfArea) {
        if self.view.state != PdfState::Ready || self.view.pages.is_empty() {
            return;
        }
        let area = area.sanitized();
        self.view.area = Some(area);
        if let Some((seq, anchor)) = self.view.jump {
            // Until the client makes the jump, what it shows is about to
            // change.
            if area.jump != seq {
                return;
            }
            self.view.page = anchor.page.clamp(1, self.view.page_count());
            // A jump that puts a page or a place at the view's top keeps
            // its page there; one that keeps a place further down in view,
            // as a zoom does, doesn't.
            self.view.top_page = if anchor.at <= PAGE_GAP {
                self.view.page
            } else {
                self.view.page_at(area.top + PAGE_GAP)
            };
            self.view.jump = None;
            self.view.landed = Some(area.top);
        } else if !self
            .view
            .landed
            .is_some_and(|top| (top - area.top).abs() < 0.5)
        {
            self.view.landed = None;
            self.view.page = self.view.page_at(area.top + area.height / 2.0);
            self.view.top_page = self.view.page_at(area.top + PAGE_GAP);
        }
        self.update_tiles(&area);
        // The text of the pages that show, for selecting it, and their
        // links.
        for page in self.view.pages_between(area.top, area.top + area.height) {
            self.want_text(page);
            self.want_links(page);
        }
    }

    fn forget_tile(&mut self, key: &PdfTileKey) {
        if let Some(tile) = self.view.tiles.remove(key) {
            self.view.tile_bytes -= tile.picture.rgba.len();
        }
    }

    /// Forget the tiles far from `area`, and ask the thread for those that
    /// show or soon will, from the middle of the view out. While a pinch
    /// is under way, the tiles that show stretch and none are asked for.
    fn update_tiles(&mut self, area: &PdfArea) {
        let pinching = self.view.settles_in().is_some();
        if !pinching {
            self.view.pinched = None;
        }
        let density = self.view.density().to_bits();
        let shown = Zone::around(area, 0.0);
        let ahead = Zone::around(area, DRAW_AHEAD);
        let keep = Zone::around(area, KEEP_AHEAD);
        let view = &self.view;

        // A tile drawn at another density stays while its page shows and
        // the newest density's tiles don't cover what shows of it yet.
        let covered: HashSet<usize> = view
            .pages_between(shown.top, shown.bottom)
            .filter(|page| {
                view.tiles_over(*page, &shown)
                    .iter()
                    .all(|key| view.tiles.contains_key(key))
            })
            .collect();
        let forget: Vec<PdfTileKey> = view
            .tiles
            .keys()
            .filter(|key| {
                let Some(zone) = view.key_zone(key) else {
                    return true;
                };
                !keep.overlaps(&zone)
                    || (key.density != density
                        && (!shown.overlaps(&zone) || covered.contains(&key.page)))
            })
            .copied()
            .collect();
        // A tile whose drawing failed is tried again once it went out of
        // reach or the density changed.
        let retry: Vec<PdfTileKey> = view
            .undrawn
            .iter()
            .filter(|key| {
                !view.takes_density(key.density)
                    || !view.key_zone(key).is_some_and(|zone| keep.overlaps(&zone))
            })
            .copied()
            .collect();
        for key in &forget {
            self.forget_tile(key);
        }
        for key in &retry {
            self.view.undrawn.remove(key);
        }

        // Past the most bytes, the tiles that don't show go, farthest
        // first.
        if self.view.tile_bytes > MAX_TILE_BYTES {
            let mut far: Vec<(f32, PdfTileKey)> = self
                .view
                .tiles
                .keys()
                .filter_map(|key| {
                    let zone = self.view.key_zone(key)?;
                    (!shown.overlaps(&zone)).then(|| (shown.distance_from_middle(&zone), *key))
                })
                .collect();
            far.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, key) in far {
                if self.view.tile_bytes <= MAX_TILE_BYTES {
                    break;
                }
                self.forget_tile(&key);
            }
        }

        if pinching {
            return;
        }
        let view = &self.view;
        // A page that shows with nothing drawn for it draws whole at the
        // preview density first, which shows something real in a fraction
        // of the time its sharp tiles take.
        let previews: Vec<PdfTileKey> = view
            .pages_between(shown.top, shown.bottom)
            .filter(|page| view.tiles(*page).next().is_none())
            .flat_map(|page| view.preview_keys(page))
            .filter(|key| !view.undrawn.contains(key))
            .take(MAX_ASKED_TILES)
            .collect();
        let mut wanted: Vec<(bool, f32, PdfTileKey)> = Vec::new();
        for page in view.pages_between(ahead.top, ahead.bottom) {
            for key in view.tiles_over(page, &ahead) {
                if view.tiles.contains_key(&key) || view.undrawn.contains(&key) {
                    continue;
                }
                if let Some(zone) = view.key_zone(&key) {
                    wanted.push((
                        !shown.overlaps(&zone),
                        shown.distance_from_middle(&zone),
                        key,
                    ));
                }
            }
            // Thousands of pages a pixel tall can't all draw at once.
            if wanted.len() >= 4 * MAX_ASKED_TILES {
                break;
            }
        }
        wanted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        wanted.truncate(MAX_ASKED_TILES);
        let tiles: Vec<PdfTileKey> = wanted.into_iter().map(|(_, _, key)| key).collect();
        let keys: HashSet<PdfTileKey> = previews.iter().chain(&tiles).copied().collect();
        if keys != self.asked {
            #[cfg(feature = "test-hooks")]
            {
                self.asked_order.clone_from(&previews);
                self.asked_order.extend(&tiles);
            }
            self.send(Request::Previews(previews));
            self.send(Request::Tiles(tiles));
            self.asked = keys;
        }
    }

    /// Draw the thumbnail of the page `page`, for a screen with
    /// `pixels_per_point`, unless it's drawn or asked for already. Past
    /// [`MAX_THUMBNAILS`], the thumbnails wanted longest ago go.
    pub(crate) fn want_thumbnail(&mut self, page: usize, pixels_per_point: f32) {
        if self.view.state != PdfState::Ready || self.view.page_size(page).is_none() {
            return;
        }
        self.wants += 1;
        self.thumbnail_wants.insert(page, self.wants);
        if self.asked_thumbnails.insert(page) {
            let density = self.view.thumbnail_density(page, pixels_per_point);
            self.send(Request::Thumbnail { page, density });
        }
        self.trim_thumbnails();
    }

    /// Past [`MAX_THUMBNAILS`], forget the thumbnails wanted longest ago.
    fn trim_thumbnails(&mut self) {
        while self.view.thumbnails.len() > MAX_THUMBNAILS {
            let wants = &self.thumbnail_wants;
            let Some(oldest) = self
                .view
                .thumbnails
                .keys()
                .min_by_key(|page| wants.get(page).copied().unwrap_or(0))
                .copied()
            else {
                break;
            };
            self.view.thumbnails.remove(&oldest);
            self.asked_thumbnails.remove(&oldest);
            self.thumbnail_wants.remove(&oldest);
        }
    }

    /// Show or hide the thumbnails, in place of the outline.
    pub(crate) fn toggle_thumbnails(&mut self) {
        self.view.thumbnails_shown = !self.view.thumbnails_shown;
        self.view.outline_shown = false;
    }

    /// Show or hide the outline, in place of the thumbnails.
    pub(crate) fn toggle_outline(&mut self) {
        self.view.outline_shown = !self.view.outline_shown;
        self.view.thumbnails_shown = false;
    }

    /// Show or hide the entries under the outline's entry `index`.
    pub(crate) fn toggle_outline_item(&mut self, index: usize) -> bool {
        let has_children = self
            .view
            .outline
            .get(index)
            .zip(self.view.outline.get(index + 1))
            .is_some_and(|(item, next)| next.depth > item.depth);
        if has_children && !self.view.outline_open.remove(&index) {
            self.view.outline_open.insert(index);
        }
        has_children
    }

    /// Go where the outline's entry `index` leads, or for a web page,
    /// return its address for the browser. Returns whether the view
    /// changed too.
    pub(crate) fn follow_outline(&mut self, index: usize) -> (bool, Option<String>) {
        match self
            .view
            .outline
            .get(index)
            .and_then(|item| item.target.clone())
        {
            Some(target) => self.follow(target),
            None => (false, None),
        }
    }

    pub(crate) fn unlock(&mut self, password: String) {
        if !matches!(self.view.state, PdfState::Locked { .. }) {
            drop(Zeroizing::new(password));
            return;
        }
        self.view.state = PdfState::Unlocking;
        self.view.waiting_since = Instant::now();
        self.send(Request::Unlock(Zeroizing::new(password)));
    }

    /// Search the PDF's text for `query`, ignoring case and how spaces and
    /// line breaks fall. An empty query ends the search.
    pub(crate) fn search(&mut self, query: &str) {
        self.search_generation += 1;
        let query = query.trim();
        self.view.search = PdfSearch {
            query: query.to_owned(),
            matches: Vec::new(),
            current: None,
            searching: !query.is_empty() && self.view.state == PdfState::Ready,
        };
        if self.view.search.searching {
            self.send(Request::Search {
                generation: self.search_generation,
                query: query.to_owned(),
            });
        }
    }

    /// Show the next match, or the one before it, wrapping around.
    pub(crate) fn step_match(&mut self, forward: bool) -> bool {
        let count = self.view.search.matches.len();
        if count == 0 {
            return false;
        }
        let current = match (self.view.search.current, forward) {
            (None, _) => 0,
            (Some(current), true) => (current + 1) % count,
            (Some(current), false) => (current + count - 1) % count,
        };
        self.view.search.current = Some(current);
        let found = self.view.search.matches[current].clone();
        self.show_match(&found);
        true
    }

    /// Have the thread read the text of the page `page`, unless it's read
    /// or being read.
    fn want_text(&mut self, page: usize) {
        if self.view.state == PdfState::Ready
            && self.view.page_size(page).is_some()
            && !self.view.texts.contains_key(&page)
            && self.asked_texts.insert(page)
        {
            self.send(Request::Text(page));
        }
    }

    /// Have the thread read the links of the page `page`, unless they're
    /// read or being read.
    fn want_links(&mut self, page: usize) {
        if self.view.state == PdfState::Ready
            && self.view.page_size(page).is_some()
            && !self.view.links.contains_key(&page)
            && self.asked_links.insert(page)
        {
            self.send(Request::Links(page));
        }
    }

    /// The last press on the pages ended without a drag: follow the link
    /// it landed on, if any. Returns the web address to open, if the link
    /// leads to one, and whether the view changed.
    pub(crate) fn click(&mut self) -> (bool, Option<String>) {
        match self.pressed_link.take() {
            Some(target) => self.follow(target),
            None => (false, None),
        }
    }

    /// Follow the link `index` of the page `page`, in the order
    /// [`PdfView::links`] lists them, as a screen reader asks.
    pub(crate) fn follow_link(&mut self, page: usize, index: usize) -> (bool, Option<String>) {
        match self.view.links(page).get(index) {
            Some(link) => self.follow(link.target.clone()),
            None => (false, None),
        }
    }

    /// Go where `target` leads, or for a web page, return its address for
    /// the browser. Returns whether the view changed too.
    fn follow(&mut self, target: PdfLinkTarget) -> (bool, Option<String>) {
        match target {
            PdfLinkTarget::Page(destination) => (self.go_to_destination(destination), None),
            PdfLinkTarget::Step(step) => (self.step(step), None),
            PdfLinkTarget::Web(address) => (false, Some(address)),
        }
    }

    /// Scroll so the place `destination` names is at the top of the view,
    /// or for a destination that names only a page, to that page's top.
    fn go_to_destination(&mut self, destination: PdfDestination) -> bool {
        if self.view.state != PdfState::Ready {
            return false;
        }
        let page = destination.page.clamp(1, self.view.page_count().max(1));
        self.view.page = page;
        self.jump_to(match destination.down {
            Some(down) => Anchor {
                page,
                down,
                at: 0.0,
                across: None,
                keep_top: false,
            },
            None => Anchor::top_of(page),
        });
        true
    }

    /// Go to the first or last page, or one page back or on from the page
    /// at the top of the view.
    pub(crate) fn step(&mut self, step: PdfPageStep) -> bool {
        let page = self.view.top_page;
        let to = match step {
            PdfPageStep::First => 1,
            PdfPageStep::Previous => page.saturating_sub(1).max(1),
            PdfPageStep::Next => page + 1,
            PdfPageStep::Last => self.view.page_count(),
        };
        self.go_to(to)
    }

    /// A press on the pages at `at`, in points from their top-left corner,
    /// at `now`: start selecting from the character nearest it, or with
    /// `extend`, as Shift does, move the selection's end there. A second
    /// and third press in a row at the same place select the word and the
    /// line. A press without a drag leaves nothing selected.
    pub(crate) fn press(&mut self, at: [f32; 2], extend: bool, now: Instant) -> bool {
        if self.view.state != PdfState::Ready {
            return false;
        }
        let clicks = match self.last_press {
            Some((then, place, clicks))
                if !extend
                    && now.saturating_duration_since(then) <= MULTI_CLICK
                    && (place[0] - at[0]).hypot(place[1] - at[1]) <= MULTI_CLICK_SLOP =>
            {
                clicks % 3 + 1
            }
            _ => 1,
        };
        self.last_press = Some((now, at, clicks));
        self.pressed_link = if extend {
            None
        } else {
            self.view.link_at(at).map(|link| link.target.clone())
        };
        let Some((page, at)) = self.view.locate(at) else {
            return false;
        };
        self.copy_pending = false;
        self.waiting_drag = None;
        self.press_on(Press {
            page,
            at,
            clicks,
            extend,
        });
        true
    }

    /// Carry out `press`, once its page's text is read.
    fn press_on(&mut self, press: Press) {
        let Some(lines) = self.view.texts.get(&press.page).cloned() else {
            self.want_text(press.page);
            if !press.extend {
                self.view.selection = None;
            }
            self.gesture = None;
            self.waiting_press = Some(press);
            return;
        };
        self.waiting_press = None;
        let Some(hit) = pdf_selection::hit(&lines, press.at) else {
            // A page without text, as a scan: nothing to select.
            if !press.extend {
                self.view.selection = None;
            }
            self.gesture = None;
            return;
        };
        match self.view.selection.filter(|_| press.extend) {
            Some(selection) => {
                let focus = Caret {
                    page: press.page,
                    line: hit.line,
                    char: hit.caret,
                };
                self.gesture = Some(Gesture {
                    anchor: (selection.anchor, selection.anchor),
                    unit: Unit::Char,
                });
                self.view.selection = Selection::new(selection.anchor, focus);
            }
            None => {
                let unit = Unit::of_clicks(press.clicks);
                let anchor = pdf_selection::around(&lines, press.page, hit, unit);
                self.gesture = Some(Gesture { anchor, unit });
                self.view.selection = Selection::new(anchor.0, anchor.1);
            }
        }
        self.want_selected_text();
    }

    /// A drag from the last press to `at`, in points from the pages'
    /// top-left corner: the selection runs from where you pressed to the
    /// character nearest it, by words or lines after a double- or
    /// triple-click.
    pub(crate) fn drag(&mut self, at: [f32; 2]) -> bool {
        if self.view.state != PdfState::Ready {
            return false;
        }
        let Some((page, at)) = self.view.locate(at) else {
            return false;
        };
        let before = self.view.selection;
        self.copy_pending = false;
        self.drag_on(page, at);
        self.view.selection != before
    }

    /// Carry out a drag to `at` on the page `page`, in its own points,
    /// once the page's text is read.
    fn drag_on(&mut self, page: usize, at: [f32; 2]) {
        let Some(lines) = self.view.texts.get(&page).cloned() else {
            self.want_text(page);
            self.waiting_drag = Some((page, at));
            return;
        };
        self.waiting_drag = None;
        // A drag over a page without text leaves the selection as it is.
        let (Some(gesture), Some(hit)) = (self.gesture, pdf_selection::hit(&lines, at)) else {
            return;
        };
        let (from, to) = pdf_selection::around(&lines, page, hit, gesture.unit);
        let (start, end) = gesture.anchor;
        self.view.selection = if from < start {
            Selection::new(end, from)
        } else {
            Selection::new(start, to.max(end))
        };
        self.want_selected_text();
    }

    /// Select the text of every page.
    pub(crate) fn select_all(&mut self) -> bool {
        let count = self.view.page_count();
        if self.view.state != PdfState::Ready || count == 0 {
            return false;
        }
        self.gesture = None;
        self.waiting_press = None;
        self.waiting_drag = None;
        self.copy_pending = false;
        self.view.selection = Selection::new(Caret::start_of(1), Caret::end_of(count));
        self.want_selected_text();
        self.settle_selection();
        true
    }

    /// Select nothing. Returns whether anything was selected.
    pub(crate) fn clear_selection(&mut self) -> bool {
        self.gesture = None;
        self.waiting_press = None;
        self.waiting_drag = None;
        self.copy_pending = false;
        self.view.selection.take().is_some()
    }

    /// Have the thread read the text of every page the selection runs
    /// across.
    fn want_selected_text(&mut self) {
        let Some(selection) = self.view.selection else {
            return;
        };
        let (start, end) = selection.ordered();
        for page in start.page..=end.page.min(self.view.page_count()) {
            self.want_text(page);
        }
    }

    /// The thread read the text of the page `page`: carry out the press
    /// and the drag that waited for it.
    fn text_read(&mut self, page: usize) {
        if let Some(press) = self.waiting_press.filter(|press| press.page == page) {
            self.press_on(press);
        }
        if self.waiting_press.is_none()
            && let Some((waiting, at)) = self.waiting_drag
            && self.view.texts.contains_key(&waiting)
        {
            self.drag_on(waiting, at);
        }
        self.settle_selection();
    }

    /// A selection of every page whose text, once read, holds no
    /// characters, as in a scan, selects nothing.
    fn settle_selection(&mut self) {
        if self
            .view
            .selected_text()
            .is_some_and(|text| text.is_empty())
        {
            self.clear_selection();
        }
    }

    /// Copy: the selected text, or `None` when nothing is selected. While
    /// the thread still reads the text of a page the selection runs
    /// across, the copy waits for [`Self::take_copy`].
    pub(crate) fn copy(&mut self) -> Option<String> {
        if !self.view.has_selection() {
            return None;
        }
        let text = self.view.selected_text().filter(|text| !text.is_empty());
        self.copy_pending = text.is_none();
        text
    }

    /// The selected text a copy waited for, once the thread read it.
    pub(crate) fn take_copy(&mut self) -> Option<String> {
        if !self.copy_pending {
            return None;
        }
        let text = self.view.selected_text()?;
        self.copy_pending = false;
        (!text.is_empty()).then_some(text)
    }

    /// The files changed: the thread reads the PDF again if it did.
    pub(crate) fn check(&self) {
        self.send(Request::Check);
    }

    pub(crate) fn retry(&mut self) {
        if !matches!(self.view.state, PdfState::Failed { .. }) {
            return;
        }
        self.view.state = PdfState::Opening;
        self.view.waiting_since = Instant::now();
        // A thread that stopped takes no more requests: start another.
        if self.requests.send(Request::Retry).is_err() {
            self.start();
        }
    }

    pub(crate) fn moved_to(&mut self, path: &str) {
        path.clone_into(&mut self.view.path);
        self.send(Request::Moved(path.to_owned()));
    }
}

/// Start a thread that reads the PDF at `path` and serves the requests
/// sent through the returned sender, answering through the returned
/// receiver. `wake` runs with each answer. The thread stops once the
/// sender drops.
pub(crate) fn start_worker(
    engine: &Arc<WorkspaceEngine>,
    path: &str,
    wake: &Arc<dyn Fn() + Send + Sync>,
    gate: &RenderGate,
) -> std::io::Result<(Sender<Request>, Receiver<Answer>)> {
    let (requests, receive_requests) = channel();
    let (send_answers, answers) = channel();
    let worker = Worker {
        engine: engine.clone(),
        path: path.to_owned(),
        requests: receive_requests,
        pending: Vec::new(),
        tiles: VecDeque::new(),
        previews: VecDeque::new(),
        answers: send_answers,
        wake: wake.clone(),
        gate: gate.clone(),
    };
    std::thread::Builder::new()
        .name("pdf".into())
        .spawn(move || worker.run())?;
    Ok((requests, answers))
}

/// What reading a PDF found.
enum Read {
    Open(Pdf),
    Locked,
    Failed(String),
}

/// A file's size and modification time, which change when another app
/// replaces it.
type Stamp = Option<(u64, Option<SystemTime>)>;

/// One PDF tab's thread.
struct Worker {
    engine: Arc<WorkspaceEngine>,
    path: String,
    requests: Receiver<Request>,
    /// Requests taken from the channel and not handled yet, but tiles.
    pending: Vec<Request>,
    /// The tiles to draw, most wanted first.
    tiles: VecDeque<PdfTileKey>,
    /// The previews to draw before the tiles.
    previews: VecDeque<PdfTileKey>,
    answers: Sender<Answer>,
    wake: Arc<dyn Fn() + Send + Sync>,
    gate: RenderGate,
}

/// What a thread does next.
enum Job {
    Request(Request),
    /// Draw the most wanted tile.
    Tiles,
}

/// What a thread does after it served an open PDF or waited on one that
/// couldn't open.
enum Next {
    Read(Option<Zeroizing<String>>),
    Stop,
}

impl Worker {
    fn answer(&self, answer: Answer) {
        if self.answers.send(answer).is_ok() {
            (self.wake)();
        }
    }

    fn run(mut self) {
        let mut password: Option<Zeroizing<String>> = None;
        loop {
            let stamp = self.stamp();
            let tried = password.is_some();
            let read = read_pdf(&self.engine, &self.path, password.take());
            let next = match read {
                Read::Open(pdf) if pdf.pages().is_empty() => {
                    self.answer(Answer::Failed {
                        message: NO_PAGES.to_owned(),
                    });
                    self.wait(&stamp)
                }
                Read::Open(pdf) => {
                    let pages = pdf
                        .pages()
                        .iter()
                        .map(|page| {
                            let (width, height) = page.render_dimensions();
                            [width, height]
                        })
                        .collect();
                    self.answer(Answer::Opened { pages });
                    self.serve(&pdf, &stamp)
                }
                Read::Locked => {
                    self.answer(Answer::Locked { wrong: tried });
                    self.wait(&stamp)
                }
                Read::Failed(message) => {
                    self.answer(Answer::Failed { message });
                    self.wait(&stamp)
                }
            };
            match next {
                Next::Read(next) => password = next,
                Next::Stop => return,
            }
        }
    }

    fn stamp(&self) -> Stamp {
        self.engine.file_version(&self.path).ok()
    }

    /// Take `request` in: a list of tiles or previews replaces the one
    /// before it.
    fn receive(&mut self, request: Request) {
        match request {
            Request::Tiles(tiles) => self.tiles = tiles.into(),
            Request::Previews(previews) => self.previews = previews.into(),
            request => self.pending.push(request),
        }
    }

    /// Whether any tile or preview waits to be drawn.
    fn has_tiles(&self) -> bool {
        !self.tiles.is_empty() || !self.previews.is_empty()
    }

    /// Take the requests waiting in the channel. `false` once the session
    /// dropped its end, as when the tab closes.
    fn take_waiting(&mut self) -> bool {
        loop {
            match self.requests.try_recv() {
                Ok(request) => self.receive(request),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
    }

    /// The next job: unlocking, checking the file and following a move
    /// first, then the tiles, the newest search, and the thumbnails.
    /// `None` once the tab closed.
    fn next(&mut self) -> Option<Job> {
        if !self.take_waiting() {
            return None;
        }
        while self.pending.is_empty() && !self.has_tiles() {
            let request = self.requests.recv().ok()?;
            self.receive(request);
            if !self.take_waiting() {
                return None;
            }
        }
        // Only the newest search counts.
        if let Some(newest) = self
            .pending
            .iter()
            .rposition(|request| matches!(request, Request::Search { .. }))
        {
            let mut index = 0;
            self.pending.retain(|request| {
                let keep = index == newest || !matches!(request, Request::Search { .. });
                index += 1;
                keep
            });
        }
        let rank = |request: &Request| match request {
            Request::Unlock(_) | Request::Check | Request::Retry | Request::Moved(_) => 0,
            Request::Tiles(_) | Request::Previews(_) => 1,
            Request::Text(_) | Request::Links(_) => 2,
            Request::Search { .. } => 3,
            Request::Thumbnail { .. } => 4,
        };
        let first = (0..self.pending.len()).min_by_key(|index| rank(&self.pending[*index]));
        match first {
            Some(index) if rank(&self.pending[index]) == 0 || !self.has_tiles() => {
                Some(Job::Request(self.pending.remove(index)))
            }
            _ => Some(Job::Tiles),
        }
    }

    /// Draw the next pass of tiles, and beside it, on a thread of its own,
    /// the next preview waiting. A page whose preview isn't worth drawing
    /// says so instead. Blurred, a scanned page often shows well before
    /// its sharp tiles, and drawn beside them, it leaves them as fast as
    /// alone.
    fn draw_tiles<'a>(&mut self, pdf: &'a Pdf, cache: &RenderCache<'a>) {
        let Some(preview) = self.previews.pop_front() else {
            self.draw_pass(pdf, cache);
            return;
        };
        let page = preview
            .page
            .checked_sub(1)
            .and_then(|index| pdf.pages().get(index));
        let worth = page.is_some_and(|page| {
            std::panic::catch_unwind(AssertUnwindSafe(|| draws_large_image(page))).unwrap_or(false)
        });
        if !worth {
            self.answer(Answer::PreviewSkipped(preview));
            return;
        }
        let answers = self.answers.clone();
        let wake = self.wake.clone();
        let gate = self.gate.clone();
        std::thread::scope(|scope| {
            let spawned = std::thread::Builder::new()
                .name("pdf-preview".into())
                .spawn_scoped(scope, move || {
                    let answer = draw_preview(pdf, preview, &gate);
                    if answers.send(answer).is_ok() {
                        wake();
                    }
                });
            if spawned.is_err() {
                tracing::warn!("could not start a PDF preview thread");
                self.answer(Answer::PreviewSkipped(preview));
            }
            self.draw_pass(pdf, cache);
        });
    }

    /// Draw the most wanted tile, with the wanted tiles above and below it
    /// in its column, up to [`TILES_PER_PASS`], in one pass over the page,
    /// and answer with each tile or that it couldn't be drawn.
    fn draw_pass<'a>(&mut self, pdf: &'a Pdf, cache: &RenderCache<'a>) {
        let Some(first) = self.tiles.pop_front() else {
            return;
        };
        let mut rows = first.row..first.row + 1;
        while rows.len() < TILES_PER_PASS {
            let next = self.tiles.iter().position(|key| {
                key.page == first.page
                    && key.density == first.density
                    && key.column == first.column
                    && (key.row == rows.end || key.row + 1 == rows.start)
            });
            let Some(key) = next.and_then(|index| self.tiles.remove(index)) else {
                break;
            };
            if key.row == rows.end {
                rows.end += 1;
            } else {
                rows.start -= 1;
            }
        }
        let keys: Vec<PdfTileKey> = rows.map(|row| PdfTileKey { row, ..first }).collect();
        let page = first
            .page
            .checked_sub(1)
            .and_then(|index| pdf.pages().get(index));
        self.gate.wait_for_tiles();
        let drawn = page
            .filter(|_| !self.gate.failing())
            .and_then(|page| draw_rows(page, cache, &keys));
        match drawn {
            Some(tiles) => {
                for tile in tiles {
                    self.answer(Answer::Tile(tile));
                }
            }
            None => {
                tracing::warn!("a PDF page couldn't be drawn");
                for key in keys {
                    self.answer(Answer::TileFailed(key));
                }
            }
        }
    }

    /// Draw the thumbnail of page `page` of `pdf` at `density` pixels per
    /// point. A thumbnail that can't be drawn stays a blank page.
    fn draw_thumbnail<'a>(&self, pdf: &'a Pdf, cache: &RenderCache<'a>, page: usize, density: f32) {
        let shown = page.checked_sub(1).and_then(|index| pdf.pages().get(index));
        self.gate.wait();
        match shown
            .filter(|_| !self.gate.failing())
            .and_then(|shown| draw(shown, cache, page, density))
        {
            Some(picture) => self.answer(Answer::Thumbnail(picture)),
            None => tracing::warn!("a PDF thumbnail couldn't be drawn"),
        }
    }

    /// Whether the file changed since `stamp`.
    fn changed(&self, stamp: &Stamp) -> bool {
        self.stamp() != *stamp
    }

    /// Wait on a PDF that couldn't open: read it again with a password,
    /// when you retry, or when the file changed.
    fn wait(&mut self, stamp: &Stamp) -> Next {
        loop {
            match self.next() {
                None => return Next::Stop,
                Some(Job::Tiles) => {
                    self.tiles.clear();
                    self.previews.clear();
                }
                Some(Job::Request(Request::Unlock(password))) => return Next::Read(Some(password)),
                Some(Job::Request(Request::Retry)) => return Next::Read(None),
                Some(Job::Request(Request::Check)) if self.changed(stamp) => {
                    return Next::Read(None);
                }
                Some(Job::Request(Request::Moved(path))) => self.path = path,
                Some(Job::Request(_)) => {}
            }
        }
    }

    /// Draw and search the open `pdf` until the tab closes or the file
    /// changes.
    /// Answer with the text of the page `page` of `pdf`, from `texts` or
    /// read into it.
    fn answer_text(&self, pdf: &Pdf, texts: &mut [Option<Arc<Vec<Line>>>], page: usize) {
        let Some(index) = page.checked_sub(1) else {
            return;
        };
        let (Some(shown), Some(text)) = (pdf.pages().get(index), texts.get_mut(index)) else {
            return;
        };
        let lines = text.get_or_insert_with(|| Arc::new(page_text(shown)));
        self.answer(Answer::Text {
            page,
            lines: Arc::clone(lines),
        });
    }

    /// Answer with the links of the page `page`, from `links` or read into
    /// it.
    fn answer_links(
        &self,
        destinations: &mut Destinations<'_>,
        links: &mut [Option<Arc<Vec<PdfLink>>>],
        page: usize,
    ) {
        let Some(slot) = page.checked_sub(1).and_then(|index| links.get_mut(index)) else {
            return;
        };
        let read = slot.get_or_insert_with(|| {
            let read = std::panic::catch_unwind(AssertUnwindSafe(|| destinations.page_links(page)));
            Arc::new(read.unwrap_or_else(|_| {
                tracing::warn!("a PDF page's links couldn't be read");
                Vec::new()
            }))
        });
        self.answer(Answer::Links {
            page,
            links: Arc::clone(read),
        });
    }

    /// Answer the requests for pages' text and links waiting among the
    /// others.
    fn answer_waiting_reads(&mut self, pdf: &Pdf, reads: &mut Reads<'_>) {
        let (waiting, others): (Vec<Request>, Vec<Request>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|request| matches!(request, Request::Text(_) | Request::Links(_)));
        self.pending = others;
        for request in waiting {
            match request {
                Request::Links(page) => {
                    self.answer_links(&mut reads.destinations, &mut reads.links, page);
                }
                Request::Text(page) => self.answer_text(pdf, &mut reads.texts, page),
                _ => {}
            }
        }
    }

    fn serve(&mut self, pdf: &Pdf, stamp: &Stamp) -> Next {
        let cache = RenderCache::new();
        let count = pdf.pages().len();
        let mut reads = Reads {
            texts: vec![None; count],
            links: vec![None; count],
            destinations: Destinations::new(pdf),
        };
        let outline = std::panic::catch_unwind(AssertUnwindSafe(|| reads.destinations.outline()))
            .unwrap_or_else(|_| {
                tracing::warn!("a PDF's outline couldn't be read");
                Vec::new()
            });
        self.answer(Answer::Outline(Arc::new(outline)));
        loop {
            match self.next() {
                None => return Next::Stop,
                Some(Job::Tiles) => self.draw_tiles(pdf, &cache),
                Some(Job::Request(Request::Thumbnail { page, density })) => {
                    self.draw_thumbnail(pdf, &cache, page, density);
                }
                Some(Job::Request(Request::Text(page))) => {
                    self.answer_text(pdf, &mut reads.texts, page);
                }
                Some(Job::Request(Request::Links(page))) => {
                    self.answer_links(&mut reads.destinations, &mut reads.links, page);
                }
                Some(Job::Request(Request::Search { generation, query })) => {
                    let mut matches = Vec::new();
                    let needle = fold(&query);
                    for (index, page) in pdf.pages().iter().enumerate() {
                        // The tab closed, so nobody waits for the search.
                        if !self.take_waiting() {
                            return Next::Stop;
                        }
                        // A newer search replaces this one.
                        if self
                            .pending
                            .iter()
                            .any(|request| matches!(request, Request::Search { .. }))
                        {
                            break;
                        }
                        // The pages in view draw, and the text you select
                        // comes, before the search goes on.
                        while self.has_tiles() {
                            self.draw_tiles(pdf, &cache);
                            if !self.take_waiting() {
                                return Next::Stop;
                            }
                        }
                        self.answer_waiting_reads(pdf, &mut reads);
                        let lines =
                            reads.texts[index].get_or_insert_with(|| Arc::new(page_text(page)));
                        matches.extend(find(lines, &needle, index + 1));
                    }
                    self.answer(Answer::Searched {
                        generation,
                        matches,
                    });
                }
                Some(Job::Request(Request::Check | Request::Retry)) if self.changed(stamp) => {
                    return Next::Read(None);
                }
                Some(Job::Request(Request::Moved(path))) => self.path = path,
                Some(Job::Request(_)) => {}
            }
        }
    }
}

/// What a PDF's thread read of its pages so far, for the requests to come.
struct Reads<'a> {
    texts: Vec<Option<Arc<Vec<Line>>>>,
    links: Vec<Option<Arc<Vec<PdfLink>>>>,
    destinations: Destinations<'a>,
}

/// Read the PDF at `path` through `local-core` and parse it, with
/// `password` when there is one.
fn read_pdf(engine: &WorkspaceEngine, path: &str, password: Option<Zeroizing<String>>) -> Read {
    let bytes = match engine.read_file_bytes(path, MAX_PDF_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.code == "file_too_large" => {
            return Read::Failed(
                "This PDF is larger than 512 MB, the most Noura opens.".to_owned(),
            );
        }
        Err(error) => {
            return Read::Failed(AppError::from_core(error, path, Access::ReadFile).message);
        }
    };
    let password = password.unwrap_or_default();
    let parsed = std::panic::catch_unwind(AssertUnwindSafe(|| {
        Pdf::new_with_password(bytes, password.as_str())
    }));
    drop(password);
    match parsed {
        Ok(Ok(pdf)) => Read::Open(pdf),
        Ok(Err(LoadPdfError::Decryption(DecryptionError::PasswordProtected))) => Read::Locked,
        Ok(Err(LoadPdfError::Decryption(DecryptionError::UnsupportedAlgorithm))) => {
            Read::Failed("This PDF is locked in a way Noura can't unlock yet.".to_owned())
        }
        Ok(Err(_)) | Err(_) => {
            tracing::warn!("a PDF couldn't be parsed");
            Read::Failed(damaged())
        }
    }
}

fn damaged() -> String {
    "Noura couldn't read this PDF. It may be damaged.".to_owned()
}

/// The pixels per point that draw a side `side` points long at `density`,
/// kept within [`MAX_SIDE`] pixels and at least one pixel: hayro rounds a
/// page's size in pixels down, and no texture can be 0 pixels on a side.
fn side_scale(side: f32, density: f32) -> f32 {
    let side = side.max(1.0);
    let density = if density.is_finite() && density > 0.0 {
        density
    } else {
        1.0
    };
    if side * density < 1.0 {
        // One pixel and a half rounds down to one, whatever the rounding
        // error.
        1.5 / side
    } else {
        density.min(MAX_SIDE / side)
    }
}

/// Draw the preview `key`, a whole page of `pdf`, with a cache of its own,
/// once `gate` lets it: the answer to send.
fn draw_preview(pdf: &Pdf, key: PdfTileKey, gate: &RenderGate) -> Answer {
    let page = key
        .page
        .checked_sub(1)
        .and_then(|index| pdf.pages().get(index));
    gate.wait();
    let cache = RenderCache::new();
    let drawn = page
        .filter(|_| !gate.failing())
        .and_then(|page| draw_rows(page, &cache, &[key]))
        .and_then(|tiles| tiles.into_iter().next());
    match drawn {
        Some(tile) => Answer::Tile(tile),
        None => {
            tracing::warn!("a PDF page's preview couldn't be drawn");
            Answer::TileFailed(key)
        }
    }
}

/// Whether `page` shows an image of at least [`PREVIEW_IMAGE_PIXELS`],
/// directly or in a form it draws, as a scanned page does.
fn draws_large_image(page: &Page<'_>) -> bool {
    fn holds(x_objects: &Dict<'_>, depth: usize) -> bool {
        x_objects.keys().take(64).any(|name| {
            let Some(stream) = x_objects.get::<Stream<'_>>(name.as_ref()) else {
                return false;
            };
            let dict = stream.dict();
            match dict.get::<Name<'_>>(b"Subtype").as_deref() {
                Some(b"Image") => {
                    let side = |key: &[u8]| u64::from(dict.get::<u32>(key).unwrap_or(0));
                    side(b"Width") * side(b"Height") >= PREVIEW_IMAGE_PIXELS
                }
                // A form inside a form, but no deeper, which a form that
                // draws itself would make endless.
                Some(b"Form") if depth < 2 => dict
                    .get::<Dict<'_>>(b"Resources")
                    .and_then(|resources| resources.get::<Dict<'_>>(b"XObject"))
                    .is_some_and(|inner| holds(&inner, depth + 1)),
                _ => false,
            }
        })
    }
    holds(&page.resources().x_objects, 0)
}

/// Draw `page`, number `number`, whole at `density` pixels per point, or
/// on a side that would draw less than a pixel, one pixel, within
/// [`MAX_SIDE`]. `None` when hayro fails.
fn draw<'a>(
    page: &'a Page<'a>,
    cache: &RenderCache<'a>,
    number: usize,
    density: f32,
) -> Option<PdfPicture> {
    let (width, height) = page.render_dimensions();
    let drawn = std::panic::catch_unwind(AssertUnwindSafe(|| {
        hayro::render(
            page,
            cache,
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: side_scale(width, density),
                y_scale: side_scale(height, density),
                bg_color: WHITE,
            },
        )
    }))
    .ok()?;
    let pixels = usize::from(drawn.width()) * usize::from(drawn.height()) * 4;
    if pixels == 0 || drawn.data_as_u8_slice().len() != pixels {
        return None;
    }
    Some(PdfPicture {
        page: number,
        width: u32::from(drawn.width()),
        height: u32::from(drawn.height()),
        rgba: Arc::from(drawn.data_as_u8_slice()),
        generation: next_generation(),
    })
}

/// Draw the tiles `keys`, one column of a page's tiles from top to bottom,
/// in one pass over `page`. `None` when hayro fails or a key lies past the
/// page.
fn draw_rows<'a>(
    page: &'a Page<'a>,
    cache: &RenderCache<'a>,
    keys: &[PdfTileKey],
) -> Option<Vec<PdfTile>> {
    let first = keys.first()?;
    let density = first.density();
    let (width, height) = page.render_dimensions();
    let pixels = page_pixels([width, height], density);
    let rects = keys
        .iter()
        .map(|key| tile_pixels(pixels, key.column, key.row))
        .collect::<Option<Vec<_>>>()?;
    let [x, y, width, _] = rects[0];
    let height = rects.iter().map(|rect| rect[3]).sum();
    let pixmap = std::panic::catch_unwind(AssertUnwindSafe(|| {
        draw_region(page, cache, density, [x, y, width, height])
    }))
    .ok()??;
    let bytes = pixmap.data_as_u8_slice();
    let row = width as usize * 4;
    if bytes.len() != row * height as usize {
        return None;
    }
    let mut start = 0;
    Some(
        keys.iter()
            .zip(&rects)
            .map(|(key, [x, y, width, height])| {
                let end = start + row * *height as usize;
                let rgba = Arc::from(&bytes[start..end]);
                start = end;
                PdfTile {
                    key: *key,
                    x: *x,
                    y: *y,
                    picture: PdfPicture {
                        page: key.page,
                        width: *width,
                        height: *height,
                        rgba,
                        generation: next_generation(),
                    },
                }
            })
            .collect(),
    )
}

/// Draw the pixels `[x, y, width, height]` of `page` drawn whole at
/// `density` pixels per point, on white. `None` for a region no pixmap can
/// hold.
fn draw_region<'a>(
    page: &'a Page<'a>,
    cache: &RenderCache<'a>,
    density: f32,
    [x, y, width, height]: [u32; 4],
) -> Option<Pixmap> {
    let (Ok(width), Ok(height)) = (u16::try_from(width), u16::try_from(height)) else {
        return None;
    };
    if width == 0 || height == 0 {
        return None;
    }
    let mut context = RenderContext::new(width, height);
    let transform = Affine::translate((-f64::from(x), -f64::from(y)))
        * Affine::scale(f64::from(density))
        * page.initial_transform(true).to_kurbo();
    hayro::render_into(
        page,
        cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &mut context,
        transform,
    );
    context.flush();
    let mut pixmap = Pixmap::new(width, height);
    context.render_with(
        &mut pixmap,
        &mut vello_cpu::Resources::default(),
        vello_cpu::RasterizerSettings {
            target_init: vello_cpu::TargetInit::Clear(WHITE),
            ..Default::default()
        },
    );
    Some(pixmap)
}

/// Why an embed of a PDF shows no page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbedProblem {
    /// The PDF needs its password, which only its tab asks for.
    Locked,
    /// The PDF couldn't be read.
    Unreadable,
}

/// One line of a page's text.
#[derive(Debug, Clone, Default)]
pub(crate) struct Line {
    pub(crate) text: String,
    /// How far down the page the line's first glyph reaches, in the
    /// page's own points.
    pub(crate) top: f32,
    /// Where each character of `text` lies on the page: its left, top,
    /// right and bottom in the page's own points, one for each character.
    /// A space Noura added between two glyphs spans the gap between them.
    pub(crate) boxes: Vec<[f32; 4]>,
}

/// Text folded for search, as pdf.js folds it: lowercase, without
/// accents, ligatures and other compatibility forms spelled out, soft
/// hyphens left out, and every run of spaces and line breaks one space.
/// So `é` finds `e` and `e` finds `é`.
fn fold(text: &str) -> Vec<char> {
    fold_indexed(text).into_iter().map(|(ch, _)| ch).collect()
}

/// [`fold`], with each folded character's place among the characters of
/// `text`. A run of spaces folds to its first, and a character that folds
/// to several, as `ﬁ` does, gives each its place.
fn fold_indexed(text: &str) -> Vec<(char, usize)> {
    let mut folded: Vec<(char, usize)> = Vec::with_capacity(text.len());
    let mut push = |ch: char, index: usize| {
        if ch.is_whitespace() {
            if folded.last().is_some_and(|(last, _)| *last != ' ') {
                folded.push((' ', index));
            }
        } else if !is_combining_mark(ch) && ch != SOFT_HYPHEN {
            folded.push((ch, index));
        }
    };
    for (index, ch) in text.chars().enumerate() {
        decompose_compatible(ch, |part| {
            for lower in part.to_lowercase() {
                // Lowercasing can add a mark, as İ's dot.
                decompose_compatible(lower, |part| push(part, index));
            }
        });
    }
    while folded.last().is_some_and(|(last, _)| *last == ' ') {
        folded.pop();
    }
    folded
}

const SOFT_HYPHEN: char = '\u{ad}';

/// Whether `line` ends a word that goes on on the next line: a letter,
/// then a hyphen.
fn ends_in_hyphen(line: &str) -> bool {
    let mut end = line.trim_end().chars().rev();
    matches!(end.next(), Some('-' | '\u{2010}' | SOFT_HYPHEN))
        && end.next().is_some_and(char::is_alphabetic)
}

/// The rectangles that cover the characters at `places` of `lines`, each
/// a line and a character of its text, one rectangle for each line they
/// lie on: left, top, width and height in the page's own points.
fn cover(lines: &[Line], places: &[(usize, Option<usize>)]) -> Vec<[f32; 4]> {
    let mut covered: Vec<(usize, [f32; 4])> = Vec::new();
    for (line, at) in places {
        let Some(&[left, top, right, bottom]) = at.and_then(|at| lines[*line].boxes.get(at)) else {
            continue;
        };
        match covered.last_mut() {
            Some((last, edges)) if last == line => {
                *edges = [
                    edges[0].min(left),
                    edges[1].min(top),
                    edges[2].max(right),
                    edges[3].max(bottom),
                ];
            }
            _ => covered.push((*line, [left, top, right, bottom])),
        }
    }
    covered
        .into_iter()
        .map(|(_, [left, top, right, bottom])| [left, top, right - left, bottom - top])
        .collect()
}

/// The places on page `page`, whose text is `lines`, where `needle` is,
/// each with the line it starts on.
fn find(lines: &[Line], needle: &[char], page: usize) -> Vec<PdfMatch> {
    if needle.is_empty() {
        return Vec::new();
    }
    // The page's text folded, and the line and character each folded
    // character comes from. The space between two lines comes from none.
    // A word a hyphen breaks at the end of a line reads whole, as pdf.js
    // reads it: the hyphen and the line break go.
    let mut folded = Vec::new();
    let mut places = Vec::new();
    let mut hyphenated = false;
    for (index, line) in lines.iter().enumerate() {
        let text = fold_indexed(&line.text);
        if text.is_empty() {
            continue;
        }
        let joins = hyphenated && text.first().is_some_and(|(ch, _)| ch.is_alphabetic());
        if joins {
            // A soft hyphen folded to nothing already.
            if folded
                .last()
                .is_some_and(|ch| matches!(ch, '-' | '\u{2010}'))
            {
                folded.pop();
                places.pop();
            }
        } else if !folded.is_empty() {
            folded.push(' ');
            places.push((index, None));
        }
        for (ch, at) in text {
            folded.push(ch);
            places.push((index, Some(at)));
        }
        hyphenated = ends_in_hyphen(&line.text);
    }
    let mut found = Vec::new();
    let mut start = 0;
    while start + needle.len() <= folded.len() {
        if folded[start..start + needle.len()] == *needle {
            let line = &lines[places[start].0];
            found.push(PdfMatch {
                page,
                snippet: line.text.trim().to_owned(),
                top: line.top,
                rects: cover(lines, &places[start..start + needle.len()]),
            });
            start += needle.len();
        } else {
            start += 1;
        }
    }
    found
}

/// The text on `page`, line by line.
fn page_text(page: &Page<'_>) -> Vec<Line> {
    page_text_until(page, None)
}

/// [`page_text`], which gives up at `deadline`: a page can draw forms
/// inside forms for hours.
fn page_text_until(page: &Page<'_>, deadline: Option<Instant>) -> Vec<Line> {
    std::panic::catch_unwind(AssertUnwindSafe(|| {
        let cache = InterpreterCache::new();
        let (width, height) = page.render_dimensions();
        let mut context = Context::new(
            page.initial_transform(true).to_kurbo(),
            Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
            &cache,
            page.xref(),
            InterpreterSettings::default(),
        );
        let mut device = TextDevice {
            deadline,
            ..TextDevice::default()
        };
        interpret_page(page, &mut context, &mut device);
        device.lines
    }))
    .unwrap_or_else(|_| {
        tracing::warn!("a PDF page's text couldn't be read");
        Vec::new()
    })
}

/// The largest PDF whose text [`read_text`] reads, in bytes.
const MAX_TEXT_PDF_BYTES: u64 = 100_000_000;

/// What a page adds to its text in the result: its number's line, a blank
/// one and a word when it holds none.
const PAGE_CHARS: usize = 32;

/// How long [`read_text`] reads one PDF.
const TEXT_TIME: Duration = Duration::from_secs(20);

/// How many PDFs [`read_text`] reads at once, those it gave up on
/// included until their threads end.
const MAX_TEXT_READS: usize = 8;

/// The text of some of a PDF's pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PdfText {
    /// How many pages the PDF has.
    pub(crate) count: usize,
    /// Each page read, by its number from 1, with its text.
    pub(crate) pages: Vec<(usize, String)>,
    /// The page to go on from, when any is left.
    pub(crate) next: Option<usize>,
}

/// Why a PDF's text can't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PdfTextError {
    Missing,
    TooLarge,
    Locked,
    Damaged,
    /// No page came before the time was up.
    Slow,
    /// As many PDFs as Noura reads at once are being read.
    Busy,
    /// The PDF has fewer pages than the one asked for: this many.
    NoPage(usize),
    /// No page from the one asked for to this one holds text.
    NoText(usize),
}

/// What the thread that reads a PDF's text sends.
enum TextRead {
    Open(usize),
    Page(String),
    Failed(PdfTextError),
}

/// The text of the PDF at `path` from page `from` on, until it holds
/// `chars` characters or the time is up. A page that would go past `chars`
/// waits for the next read, unless it's the first. `engine` keeps the path
/// inside the workspace; whether the reader may see the file is the
/// caller's to check.
///
/// The PDF is untrusted, so a thread of its own parses it: a page that
/// breaks hayro reads as empty, and the caller goes on when the time is
/// up, whatever that thread still does.
pub(crate) fn read_text(
    engine: &WorkspaceEngine,
    path: &str,
    from: usize,
    chars: usize,
) -> Result<PdfText, PdfTextError> {
    let bytes = engine
        .read_file_bytes(path, MAX_TEXT_PDF_BYTES)
        .map_err(|error| {
            if error.code == "file_too_large" {
                PdfTextError::TooLarge
            } else {
                PdfTextError::Missing
            }
        })?;
    text_of(bytes, from, chars, TEXT_TIME)
}

fn text_of(
    bytes: Vec<u8>,
    from: usize,
    chars: usize,
    time: Duration,
) -> Result<PdfText, PdfTextError> {
    static READING: AtomicUsize = AtomicUsize::new(0);
    struct Turn;
    impl Drop for Turn {
        fn drop(&mut self) {
            READING.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let taken = READING.fetch_add(1, Ordering::SeqCst);
    let turn = Turn;
    if taken >= MAX_TEXT_READS {
        return Err(PdfTextError::Busy);
    }
    let deadline = Instant::now() + time;
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("pdf-text".to_owned())
        .spawn(move || {
            let _turn = turn;
            send_text(bytes, from, deadline, &sender);
        })
        .map_err(|_| PdfTextError::Busy)?;
    let next = || {
        receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()
    };
    let count = match next() {
        Some(TextRead::Open(count)) => count,
        Some(TextRead::Failed(error)) => return Err(error),
        _ => return Err(PdfTextError::Slow),
    };
    let mut text = PdfText {
        count,
        pages: Vec::new(),
        next: None,
    };
    let mut held = 0;
    for page in from..=count {
        let words = match next() {
            Some(TextRead::Page(words)) => words,
            _ => {
                text.next = Some(page);
                break;
            }
        };
        // The line with the page's number and the blank one before it count.
        held += words.chars().count() + PAGE_CHARS;
        if held > chars && !text.pages.is_empty() {
            text.next = Some(page);
            break;
        }
        text.pages.push((page, words));
    }
    match text.pages.last() {
        None => Err(PdfTextError::Slow),
        Some((last, _)) if text.pages.iter().all(|(_, words)| words.is_empty()) => {
            Err(PdfTextError::NoText(*last))
        }
        Some(_) => Ok(text),
    }
}

/// Parse the PDF `bytes` hold and send how many pages it has, then the
/// text of each from page `from` on, until nobody listens.
fn send_text(
    bytes: Vec<u8>,
    from: usize,
    deadline: Instant,
    sender: &std::sync::mpsc::SyncSender<TextRead>,
) {
    let parsed = std::panic::catch_unwind(AssertUnwindSafe(|| Pdf::new(bytes)));
    let pdf = match parsed {
        Ok(Ok(pdf)) => pdf,
        Ok(Err(LoadPdfError::Decryption(_))) => {
            let _ = sender.send(TextRead::Failed(PdfTextError::Locked));
            return;
        }
        Ok(Err(_)) | Err(_) => {
            let _ = sender.send(TextRead::Failed(PdfTextError::Damaged));
            return;
        }
    };
    let pages = pdf.pages();
    let first = if from > pages.len() {
        TextRead::Failed(PdfTextError::NoPage(pages.len()))
    } else {
        TextRead::Open(pages.len())
    };
    if sender.send(first).is_err() {
        return;
    }
    for page in pages.iter().skip(from.saturating_sub(1)) {
        let lines = page_text_until(page, Some(deadline));
        if Instant::now() >= deadline {
            return;
        }
        let words = lines
            .iter()
            .map(|line| line.text.trim_end())
            .collect::<Vec<_>>()
            .join("\n");
        if sender
            .send(TextRead::Page(words.trim().to_owned()))
            .is_err()
        {
            return;
        }
    }
}

/// Collects the text a page draws, line by line, from each glyph's Unicode
/// value and where it lands. Glyphs that draw on another baseline start a
/// new line, and a gap wider than a quarter of the text's size reads as a
/// space.
#[derive(Default)]
struct TextDevice {
    lines: Vec<Line>,
    /// Where the last glyph ended, and the size of its text.
    last: Option<(Point, f64)>,
    /// The last run's first glyph and length, to skip text drawn twice to
    /// fill and then stroke it.
    last_run: Option<(Point, usize)>,
    /// When to give up on the page, if ever.
    deadline: Option<Instant>,
}

impl TextDevice {
    /// Leave the page once its deadline passed. hayro has no way to stop,
    /// so this unwinds to [`page_text_until`], past the panic hook.
    fn check_time(&self) {
        if self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            std::panic::resume_unwind(Box::new("the page's time is up"));
        }
    }

    fn push(&mut self, glyph: &Glyph<'_>, transform: Affine) {
        let origin = transform * Point::ORIGIN;
        // Glyph outlines use 1000 units to the em.
        let size = (transform * Point::new(0.0, 1000.0) - origin).hypot();
        let advance = match glyph {
            Glyph::Outline(outline) => outline.advance_width().unwrap_or(500.0),
            Glyph::Type3(_) => 500.0,
        };
        let end = transform * Point::new(f64::from(advance), 0.0);
        let text = match glyph.as_unicode() {
            Some(BfString::Char(ch)) => ch.to_string(),
            Some(BfString::String(text)) => text,
            None => return,
        };
        // A glyph that stands for several characters, such as a ligature,
        // shares its advance among them. One that stands for none adds no
        // box, so each character keeps its own.
        let count = text.chars().count();
        let boxes = (0..count).map(|index| {
            let share = f64::from(advance) / count as f64;
            glyph_box(transform, share * index as f64, share * (index + 1) as f64)
        });
        match self.last {
            Some((last, last_size)) if (origin.y - last.y).abs() <= 0.5 * last_size.max(size) => {
                let gap = origin.x - last.x;
                let line = self.lines.last_mut().expect("a line holds the last glyph");
                if gap > 0.25 * size && !line.text.ends_with(char::is_whitespace) {
                    line.text.push(' ');
                    let [_, top, _, bottom] = glyph_box(transform, 0.0, f64::from(advance));
                    line.boxes
                        .push([last.x as f32, top, origin.x as f32, bottom]);
                }
            }
            _ => self.lines.push(Line {
                text: String::new(),
                // The page's own space runs down from its top, and a
                // glyph reaches its size above its baseline.
                top: (origin.y - size).max(0.0) as f32,
                boxes: Vec::new(),
            }),
        }
        if let Some(line) = self.lines.last_mut() {
            line.text.push_str(&text);
            line.boxes.extend(boxes);
        }
        self.last = Some((end, size));
    }
}

/// How far above its baseline a line of text reaches, and how far below,
/// as shares of its size: about the ascender and descender of most text
/// fonts.
const ASCENT: f64 = 0.8;
const DESCENT: f64 = 0.2;

/// The box on the page around the part of a glyph from `from` to `to`
/// units along its advance, as `transform` draws the glyph: its left,
/// top, right and bottom in the page's own points. Glyphs use 1000 units
/// to the em, up from the baseline, and a box spans the line's ascent and
/// descent whatever the glyph's own outline, so the boxes of a word line
/// up.
fn glyph_box(transform: Affine, from: f64, to: f64) -> [f32; 4] {
    let corners = [
        Point::new(from, -DESCENT * 1000.0),
        Point::new(to, -DESCENT * 1000.0),
        Point::new(from, ASCENT * 1000.0),
        Point::new(to, ASCENT * 1000.0),
    ]
    .map(|corner| transform * corner);
    let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
    let (mut right, mut bottom) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for corner in corners {
        left = left.min(corner.x);
        top = top.min(corner.y);
        right = right.max(corner.x);
        bottom = bottom.max(corner.y);
    }
    [left, top, right, bottom].map(|edge| edge as f32)
}

impl<'a> Device<'a> for TextDevice {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {
        self.check_time();
    }

    fn push_clip_path(&mut self, _: &ClipPath) {
        self.check_time();
    }

    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {
        self.check_time();
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        self.check_time();
        let glyphs = run.glyphs();
        let first = glyphs
            .first()
            .map(|glyph| props.transform * glyph.transform() * Point::ORIGIN);
        let key = first.map(|first| (first, glyphs.len()));
        if matches!(mode, DrawMode::Stroke(_)) && key.is_some() && key == self.last_run {
            return;
        }
        self.last_run = key;
        for glyph in glyphs {
            self.push(glyph, props.transform * glyph.transform());
        }
    }

    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {
        self.check_time();
    }

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, mpsc::channel},
        time::{Duration, Instant},
    };

    use local_core::WorkspaceEngine;

    use super::{
        Line, MAX_SIDE, PAGE_GAP, PdfArea, PdfSession, PdfState, PdfTextError, PdfView, RenderGate,
        TILE_HEIGHT, Zone, damaged, find, fold, glyph_box, is_pdf, page_in_link, page_pixels,
        page_to_open, side_scale, text_of, tile_pixels,
    };
    use hayro::kurbo::Affine;

    #[test]
    fn a_link_names_a_page_with_page_and_a_whole_number() {
        assert_eq!(page_in_link("Doc.pdf#page=7"), Some(7));
        assert_eq!(page_in_link("Doc.pdf#zoom=2&page=3"), Some(3));
        assert_eq!(page_in_link("Doc.pdf#page=2|Second"), Some(2));
        assert_eq!(page_in_link("Doc.pdf#page=0003"), Some(3));
        for target in [
            "Doc.pdf",
            "Doc.pdf#page=",
            "Doc.pdf#page=0",
            "Doc.pdf#page=000",
            "Doc.pdf#page=-1",
            "Doc.pdf#page=1.5",
            "Doc.pdf#page=bad",
            "Doc.pdf#page=-99999999999",
            "Doc.pdf#Heading",
        ] {
            assert_eq!(page_in_link(target), None, "{target}");
        }
    }

    #[test]
    fn a_page_number_too_large_to_hold_is_past_the_end() {
        for target in [
            "Doc.pdf#page=4294967296",
            "Doc.pdf#page=99999999999",
            "Doc.pdf#page=999999999999999999999999999999",
        ] {
            assert_eq!(page_in_link(target), Some(u32::MAX), "{target}");
            assert_eq!(page_to_open(page_in_link(target), 3), 3, "{target}");
        }
    }

    #[test]
    fn a_page_past_the_end_opens_the_last_and_none_opens_the_first() {
        assert_eq!(page_to_open(Some(2), 3), 2);
        assert_eq!(page_to_open(Some(200), 20), 20);
        assert_eq!(page_to_open(None, 20), 1);
        assert_eq!(page_to_open(Some(4), 0), 1);
    }

    #[test]
    fn every_side_draws_at_least_one_pixel_and_at_most_the_largest() {
        // hayro rounds a side's pixels down.
        let pixels = |side: f32, density: f32| (side * side_scale(side, density)) as u16;
        assert_eq!(pixels(612.0, 2.0), 1224);
        assert_eq!(pixels(1.0, 0.25), 1);
        assert_eq!(pixels(1.0, 0.284), 1);
        assert_eq!(pixels(3.0, 0.01), 1);
        assert_eq!(pixels(14400.0, 2.0), MAX_SIDE as u16);
        assert_eq!(pixels(14400.0, 0.0001), 1);
        for density in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!((1..=MAX_SIDE as u16).contains(&pixels(10.0, density)));
        }
    }

    /// A session of the fixture PDF `name`, open in a new workspace, and
    /// the folders that hold the workspace and its app data.
    fn session(name: &str, bytes: &[u8]) -> (PdfSession, [tempfile::TempDir; 2]) {
        let app_data = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(name), bytes).unwrap();
        let engine =
            WorkspaceEngine::open_or_initialize_with_app_data(folder.path(), None, app_data.path())
                .unwrap();
        let session = PdfSession::open(
            Arc::new(engine),
            name,
            Arc::new(|| {}),
            RenderGate::default(),
        );
        (session, [app_data, folder])
    }

    fn wait_until(session: &mut PdfSession, what: &str, done: impl Fn(&PdfView) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            session.poll();
            if done(session.view()) {
                return;
            }
            assert!(Instant::now() < deadline, "timed out waiting until {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The 400 dense pages of the large fixture, which take the search a
    /// while.
    const LARGE: &[u8] = include_bytes!("../tests/fixtures/pdf/large.pdf");

    const TEXT: &[u8] = include_bytes!("../tests/fixtures/pdf/text.pdf");

    /// Show `height` points of the session's pages from `top` down, in a
    /// view as wide as the tab, after the jump the view asks for, if any.
    fn show(session: &mut PdfSession, top: f32, height: f32) {
        let jump = session.view().jump();
        let width = session.view().content_size()[0];
        session.show_area(PdfArea {
            left: 0.0,
            top: jump.map_or(top, |jump| jump.top),
            width,
            height,
            jump: jump.map_or(0, |jump| jump.seq),
        });
    }

    /// A view of pages `sizes` laid out in a tab with room for pages
    /// `width` points wide.
    fn laid_out(sizes: &[[f32; 2]], width: f32) -> PdfView {
        let mut view = PdfView::new("doc.pdf");
        view.set_pages(sizes.to_vec());
        view.state = PdfState::Ready;
        view.width = Some(width);
        view
    }

    #[test]
    fn pages_lay_out_one_under_the_other_lined_up_on_their_middles() {
        let view = laid_out(&[[612.0, 792.0], [792.0, 612.0], [612.0, 14000.0]], 396.0);
        // Fit width fits the widest page, 792 points, in 396.
        assert_eq!(view.scale(), 0.5);
        let column = 396.0 + 2.0 * PAGE_GAP;
        let middle = (column - 306.0) / 2.0;
        assert_eq!(view.page_rect(1), Some([middle, PAGE_GAP, 306.0, 396.0]));
        assert_eq!(
            view.page_rect(2),
            Some([PAGE_GAP, 2.0 * PAGE_GAP + 396.0, 396.0, 306.0])
        );
        assert_eq!(
            view.page_rect(3),
            Some([middle, 3.0 * PAGE_GAP + 702.0, 306.0, 7000.0])
        );
        assert_eq!(view.page_rect(4), None);
        assert_eq!(view.content_size(), [column, 4.0 * PAGE_GAP + 7702.0]);
    }

    #[test]
    fn the_pages_between_two_heights_are_those_any_part_of_which_lies_there() {
        // At full size, page n spans 12 + 112 (n - 1) to 100 points below.
        let view = laid_out(&[[100.0, 100.0]; 5], 100.0);
        assert_eq!(view.scale(), 1.0);
        assert_eq!(view.pages_between(0.0, 12.0), 1..1, "the gap above page 1");
        assert_eq!(view.pages_between(0.0, 13.0), 1..2);
        assert_eq!(view.pages_between(112.0, 124.5), 2..3);
        assert_eq!(view.pages_between(50.0, 600.0), 1..6);
        assert_eq!(view.pages_between(1000.0, 2000.0), 6..6);
        // The page at a height takes half of each gap beside it.
        assert_eq!(view.page_at(0.0), 1);
        assert_eq!(view.page_at(117.9), 1);
        assert_eq!(view.page_at(118.0), 2);
        assert_eq!(view.page_at(10_000.0), 5);
    }

    #[test]
    fn a_page_draws_in_tiles_at_most_the_largest_and_at_least_a_pixel() {
        assert_eq!(page_pixels([612.0, 14000.0], 2.0), [1224, 28000]);
        assert_eq!(page_pixels([612.0, 792.0], 2.745), [1680, 2175]);
        // 612 points at 2 × 840 / 612 pixels a point fill 840 points of a
        // 2x screen, which f32 rounds to a hair over 1,680 pixels.
        assert_eq!(page_pixels([612.0, 14000.0], 2.0 * 840.0 / 612.0)[0], 1680);
        assert_eq!(page_pixels([1.0, 1.0], 0.25), [1, 1]);
        assert_eq!(page_pixels([14400.0, 0.0], 64.0), [921_600, 1]);
        let tall = [1224, 28000];
        assert_eq!(tile_pixels(tall, 0, 0), Some([0, 0, 1224, TILE_HEIGHT]));
        assert_eq!(tile_pixels(tall, 0, 27), Some([0, 27_648, 1224, 352]));
        assert_eq!(tile_pixels(tall, 0, 28), None);
        assert_eq!(tile_pixels(tall, 1, 0), None);
        assert_eq!(tile_pixels([5000, 10], 2, 0), Some([4096, 0, 904, 10]));
        assert_eq!(tile_pixels([5000, 10], u32::MAX, 0), None);
    }

    #[test]
    fn the_tiles_over_a_zone_draw_a_pixel_for_each_of_the_screens() {
        let mut view = laid_out(&[[612.0, 14000.0]], 612.0);
        view.pixels_per_point = 2.0;
        assert_eq!(view.density(), 2.0);
        // 700 points from 5,000 points down the page are pixels 10,000 to
        // 11,400: rows 9 to 11.
        let area = PdfArea {
            left: 0.0,
            top: PAGE_GAP + 5000.0,
            width: 636.0,
            height: 700.0,
            jump: 0,
        };
        let keys = view.tiles_over(1, &Zone::around(&area, 0.0));
        let places: Vec<(u32, u32)> = keys.iter().map(|key| (key.column, key.row)).collect();
        assert_eq!(places, [(0, 9), (0, 10), (0, 11)]);
        assert_eq!(
            view.key_zone(&keys[0]),
            Some(Zone {
                left: PAGE_GAP,
                top: PAGE_GAP + 9.0 * 512.0,
                right: PAGE_GAP + 612.0,
                bottom: PAGE_GAP + 10.0 * 512.0,
            })
        );
        assert!(
            view.tiles_over(1, &Zone::around(&area, 0.0))
                .iter()
                .all(|key| key.density() == 2.0)
        );
    }

    #[test]
    fn the_page_draws_while_a_long_search_runs() {
        let (mut session, _folders) = session("large.pdf", LARGE);
        wait_until(&mut session, "the PDF opens", |view| {
            view.state() == &PdfState::Ready
        });
        session.search("no such words");
        // The search is under way when the page is asked for.
        std::thread::sleep(Duration::from_millis(200));

        session.go_to(5);
        session.size(612.0, 1.0, 1.0);
        show(&mut session, 0.0, 700.0);

        wait_until(&mut session, "page 5 draws", |view| {
            view.tiles(5).next().is_some()
        });
        assert!(session.view().search().searching, "the search ended first");
    }
    #[test]
    fn a_search_stops_when_its_tab_closes() {
        let (mut session, _folders) = session("large.pdf", LARGE);
        let engine = Arc::clone(&session.engine);
        wait_until(&mut session, "the PDF opens", |view| {
            view.state() == &PdfState::Ready
        });
        session.search("no such words");
        std::thread::sleep(Duration::from_millis(200));

        drop(session);

        // The thread lets go of the workspace when it stops.
        let deadline = Instant::now() + Duration::from_secs(10);
        while Arc::strong_count(&engine) > 1 {
            assert!(Instant::now() < deadline, "the thread kept searching");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn try_again_starts_a_new_thread_when_the_tabs_thread_stopped() {
        let (mut session, _folders) = session("text.pdf", TEXT);
        wait_until(&mut session, "the PDF opens", |view| {
            view.state() == &PdfState::Ready
        });
        session.go_to(3);

        // The thread stops, which drops its ends of both channels.
        session.requests = channel().0;
        session.answers = channel().1;
        assert!(session.poll());
        assert_eq!(
            session.view().state(),
            &PdfState::Failed { message: damaged() }
        );

        session.retry();
        assert_eq!(session.view().state(), &PdfState::Opening);
        wait_until(&mut session, "the PDF opens again", |view| {
            view.state() == &PdfState::Ready
        });
        assert_eq!(session.view().page_count(), 3);
        assert_eq!(session.view().page(), 3, "the page you were on stays");
        session.size(612.0, 1.0, 1.0);
        show(&mut session, 0.0, 700.0);
        assert_eq!(session.view().page(), 3);
        wait_until(&mut session, "the page draws", |view| {
            view.tiles(3).next().is_some()
        });
    }

    #[test]
    fn a_page_that_cant_be_drawn_says_so_and_draws_again_at_another_zoom() {
        let (mut session, _folders) = session("text.pdf", TEXT);
        wait_until(&mut session, "the PDF opens", |view| {
            view.state() == &PdfState::Ready
        });
        session.gate.fail(true);
        session.size(612.0, 1.0, 1.0);
        show(&mut session, 0.0, 700.0);
        assert!(!session.view().page_failed(1));
        wait_until(&mut session, "the drawing fails", |view| {
            view.page_failed(1)
        });
        assert!(session.view().tiles(1).next().is_none());

        // Showing the same place again asks for nothing, so a page that
        // can't be drawn doesn't keep the thread busy.
        session.gate.fail(false);
        show(&mut session, 0.0, 700.0);
        assert!(session.asked.is_empty());
        assert!(session.view().page_failed(1));

        session.zoom(true);
        assert!(!session.view().page_failed(1), "a new zoom tries again");
        show(&mut session, 0.0, 700.0);
        wait_until(&mut session, "page 1 draws", |view| {
            view.tiles(1).next().is_some()
        });
        assert!(!session.view().page_failed(1));
    }

    #[test]
    fn only_files_ending_in_pdf_are_pdfs() {
        assert!(is_pdf("Docs/Scan.PDF"));
        assert!(is_pdf("a.pdf"));
        assert!(!is_pdf(".pdf"));
        assert!(!is_pdf("pdf"));
        assert!(!is_pdf("Docs.pdf/notes.md"));
    }

    /// A line of `text` whose characters sit 10 points wide each from the
    /// page's left, 12 points tall from `top` down.
    fn line(text: &str, top: f32) -> Line {
        Line {
            text: text.to_owned(),
            top,
            boxes: (0..text.chars().count())
                .map(|index| {
                    let left = 10.0 * index as f32;
                    [left, top, left + 10.0, top + 12.0]
                })
                .collect(),
        }
    }

    #[test]
    fn a_search_ignores_case_and_how_lines_and_spaces_fall() {
        let lines = [line("The quick  brown", 60.0), line("Fox. QUICK fox", 76.0)];
        let found = find(&lines, &fold("brown fox"), 4);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].page, found[0].snippet.as_str(), found[0].top),
            (4, "The quick  brown", 60.0)
        );
        let found = find(&lines, &fold("Quick"), 4);
        let snippets: Vec<(&str, f32)> = found
            .iter()
            .map(|found| (found.snippet.as_str(), found.top))
            .collect();
        assert_eq!(
            snippets,
            [("The quick  brown", 60.0), ("Fox. QUICK fox", 76.0)]
        );
        assert!(find(&lines, &fold("   "), 4).is_empty());
    }

    #[test]
    fn a_match_covers_its_characters_with_a_rectangle_on_each_line() {
        let lines = [line("The quick  brown", 60.0), line("Fox. QUICK fox", 76.0)];
        // "quick" is characters 4 to 8 of the first line.
        let found = find(&lines, &fold("QUICK"), 1);
        assert_eq!(found[0].rects, [[40.0, 60.0, 50.0, 12.0]]);
        assert_eq!(found[1].rects, [[50.0, 76.0, 50.0, 12.0]]);
        // Two spaces fold to one, and the match covers both.
        let found = find(&lines, &fold("quick brown"), 1);
        assert_eq!(found[0].rects, [[40.0, 60.0, 120.0, 12.0]]);
        // From the end of one line onto the next: a rectangle on each,
        // and none for the space that joins them.
        let found = find(&lines, &fold("brown fox"), 1);
        assert_eq!(
            found[0].rects,
            [[110.0, 60.0, 50.0, 12.0], [0.0, 76.0, 30.0, 12.0]]
        );
        // A line without boxes, as in a PDF whose text hayro couldn't
        // place, gives none.
        let bare = [Line {
            text: "quick".to_owned(),
            top: 0.0,
            boxes: Vec::new(),
        }];
        assert!(find(&bare, &fold("quick"), 1)[0].rects.is_empty());
    }

    #[test]
    fn a_search_ignores_accents_and_spells_out_ligatures_both_ways() {
        let lines = [
            line("Le café du coin", 60.0),
            line("Cafe e\u{301}tudiant ﬁn", 76.0),
        ];
        // Both spellings of "café" find both, the second with its accent
        // as a mark after the "e".
        for query in ["cafe", "CAFÉ", "Cafe\u{301}"] {
            assert_eq!(find(&lines, &fold(query), 1).len(), 2, "{query}");
        }
        let found = find(&lines, &fold("etudiant"), 1);
        assert_eq!(found.len(), 1);
        // "étudiant" is characters 5 to 13, its mark included.
        assert_eq!(found[0].rects, [[50.0, 76.0, 90.0, 12.0]]);
        // "ﬁn" reads as "fin", and "ﬁ" covers both of its letters.
        let found = find(&lines, &fold("fin"), 1);
        assert_eq!(found[0].rects, [[150.0, 76.0, 20.0, 12.0]]);
        // İ loses its dot, and Œ, a letter of its own, stays one.
        assert_eq!(
            fold("İSTANBUL ŒUVRE"),
            "istanbul œuvre".chars().collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_word_a_hyphen_breaks_at_the_end_of_a_line_reads_whole() {
        let lines = [
            line("an exam-", 60.0),
            line("ple and a well-", 76.0),
            line("- listed item, tea\u{ad}", 92.0),
            line("pot", 108.0),
        ];
        let found = find(&lines, &fold("example"), 1);
        assert_eq!(found.len(), 1);
        // "exam" on the first line and "ple" on the second, without the
        // hyphen.
        assert_eq!(
            found[0].rects,
            [[30.0, 60.0, 40.0, 12.0], [0.0, 76.0, 30.0, 12.0]]
        );
        assert!(find(&lines, &fold("exam ple"), 1).is_empty());
        assert!(find(&lines, &fold("exam-"), 1).is_empty());
        // A hyphen before a line that starts with no letter stays, and the
        // line break reads as a space.
        assert_eq!(find(&lines, &fold("well- -"), 1).len(), 1);
        // A soft hyphen at the end of a line joins too, and one inside a
        // line reads as nothing.
        assert_eq!(find(&lines, &fold("teapot"), 1).len(), 1);
        let soft = [line("co\u{ad}operate", 60.0)];
        assert_eq!(find(&soft, &fold("cooperate"), 1).len(), 1);
    }

    #[test]
    fn a_long_pdfs_text_goes_on_at_the_page_that_didnt_fit() {
        let read = |from, chars, time| {
            let bytes = include_bytes!("../tests/fixtures/pdf/text.pdf").to_vec();
            text_of(bytes, from, chars, time)
        };
        let time = Duration::from_secs(20);
        let all = read(1, 40_000, time).unwrap();
        assert_eq!((all.count, all.pages.len(), all.next), (3, 3, None));
        // The first page goes even when it's too long, and nothing is lost
        // between one read and the next.
        let mut pages = Vec::new();
        let mut from = Some(1);
        while let Some(page) = from {
            let part = read(page, 1, time).unwrap();
            assert_eq!(part.pages.len(), 1);
            pages.extend(part.pages);
            from = part.next;
        }
        assert_eq!(pages, all.pages);
        assert_eq!(read(4, 1, time), Err(PdfTextError::NoPage(3)));
    }

    #[test]
    fn a_pdf_that_would_draw_for_years_is_given_up() {
        // Twelve forms, each of which draws the next ten times.
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Contents 4 0 R \
             /Resources << /XObject << /F 5 0 R >> >> >>"
                .to_owned(),
            "<< /Length 5 >>\nstream\n/F Do\nendstream".to_owned(),
        ];
        for next in 6..=17 {
            let draw = "/F Do ".repeat(10);
            objects.push(format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 99 99] /Resources << /XObject \
                 << /F {next} 0 R >> >> /Length {} >>\nstream\n{draw}\nendstream",
                draw.len()
            ));
        }
        objects.push(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 99 99] /Length 12 >>\nstream\n\
             0 0 9 9 re f\nendstream"
                .to_owned(),
        );
        let mut pdf = "%PDF-1.4\n".to_owned();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
        for (index, object) in objects.iter().enumerate() {
            table.push_str(&format!("{:010} 00000 n \n", pdf.len()));
            pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
        }
        let start = pdf.len();
        pdf.push_str(&format!(
            "{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF",
            objects.len() + 1
        ));
        let started = Instant::now();
        assert_eq!(
            text_of(pdf.into_bytes(), 1, 1_000, Duration::from_millis(500)),
            Err(PdfTextError::Slow)
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_glyphs_box_spans_its_advance_and_the_lines_ascent_and_descent() {
        // 24-point text on a baseline 122 points down the page, whose
        // space runs down from its top.
        let upright = Affine::new([0.024, 0.0, 0.0, -0.024, 72.0, 122.0]);
        let [left, top, right, bottom] = glyph_box(upright, 0.0, 500.0);
        assert!((left - 72.0).abs() < 1e-3 && (right - 84.0).abs() < 1e-3);
        assert!((top - 102.8).abs() < 1e-3 && (bottom - 126.8).abs() < 1e-3);
        // The second half of the advance, as for a ligature's second
        // character.
        let [left, _, right, _] = glyph_box(upright, 250.0, 500.0);
        assert!((left - 78.0).abs() < 1e-3 && (right - 84.0).abs() < 1e-3);
        // Text turned a quarter runs down the page, and its box with it.
        let turned = Affine::new([0.0, 0.024, 0.024, 0.0, 100.0, 50.0]);
        let [left, top, right, bottom] = glyph_box(turned, 0.0, 500.0);
        assert!((left - 95.2).abs() < 1e-3 && (right - 119.2).abs() < 1e-3);
        assert!((top - 50.0).abs() < 1e-3 && (bottom - 62.0).abs() < 1e-3);
    }
}
