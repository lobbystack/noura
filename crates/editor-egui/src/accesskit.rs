//! The note in the accessibility tree: one multi-line text node whose value
//! is the note's text, with text runs a screen reader reads and the caret
//! and selection it announces.
//!
//! Modelled on egui's `text_selection::accesskit_text` (one text run per
//! visual row, at most 255 characters each, with character lengths,
//! positions, widths and word starts), which this can't call: it reads an
//! egui `Galley`, and the editor lays its text out with glyphon. Rows come
//! from the fragments the frame painted. Lines the frame didn't lay out
//! still get runs, with their text but no geometry, so the runs always
//! spell out the whole note and selections anywhere in it resolve.

use crate::words::word;
use egui::accesskit::{self, Role};
use egui::{Id, Sense, Ui, UiBuilder};

use crate::MdRender;
use crate::widget::utils::wrap_layout::FragmentContent;
use editor_core::offset_types::{Grapheme, RangeExt as _};

/// AccessKit's word starts are `u8` indices, so a run holds at most this
/// many characters when it reports them.
const MAX_CHARS_PER_RUN: usize = 255;

/// Where one grapheme drew: its x span and its row.
#[derive(Clone, Copy)]
struct Placed {
    x: f32,
    width: f32,
    top: f32,
    bottom: f32,
    is_rtl: bool,
}

/// One text run: a stretch of the note's text.
struct Run {
    /// Byte range in the note.
    bytes: std::ops::Range<usize>,
    /// The byte offset where each character starts, relative to the run.
    char_starts: Vec<usize>,
    /// Each character's x and width in screen coordinates, when the frame
    /// drew the run.
    geometry: Option<Vec<(f32, f32)>>,
    /// The row it drew on.
    rows: Option<(f32, f32)>,
    /// Whether the previous run continues the same visual row.
    continues_row: bool,
    /// Writing direction reported to AccessKit for this run.
    direction: accesskit::TextDirection,
}

/// A text run as AccessKit gets it, worked out once per text and layout.
pub(crate) struct RunNode {
    run: Run,
    character_lengths: Vec<u8>,
    word_starts: Option<Vec<u8>>,
    /// The run's bounds, and each character's position in it and width,
    /// when the frame drew it.
    geometry: Option<(accesskit::Rect, Vec<f32>, Vec<f32>)>,
    previous_on_line: bool,
    next_on_line: bool,
}

/// The runs worked out for a text version and the fragments a frame drew,
/// so frames that change neither, such as a caret's blink, don't work
/// them out again.
#[derive(Default)]
pub(crate) struct RunCache(pub(crate) std::cell::RefCell<Option<(u64, std::sync::Arc<[RunNode]>)>>);

impl MdRender {
    /// Reports the note to AccessKit as the node `id`: a multi-line text
    /// input called `label` whose value is the note's text, with text runs
    /// as children and the selection. Does nothing while AccessKit is off.
    pub(crate) fn update_accesskit(&self, ui: &mut Ui, id: Id, label: &str) {
        let text = self.buffer.current.text();
        let label = word(ui.ctx(), label);
        let reported = ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(Role::MultilineTextInput);
            node.set_label(label);
            node.set_value(text);
            if self.readonly {
                node.set_read_only();
            }
        });
        if reported.is_none() {
            return;
        }

        let runs = self.accesskit_run_nodes();
        if runs.is_empty() {
            return;
        }
        for (index, run) in runs.iter().enumerate() {
            let run_id = id.with(("text-run", index));
            let builder = UiBuilder::new()
                .scope_id(run_id)
                .accessibility_parent(id)
                .accessibility_role(Role::TextRun)
                .sense(Sense::empty());
            let _run_ui = ui.new_child(builder);
            ui.ctx().accesskit_node_builder(run_id, |node| {
                fill_run(node, run, text, index, id);
            });
        }

        let position = |offset: Grapheme| {
            let byte = self.buffer.current.segs.offset_to_byte(offset).0;
            let index = runs
                .iter()
                .position(|node| node.run.bytes.start <= byte && byte < node.run.bytes.end)
                .unwrap_or(runs.len().saturating_sub(1));
            let run = &runs[index].run;
            let into = byte.saturating_sub(run.bytes.start);
            let character_index = match run.char_starts.binary_search(&into) {
                Ok(index) => index,
                Err(index) => index,
            };
            accesskit::TextPosition {
                node: id.with(("text-run", index)).accesskit_id(),
                character_index,
            }
        };
        let (anchor, focus) = self.buffer.current.selection;
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_text_selection(accesskit::TextSelection {
                anchor: position(anchor),
                focus: position(focus),
            });
        });
    }

    /// The runs for this frame: the ones worked out before when neither
    /// the text nor what the frame drew changed since.
    fn accesskit_run_nodes(&self) -> std::sync::Arc<[RunNode]> {
        let key = self.accesskit_key();
        if let Some((cached, nodes)) = &*self.accesskit_runs.0.borrow()
            && *cached == key
        {
            return std::sync::Arc::clone(nodes);
        }
        let text = self.buffer.current.text();
        let runs = self.accesskit_runs();
        let continues: Vec<bool> = runs.iter().map(|run| run.continues_row).collect();
        let nodes: std::sync::Arc<[RunNode]> = runs
            .into_iter()
            .enumerate()
            .map(|(index, run)| {
                let next_on_line = continues.get(index + 1).copied().unwrap_or(false);
                run_node(run, text, index, next_on_line)
            })
            .collect();
        *self.accesskit_runs.0.borrow_mut() = Some((key, std::sync::Arc::clone(&nodes)));
        nodes
    }

    /// What the runs depend on: the text's version and where the frame
    /// drew each fragment, with its characters' advances.
    fn accesskit_key(&self) -> u64 {
        use std::hash::{Hash as _, Hasher as _};
        let mut state = std::collections::hash_map::DefaultHasher::new();
        self.text_seq.hash(&mut state);
        self.bounds_seq.hash(&mut state);
        for fragment in &self.fragments {
            fragment.source_range.hash(&mut state);
            for value in [
                fragment.rect.min.x,
                fragment.rect.min.y,
                fragment.rect.max.x,
                fragment.rect.max.y,
                fragment.content_inset.left,
            ] {
                value.to_bits().hash(&mut state);
            }
            fragment.atomic.hash(&mut state);
            fragment.is_rtl_row.hash(&mut state);
            match &fragment.content {
                FragmentContent::Glyphs {
                    cluster_advances, ..
                } => {
                    for advance in cluster_advances {
                        advance.to_bits().hash(&mut state);
                    }
                }
                FragmentContent::BiDiRun {
                    is_rtl, clusters, ..
                } => {
                    is_rtl.hash(&mut state);
                    for c in clusters {
                        c.offset.hash(&mut state);
                        c.x.to_bits().hash(&mut state);
                        c.w.to_bits().hash(&mut state);
                        c.is_rtl.hash(&mut state);
                    }
                }
                _ => {}
            }
        }
        state.finish()
    }

    /// Where each grapheme the frame drew sits, by grapheme offset.
    fn placed_graphemes(&self) -> std::collections::HashMap<usize, Placed> {
        let mut placed = std::collections::HashMap::new();
        for fragment in &self.fragments {
            let (start, end) = (fragment.source_range.start(), fragment.source_range.end());
            if start == end {
                continue;
            }
            let (top, bottom) = (fragment.rect.top(), fragment.rect.bottom());
            match &fragment.content {
                FragmentContent::Glyphs {
                    cluster_advances, ..
                } if !fragment.atomic && cluster_advances.len() == end.0 - start.0 => {
                    let mut x = fragment.rect.left() + fragment.content_inset.left;
                    for (offset, advance) in (start.0..end.0).zip(cluster_advances) {
                        placed.insert(
                            offset,
                            Placed {
                                x,
                                width: *advance,
                                top,
                                bottom,
                                is_rtl: false,
                            },
                        );
                        x += advance;
                    }
                }
                FragmentContent::BiDiRun { clusters, .. }
                    if !fragment.atomic && !clusters.is_empty() =>
                {
                    for c in clusters {
                        placed.insert(
                            c.offset.0,
                            Placed {
                                x: fragment.rect.left() + c.x,
                                width: c.w,
                                top,
                                bottom,
                                is_rtl: c.is_rtl,
                            },
                        );
                    }
                }
                _ => {
                    // An atom such as an image or a footnote mark: its
                    // first grapheme spans it.
                    for offset in start.0..end.0 {
                        let first = offset == start.0;
                        placed.entry(offset).or_insert(Placed {
                            x: if first {
                                fragment.rect.left()
                            } else {
                                fragment.rect.right()
                            },
                            width: if first { fragment.rect.width() } else { 0.0 },
                            top,
                            bottom,
                            is_rtl: fragment.is_rtl_row,
                        });
                    }
                }
            }
        }
        placed
    }

    /// The characters of the graphemes in `range`: each one's grapheme
    /// and starting byte in the note. A grapheme is one character, unless
    /// it is too long to report as one, when each of its scalars is.
    fn accesskit_characters(&self, range: (Grapheme, Grapheme)) -> Vec<(usize, usize)> {
        let segs = &self.buffer.current.segs;
        let text = self.buffer.current.text();
        let mut out = Vec::with_capacity(range.1.0.saturating_sub(range.0.0));
        for offset in range.0.0..range.1.0 {
            let start = segs.offset_to_byte(Grapheme(offset)).0;
            let end = segs.offset_to_byte(Grapheme(offset + 1)).0;
            if end - start <= usize::from(u8::MAX) {
                out.push((offset, start));
            } else {
                out.extend(
                    text[start..end]
                        .char_indices()
                        .map(|(at, _)| (offset, start + at)),
                );
            }
        }
        out
    }

    /// A run of text the frame didn't draw.
    fn undrawn_run(&self, range: (Grapheme, Grapheme)) -> Run {
        let segs = &self.buffer.current.segs;
        let base = segs.offset_to_byte(range.0).0;
        Run {
            bytes: base..segs.offset_to_byte(range.1).0,
            char_starts: self
                .accesskit_characters(range)
                .into_iter()
                .map(|(_, start)| start - base)
                .collect(),
            geometry: None,
            rows: None,
            continues_row: false,
            direction: accesskit::TextDirection::LeftToRight,
        }
    }

    /// The note's text as runs: one per drawn row of each line the frame
    /// laid out, at most [`MAX_CHARS_PER_RUN`] characters each, and one per
    /// stretch of lines it didn't.
    fn accesskit_runs(&self) -> Vec<Run> {
        use editor_core::bounds::RangesExt as _;

        let lines = &self.bounds.source_lines;
        let last = self.buffer.current.segs.last_cursor_position();
        let placed = self.placed_graphemes();
        let mut drawn = vec![false; lines.len()];
        for fragment in &self.fragments {
            let (first, end) = lines.find_containing(fragment.source_range.start(), true, true);
            if first < end {
                drawn[first] = true;
            }
        }

        let mut runs: Vec<Run> = Vec::new();
        let mut undrawn_from: Option<Grapheme> = None;
        for (index, line) in lines.iter().enumerate() {
            // The line and the line break after it.
            let next = lines.get(index + 1).map_or(last, |next| next.0);
            if !drawn[index] {
                undrawn_from.get_or_insert(line.0);
                continue;
            }
            if let Some(from) = undrawn_from.take() {
                runs.push(self.undrawn_run((from, line.0)));
            }
            self.push_line_runs(&mut runs, (line.0, next), &placed);
        }
        if let Some(from) = undrawn_from {
            runs.push(self.undrawn_run((from, last)));
        }
        if runs.is_empty() {
            // An empty note still has a place for the caret.
            runs.push(self.undrawn_run((Grapheme(0), Grapheme(0))));
        }
        runs
    }

    /// Runs for one drawn line and its line break, split where its drawn
    /// graphemes change rows. A grapheme that drew nothing, such as hidden
    /// syntax, sits where the next drawn one starts, or after the last.
    fn push_line_runs(
        &self,
        runs: &mut Vec<Run>,
        range: (Grapheme, Grapheme),
        placed: &std::collections::HashMap<usize, Placed>,
    ) {
        let segs = &self.buffer.current.segs;
        // The frame sorted its fragments by source range.
        let line_start = self.fragments.get(
            self.fragments
                .partition_point(|fragment| fragment.source_range.start() < range.0),
        );
        let line_dir = if line_start.is_some_and(|f| f.is_rtl_row) {
            accesskit::TextDirection::RightToLeft
        } else {
            accesskit::TextDirection::LeftToRight
        };
        let mut run = Run {
            bytes: segs.offset_to_byte(range.0).0..segs.offset_to_byte(range.0).0,
            char_starts: Vec::new(),
            geometry: Some(Vec::new()),
            rows: line_start.map(|fragment| (fragment.rect.top(), fragment.rect.bottom())),
            continues_row: false,
            direction: line_dir,
        };
        let mut row_top: Option<f32> = None;
        let mut end_x = line_start.map_or(0.0, |fragment| {
            if fragment.is_rtl_row {
                fragment.rect.right()
            } else {
                fragment.rect.left()
            }
        });
        // Characters that drew nothing yet, waiting for a position.
        let mut pending: Vec<usize> = Vec::new();

        fn push(run: &mut Run, start: usize, x: f32, width: f32) {
            run.char_starts.push(start - run.bytes.start);
            if let Some(geometry) = &mut run.geometry {
                geometry.push((x, width));
            }
        }
        fn split(
            runs: &mut Vec<Run>,
            run: &mut Run,
            at: usize,
            same_row: bool,
            direction: accesskit::TextDirection,
        ) {
            let next = Run {
                bytes: at..at,
                char_starts: Vec::new(),
                geometry: Some(Vec::new()),
                rows: None,
                continues_row: same_row,
                direction,
            };
            let mut done = std::mem::replace(run, next);
            done.bytes.end = at;
            if !done.char_starts.is_empty() {
                runs.push(done);
            }
        }

        for (grapheme, start) in self.accesskit_characters(range) {
            let Some(place) = placed.get(&grapheme).copied() else {
                if run.char_starts.len() + pending.len() >= MAX_CHARS_PER_RUN {
                    for pending_start in pending.drain(..) {
                        push(&mut run, pending_start, end_x, 0.0);
                    }
                    split(runs, &mut run, start, true, line_dir);
                }
                pending.push(start);
                continue;
            };
            let first = pending.first().copied().unwrap_or(start);
            let new_row = row_top.is_some_and(|top| (top - place.top).abs() > 0.5);
            if new_row || run.char_starts.len() + pending.len() >= MAX_CHARS_PER_RUN {
                split(runs, &mut run, first, !new_row, line_dir);
            }
            for pending_start in pending.drain(..) {
                let pending_x = if place.is_rtl {
                    place.x + place.width
                } else {
                    place.x
                };
                push(&mut run, pending_start, pending_x, 0.0);
            }
            push(&mut run, start, place.x, place.width);
            row_top = Some(place.top);
            run.rows = Some(run.rows.map_or((place.top, place.bottom), |(top, bottom)| {
                (top.min(place.top), bottom.max(place.bottom))
            }));
            end_x = if place.is_rtl {
                place.x
            } else {
                place.x + place.width
            };
        }
        for pending_start in pending.drain(..) {
            push(&mut run, pending_start, end_x, 0.0);
        }
        run.bytes.end = segs.offset_to_byte(range.1).0;
        if !run.char_starts.is_empty() {
            runs.push(run);
        }
    }
}

/// Works out what AccessKit gets for `run`, the `index`th, which the next
/// run continues on its row when `next_on_line`.
fn run_node(run: Run, text: &str, index: usize, next_on_line: bool) -> RunNode {
    let value = &text[run.bytes.clone()];
    let character_lengths: Vec<u8> = run
        .char_starts
        .iter()
        .zip(run.char_starts.iter().skip(1).chain([&value.len()]))
        .map(|(start, end)| (end - start) as u8)
        .collect();

    let word_starts = (run.char_starts.len() <= MAX_CHARS_PER_RUN).then(|| {
        let mut word_starts = Vec::new();
        let mut previous_word = false;
        for (character, start) in run.char_starts.iter().enumerate() {
            let word = value[*start..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
            if word && !previous_word && character > 0 {
                word_starts.push(character as u8);
            }
            previous_word = word;
        }
        word_starts
    });

    let geometry = match (&run.geometry, run.rows) {
        (Some(geometry), Some((top, bottom))) => {
            // Use min x across all characters (not `first`) so RTL runs whose
            // first logical character sits on the right report non-negative
            // relative character positions.
            let min_x = geometry
                .iter()
                .map(|(x, _)| *x)
                .fold(f32::INFINITY, f32::min);
            let x0 = if min_x.is_finite() { min_x } else { 0.0 };
            let x1 = geometry
                .iter()
                .map(|(x, width)| x + width)
                .fold(x0, f32::max);
            Some((
                accesskit::Rect {
                    x0: x0.into(),
                    y0: top.into(),
                    x1: x1.into(),
                    y1: bottom.into(),
                },
                geometry.iter().map(|(x, _)| x - x0).collect(),
                geometry.iter().map(|(_, width)| *width).collect(),
            ))
        }
        _ => None,
    };
    let previous_on_line = run.continues_row && index > 0;
    RunNode {
        run,
        character_lengths,
        word_starts,
        geometry,
        previous_on_line,
        next_on_line,
    }
}

fn fill_run(node: &mut accesskit::Node, run: &RunNode, text: &str, index: usize, id: Id) {
    node.set_text_direction(run.run.direction);
    node.set_value(&text[run.run.bytes.clone()]);
    node.set_character_lengths(run.character_lengths.clone());
    if let Some(word_starts) = &run.word_starts {
        node.set_word_starts(word_starts.clone());
    }
    if let Some((bounds, positions, widths)) = &run.geometry {
        node.set_bounds(*bounds);
        node.set_character_positions(positions.clone());
        node.set_character_widths(widths.clone());
    }
    if run.previous_on_line {
        node.set_previous_on_line(id.with(("text-run", index - 1)).accesskit_id());
    }
    if run.next_on_line {
        node.set_next_on_line(id.with(("text-run", index + 1)).accesskit_id());
    }
}
