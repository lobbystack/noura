//! Keeps the text you read or write where it is on the screen while
//! somebody else, or another app, changes the note around it. The scroll
//! position names a block by its index, so a paragraph added above would
//! push everything down.

use comrak::nodes::AstNode;
use editor_core::offset_types::Grapheme;
use egui::{Rect, Ui};

use crate::Editor;
use crate::scroll_content::{DocRowId, DocScrollContent};
use crate::widgets::affine_scroll::{Offset, Rows as _};

/// Heights closer than this are the same place.
const SAME: f32 = 0.5;
/// Lines remembered beside the caret's, in case one goes away.
const LINES: usize = 4;
/// Layouts one change may take to find its place.
const TRIES: u8 = 2;

/// Where the last frame drew a few points of the text.
pub struct Place {
    seq: usize,
    /// Each point with its distance from the top of the view: the caret's
    /// first when it showed, then the first lines'.
    points: Vec<(Grapheme, f32)>,
    /// How far into its block the first point was, and how tall that was.
    within: Option<(f32, f32)>,
    /// The view showed the start of the note.
    at_top: bool,
    /// Layouts this place already asked for.
    tries: u8,
}

impl Editor {
    /// Scrolls the note back under your eyes after a change you didn't
    /// make, and remembers where this frame drew it. Call it once the
    /// frame's fragments are in order.
    pub(crate) fn keep_place<'a>(&mut self, ui: &Ui, root: &'a AstNode<'a>, canvas: Rect) {
        let place = self.edit.place.take();
        let back = place.and_then(|place| self.back_to(ui, root, canvas, place));
        self.edit.place = Some(match back {
            Some(place) => {
                ui.ctx().request_discard("someone changed the note above");
                place
            }
            None => self.place_now(ui, root, canvas),
        });
    }

    fn top_of(&self, point: Grapheme, canvas: Rect) -> Option<f32> {
        self.edit
            .renderer
            .fragment_at_offset(point)
            .filter(|fragment| !fragment.far)
            .map(|fragment| fragment.rect.top() - canvas.top())
    }

    fn caret(&self, ui: &Ui) -> Option<Grapheme> {
        let focused = ui.memory(|memory| memory.has_focus(self.id()));
        focused.then(|| self.selection().1)
    }

    fn place_now<'a>(&self, ui: &Ui, root: &'a AstNode<'a>, canvas: Rect) -> Place {
        let renderer = &self.edit.renderer;
        let shows = |top: f32| top >= 0.0 && top < canvas.height();
        let caret = self.caret(ui);
        let caret = caret.and_then(|at| Some((at, self.top_of(at, canvas)?)));
        // A point inside a line moves with it, whatever lands before it.
        let lines = renderer
            .fragments
            .iter()
            .filter(|fragment| !fragment.far && !fragment.atomic)
            .filter(|fragment| fragment.source_range.0 + 1 < fragment.source_range.1)
            .filter(|fragment| shows(fragment.rect.top() - canvas.top()))
            .map(|fragment| fragment.source_range.0 + 1)
            .filter_map(|at| Some((at, self.top_of(at, canvas)?)))
            .take(LINES);
        let content = DocScrollContent::for_frame(renderer, root, canvas.height());
        let offset = self.edit.scroll_area.offset(&content);
        let points: Vec<_> = caret
            .filter(|(_, top)| shows(*top))
            .into_iter()
            .chain(lines)
            .collect();
        let within = points.first().and_then(|(point, top)| {
            let row = content.find_text_row(*point)?;
            let rows = self.edit.scroll_area.state.visible(&content);
            let row = rows.into_iter().find(|visible| visible.id == row)?;
            Some((top - row.top, row.height))
        });
        Place {
            seq: renderer.buffer.current.seq,
            points,
            within,
            at_top: offset
                .is_none_or(|at| at.anchor == DocRowId::Leading && at.intra_precise <= SAME),
            tries: 0,
        }
    }

    /// Scrolls to where `place` was, and returns it as the next layout
    /// should find it. `None` when nothing moved it or you moved yourself.
    fn back_to<'a>(
        &mut self,
        ui: &Ui,
        root: &'a AstNode<'a>,
        canvas: Rect,
        mut place: Place,
    ) -> Option<Place> {
        let buffer = &self.edit.renderer.buffer;
        let seq = buffer.current.seq;
        if place.tries == TRIES || !(place.tries > 0 || buffer.changed_by_others(place.seq)) {
            return None;
        }
        let scrolling = ui.input(|input| input.smooth_scroll_delta().y != 0.0)
            || self.edit.scroll_area.velocity().y != 0.0;
        if scrolling {
            return None;
        }
        place.points.retain_mut(|(point, _)| {
            let mut range = (*point, *point);
            let kept = buffer.transform_range(place.seq, &mut range);
            *point = range.0;
            kept
        });
        place.seq = seq;
        let (point, before) = *place.points.first()?;
        let now = self.top_of(point, canvas);
        if now.is_some_and(|now| (now - before).abs() <= SAME) {
            return None;
        }
        let shows = |top: f32| top >= 0.0 && top + SAME < canvas.height();
        let caret = self.caret(ui).and_then(|at| self.top_of(at, canvas));
        // At the start of a note, what someone adds there shows, as long as
        // the line you write in does too.
        if place.at_top && (self.caret(ui).is_none() || caret.is_some_and(shows)) {
            return None;
        }
        // Undo went to another line, which matters more than the last one.
        if let (Some(caret), Some(now)) = (caret, now)
            && shows(caret)
            && !shows(caret - (now - before))
        {
            return None;
        }
        let content = DocScrollContent::for_frame(&self.edit.renderer, root, canvas.height());
        let area = &self.edit.scroll_area;
        let to = match now {
            Some(now) => area.state.offset_at_viewport_y(&content, now - before)?,
            // Too far to be laid out: count the rows' heights back from its
            // block, which grew above the line if it grew. The next layout
            // finds the line itself.
            None => {
                let mut row = content.find_text_row(point)?;
                let (within, height) = place.within?;
                let mut above = before - within - (content.precise(&row) - height);
                while above > 0.0
                    && let Some(previous) = content.prev(&row)
                {
                    row = previous;
                    above -= content.precise(&row);
                }
                Offset::new(row, (-above).max(0.0))
            }
        };
        self.edit.scroll_area.set_offset(&content, to);
        place.tries += 1;
        Some(place)
    }
}
