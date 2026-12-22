//! How a conversation moves: springs that never overshoot, and rows that
//! open to their height instead of pushing the rest down at once.
//!
//! The timings follow OpenCode's desktop client:
//! `docs/provenance/opencode.md`.

use std::collections::HashMap;

use egui::{Align, Color32, Layout, Rect, Ui, UiBuilder, vec2};

use crate::theme::{Palette, SPACE_8, prefers_reduced_motion};

/// How long a new row takes to open, and text that grew to show.
const GROW: f32 = 0.27;

/// How long a row that ends takes to close.
const LEAVE: f32 = 0.20;

/// The soft edge under a row that is still opening.
const EDGE: f32 = 24.0;

/// A conversation that gets more new rows than this at once, as when it
/// loads, shows them right away.
const MOST_NEW: usize = 8;

/// The longest step a spring takes, so a window that drew nothing for a
/// while doesn't skip the motion.
const LONGEST_STEP: f32 = 0.05;

/// Text that streams in keeps the height it had when it gets this much
/// shorter, as when a word turns into the start of a list.
const KEEP: f32 = 24.0;

pub(super) fn now(ui: &Ui) -> f64 {
    ui.input(|input| input.time)
}

/// How far a spring that takes `seconds` to look done has come `at`
/// seconds in, from 0 to 1.
pub(super) fn sprung(at: f64, seconds: f32) -> f32 {
    let turned = at.max(0.0) as f32 * stiffness(seconds);
    if turned > 9.0 {
        return 1.0;
    }
    1.0 - (1.0 + turned) * (-turned).exp()
}

/// The angular frequency of a critically damped spring that looks done
/// after `seconds`.
fn stiffness(seconds: f32) -> f32 {
    std::f32::consts::TAU / (1.2 * seconds)
}

/// A length on its way to another. It carries its speed, so a target that
/// moves again on the way never makes it jerk.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Length {
    pub at: f32,
    speed: f32,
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
        let step = ((time - self.time) as f32).clamp(0.0, LONGEST_STEP);
        self.time = time;
        let stiffness = stiffness(seconds);
        let away = self.at - target;
        let pull = (self.speed + stiffness * away) * step;
        let fade = (-stiffness * step).exp();
        self.speed = (self.speed - stiffness * pull) * fade;
        self.at = target + (away + pull) * fade;
        let arrived = (self.at - target).abs() < 0.25 && self.speed.abs() < 8.0;
        if arrived {
            self.set(target, time);
        }
        arrived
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
            (self.height.at / self.full.min(KEEP)).clamp(0.0, 1.0)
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
            if row.eases && !still {
                row.height.toward(row.goal, time, GROW);
            }
        }
        let mut taller = 0.0;
        self.rows.retain(|_, row| {
            let stays = row.seen == frame;
            taller += if stays { row.takes(ui, space) } else { 0.0 } - row.took;
            stays
        });
        taller
    }

    /// The row `to` takes the place of `from`, which is gone.
    pub fn hand_over(&mut self, from: &str, to: &str) {
        if let Some(row) = self.rows.remove(from) {
            self.rows.insert(to.to_owned(), row);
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
        if row.eases {
            edge(ui, drawn, shown);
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

/// Fade the end of what `rect` holds when only `shown` points of it show.
fn edge(ui: &Ui, rect: Rect, shown: f32) {
    let hidden = rect.height() - shown;
    let height = EDGE.min(hidden).min(shown);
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
        (fold.height.at / fold.full.min(KEEP)).clamp(0.0, 1.0)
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
    if !arrived {
        edge(ui, drawn, shown);
        ui.ctx().request_repaint();
    }
    ui.advance_cursor_after_rect(Rect::from_min_size(top, vec2(drawn.width(), shown)));
    ui.data_mut(|data| data.insert_temp(id, fold));
    !arrived
}

/// How strong a message still glows `age` seconds after you sent it, from
/// 0 to 1: it lights up fast, then fades.
pub(super) fn glow(age: f32) -> f32 {
    const RISE: f32 = 0.07;
    const FADES: f32 = 0.7;
    const LENGTH: f32 = 0.9;
    let light = if age < RISE {
        1.0 - (1.0 - age.max(0.0) / RISE).powi(3)
    } else {
        let past = age - RISE;
        0.78 * 0.5_f32.powf(past / 0.11) + 0.22 * 0.5_f32.powf(past / 0.2)
    };
    let out = ((age - FADES) / (LENGTH - FADES)).clamp(0.0, 1.0);
    light * (1.0 - out * out * (3.0 - 2.0 * out))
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
    fn a_length_keeps_its_speed_when_its_target_moves() {
        let mut length = Length::new(0.0, 0.0);
        let mut moves = Vec::new();
        for frame in 1..20 {
            let before = length.at;
            let target = if frame < 10 { 20.0 } else { 40.0 };
            length.toward(target, f64::from(frame) / 120.0, GROW);
            moves.push(length.at - before);
        }
        for pair in moves.windows(2) {
            assert!((pair[1] - pair[0]).abs() < 0.6, "{moves:?}");
        }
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

    #[test]
    fn a_spring_starts_at_nothing_and_ends_whole() {
        assert_eq!(sprung(0.0, 0.3), 0.0);
        assert!(sprung(0.3, 0.3) > 0.95);
        assert_eq!(sprung(1.0, 0.3), 1.0);
    }
}
