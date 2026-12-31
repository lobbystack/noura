//! Whole-row bidirectional shaping and visual fragment layout for RTL and
//! mixed LTR/RTL lines.
//!
//! Pure-LTR rows keep the per-word cache pipeline in `wrap_layout.rs`. Any row
//! whose base direction is RTL or that contains strong RTL characters routes
//! through [`build_bidi_row`], which shapes each contiguous text stretch with
//! `cosmic-text`'s `set_rich_text` so Arabic/Persian cursive joining and UAX #9
//! reordering run across the entire visual line (and across inline bold,
//! italic, link, and wiki-link spans).

use std::ops::Range;
use std::sync::{Arc, Mutex, RwLock};

use editor_core::bidi::{
    Direction, contains_rtl_char, disables_letter_spacing, is_arabic_joining_char,
    is_arabic_left_joining_char,
};
use editor_core::offset_types::{Grapheme, RangeExt as _};
use editor_core::unicode_segs::UnicodeSegs;
use egui::{Pos2, Rect, Vec2};

use crate::widgets::glyphon_cache::{GlyphonCache, GlyphonCacheKey, GlyphonCacheSpan};

use super::wrap_layout::{
    BiDiCluster, EmbedSpec, FontFamily, Format, Fragment, FragmentContent, FragmentInset,
    InlineItem, Layout, MONO_SCALE, ShapedRowBuffer, StyleInfo, active_interaction,
    format_for_range, format_to_attrs, tracked_spans,
};

/// Returns `true` when the items in one broken visual row need whole-row BiDi
/// shaping and visual reordering (either the paragraph's base direction is RTL
/// or any visible text in the row contains an RTL character).
pub(crate) fn row_needs_bidi(direction: Direction, items: &[InlineItem], layout: &Layout) -> bool {
    if direction.is_rtl() {
        return true;
    }
    items.iter().any(|item| match item {
        InlineItem::Box {
            visible_byte_range, ..
        }
        | InlineItem::Glue {
            visible_byte_range, ..
        } => {
            let lo = visible_byte_range.start as usize;
            let hi = visible_byte_range.end as usize;
            lo < hi && layout.visible_slice(lo..hi).is_some_and(contains_rtl_char)
        }
        _ => false,
    })
}

/// One source-mapped text item inside a BiDi row.
#[derive(Clone)]
struct TextPiece {
    visible: Range<usize>,
    text: String,
    format: Format,
    source_range: (Grapheme, Grapheme),
    style_stack: Vec<StyleInfo>,
    interaction: Option<(egui::Id, egui::Sense)>,
    atomic: bool,
}

enum RowAtom {
    Text(Vec<TextPiece>),
    Embed {
        spec: EmbedSpec,
        style_stack: Vec<StyleInfo>,
        interaction: Option<(egui::Id, egui::Sense)>,
    },
    Pad {
        advance: f32,
        source_pos: Grapheme,
        style_stack: Vec<StyleInfo>,
        interaction: Option<(egui::Id, egui::Sense)>,
    },
}

enum VisualSlot {
    ShapedText {
        buffer: Arc<RwLock<glyphon::Buffer>>,
        width: f32,
        min_x_px: f32,
        fragments: Vec<Fragment>,
        byte_x: Vec<(u32, f32)>,
    },
    Embed {
        spec: EmbedSpec,
        style_stack: Vec<StyleInfo>,
        interaction: Option<(egui::Id, egui::Sense)>,
    },
    Pad {
        advance: f32,
        source_pos: Grapheme,
        style_stack: Vec<StyleInfo>,
        interaction: Option<(egui::Id, egui::Sense)>,
    },
}

impl VisualSlot {
    fn width(&self) -> f32 {
        match self {
            Self::ShapedText { width, .. } => *width,
            Self::Embed { spec, .. } => spec.advance,
            Self::Pad { advance, .. } => *advance,
        }
    }
}

pub(crate) struct BiDiRowOutput {
    pub fragments: Vec<Fragment>,
    pub shaped_buffers: Vec<ShapedRowBuffer>,
    pub source_range: (Grapheme, Grapheme),
    pub byte_x: Vec<(u32, f32)>,
    pub row_visible_lo: Option<u32>,
    pub row_visible_hi: Option<u32>,
}

struct WrapBreakInfo {
    source_range: (Grapheme, Grapheme),
    vis_range: Range<u32>,
    style_stack: Vec<StyleInfo>,
    interaction: Option<(egui::Id, egui::Sense)>,
}

/// Shapes and lays out one visual row with whole-row BiDi shaping and visual
/// reordering. `style_stack` and `interaction_stack` are updated to their
/// end-of-row state just like `build_rows`'s LTR path.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_bidi_row(
    fs: &Arc<Mutex<glyphon::FontSystem>>,
    cache: &Arc<Mutex<GlyphonCache>>,
    segs: &UnicodeSegs,
    items: &[InlineItem],
    wrap_break_rel: Option<usize>,
    layout: &Layout,
    width: f32,
    row_height: f32,
    inline_pad: f32,
    text_top: f32,
    text_bottom: f32,
    baseline: f32,
    ppi: f32,
    style_stack: &mut Vec<StyleInfo>,
    interaction_stack: &mut Vec<(egui::Id, egui::Sense)>,
) -> BiDiRowOutput {
    let row_dir = layout.direction();
    let row_is_rtl = row_dir.is_rtl();

    let mut atoms: Vec<RowAtom> = Vec::new();
    let mut row_visible_lo: Option<u32> = None;
    let mut row_visible_hi: Option<u32> = None;
    let mut src_lo = layout.source_range().end();
    let mut src_hi = layout.source_range().start();
    let mut wrap_break_info: Option<WrapBreakInfo> = None;

    // Track synthetic left pad when a bg-styled scope wrapped from an earlier row.
    let mut synthetic_left_pad: Option<(usize, Grapheme)> = None;
    if style_stack
        .last()
        .is_some_and(|s| s.format.background != egui::Color32::TRANSPARENT)
    {
        let info = style_stack.last().unwrap();
        let idx = atoms.len();
        atoms.push(RowAtom::Pad {
            advance: inline_pad,
            source_pos: info.source_range.start(),
            style_stack: style_stack.clone(),
            interaction: active_interaction(interaction_stack),
        });
        synthetic_left_pad = Some((idx, info.source_range.start()));
    }

    let push_piece = |atoms: &mut Vec<RowAtom>, piece: TextPiece| {
        if let Some(RowAtom::Text(pieces)) = atoms.last_mut() {
            pieces.push(piece);
        } else {
            atoms.push(RowAtom::Text(vec![piece]));
        }
    };

    for (rel_idx, it) in items.iter().enumerate() {
        let is_wrap_break = wrap_break_rel == Some(rel_idx);
        match it {
            InlineItem::Box {
                source_range,
                visible_byte_range,
                atomic,
                ..
            } => {
                let lo = visible_byte_range.start as usize;
                let hi = visible_byte_range.end as usize;
                let Some(text) = layout.visible_slice(lo..hi) else {
                    continue;
                };
                if text.is_empty() {
                    continue;
                }
                src_lo = src_lo.min(source_range.start());
                src_hi = src_hi.max(source_range.end());
                row_visible_lo = Some(row_visible_lo.map_or(visible_byte_range.start, |v| {
                    v.min(visible_byte_range.start)
                }));
                row_visible_hi = Some(
                    row_visible_hi
                        .map_or(visible_byte_range.end, |v| v.max(visible_byte_range.end)),
                );
                let format = style_stack
                    .last()
                    .map(|s| s.format.clone())
                    .or_else(|| format_for_range(layout.format_runs(), lo, hi))
                    .unwrap_or_else(super::wrap_layout::default_format);
                push_piece(
                    &mut atoms,
                    TextPiece {
                        visible: lo..hi,
                        text: text.to_owned(),
                        format,
                        source_range: *source_range,
                        style_stack: style_stack.clone(),
                        interaction: active_interaction(interaction_stack),
                        atomic: *atomic,
                    },
                );
            }
            InlineItem::Glue {
                natural,
                source_range,
                visible_byte_range,
                ..
            } => {
                row_visible_lo = Some(row_visible_lo.map_or(visible_byte_range.start, |v| {
                    v.min(visible_byte_range.start)
                }));
                row_visible_hi = Some(
                    row_visible_hi
                        .map_or(visible_byte_range.end, |v| v.max(visible_byte_range.end)),
                );
                if is_wrap_break {
                    wrap_break_info = Some(WrapBreakInfo {
                        source_range: *source_range,
                        vis_range: visible_byte_range.clone(),
                        style_stack: style_stack.clone(),
                        interaction: active_interaction(interaction_stack),
                    });
                    continue;
                }
                src_lo = src_lo.min(source_range.start());
                src_hi = src_hi.max(source_range.end());
                // Zero-width intra-token break glue has no text to shape; skip
                // it so it cannot split Arabic cursive words into separate runs.
                if *natural == 0.0 || visible_byte_range.start >= visible_byte_range.end {
                    continue;
                }
                let lo = visible_byte_range.start as usize;
                let hi = visible_byte_range.end as usize;
                let Some(text) = layout.visible_slice(lo..hi) else {
                    continue;
                };
                if text.is_empty() {
                    continue;
                }
                let format = style_stack
                    .last()
                    .map(|s| s.format.clone())
                    .or_else(|| format_for_range(layout.format_runs(), lo, hi))
                    .unwrap_or_else(super::wrap_layout::default_format);
                push_piece(
                    &mut atoms,
                    TextPiece {
                        visible: lo..hi,
                        text: text.to_owned(),
                        format,
                        source_range: *source_range,
                        style_stack: style_stack.clone(),
                        interaction: active_interaction(interaction_stack),
                        atomic: false,
                    },
                );
            }
            InlineItem::Pad {
                advance,
                source_pos,
            } => {
                atoms.push(RowAtom::Pad {
                    advance: *advance,
                    source_pos: *source_pos,
                    style_stack: style_stack.clone(),
                    interaction: active_interaction(interaction_stack),
                });
            }
            InlineItem::Embed(spec) => {
                src_lo = src_lo.min(spec.source_range.start());
                src_hi = src_hi.max(spec.source_range.end());
                atoms.push(RowAtom::Embed {
                    spec: spec.clone(),
                    style_stack: style_stack.clone(),
                    interaction: active_interaction(interaction_stack),
                });
            }
            InlineItem::Break {
                source_range,
                visible_byte_range,
            } => {
                row_visible_lo = Some(row_visible_lo.map_or(visible_byte_range.start, |v| {
                    v.min(visible_byte_range.start)
                }));
                row_visible_hi = Some(
                    row_visible_hi
                        .map_or(visible_byte_range.end, |v| v.max(visible_byte_range.end)),
                );
                wrap_break_info = Some(WrapBreakInfo {
                    source_range: *source_range,
                    vis_range: visible_byte_range.clone(),
                    style_stack: style_stack.clone(),
                    interaction: active_interaction(interaction_stack),
                });
            }
            InlineItem::StyleOpen(info) => style_stack.push(info.clone()),
            InlineItem::StyleClose => {
                style_stack.pop();
            }
            InlineItem::InteractionOpen(id, sense) => interaction_stack.push((*id, *sense)),
            InlineItem::InteractionClose => {
                interaction_stack.pop();
            }
        }
    }

    if let Some((idx, _)) = synthetic_left_pad
        && src_lo <= src_hi
        && let Some(RowAtom::Pad { source_pos, .. }) = atoms.get_mut(idx)
    {
        *source_pos = src_lo;
    }

    if style_stack
        .last()
        .is_some_and(|s| s.format.background != egui::Color32::TRANSPARENT)
    {
        let info = style_stack.last().unwrap();
        let source_pos = if src_lo <= src_hi {
            src_hi
        } else {
            info.source_range.start()
        };
        atoms.push(RowAtom::Pad {
            advance: inline_pad,
            source_pos,
            style_stack: style_stack.clone(),
            interaction: active_interaction(interaction_stack),
        });
    }

    let has_rtl_format_split = atoms.len() == 1
        && matches!(atoms.first(), Some(RowAtom::Text(pieces)) if has_incompatible_format_split(pieces));
    let visual_slots = if atoms.len() == 1
        && !has_rtl_format_split
        && let Some(RowAtom::Text(pieces)) = atoms.first()
    {
        shape_text_pieces(
            fs,
            cache,
            segs,
            layout,
            pieces,
            row_dir,
            row_is_rtl,
            row_height,
            text_top,
            text_bottom,
            ppi,
            false,
            false,
        )
    } else {
        order_and_shape_atoms(
            fs,
            cache,
            segs,
            layout,
            &atoms,
            row_dir,
            row_is_rtl,
            row_height,
            text_top,
            text_bottom,
            ppi,
        )
    };

    let total_w: f32 = visual_slots.iter().map(VisualSlot::width).sum();
    let row_left = if row_is_rtl {
        (width - total_w).max(0.0)
    } else {
        0.0
    };

    let mut cur_x = row_left;
    let mut fragments: Vec<Fragment> = Vec::new();
    let mut shaped_buffers: Vec<ShapedRowBuffer> = Vec::new();
    let mut byte_x: Vec<(u32, f32)> = Vec::new();

    for slot in visual_slots {
        match slot {
            VisualSlot::ShapedText {
                buffer,
                width: slot_w,
                min_x_px,
                fragments: mut slot_frags,
                byte_x: slot_byte_x,
            } => {
                // `paint_rect.min.x` subtracts `min_x_px / ppi` in `show_wrap_layout`,
                // so place the buffer's visual left edge cleanly at `cur_x`.
                shaped_buffers.push(ShapedRowBuffer {
                    rect: Rect::from_min_max(
                        Pos2::new(cur_x - min_x_px / ppi, text_top),
                        Pos2::new(cur_x + slot_w, text_bottom),
                    ),
                    visual_rect: Rect::from_min_max(
                        Pos2::new(cur_x, text_top),
                        Pos2::new(cur_x + slot_w, text_bottom),
                    ),
                    buffer,
                });
                for frag in &mut slot_frags {
                    frag.rect = frag.rect.translate(Vec2::new(cur_x, 0.0));
                }
                fragments.append(&mut slot_frags);
                for (b, bx) in slot_byte_x {
                    byte_x.push((b, cur_x + bx));
                }
                cur_x += slot_w;
            }
            VisualSlot::Embed {
                spec,
                style_stack,
                interaction,
            } => {
                let img_top = baseline - spec.ascent;
                let img_bottom = baseline + spec.descent;
                fragments.push(Fragment {
                    rect: Rect::from_min_max(
                        Pos2::new(cur_x, img_top),
                        Pos2::new(cur_x + spec.advance, img_bottom),
                    ),
                    content_inset: FragmentInset::default(),
                    source_range: spec.source_range,
                    style_stack,
                    content: FragmentContent::Embed {
                        url: spec.url,
                        kind: spec.kind,
                    },
                    atomic: true,
                    interaction,
                    far: false,
                    is_rtl_row: row_is_rtl,
                });
                cur_x += spec.advance;
            }
            VisualSlot::Pad {
                advance,
                source_pos,
                style_stack,
                interaction,
            } => {
                fragments.push(Fragment {
                    rect: Rect::from_min_max(
                        Pos2::new(cur_x, text_top),
                        Pos2::new(cur_x + advance, text_bottom),
                    ),
                    content_inset: FragmentInset::default(),
                    source_range: (source_pos, source_pos),
                    style_stack,
                    content: FragmentContent::Spacer,
                    atomic: false,
                    interaction,
                    far: false,
                    is_rtl_row: row_is_rtl,
                });
                cur_x += advance;
            }
        }
    }

    // Trailing wrap-break / hard-break spacer sits at the row's visual end edge
    // so cursor affinity at soft-wrap seams stays on this row.
    if let Some(WrapBreakInfo {
        source_range,
        vis_range,
        style_stack: wb_style,
        interaction: wb_interaction,
    }) = wrap_break_info
    {
        let edge_x = if row_is_rtl { row_left } else { cur_x };
        byte_x.push((vis_range.start, edge_x));
        byte_x.push((vis_range.end, edge_x));
        fragments.push(Fragment {
            rect: Rect::from_min_max(Pos2::new(edge_x, text_top), Pos2::new(edge_x, text_bottom)),
            content_inset: FragmentInset::default(),
            source_range,
            style_stack: wb_style,
            content: FragmentContent::Spacer,
            atomic: false,
            interaction: wb_interaction,
            far: false,
            is_rtl_row: row_is_rtl,
        });
    }

    if src_lo > src_hi {
        src_lo = layout.source_range().start();
        src_hi = layout.source_range().start();
    }

    BiDiRowOutput {
        fragments,
        shaped_buffers,
        source_range: (src_lo, src_hi),
        byte_x,
        row_visible_lo,
        row_visible_hi,
    }
}

/// Orders mixed `Text` / `Embed` / `Pad` atoms using UAX #9 `visual_runs` on
/// a row proxy string where embeds and pads act as U+FFFC (`ON`) objects.
#[allow(clippy::too_many_arguments)]
fn order_and_shape_atoms(
    fs: &Arc<Mutex<glyphon::FontSystem>>,
    cache: &Arc<Mutex<GlyphonCache>>,
    segs: &UnicodeSegs,
    layout: &Layout,
    atoms: &[RowAtom],
    _row_dir: Direction,
    row_is_rtl: bool,
    row_height: f32,
    text_top: f32,
    text_bottom: f32,
    ppi: f32,
) -> Vec<VisualSlot> {
    let mut proxy = String::new();
    let mut atom_ranges: Vec<(usize, Range<usize>)> = Vec::with_capacity(atoms.len());
    for (idx, atom) in atoms.iter().enumerate() {
        let start = proxy.len();
        match atom {
            RowAtom::Text(pieces) => {
                for p in pieces {
                    proxy.push_str(&p.text);
                }
            }
            RowAtom::Embed { .. } | RowAtom::Pad { .. } => {
                proxy.push('\u{FFFC}');
            }
        }
        atom_ranges.push((idx, start..proxy.len()));
    }
    if proxy.is_empty() {
        return Vec::new();
    }

    let base_level = if row_is_rtl {
        unicode_bidi::Level::rtl()
    } else {
        unicode_bidi::Level::ltr()
    };
    let bidi = unicode_bidi::BidiInfo::new(&proxy, Some(base_level));
    let Some(para) = bidi.paragraphs.first() else {
        return Vec::new();
    };
    let (levels, runs) = bidi.visual_runs(para, 0..proxy.len());

    let mut slots: Vec<VisualSlot> = Vec::new();
    for run in runs {
        let run_level = levels[run.start];
        let run_is_rtl = run_level.is_rtl();
        let run_dir = if run_is_rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        let overlapping: Vec<(usize, Range<usize>)> = atom_ranges
            .iter()
            .filter_map(|(idx, r)| {
                let s = r.start.max(run.start);
                let e = r.end.min(run.end);
                (s < e).then_some((*idx, s..e))
            })
            .collect();

        let iter: Box<dyn Iterator<Item = (usize, Range<usize>)>> = if run_is_rtl {
            Box::new(overlapping.into_iter().rev())
        } else {
            Box::new(overlapping.into_iter())
        };

        for (atom_idx, sub_range) in iter {
            match &atoms[atom_idx] {
                RowAtom::Embed {
                    spec,
                    style_stack,
                    interaction,
                } => slots.push(VisualSlot::Embed {
                    spec: spec.clone(),
                    style_stack: style_stack.clone(),
                    interaction: *interaction,
                }),
                RowAtom::Pad {
                    advance,
                    source_pos,
                    style_stack,
                    interaction,
                } => slots.push(VisualSlot::Pad {
                    advance: *advance,
                    source_pos: *source_pos,
                    style_stack: style_stack.clone(),
                    interaction: *interaction,
                }),
                RowAtom::Text(pieces) => {
                    let atom_start = atom_ranges[atom_idx].1.start;
                    let local_lo = sub_range.start - atom_start;
                    let local_hi = sub_range.end - atom_start;
                    let sliced = slice_pieces(segs, layout, pieces, local_lo..local_hi);
                    if !sliced.is_empty() {
                        slots.extend(shape_text_pieces(
                            fs,
                            cache,
                            segs,
                            layout,
                            &sliced,
                            run_dir,
                            row_is_rtl,
                            row_height,
                            text_top,
                            text_bottom,
                            ppi,
                            false,
                            false,
                        ));
                    }
                }
            }
        }
    }
    slots
}

/// Slices a `Vec<TextPiece>` to a byte range within their concatenated text.
fn slice_pieces(
    segs: &UnicodeSegs,
    layout: &Layout,
    pieces: &[TextPiece],
    range: Range<usize>,
) -> Vec<TextPiece> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    for p in pieces {
        let p_start = cursor;
        let p_end = cursor + p.text.len();
        cursor = p_end;
        let s = range.start.max(p_start);
        let e = range.end.min(p_end);
        if s >= e {
            continue;
        }
        let rel_lo = s - p_start;
        let rel_hi = e - p_start;
        let text = p.text[rel_lo..rel_hi].to_owned();
        let vis_lo = p.visible.start + rel_lo;
        let vis_hi = p.visible.start + rel_hi;
        let source_range = if p.atomic {
            p.source_range
        } else {
            super::wrap_layout::source_range_for_visible_with_segs(segs, layout, vis_lo, vis_hi)
        };
        out.push(TextPiece {
            visible: vis_lo..vis_hi,
            text,
            format: p.format.clone(),
            source_range,
            style_stack: p.style_stack.clone(),
            interaction: p.interaction,
            atomic: p.atomic,
        });
    }
    out
}

/// One byte in the shaped string mapped back to its owning piece and visible
/// byte offset (`None` for synthetic directional marks and ZWJs).
#[derive(Clone, Copy)]
struct ShapedByteMap {
    piece_idx: usize,
    vis_byte: usize,
}

fn formats_break_arabic_run(a: &Format, b: &Format) -> bool {
    a.family != b.family || a.bold != b.bold || a.italic != b.italic
}

/// Returns `true` when two adjacent non-whitespace pieces differ in font
/// family, weight, or style (which triggers `cosmic-text` 0.19's whole-word
/// reverse bug on RTL runs).
fn has_incompatible_format_split(pieces: &[TextPiece]) -> bool {
    pieces.windows(2).any(|w| {
        formats_break_arabic_run(&w[0].format, &w[1].format)
            && !w[0].text.chars().all(char::is_whitespace)
            && !w[1].text.chars().all(char::is_whitespace)
    })
}

/// Shapes a sequence of contiguous `TextPiece`s into one or more
/// `glyphon::Buffer`s via `set_rich_text`, returning exact visual fragments
/// and cluster geometry in visual left-to-right order.
///
/// In `cosmic-text` 0.19, `ShapeWord::build` appends incompatible font/weight/
/// style runs in logical order and then reverses the entire word for RTL
/// lines, swapping halves of words like `**كت**اب`. Splitting incompatible
/// runs within an RTL stretch (while keeping ZWJ joining context across Arabic
/// letters) avoids that reversal and keeps cursive forms connected.
#[allow(clippy::too_many_arguments)]
fn shape_text_pieces(
    fs: &Arc<Mutex<glyphon::FontSystem>>,
    cache: &Arc<Mutex<GlyphonCache>>,
    segs: &UnicodeSegs,
    layout: &Layout,
    pieces: &[TextPiece],
    forced_dir: Direction,
    row_is_rtl: bool,
    row_height: f32,
    text_top: f32,
    text_bottom: f32,
    ppi: f32,
    extra_leading_zwj: bool,
    extra_trailing_zwj: bool,
) -> Vec<VisualSlot> {
    if forced_dir.is_rtl() && has_incompatible_format_split(pieces) {
        // Group consecutive pieces sharing compatible font/weight/style.
        let mut groups: Vec<Range<usize>> = Vec::new();
        let mut g_start = 0usize;
        for i in 1..pieces.len() {
            let incompatible = formats_break_arabic_run(&pieces[g_start].format, &pieces[i].format)
                && !pieces[i - 1].text.chars().all(char::is_whitespace)
                && !pieces[i].text.chars().all(char::is_whitespace);
            if incompatible {
                groups.push(g_start..i);
                g_start = i;
            }
        }
        groups.push(g_start..pieces.len());
        if groups.len() > 1 {
            let mut out = Vec::with_capacity(groups.len());
            // Reverse group order so visual left-to-right matches RTL reading order.
            for (g_idx, range) in groups.iter().enumerate().rev() {
                let prev_joins = g_idx > 0
                    && pieces[groups[g_idx - 1].end - 1]
                        .text
                        .chars()
                        .last()
                        .is_some_and(is_arabic_left_joining_char)
                    && pieces[range.start]
                        .text
                        .chars()
                        .next()
                        .is_some_and(is_arabic_joining_char);
                let next_joins = g_idx + 1 < groups.len()
                    && pieces[range.end - 1]
                        .text
                        .chars()
                        .last()
                        .is_some_and(is_arabic_left_joining_char)
                    && pieces[groups[g_idx + 1].start]
                        .text
                        .chars()
                        .next()
                        .is_some_and(is_arabic_joining_char);
                out.extend(shape_text_pieces(
                    fs,
                    cache,
                    segs,
                    layout,
                    &pieces[range.clone()],
                    forced_dir,
                    row_is_rtl,
                    row_height,
                    text_top,
                    text_bottom,
                    ppi,
                    prev_joins,
                    next_joins,
                ));
            }
            return out;
        }
    }
    let mut raw_text = String::new();
    for p in pieces {
        raw_text.push_str(&p.text);
    }
    let no_tracking = disables_letter_spacing(&raw_text);
    let base_tracking = if no_tracking {
        0.0
    } else {
        crate::style::tracking(row_height)
    };

    // Check whether cosmic-text's automatic UAX #9 paragraph level matches
    // `forced_dir`. When it doesn't (e.g. `dir: rtl` on an English-starting
    // paragraph, or a wrapped continuation line), prepend an invisible mark
    // so `ShapeLine::rtl` and `bidi.paragraphs[0].level` match `forced_dir`.
    let natural_dir = match unicode_bidi::get_base_direction(raw_text.as_str()) {
        unicode_bidi::Direction::Rtl => Direction::Rtl,
        unicode_bidi::Direction::Ltr => Direction::Ltr,
        unicode_bidi::Direction::Mixed => Direction::Ltr,
    };
    let dir_mark: Option<char> = if natural_dir != forced_dir {
        Some(if forced_dir.is_rtl() {
            '\u{200F}' // RLM
        } else {
            '\u{200E}' // LRM
        })
    } else {
        None
    };

    // Build the final rich-text spans and a per-byte map back to `(piece_idx, vis_byte)`.
    // When weight/style/family changes in the middle of an Arabic word (e.g. `**كت**اب`),
    // insert a synthetic ZWJ on both sides of the boundary so harfrust keeps the
    // joining forms connected.
    let mut shaped_text = String::with_capacity(raw_text.len() + 16);
    let mut byte_map: Vec<Option<ShapedByteMap>> = Vec::with_capacity(raw_text.len() + 16);
    // `(shaped_range, format)`
    let mut rich_spans: Vec<(Range<usize>, Format)> = Vec::with_capacity(pieces.len() + 2);

    if let Some(mark) = dir_mark {
        let start = shaped_text.len();
        shaped_text.push(mark);
        byte_map.resize(shaped_text.len(), None);
        let fmt = pieces[0].format.clone();
        rich_spans.push((start..shaped_text.len(), fmt));
    }

    for (idx, p) in pieces.iter().enumerate() {
        let need_leading_zwj = (idx == 0 && extra_leading_zwj)
            || (idx > 0
                && formats_break_arabic_run(&pieces[idx - 1].format, &p.format)
                && pieces[idx - 1]
                    .text
                    .chars()
                    .last()
                    .is_some_and(is_arabic_left_joining_char)
                && p.text.chars().next().is_some_and(is_arabic_joining_char));
        let need_trailing_zwj = (idx + 1 == pieces.len() && extra_trailing_zwj)
            || (idx + 1 < pieces.len()
                && formats_break_arabic_run(&p.format, &pieces[idx + 1].format)
                && p.text
                    .chars()
                    .last()
                    .is_some_and(is_arabic_left_joining_char)
                && pieces[idx + 1]
                    .text
                    .chars()
                    .next()
                    .is_some_and(is_arabic_joining_char));

        let span_start = shaped_text.len();
        if need_leading_zwj {
            shaped_text.push('\u{200D}');
            byte_map.resize(shaped_text.len(), None);
        }
        for (rel, ch) in p.text.char_indices() {
            let entry = ShapedByteMap {
                piece_idx: idx,
                vis_byte: p.visible.start + rel,
            };
            shaped_text.push(ch);
            for _ in 0..ch.len_utf8() {
                byte_map.push(Some(entry));
            }
        }
        if need_trailing_zwj {
            shaped_text.push('\u{200D}');
            byte_map.resize(shaped_text.len(), None);
        }
        rich_spans.push((span_start..shaped_text.len(), p.format.clone()));
    }

    let line_metric = row_height * ppi;
    let align = if forced_dir.is_rtl() {
        glyphon::cosmic_text::Align::Right
    } else {
        glyphon::cosmic_text::Align::Left
    };

    // Build cache key encoding every span, metric, direction, and tracking flag.
    let cache_spans: Vec<GlyphonCacheSpan> = rich_spans
        .iter()
        .map(|(r, fmt)| GlyphonCacheSpan {
            text: shaped_text[r.clone()].to_owned(),
            family: fmt.family.glyphon_cache_family(),
            bold: fmt.bold,
            italic: fmt.italic,
            color: Some(fmt.color.to_array()),
        })
        .collect();
    let dir_tag = if forced_dir.is_rtl() { 0x4u32 } else { 0x8u32 };
    let key = GlyphonCacheKey {
        spans: cache_spans,
        font_size_bits: (row_height * ppi).to_bits() ^ if no_tracking { 0x1 } else { 0x0 },
        line_height_bits: line_metric.to_bits() ^ dir_tag,
        // Use a dedicated marker so whole-row BiDi buffers never collide with
        // single-chunk `Wrap::None` buffers (`^ 1`) or `Wrap::WordOrGlyph` buffers.
        width_bits: f32::MAX.to_bits() ^ dir_tag ^ 0x10,
    };

    let buffer = {
        let fs = Arc::clone(fs);
        let shaped_text_owned = shaped_text.clone();
        let rich_spans_owned = rich_spans.clone();
        cache.lock().unwrap().get_or_shape(key, move || {
            let mut guard = fs.lock().unwrap();
            let mut b =
                glyphon::Buffer::new(&mut guard, glyphon::Metrics::new(line_metric, line_metric));
            b.set_size(None, None);
            b.set_wrap(glyphon::Wrap::None);
            b.set_tab_width(4);

            let default_owned = format_to_attrs(&rich_spans_owned[0].1);
            let default_attrs = default_owned
                .as_attrs()
                .metrics(glyphon::Metrics::new(line_metric, line_metric));

            let owned_attrs: Vec<(Range<usize>, glyphon::AttrsOwned, f32)> = rich_spans_owned
                .iter()
                .map(|(r, fmt)| {
                    let span_font = if fmt.family == FontFamily::Mono {
                        row_height * MONO_SCALE
                    } else {
                        row_height
                    };
                    (r.clone(), format_to_attrs(fmt), span_font * ppi)
                })
                .collect();

            let mut spans: Vec<(&str, glyphon::Attrs<'_>)> = Vec::new();
            for (r, attrs_owned, span_font_px) in &owned_attrs {
                let text_slice = &shaped_text_owned[r.clone()];
                let base_a = attrs_owned
                    .as_attrs()
                    .metrics(glyphon::Metrics::new(*span_font_px, line_metric));
                if base_tracking == 0.0
                    || matches!(attrs_owned.family_owned, glyphon::FamilyOwned::Monospace)
                {
                    spans.push((text_slice, base_a));
                } else {
                    let tracked = base_a.clone().letter_spacing(base_tracking);
                    for (sub, track) in tracked_spans(text_slice) {
                        spans.push((
                            sub,
                            if track {
                                tracked.clone()
                            } else {
                                base_a.clone()
                            },
                        ));
                    }
                }
            }

            b.set_rich_text(
                spans,
                &default_attrs,
                glyphon::Shaping::Advanced,
                Some(align),
            );
            b.shape_until_scroll(&mut guard, false);
            b
        })
    };

    // Extract visual glyphs, skipping synthetic direction marks and ZWJs.
    #[derive(Clone)]
    struct MappedGlyph {
        piece_idx: usize,
        vis_lo: usize,
        vis_hi: usize,
        x: f32,
        w: f32,
        is_rtl: bool,
    }

    let (min_x_px, max_x_px, mapped_glyphs) = {
        let guard = buffer.read().unwrap();
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut out: Vec<MappedGlyph> = Vec::new();

        for run in guard.layout_runs() {
            for g in run.glyphs.iter() {
                let l = g.x;
                let r = g.x + g.w;
                if l < min_x {
                    min_x = l;
                }
                if r > max_x {
                    max_x = r;
                }
                let gs = g.start.min(byte_map.len());
                let ge = g.end.min(byte_map.len());
                let mut found: Option<(usize, usize, usize)> = None;
                for entry in byte_map[gs..ge].iter().flatten() {
                    match &mut found {
                        None => found = Some((entry.piece_idx, entry.vis_byte, entry.vis_byte)),
                        Some((pidx, lo, hi)) if *pidx == entry.piece_idx => {
                            *lo = (*lo).min(entry.vis_byte);
                            *hi = (*hi).max(entry.vis_byte);
                        }
                        Some(_) => {}
                    }
                }
                let Some((piece_idx, vis_lo, vis_last)) = found else {
                    continue;
                };
                let vis_hi = shaped_vis_end(pieces, piece_idx, vis_last);
                out.push(MappedGlyph {
                    piece_idx,
                    vis_lo,
                    vis_hi,
                    x: g.x,
                    w: g.w,
                    is_rtl: g.level.is_rtl(),
                });
            }
        }
        (min_x, max_x, out)
    };

    if !min_x_px.is_finite() {
        return vec![VisualSlot::ShapedText {
            buffer,
            width: 0.0,
            min_x_px: 0.0,
            fragments: Vec::new(),
            byte_x: Vec::new(),
        }];
    }

    let slot_w = ((max_x_px - min_x_px) / ppi).max(0.0);
    let mut byte_x: Vec<(u32, f32)> = Vec::new();
    let mut fragments: Vec<Fragment> = Vec::new();

    // Group contiguous visual glyphs sharing `(piece_idx, is_rtl)` into one
    // visual `Fragment`. Glyphs are already in visual left-to-right order.
    let mut g_idx = 0usize;
    while g_idx < mapped_glyphs.len() {
        let first = &mapped_glyphs[g_idx];
        let pidx = first.piece_idx;
        let is_rtl = first.is_rtl;
        let mut g_end = g_idx + 1;
        while g_end < mapped_glyphs.len()
            && mapped_glyphs[g_end].piece_idx == pidx
            && mapped_glyphs[g_end].is_rtl == is_rtl
        {
            g_end += 1;
        }
        let group = &mapped_glyphs[g_idx..g_end];
        let frag_left = group
            .iter()
            .map(|g| (g.x - min_x_px) / ppi)
            .fold(f32::INFINITY, f32::min)
            .max(0.0);
        let frag_right = group
            .iter()
            .map(|g| (g.x + g.w - min_x_px) / ppi)
            .fold(frag_left, f32::max);
        let piece = &pieces[pidx];

        let min_vis = group.iter().map(|g| g.vis_lo).min().unwrap();
        let max_vis = group.iter().map(|g| g.vis_hi).max().unwrap();
        let source_range = if piece.atomic {
            piece.source_range
        } else {
            super::wrap_layout::source_range_for_visible_with_segs(segs, layout, min_vis, max_vis)
        };

        let mut clusters: Vec<BiDiCluster> = Vec::new();
        if !piece.atomic {
            for g in group {
                let gx = ((g.x - min_x_px) / ppi - frag_left).max(0.0);
                let gw = (g.w / ppi).max(0.0);
                let gr = super::wrap_layout::source_range_for_visible_with_segs(
                    segs, layout, g.vis_lo, g.vis_hi,
                );
                let count = gr.end().0.saturating_sub(gr.start().0);
                if count == 0 {
                    continue;
                }
                if g.is_rtl {
                    byte_x.push((g.vis_lo as u32, frag_left + gx + gw));
                    byte_x.push((g.vis_hi as u32, frag_left + gx));
                } else {
                    byte_x.push((g.vis_lo as u32, frag_left + gx));
                    byte_x.push((g.vis_hi as u32, frag_left + gx + gw));
                }
                if count == 1 {
                    if let Some(existing) = clusters.iter_mut().find(|c| c.offset == gr.start()) {
                        let right = (existing.x + existing.w).max(gx + gw);
                        existing.x = existing.x.min(gx);
                        existing.w = right - existing.x;
                    } else {
                        clusters.push(BiDiCluster {
                            offset: gr.start(),
                            x: gx,
                            w: gw,
                            is_rtl: g.is_rtl,
                        });
                    }
                } else {
                    // Ligatures such as Arabic lam-alef (`لا`): split the glyph
                    // advance evenly across graphemes in visual order.
                    let sub_w = gw / count as f32;
                    for k in 0..count {
                        let sub_x = if g.is_rtl {
                            gx + (count - 1 - k) as f32 * sub_w
                        } else {
                            gx + k as f32 * sub_w
                        };
                        let offset = gr.start() + k;
                        if let Some(existing) = clusters.iter_mut().find(|c| c.offset == offset) {
                            let right = (existing.x + existing.w).max(sub_x + sub_w);
                            existing.x = existing.x.min(sub_x);
                            existing.w = right - existing.x;
                        } else {
                            clusters.push(BiDiCluster {
                                offset,
                                x: sub_x,
                                w: sub_w,
                                is_rtl: g.is_rtl,
                            });
                        }
                    }
                }
            }
            clusters.sort_by(|a, b| a.x.total_cmp(&b.x));
        } else if is_rtl {
            byte_x.push((min_vis as u32, frag_right));
            byte_x.push((max_vis as u32, frag_left));
        } else {
            byte_x.push((min_vis as u32, frag_left));
            byte_x.push((max_vis as u32, frag_right));
        }

        let frag_text = layout
            .visible_slice(min_vis..max_vis)
            .unwrap_or("")
            .to_owned();

        fragments.push(Fragment {
            rect: Rect::from_min_max(
                Pos2::new(frag_left, text_top),
                Pos2::new(frag_right, text_bottom),
            ),
            content_inset: FragmentInset::default(),
            source_range,
            style_stack: piece.style_stack.clone(),
            content: FragmentContent::BiDiRun {
                is_rtl,
                text: frag_text,
                clusters,
            },
            atomic: piece.atomic,
            interaction: piece.interaction,
            far: false,
            is_rtl_row: row_is_rtl,
        });

        g_idx = g_end;
    }

    vec![VisualSlot::ShapedText {
        buffer,
        width: slot_w,
        min_x_px,
        fragments,
        byte_x,
    }]
}

/// Given the start visible byte of the last codepoint in a glyph cluster,
/// returns the exclusive end visible byte within `pieces[piece_idx]`.
fn shaped_vis_end(pieces: &[TextPiece], piece_idx: usize, vis_last: usize) -> usize {
    let p = &pieces[piece_idx];
    let rel = vis_last.saturating_sub(p.visible.start);
    let len = p.text[rel..].chars().next().map_or(0, char::len_utf8);
    (p.visible.start + rel + len).min(p.visible.end)
}

/// Finds the next caret offset when pressing `ArrowLeft` (`move_left = true`)
/// or `ArrowRight` (`move_left = false`) on an RTL or mixed BiDi row.
///
/// Returns `None` when the caret is on a pure-LTR row so callers keep the
/// standard logical character step. Inside a BiDi row every step moves strictly
/// left or right by visual x so the caret can never trap or loop at a BiDi
/// boundary; stepping off the visual edge crosses to the adjacent line.
pub(crate) fn visual_horizontal_step(
    fragments: &[Fragment],
    offset: Grapheme,
    last: Grapheme,
    move_left: bool,
) -> Option<Grapheme> {
    let frag_idx = fragments.iter().enumerate().rev().find_map(|(i, f)| {
        let (s, e) = f.source_range;
        (s <= offset && offset <= e).then_some(i)
    })?;
    let cur_frag = &fragments[frag_idx];
    let cur_mid_y = cur_frag.rect.center().y;

    // Collect every non-far fragment sharing this visual row.
    let row_frags: Vec<&Fragment> = fragments
        .iter()
        .filter(|f| !f.far && f.rect.y_range().contains(cur_mid_y))
        .collect();
    if row_frags.is_empty() {
        return None;
    }

    let is_bidi_row = row_frags
        .iter()
        .any(|f| f.is_rtl_row || matches!(f.content, FragmentContent::BiDiRun { .. }));
    if !is_bidi_row {
        return None;
    }

    let row_is_rtl = row_frags.iter().any(|f| f.is_rtl_row);
    let row_start = row_frags
        .iter()
        .map(|f| f.source_range.start())
        .min()
        .unwrap_or(offset);
    let row_end = row_frags
        .iter()
        .filter(|f| f.rect.width() > 0.0 || !matches!(f.content, FragmentContent::Spacer))
        .map(|f| f.source_range.end())
        .max()
        .unwrap_or(offset);

    let view = super::wrap_layout::Fragments(fragments);
    let cur_x = view.fragment_x(cur_frag, offset);

    // Gather every valid caret stop `(offset, x)` on the row.
    let mut stops: Vec<(Grapheme, f32)> = Vec::new();
    for f in &row_frags {
        match &f.content {
            FragmentContent::BiDiRun { clusters, .. } if !clusters.is_empty() => {
                for c in clusters {
                    let start_x = if c.is_rtl {
                        f.rect.left() + c.x + c.w
                    } else {
                        f.rect.left() + c.x
                    };
                    stops.push((c.offset, start_x));
                    let end_x = if c.is_rtl {
                        f.rect.left() + c.x
                    } else {
                        f.rect.left() + c.x + c.w
                    };
                    stops.push((c.offset + 1, end_x));
                }
            }
            FragmentContent::Glyphs {
                cluster_advances, ..
            } if !f.atomic && !cluster_advances.is_empty() => {
                let mut x = f.rect.left() + f.content_inset.left;
                stops.push((f.source_range.start(), x));
                for (i, adv) in cluster_advances.iter().enumerate() {
                    x += adv;
                    stops.push((f.source_range.start() + i + 1, x));
                }
            }
            _ => {
                let s = f.source_range.start();
                let e = f.source_range.end();
                stops.push((s, view.fragment_x(f, s)));
                if e != s {
                    stops.push((e, view.fragment_x(f, e)));
                }
            }
        }
    }

    const EPS: f32 = 0.05;
    let candidate = if move_left {
        stops
            .into_iter()
            .filter(|(off, x)| *off != offset && *x < cur_x - EPS)
            .max_by(|(oa, xa), (ob, xb)| xa.total_cmp(xb).then_with(|| ob.cmp(oa)))
    } else {
        stops
            .into_iter()
            .filter(|(off, x)| *off != offset && *x > cur_x + EPS)
            .min_by(|(oa, xa), (ob, xb)| xa.total_cmp(xb).then_with(|| oa.cmp(ob)))
    };

    if let Some((next, _)) = candidate {
        return Some(next.min(last));
    }

    // At the visual edge of the row: cross cleanly to the adjacent line.
    let step_forward = if row_is_rtl { move_left } else { !move_left };
    if step_forward {
        Some((row_end + 1).min(last))
    } else {
        Some(Grapheme(row_start.0.saturating_sub(1)))
    }
}
