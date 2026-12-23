//! How a conversation moves: rows open to their height instead of pushing the
//! rest down at once.

use std::{collections::HashMap, sync::Arc};

use app_core::ViewNode;
use egui::{Align, Color32, Layout, Rect, Style, Ui, UiBuilder, Vec2, vec2};

use crate::theme::{Palette, SPACE_8, prefers_reduced_motion};

/// How long a new row takes to open, and text that grew to show, in
/// seconds. A line of text opens before the next one is written.
const GROW: f32 = 0.28;

/// How long a row that ends takes to close, in seconds. It's a little
/// quicker than a row that opens, so what both move goes one way.
const LEAVE: f32 = 0.22;

/// The soft edge under a row that is still opening: about a line of text.
const EDGE: f32 = 20.0;

/// A conversation that gets more new rows than this at once, as when it
/// loads, shows them right away. A run adds up to three: your message, an
/// answer and the line under way.
const MOST_NEW: usize = 3;

/// Text that streams in keeps the height it had when it gets this much
/// shorter, as when a word turns into the start of a list. It's a line of
/// text and the space after it.
const KEEP: f32 = 28.0;

/// How tall a row is once the room above it has opened, or its whole height
/// if that's less: a step's line, so the two open as one.
const ROOM_OPENS: f32 = 24.0;

/// How much of a move is left after its time, as a power of e. At 6, two
/// hundredths are, less than a point for most rows.
const SETTLES: f64 = 6.0;

/// A length this close to its target, in points, and slower than this, in
/// points a second, is there. Both are too small to see.
const NEAR: f64 = 0.1;
const SLOW: f64 = 6.0;

pub(super) fn now(ui: &Ui) -> f64 {
    ui.input(|input| input.time)
}

/// How far a move that takes `seconds` has come `at` seconds in, from 0 to
/// 1. It moves as a [`Length`] does.
pub(super) fn sprung(at: f64, seconds: f32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    let turns = at.max(0.0) * SETTLES / f64::from(seconds);
    let left = (1.0 + turns) * (-turns).exp();
    // A thousandth of a row's room is less than a pixel.
    if left < 0.001 {
        1.0
    } else {
        (1.0 - left) as f32
    }
}

/// A length on its way to another. It moves like a weight on a spring damped
/// just enough not to swing: it picks up speed, then slows down as it gets
/// there. It keeps its speed when its target changes, so a row whose text
/// grows line by line makes one move of it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Length {
    pub at: f32,
    /// How fast it goes, in points a second.
    speed: f64,
    time: f64,
}

impl Length {
    pub fn new(at: f32, time: f64) -> Self {
        Self {
            at,
            speed: 0.0,
            time,
        }
    }

    /// Be `target` now.
    pub fn set(&mut self, target: f32, time: f64) {
        *self = Self::new(target, time);
    }

    /// Move on to `time` toward `target`. Returns whether it arrived.
    pub fn toward(&mut self, target: f32, time: f64, seconds: f32) -> bool {
        let since = (time - self.time).max(0.0);
        self.time = time;
        // The spring's own equation, so the frame rate changes nothing.
        let from = f64::from(self.at) - f64::from(target);
        let pull = SETTLES / f64::from(seconds.max(0.001));
        let push = self.speed + pull * from;
        let fades = (-pull * since).exp();
        let left = (from + push * since) * fades;
        self.speed = (self.speed - pull * push * since) * fades;
        let passed = left * from < 0.0;
        let there = left.abs() < NEAR && self.speed.abs() < SLOW;
        if passed || there {
            self.set(target, time);
            return true;
        }
        self.at = (f64::from(target) + left) as f32;
        if self.at < 0.0 {
            // It turned around just above nothing.
            self.set(0.0, time);
        }
        false
    }
}

/// What a conversation's rows tell each other while they draw.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::plugin_view) struct Motion {
    /// Whether a run is under way.
    pub live: bool,
    /// How long ago the row being drawn came, if it came while the
    /// conversation showed.
    pub age: Option<f32>,
    /// The row being drawn holds text that streams in.
    pub grows: bool,
    /// Something moves, so the next frame comes at once.
    pub moves: bool,
}

/// What a column of rows remembers between frames.
#[derive(Clone, Default)]
pub(super) struct Rows {
    rows: HashMap<String, Row>,
    /// The frame that drew it last.
    frame: u64,
    /// What's new this frame opens, because the column showed before.
    opens: bool,
    /// The column drew a frame ago, in the style and at the scale it has
    /// now.
    known: bool,
    look: Option<(Arc<Style>, f32)>,
    /// The messages at rest, as they drew last.
    drawn: HashMap<String, ViewNode>,
}

/// The room kept under a row, such as an answer's footer. What the row
/// holds can grow or shrink above it.
#[derive(Clone, Copy, Default)]
struct Tail {
    from: f32,
    to: f32,
    /// When it began to go from one to the other, if it moves.
    since: Option<f64>,
    /// When it came, if it came while the column showed.
    came: Option<f64>,
}

impl Tail {
    fn at(&self, time: f64) -> f32 {
        let share = self.since.map_or(1.0, |since| sprung(time - since, LEAVE));
        self.from + (self.to - self.from) * share
    }
}

/// A row and the room under it, as they drew.
pub(super) struct Footing {
    pub answer: Rect,
    pub room: Rect,
    /// When the room came, if it came while the column showed.
    pub came: Option<f64>,
    /// The row above has its whole height.
    pub rests: bool,
}

#[derive(Clone, Copy)]
struct Row {
    height: Length,
    /// How much of it shows without the soft edge.
    clear: f32,
    /// How tall what it holds drew last, and in how much room.
    full: f32,
    width: f32,
    /// The height it eases to.
    goal: f32,
    /// Its height eases to what it holds, because it's new or its text
    /// grows. Any other change shows at once, as when the window resizes.
    eases: bool,
    /// When it came, if it came while the column showed.
    born: Option<f64>,
    /// The room above it, on top of the space every row gets, or none for
    /// the first row.
    more: Option<f32>,
    tail: Tail,
    /// How much of the column it took last, with the room above it.
    took: f32,
    seen: u64,
}

impl Row {
    fn new(time: f64, frame: u64) -> Self {
        Self {
            height: Length::new(0.0, time),
            clear: 0.0,
            full: 0.0,
            width: 0.0,
            goal: 0.0,
            eases: false,
            born: None,
            more: None,
            tail: Tail::default(),
            took: 0.0,
            seen: frame,
        }
    }

    /// How much of the room above it has opened, from 0 to 1. Its height
    /// decides, not how much of its text shows, which drops when more text
    /// comes. A row's first frame draws nothing: it only measures.
    /// A row that stays empty never opens it.
    fn share(&self) -> f32 {
        if self.born.is_some() && self.full <= 0.0 {
            0.0
        } else if self.born.is_none() || !self.eases {
            1.0
        } else {
            (self.height.at / self.full.min(ROOM_OPENS)).clamp(0.0, 1.0)
        }
    }

    /// How much of the column it takes now, in rows `space` apart.
    fn takes(&self, ui: &Ui, space: f32) -> f32 {
        let room = self
            .more
            .map_or(0.0, |more| space + room(ui, space, more, self.share()));
        room + snapped(ui, self.height.at) + snapped(ui, self.tail.at(now(ui)))
    }
}

impl Rows {
    /// Get ready to draw the rows `ids`, `space` points apart. The ones
    /// that weren't there a frame ago open from nothing. Returns how much
    /// taller the column gets than it drew last, as far as its rows' own
    /// motion goes.
    pub fn begin<'a>(
        &mut self,
        ui: &Ui,
        space: f32,
        ids: impl Iterator<Item = &'a str> + Clone,
    ) -> f32 {
        let frame = ui.ctx().cumulative_frame_nr();
        let time = now(ui);
        // Shown again after another page, or its first time.
        let watched = !self.rows.is_empty() && self.frame + 1 >= frame;
        let new = ids
            .clone()
            .filter(|id| !self.rows.contains_key(*id))
            .count();
        let still = prefers_reduced_motion(ui.ctx());
        let opens = watched && new <= MOST_NEW && !still;
        self.frame = frame;
        self.opens = opens;
        let look = (ui.ctx().global_style(), ui.pixels_per_point());
        self.known = watched && self.look.as_ref() == Some(&look);
        self.look = Some(look);
        for id in ids {
            let row = self.rows.entry(id.to_owned()).or_insert_with(|| Row {
                eases: opens,
                born: opens.then_some(time),
                ..Row::new(time, frame)
            });
            row.seen = frame;
            if !watched {
                row.eases = false;
                row.tail.since = None;
                row.tail.came = None;
            }
            if still {
                // The setting can come on during a move.
                row.eases = false;
                row.height.set(row.goal, time);
                row.tail.since = None;
            } else if row.eases {
                row.height.toward(row.goal, time, GROW);
            }
        }
        let mut taller = 0.0;
        self.rows.retain(|_, row| {
            let stays = row.seen == frame;
            taller += if stays { row.takes(ui, space) } else { 0.0 } - row.took;
            stays
        });
        self.drawn.retain(|id, _| self.rows.contains_key(id));
        taller
    }

    /// The row `to` takes the place of `from`, which is gone.
    pub fn hand_over(&mut self, from: &str, to: &str) {
        if let Some(row) = self.rows.remove(from) {
            self.rows.insert(to.to_owned(), row);
        }
    }

    /// The size of the message `node`, if it would draw `width` points wide
    /// just as it did a frame ago.
    pub fn at_rest(&self, node: &ViewNode, width: f32) -> Option<Vec2> {
        let row = self.rows.get(&node.id)?;
        let rests = self.known && !row.eases && row.tail.since.is_none();
        let same = row.width == width && row.height.at == row.full && row.full > 0.0;
        (rests && same && self.drawn.get(&node.id) == Some(node)).then(|| vec2(width, row.full))
    }

    /// Remember the message `node`, which just drew, once it's at rest.
    pub fn keep(&mut self, node: &ViewNode) {
        if self.rows.get(&node.id).is_some_and(|row| row.eases) {
            self.drawn.remove(&node.id);
        } else if self.drawn.get(&node.id) != Some(node) {
            self.drawn.insert(node.id.clone(), node.clone());
        }
    }

    /// How long ago the row `id` came, while that's worth showing.
    pub fn age(&self, id: &str, time: f64) -> Option<f32> {
        let born = self.rows.get(id)?.born?;
        Some((time - born) as f32)
    }

    /// Draw the row `id` with `add`, at the height it has opened to, with
    /// `more` room above it than every row gets, or none for the first
    /// row. `add` returns whether what it holds grows on its own, as an
    /// answer that streams in does. `tail` is the room to keep under the
    /// row, and whether to take it at once. Returns whether the row still
    /// moves, and where it and that room are.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: &str,
        more: Option<f32>,
        (tail, at_once): (f32, bool),
        add: impl FnOnce(&mut Ui) -> bool,
    ) -> (bool, Footing) {
        let time = now(ui);
        let still = prefers_reduced_motion(ui.ctx());
        let mut row = self
            .rows
            .get(id)
            .copied()
            .unwrap_or_else(|| Row::new(time, self.frame));
        row.more = more;
        let share = row.share();
        let space = ui.spacing().item_spacing.y;
        if let Some(more) = more {
            ui.add_space(room(ui, space, more, share));
        }
        let top = ui.cursor().min;
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt((id, "row"))
                .max_rect(ui.available_rect_before_wrap())
                .layout(Layout::top_down(Align::Min)),
        );
        if row.eases {
            let mut clip = child.clip_rect();
            clip.max.y = clip.max.y.min(top.y + row.height.at);
            child.set_clip_rect(clip);
        }
        if share < 1.0 {
            child.multiply_opacity(share);
        }
        let grows = add(&mut child) && !still;
        let drawn = child.min_rect();
        let full = drawn.height();
        let same_width = row.width == ui.available_width();
        // Its first frame measures it, and only the next can tell that it
        // stays empty.
        let measured = row.width > 0.0;
        // A new row that was empty until now opens as it would have.
        let fills = measured && row.born.is_some() && row.full <= 0.0 && full > 0.0;
        if fills && !row.eases && !still {
            row.eases = true;
            ui.ctx()
                .request_discard("an empty row got something to show");
        }
        row.width = ui.available_width();
        if grows && !row.eases && row.full > 0.0 {
            row.eases = true;
            row.born = None;
            if full > row.height.at {
                // This frame drew the new text over what's below it.
                ui.ctx().request_discard("an answer began to grow");
            }
        }
        row.full = full;
        if !grows || full > row.goal || row.goal - full > KEEP {
            row.goal = full;
        }
        let rests = !grows && (full > 0.0 || measured) && row.height.at == full;
        let wider = !same_width && row.height.at > full;
        if !row.eases || still || rests || wider {
            row.eases &= !still && !rests;
            row.goal = full;
            row.height.set(full, time);
        }
        let shown = snapped(ui, row.height.at);
        let depth = soft(&mut row.clear, full, shown);
        if row.eases {
            edge(ui, drawn, shown, depth);
        }
        if row.tail.to != tail {
            let moves = self.opens && !still;
            row.tail = Tail {
                from: row.tail.at(time),
                to: tail,
                since: (moves && !at_once).then_some(time),
                came: moves.then_some(time),
            };
        }
        if row
            .tail
            .since
            .is_some_and(|since| sprung(time - since, LEAVE) >= 1.0)
        {
            row.tail.since = None;
        }
        let moves = row.eases || row.tail.since.is_some();
        if moves {
            ui.ctx().request_repaint();
        }
        let answer = Rect::from_min_size(top, vec2(row.width, shown));
        let kept = vec2(row.width, snapped(ui, row.tail.at(time)));
        let footing = Footing {
            answer,
            room: Rect::from_min_size(answer.left_bottom(), kept),
            came: row.tail.came,
            rests: row.height.at == row.full,
        };
        let taken = vec2(drawn.width(), shown + kept.y);
        ui.advance_cursor_after_rect(Rect::from_min_size(top, taken));
        row.took = row.takes(ui, space);
        self.rows.insert(id.to_owned(), row);
        (moves, footing)
    }
}

/// What to add above a row that is `share` of the way open, after the
/// `space` that every row gets and egui left already: `more`, less what
/// hasn't opened. It goes above and never below, where the end of the
/// conversation would count it.
pub(super) fn room(ui: &Ui, space: f32, more: f32, share: f32) -> f32 {
    snapped(ui, more * share - space * (1.0 - share))
}

/// `length` on the screen's pixels, so the text under it stays sharp.
pub(super) fn snapped(ui: &Ui, length: f32) -> f32 {
    let pixels = ui.pixels_per_point();
    (length * pixels).round() / pixels
}

/// How deep the soft edge is when `shown` of `full` points show, the first
/// `clear` of them without one. It leaves those alone, so a line you can
/// read doesn't fade again when more text opens under it. `clear` moves on
/// to what shows now.
fn soft(clear: &mut f32, full: f32, shown: f32) -> f32 {
    let depth = EDGE.min(full - shown).min(shown - *clear).max(0.0);
    *clear = shown - depth;
    depth
}

/// Fade the last `height` of the `shown` points that show of what `rect`
/// holds.
fn edge(ui: &Ui, rect: Rect, shown: f32, height: f32) {
    if height < 1.0 {
        return;
    }
    let bottom = rect.top() + shown;
    let mut mesh = egui::Mesh::default();
    let color = Palette::of(ui.ctx()).background;
    let band = Rect::from_x_y_ranges(rect.x_range(), bottom - height..=bottom);
    mesh.colored_vertex(band.left_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(band.right_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(band.left_bottom(), color);
    mesh.colored_vertex(band.right_bottom(), color);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// What opens under a row, such as a step's details.
#[derive(Clone, Copy, Default)]
struct Fold {
    height: Length,
    /// How much of it shows without the soft edge.
    clear: f32,
    full: f32,
    width: f32,
    frame: u64,
}

/// Draw `add` under a row while it's `open`, unfolding and folding.
/// Returns whether it still moves.
pub(super) fn fold(
    ui: &mut Ui,
    id: egui::Id,
    open: bool,
    seconds: f32,
    add: impl FnOnce(&mut Ui),
) -> bool {
    let id = id.with("fold");
    let time = now(ui);
    let frame = ui.ctx().cumulative_frame_nr();
    let known: Option<Fold> = ui.data(|data| data.get_temp(id));
    let mut fold = known.unwrap_or_default();
    let width = ui.available_width();
    let watched = fold.frame + 1 >= frame && known.is_some();
    let still = !watched || prefers_reduced_motion(ui.ctx());
    fold.frame = frame;
    if !open && (still || fold.height.at < 0.5) {
        fold.height.set(0.0, time);
        ui.data_mut(|data| data.insert_temp(id, fold));
        return false;
    }
    // The room between the row and what opened comes and goes with it.
    let share = if still {
        1.0
    } else if fold.full > 0.0 {
        (fold.height.at / fold.full.min(ROOM_OPENS)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let space = ui.spacing().item_spacing.y;
    ui.add_space(room(ui, space, SPACE_8 - space, share));
    let top = ui.cursor().min;
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("fold")
            .max_rect(ui.available_rect_before_wrap())
            .layout(Layout::top_down(Align::Min)),
    );
    let mut clip = child.clip_rect();
    if !still {
        clip.max.y = clip.max.y.min(top.y + fold.height.at);
        child.set_clip_rect(clip);
    }
    add(&mut child);
    let drawn = child.min_rect();
    let full = drawn.height();
    fold.full = full;
    let arrived = if still || (fold.width != width && fold.width > 0.0) {
        fold.height.set(full, time);
        true
    } else {
        fold.height
            .toward(if open { full } else { 0.0 }, time, seconds)
    };
    fold.width = width;
    let shown = snapped(ui, fold.height.at.clamp(0.0, full));
    if !open {
        // What folds away fades, however long it has shown.
        fold.clear = 0.0;
    }
    let depth = soft(&mut fold.clear, full, shown);
    if !arrived {
        edge(ui, drawn, shown, depth);
        ui.ctx().request_repaint();
    }
    ui.advance_cursor_after_rect(Rect::from_min_size(top, vec2(drawn.width(), shown)));
    ui.data_mut(|data| data.insert_temp(id, fold));
    !arrived
}

/// How long the light on a message you sent takes to come, about as long as
/// its row takes to open, and then to go, in seconds.
const LIGHTS: f32 = 0.22;
const DIMS: f32 = 0.6;

/// How strong a message still glows `age` seconds after you sent it, from
/// 0 to 1.
pub(super) fn glow(age: f32) -> f32 {
    if age < LIGHTS {
        smooth(age / LIGHTS)
    } else {
        1.0 - smooth((age - LIGHTS) / DIMS)
    }
}

/// How far a change shows that is `share` of the way in time. It starts and
/// ends slowly, at 0 and 1.
pub(super) fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How much of a row that left at `since` still shows, from 1 to 0.
pub(super) fn leaving(since: f64, time: f64) -> f32 {
    1.0 - sprung(time - since, LEAVE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_arrives_without_passing_its_target() {
        for step in [1.0 / 120.0, 1.0 / 60.0, 1.0 / 20.0] {
            let mut length = Length::new(0.0, 0.0);
            let mut last = 0.0;
            let mut frames = 0;
            while !length.toward(100.0, f64::from(frames) * step, GROW) {
                assert!(length.at >= last && length.at <= 100.0, "{length:?}");
                last = length.at;
                frames += 1;
                assert!(f64::from(frames) * step < 1.0, "it takes under a second");
            }
            assert_eq!(length.at, 100.0);
        }
    }

    #[test]
    fn a_move_goes_one_way_and_ends() {
        for seconds in [0.1, LEAVE, GROW, 1.0] {
            let mut last = 0.0;
            for at in [-3600.0, -0.1, 0.0] {
                assert_eq!(sprung(at, seconds), 0.0);
            }
            for frame in 0..600 {
                let share = sprung(f64::from(frame) / 120.0, seconds);
                assert!((last..=1.0).contains(&share), "{last} then {share}");
                last = share;
            }
            assert!(sprung(f64::from(seconds), seconds) > 0.95);
            assert_eq!(sprung(f64::from(seconds) * 2.0, seconds), 1.0);
            assert_eq!(sprung(3600.0, seconds), 1.0);
        }
        assert_eq!(sprung(0.0, 0.0), 1.0);
    }

    /// Move `length` at `rate` frames a second from `time` toward what
    /// `target` says for each frame, until it arrives. Returns where it was
    /// on each frame.
    fn play(length: &mut Length, rate: f64, target: impl Fn(usize) -> f32) -> Vec<f32> {
        let start = length.time;
        let mut seen = vec![length.at];
        for frame in 1..1000 {
            let arrived = length.toward(target(frame), start + frame as f64 / rate, GROW);
            seen.push(length.at);
            assert!(length.at.is_finite() && length.at >= 0.0, "{seen:?}");
            if arrived {
                assert_eq!(length.at, target(frame));
                return seen;
            }
        }
        panic!("it never arrives: {seen:?}");
    }

    #[test]
    fn a_length_arrives_at_any_frame_rate_either_way() {
        for rate in [20.0, 60.0, 120.0] {
            for (from, to) in [
                (0.0, 100.0),
                (300.0, 20.0),
                (40.0, 40.3),
                (40.0, 0.0),
                (7.0, 7.0),
            ] {
                let seen = play(&mut Length::new(from, 5.0), rate, |_| to);
                let up = to >= from;
                assert!(seen.is_sorted_by(|a, b| if up { a <= b } else { a >= b }));
                assert!(seen.len() as f64 / rate < 0.6, "{} frames", seen.len());
            }
        }
    }

    #[test]
    fn a_length_makes_one_move_of_many_targets() {
        // Each line of text moves the target on by 20 points.
        let mut length = Length::new(0.0, 0.0);
        let seen = play(&mut length, 120.0, |frame| {
            20.0 * (1 + frame / 12).min(6) as f32
        });
        let steps: Vec<f32> = seen.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(steps.iter().all(|step| *step >= 0.0), "{steps:?}");
        for pair in steps.windows(2) {
            assert!((pair[1] - pair[0]).abs() < 0.5, "it jerks: {steps:?}");
        }
        // Turning around halfway, it slows down first.
        let mut length = Length::new(0.0, 0.0);
        let seen = play(
            &mut length,
            120.0,
            |frame| if frame < 15 { 100.0 } else { 0.0 },
        );
        assert!(seen.iter().all(|at| *at <= 100.0));
        for three in seen.windows(3) {
            let change = (three[2] - three[1]) - (three[1] - three[0]);
            assert!(change.abs() < 4.0, "it jerks: {seen:?}");
        }
        // A target that moves on every frame.
        let mut length = Length::new(0.0, 0.0);
        let seen = play(&mut length, 60.0, |frame| frame.min(60) as f32 * 3.0);
        assert!(seen.is_sorted() && seen.len() < 100, "{}", seen.len());
    }

    #[test]
    fn a_length_keeps_to_the_clock() {
        let mut length = Length::new(0.0, 10.0);
        length.toward(100.0, 10.1, GROW);
        let at = length.at;
        assert!(at > 0.0 && at < 100.0);
        assert!(!length.toward(100.0, 10.1, GROW));
        assert_eq!(length.at, at, "the same moment moves nothing");
        length.toward(100.0, 10.05, GROW);
        assert_eq!(length.at, at, "nor does an earlier one");
        assert!(length.toward(100.0, 70.0, GROW));
        assert_eq!(length.at, 100.0);
    }

    #[test]
    fn text_that_shows_does_not_fade_again() {
        let mut clear = 0.0;
        // It opens to 40, then gets another line on the way and one at rest.
        let shown = (0..=40).map(|at| (at, if at < 30 { 40 } else { 60 }));
        let more = (41..=60).map(|at| (at, 60));
        let last = (60..=80).map(|at| (at, 80));
        for (at, full) in shown.chain(more).chain(last) {
            let before = clear;
            let depth = soft(&mut clear, full as f32, at as f32);
            assert!((0.0..=EDGE).contains(&depth), "{depth} at {at}");
            assert!(clear >= before, "{before} then {clear} at {at}");
            if at == full {
                assert_eq!(depth, 0.0, "nothing fades once it's open");
            }
            if at == 25 || at == 50 || at == 70 {
                assert!(depth >= 10.0, "a hard edge at {at}: {depth}");
            }
        }
        // Text that gets shorter has no edge.
        assert_eq!(soft(&mut clear, 50.0, 50.0), 0.0);
    }

    #[test]
    fn a_message_lights_up_once() {
        let seen: Vec<f32> = (-10..80).map(|frame| glow(frame as f32 / 60.0)).collect();
        assert!(seen.iter().all(|light| (0.0..=1.0).contains(light)));
        let top = seen.iter().position(|light| *light > 0.99).unwrap();
        assert!(seen[..=top].is_sorted());
        assert!(seen[top + 3..].is_sorted_by(|one, next| one >= next));
        assert!(seen.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.12));
        for age in [LIGHTS + DIMS, 1.0, 3600.0, f32::MAX, f32::INFINITY] {
            assert_eq!(glow(age), 0.0, "at {age}");
        }
        assert_eq!(glow(f32::NEG_INFINITY), 0.0);
    }

    #[test]
    fn more_new_rows_than_a_run_adds_show_at_once() {
        let names = ["a", "b", "c", "d", "e"];
        let rows = |count: usize| -> Vec<(&str, f32)> {
            names[..count].iter().map(|name| (*name, 40.0)).collect()
        };
        let whole = |count: usize| 40.0 * count as f32 + SPACE_8 * (count - 1) as f32;
        let ctx = egui::Context::default();
        draw(&ctx, &rows(1), 3);
        let (moves, tall) = draw(&ctx, &rows(1 + MOST_NEW), 2);
        assert!(moves && tall < whole(1 + MOST_NEW), "{tall}");
        let ctx = egui::Context::default();
        draw(&ctx, &rows(1), 3);
        assert_eq!(
            draw(&ctx, &rows(2 + MOST_NEW), 1),
            (false, whole(2 + MOST_NEW))
        );
    }

    #[test]
    fn less_motion_ends_a_move_on_the_next_frame() {
        let ctx = egui::Context::default();
        draw(&ctx, &[("a", 40.0)], 3);
        assert!(draw(&ctx, &[("a", 40.0), ("b", 40.0)], 4).0);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let rest = (false, 80.0 + SPACE_8);
        assert_eq!(draw(&ctx, &[("a", 40.0), ("b", 40.0)], 1), rest);
    }

    /// Draw the rows `rows`, each with its height, `frames` times at 60
    /// frames a second. Returns whether the last frame asked for another,
    /// and how tall the column was.
    fn draw(ctx: &egui::Context, rows: &[(&str, f32)], frames: usize) -> (bool, f32) {
        let id = egui::Id::unique("rows");
        let mut last = (false, 0.0);
        for _ in 0..frames {
            let input = egui::RawInput {
                time: Some(ctx.input(|input| input.time) + 1.0 / 60.0),
                ..Default::default()
            };
            let mut tall = 0.0;
            let mut moves = false;
            let mut output = ctx.run_ui(input, |ui| {
                let mut column: Rows = ui.data_mut(|data| data.remove_temp(id)).unwrap_or_default();
                column.begin(ui, SPACE_8, rows.iter().map(|(id, _)| *id));
                ui.spacing_mut().item_spacing.y = SPACE_8;
                let shown = ui.scope(|ui| {
                    for (index, (id, height)) in rows.iter().enumerate() {
                        let more = (index > 0).then_some(0.0);
                        moves |= column
                            .show(ui, id, more, (0.0, false), |ui| {
                                if *height > 0.0 {
                                    ui.allocate_space(vec2(10.0, *height));
                                }
                                false
                            })
                            .0;
                    }
                });
                tall = shown.response.rect.height();
                ui.data_mut(|data| data.insert_temp(id, column));
            });
            output.textures_delta.clear();
            last = (moves, tall);
        }
        last
    }

    #[test]
    fn a_new_row_that_stays_empty_comes_to_rest() {
        let ctx = egui::Context::default();
        let first = ("first", 20.0);
        let (_, alone) = draw(&ctx, &[first], 3);
        let (moves, tall) = draw(&ctx, &[first, ("empty", 0.0)], 5);
        assert!(!moves, "it still asks for frames");
        assert_eq!(tall, alone, "it takes no room");
        // What it holds later opens like a new row, then rests too.
        let filled = [first, ("empty", 40.0)];
        let (moves, tall) = draw(&ctx, &filled, 3);
        assert!(moves && tall < alone + 40.0, "{tall}");
        let (moves, tall) = draw(&ctx, &filled, 60);
        assert!(!moves);
        assert_eq!(tall, alone + SPACE_8 + 40.0);
    }
}
