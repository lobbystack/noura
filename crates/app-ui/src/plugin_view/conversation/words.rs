//! A line of words that changes in place. The part that changed rolls up
//! and out while its replacement rolls in from below, the rest slides to
//! its new place, and a light passes over a line that is under way.
//!
//! The motion follows OpenCode's desktop client, whose own framework
//! masks and slides boxes. Here it moves and colors the glyphs egui laid
//! out: `docs/provenance/opencode.md`.

use std::{ops::Range, sync::Arc, time::Duration};

use egui::{Color32, FontId, Galley, Pos2, TextFormat, Ui, epaint::text::Row};

use super::motion::{now, sprung};
use crate::{common::mix, theme::prefers_reduced_motion};

/// How long words take to roll.
const ROLL: f32 = 0.30;

/// The rest of the line slides ahead of the roll, so there's room.
const SLIDE: f32 = 0.78 * ROLL;

/// When a roll is over for the next one to start.
const ROLLED: f64 = 0.36;

/// How far above and below the line the rolling words fade out.
const FADE: f32 = 8.0;

/// The soft edge at the end of words that get longer or shorter.
const TRAIL: f32 = 12.0;

/// The light over a line that is under way: how wide it is, how fast it
/// goes in points a second, and how far it takes the color.
const LIGHT: f32 = 140.0;
const LIGHT_SPEED: f32 = 145.0;
const LIGHT_STRENGTH: f32 = 0.85;

/// How often the light moves. It's wide and soft, so more frames than
/// this look the same and only cost battery.
const LIGHT_EVERY: Duration = Duration::from_millis(33);

/// How long a new step under way waits before its words show, and how
/// long the words shown stay at least, in seconds. A model often thinks
/// for a few milliseconds between two calls.
const SETTLE: f64 = 0.25;
const DWELL: f64 = 0.5;

/// The space between what was done and what it was done to, as in `Read`
/// and `3 files`. What follows it shows in the stronger color.
const PART: char = '\u{2002}';

/// Between two things a line lists.
const NEXT: char = '\u{b7}';

/// The room on each side of [`NEXT`], besides its spaces.
const AROUND: f32 = 3.0;

/// What a line remembers between frames.
#[derive(Debug, Clone, Default)]
pub(super) struct Line {
    shown: String,
    /// The words before these, while they roll out.
    was: Option<String>,
    since: f64,
    /// Newer words that wait their turn, and since when.
    next: Option<(String, f64)>,
    live: bool,
    /// Where the light starts, from the line's start.
    light: f32,
    light_at: f64,
}

/// The two inks of a line.
#[derive(Clone, Copy)]
pub(super) struct Inks {
    pub weak: Color32,
    pub strong: Color32,
}

impl Line {
    /// Take in the words `title`, of a step that is `live` or not. Returns
    /// how long until words that wait may show.
    fn follow(&mut self, title: &str, live: bool, time: f64) -> Option<f64> {
        let was_live = std::mem::replace(&mut self.live, live);
        if self.shown.is_empty() {
            self.shown = title.to_owned();
            self.since = time;
            self.light = -LIGHT;
            self.light_at = time;
            return None;
        }
        if self.shown == title {
            self.next = None;
            return None;
        }
        let first = match self.next.take() {
            Some((next, first)) if next == title => first,
            _ => time,
        };
        let rolled = match self.was {
            Some(_) => self.since + ROLLED,
            None => time,
        };
        // A step that ended says so at once, and a thought its heading.
        let same_step = lead(title) == lead(&self.shown);
        let due = if live && was_live && !same_step {
            (first + SETTLE).max(self.since + DWELL)
        } else {
            rolled
        };
        if time + 1e-6 < due {
            self.next = Some((title.to_owned(), first));
            return Some(due - time);
        }
        self.was = Some(std::mem::replace(&mut self.shown, title.to_owned()));
        self.since = time;
        None
    }

    /// The words that show, or show once a roll is over.
    pub fn words(&self) -> &str {
        &self.shown
    }

    /// Follow `title` and draw it with its left edge at `at` and its
    /// middle at `at.y`, in up to `room` points. Returns how wide it is.
    pub fn show(
        &mut self,
        ui: &Ui,
        (title, live): (&str, bool),
        (at, room): (Pos2, f32),
        font: &FontId,
        inks: Inks,
    ) -> f32 {
        let still = prefers_reduced_motion(ui.ctx());
        let time = now(ui);
        if still {
            *self = Self::default();
        }
        if let Some(wait) = self.follow(title, live, time) {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(wait));
        }
        let galley = |words: &str| layout(ui, words, font, room);
        let mut new = galley(&self.shown);
        let width = new.size().x;
        let top = at.y - new.size().y / 2.0;
        let place = egui::pos2(at.x, top);
        let since = time - self.since;
        let old = self.was.as_deref().map(galley);
        let mut shown = width;
        match old {
            Some(old) if !still && sprung(since, ROLL) < 1.0 => {
                let (rolled, slid) = (sprung(since, ROLL), sprung(since, SLIDE));
                shown = old.size().x + (width - old.size().x) * slid;
                let mut old = old;
                ink(&mut old, inks, live);
                ink(&mut new, inks, live);
                roll(&mut old, &mut new, rolled, slid);
                self.shine(ui, &mut new, inks, time);
                ui.painter().galley(place, old, inks.weak);
                ui.painter().galley(place, new, inks.weak);
                ui.ctx().request_repaint();
            }
            _ => {
                self.was = None;
                ink(&mut new, inks, live);
                self.shine(ui, &mut new, inks, time);
                ui.painter().galley(place, new, inks.weak);
            }
        }
        shown
    }

    /// Pass the light over a line that is under way.
    fn shine(&mut self, ui: &Ui, galley: &mut Arc<Galley>, inks: Inks, time: f64) {
        if !self.live || prefers_reduced_motion(ui.ctx()) {
            self.light = -LIGHT;
            self.light_at = time;
            return;
        }
        let width = galley.size().x;
        let passed = (time - self.light_at).clamp(0.0, 0.25) as f32;
        self.light += passed * LIGHT_SPEED;
        self.light_at = time;
        if self.light > width {
            self.light = -LIGHT;
        }
        let lit = mix(inks.weak, inks.strong, LIGHT_STRENGTH);
        let middle = self.light + LIGHT / 2.0;
        each_vertex(galley, |vertex| {
            let share = 1.0 - (vertex.pos.x - middle).abs() / (LIGHT / 2.0);
            if share > 0.0 {
                let alpha = f32::from(vertex.color.a()) / 255.0;
                vertex.color = mix(inks.weak, lit, share).gamma_multiply(alpha);
            }
        });
        ui.ctx().request_repaint_after(LIGHT_EVERY);
    }
}

/// The first thing a line says, before its ` · `: a thought's line keeps
/// it when its heading changes.
fn lead(title: &str) -> &str {
    title.split(NEXT).next().unwrap_or(title).trim()
}

/// `words` on one line of up to `room` points, with more room around each
/// [`NEXT`].
pub(super) fn layout(ui: &Ui, words: &str, font: &FontId, room: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::default();
    let format = TextFormat::simple(font.clone(), Color32::WHITE);
    for (index, part) in words.split(NEXT).enumerate() {
        if index > 0 {
            job.append(NEXT.encode_utf8(&mut [0; 4]), AROUND, format.clone());
        }
        let before = if index > 0 { AROUND } else { 0.0 };
        job.append(part, before, format.clone());
    }
    job.break_on_newline = false;
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// How wide `words` are at rest, on one line of up to `room` points.
pub(super) fn width(ui: &Ui, words: &str, font: &FontId, room: f32) -> f32 {
    layout(ui, words, font, room).size().x
}

fn row(galley: &mut Arc<Galley>) -> Option<&mut Row> {
    let row = Arc::make_mut(galley).rows.first_mut()?;
    Some(Arc::make_mut(&mut row.row))
}

fn each_vertex(galley: &mut Arc<Galley>, mut change: impl FnMut(&mut egui::epaint::Vertex)) {
    if let Some(row) = row(galley) {
        row.visuals.mesh.vertices.iter_mut().for_each(&mut change);
    }
}

/// The vertices of the glyphs `glyphs`.
fn vertices(row: &Row, glyphs: Range<usize>) -> Range<usize> {
    let from = |glyph: usize| {
        row.glyphs
            .get(glyph)
            .map_or(row.visuals.mesh.vertices.len(), |glyph| {
                glyph.first_vertex as usize
            })
    };
    from(glyphs.start)..from(glyphs.end)
}

/// Color a line: what each thing it lists was done to in the strong ink,
/// and all else in the weak one. A line under way is weak all through, and
/// the light picks it out.
fn ink(galley: &mut Arc<Galley>, inks: Inks, live: bool) {
    let Some(row) = row(galley) else {
        return;
    };
    let mut strong = false;
    for glyph in 0..row.glyphs.len() {
        match row.glyphs[glyph].chr {
            PART => strong = !live,
            NEXT => strong = false,
            _ => {}
        }
        let color = if strong { inks.strong } else { inks.weak };
        for vertex in vertices(row, glyph..glyph + 1) {
            row.visuals.mesh.vertices[vertex].color = color;
        }
    }
}

/// The glyphs `old` and `new` start and end with alike, as whole words, so
/// `1 file` gives way to `2 files` as a whole.
fn alike(old: &Row, new: &Row) -> (usize, usize) {
    let glyph = |row: &Row, at: usize| row.glyphs[at].chr;
    let most = old.glyphs.len().min(new.glyphs.len());
    let mut start = 0;
    let mut word = 0;
    while start < most && glyph(old, start) == glyph(new, start) {
        start += 1;
        if glyph(new, start - 1).is_whitespace() {
            word = start;
        }
    }
    if start == old.glyphs.len() && start == new.glyphs.len() {
        return (start, 0);
    }
    // `Thinking` stays as its heading comes after it.
    let ends = |row: &Row| row.glyphs.get(start).is_none_or(|next| next.chr == ' ');
    let start = if ends(old) && ends(new) { start } else { word };
    let mut end = 0;
    let mut word = 0;
    while end < most - start
        && glyph(old, old.glyphs.len() - 1 - end) == glyph(new, new.glyphs.len() - 1 - end)
    {
        end += 1;
        if glyph(new, new.glyphs.len() - end).is_whitespace() {
            word = end;
        }
    }
    let whole = end == old.glyphs.len() - start || end == new.glyphs.len() - start;
    (start, if whole { end } else { word })
}

/// Move the glyphs of `old` out and of `new` in, `rolled` and `slid` of
/// the way, from 0 to 1.
fn roll(old: &mut Arc<Galley>, new: &mut Arc<Galley>, rolled: f32, slid: f32) {
    let (Some(old), Some(new)) = (row(old), row(new)) else {
        return;
    };
    let (start, end) = alike(old, new);
    let height = new.size.y;
    let left = |row: &Row, glyph: usize| {
        row.glyphs
            .get(glyph)
            .map_or(row.size.x, |glyph| glyph.pos.x)
    };
    let (old_end, new_end) = (old.glyphs.len() - end, new.glyphs.len() - end);
    let tail = left(old, old_end) - left(new, new_end);
    let tail = tail * (1.0 - slid);
    // The words that roll show only up to where the rest of the line is.
    let edge = left(new, new_end) + tail;
    let travel = height + FADE;
    let mask = |y: f32| {
        let past = (-y).max(y - height).max(0.0);
        (1.0 - past / FADE).clamp(0.0, 1.0)
    };
    let trail = |x: f32| (1.0 - (x - edge) / TRAIL).clamp(0.0, 1.0);
    for vertex in vertices(new, start..new_end) {
        let vertex = &mut new.visuals.mesh.vertices[vertex];
        vertex.pos.y += travel * (1.0 - rolled);
        let show = mask(vertex.pos.y) * trail(vertex.pos.x) * rolled;
        vertex.color = vertex.color.gamma_multiply(show);
    }
    for vertex in vertices(new, new_end..new.glyphs.len()) {
        new.visuals.mesh.vertices[vertex].pos.x += tail;
    }
    let going = vertices(old, start..old_end);
    for (index, vertex) in old.visuals.mesh.vertices.iter_mut().enumerate() {
        vertex.pos.y -= travel * rolled;
        let show = if going.contains(&index) {
            mask(vertex.pos.y) * trail(vertex.pos.x) * (1.0 - rolled)
        } else {
            0.0
        };
        vertex.color = vertex.color.gamma_multiply(show);
    }
    // egui skips a line whose glyphs lie outside what it clips to, by the
    // bounds it laid them out in.
    let room = egui::vec2(tail.abs(), travel);
    for row in [old, new] {
        row.visuals.mesh_bounds = row.visuals.mesh_bounds.expand2(room);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(old: &str, new: &str) -> (Arc<Galley>, Arc<Galley>) {
        let ctx = egui::Context::default();
        let mut both = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::proportional(14.0);
            both = Some((layout(ui, old, &font, 600.0), layout(ui, new, &font, 600.0)));
        });
        output.textures_delta.clear();
        both.unwrap()
    }

    /// What stays, what goes, what comes and what stays, for two lines.
    fn parts(old: &str, new: &str) -> [String; 4] {
        let (a, b) = rows(old, new);
        let (start, end) = alike(&a.rows[0].row, &b.rows[0].row);
        let cut = |text: &str, from: usize, to: usize| -> String {
            text.chars()
                .skip(from)
                .take(to.saturating_sub(from))
                .collect()
        };
        let (olds, news) = (old.chars().count(), new.chars().count());
        [
            cut(new, 0, start),
            cut(old, start, olds - end),
            cut(new, start, news - end),
            cut(new, news - end, news),
        ]
    }

    #[test]
    fn only_the_words_that_changed_roll() {
        assert_eq!(
            parts("Read 3 files", "Read 4 files"),
            ["Read ", "3", "4", " files"]
        );
        assert_eq!(
            parts("Read 1 file", "Read 2 files"),
            ["Read ", "1 file", "2 files", ""]
        );
        assert_eq!(
            parts("Thinking", "Thinking \u{b7} Checking"),
            ["Thinking", "", " \u{b7} Checking", ""]
        );
        assert_eq!(
            parts("Read 1 file", "Ran 1 command \u{b7} Read 1 file"),
            ["", "", "Ran 1 command \u{b7} ", "Read 1 file"]
        );
        assert_eq!(
            parts("Working", "Thinking"),
            ["", "Working", "Thinking", ""]
        );
        // Words that merely start alike roll whole.
        assert_eq!(
            parts("Reading A.md", "Read A.md"),
            ["", "Reading", "Read", " A.md"]
        );
    }

    #[test]
    fn a_roll_starts_as_the_old_words_and_ends_as_the_new() {
        let seen = |row: &Row| {
            row.visuals
                .mesh
                .vertices
                .iter()
                .filter(|vertex| vertex.color.a() > 0)
                .count()
        };
        let (old, new) = rows("Working", "Thinking");
        let (mut first_old, mut first_new) = (old.clone(), new.clone());
        roll(&mut first_old, &mut first_new, 0.0, 0.0);
        assert_eq!(
            seen(&first_old.rows[0].row),
            old.rows[0].visuals.mesh.vertices.len()
        );
        assert_eq!(seen(&first_new.rows[0].row), 0);
        let (mut last_old, mut last_new) = (old, new.clone());
        roll(&mut last_old, &mut last_new, 1.0, 1.0);
        assert_eq!(seen(&last_old.rows[0].row), 0);
        assert_eq!(last_new.rows[0].visuals.mesh, new.rows[0].visuals.mesh);
    }

    #[test]
    fn a_step_too_short_to_read_never_shows() {
        let mut line = Line::default();
        assert_eq!(line.follow("Reading A.md", true, 0.0), None);
        // A thought of a few milliseconds between two calls.
        assert!(line.follow("Thinking", true, 1.0).is_some());
        assert_eq!(line.shown, "Reading A.md");
        assert!(line.follow("Reading B.md", true, 1.01).is_some());
        assert!(line.follow("Reading B.md", true, 1.2).is_some());
        assert_eq!(line.follow("Reading B.md", true, 1.27), None);
        assert_eq!(line.shown, "Reading B.md");
        // Shown words stay for half a second.
        assert!(line.follow("Thinking", true, 1.3).is_some());
        assert!(line.follow("Thinking", true, 1.7).is_some());
        assert_eq!(line.follow("Thinking", true, 1.78), None);
        assert_eq!(line.shown, "Thinking");
    }

    #[test]
    fn a_heading_and_the_end_of_a_step_show_at_once() {
        let mut line = Line::default();
        line.follow("Thinking", true, 0.0);
        assert_eq!(line.follow("Thinking \u{b7} Dates", true, 0.1), None);
        assert_eq!(line.shown, "Thinking \u{b7} Dates");
        // It waits only for the heading to finish rolling.
        assert!(line.follow("Thought \u{b7} Dates", false, 0.2).is_some());
        assert_eq!(line.follow("Thought \u{b7} Dates", false, 0.5), None);
        assert_eq!(line.shown, "Thought \u{b7} Dates");
    }
}
