//! A line of words that changes in place.

use std::{ops::Range, sync::Arc, time::Duration};

use egui::{Color32, FontId, Galley, Pos2, TextFormat, Ui, Vec2, epaint::text::Row, pos2, vec2};

use super::motion::{now, smooth};
use crate::{common::mix, theme::prefers_reduced_motion};

/// The space between what was done and what it was done to, as in `Read`
/// and `3 files`. What follows it shows in the stronger color.
const PART: char = '\u{2002}';

/// Between two things a line lists.
const NEXT: char = '\u{b7}';

/// The room on each side of [`NEXT`], besides its spaces.
const AROUND: f32 = 3.0;

/// How long the words take to change, in seconds, and the share of that in
/// which the old ones go. The new ones come in the rest, so the two never
/// show at once.
pub(super) const CHANGE: f64 = 0.28;
pub(super) const GOES: f32 = 0.45;

/// How far words rise as they go and as they come, in points. It's less
/// than the room above and below them in a step's line.
pub(super) const RISES: f32 = 3.0;

/// How long a line stays before other words take its place, in seconds.
const READ: f64 = 0.7;

/// How long something is under way before the line says so, in seconds.
/// What ends sooner never shows, unless the line has said something else
/// than what's under way for as long as [`STALE`].
const LASTS: f64 = 0.2;
const STALE: f64 = 1.5;

/// How long the light over a line rests and then takes to cross it, in
/// seconds.
const RESTS: f64 = 0.8;
const CROSSES: f64 = 1.7;

/// How long the light takes to come and go as work starts and ends.
const LIGHTS: f64 = 0.2;

/// How much of the stronger ink the light brings at its brightest.
const LIGHT: f32 = 0.75;

/// How far the light reaches on each side, in points and as a share of the
/// line.
const REACHES: f32 = 40.0;
const REACHES_SHARE: f32 = 0.15;

/// How often a line redraws while only its light moves, in seconds. The
/// light is soft enough to look smooth at 30 frames a second.
const TICK: f64 = 1.0 / 30.0;

/// What a line remembers between frames.
#[derive(Debug, Clone, Default)]
pub(super) struct Line {
    /// What it says, or is changing to, since when, and whether that was
    /// under way.
    shown: String,
    since: f64,
    live: bool,
    /// What it said before, while the words change.
    old: Option<Old>,
    /// What it should say next, once it may change.
    next: Option<Next>,
    light: Light,
    /// The frame and the time that drew it last.
    frame: Option<u64>,
    time: f64,
}

#[derive(Debug, Clone)]
struct Old {
    words: String,
    live: bool,
    /// Its words are gone, and the new ones come.
    gone: bool,
}

#[derive(Debug, Clone)]
struct Next {
    title: String,
    since: f64,
    /// Since when the line hasn't said what's under way.
    stale: f64,
}

/// The light that passes over a line under way.
#[derive(Debug, Clone, Copy, Default)]
struct Light {
    /// Seconds into its rest and crossing.
    at: f64,
    strength: f32,
}

impl Light {
    /// Move on by `since` seconds.
    fn step(&mut self, live: bool, since: f64) {
        // After a while away it starts over instead of skipping ahead.
        self.at = if since > RESTS + LIGHTS {
            0.0
        } else {
            (self.at + since) % (RESTS + CROSSES)
        };
        let change = (since / LIGHTS) as f32;
        let change = if live { change } else { -change };
        self.strength = (self.strength + change).clamp(0.0, 1.0);
    }

    /// How bright it is `x` points into a line `width` points long.
    fn over(&self, x: f32, width: f32) -> f32 {
        if self.strength <= 0.0 || self.at < RESTS {
            return 0.0;
        }
        let reach = REACHES + width * REACHES_SHARE;
        let share = ((self.at - RESTS) / CROSSES) as f32;
        let middle = -reach + share * (width + 2.0 * reach);
        let near = 1.0 - (x - middle).abs() / reach;
        smooth(near) * self.strength
    }
}

/// The two inks of a line.
#[derive(Clone, Copy)]
pub(super) struct Inks {
    pub weak: Color32,
    pub strong: Color32,
}

impl Line {
    /// The words on screen.
    pub fn words(&self) -> &str {
        match &self.old {
            Some(old) if !old.gone => &old.words,
            _ => &self.shown,
        }
    }

    /// Draw the line, which should say `title`, `live` while that is under
    /// way, from `at` in up to `room` points. Returns how wide it is now.
    ///
    /// The words both lines start and end with stay. The ones between fade
    /// out, then the new ones fade in, and what's after them moves while
    /// there's nothing in its way.
    pub fn show(
        &mut self,
        ui: &Ui,
        (title, live): (&str, bool),
        (at, room): (Pos2, f32),
        font: &FontId,
        inks: Inks,
    ) -> f32 {
        let time = now(ui);
        let frame = ui.ctx().cumulative_frame_nr();
        let watched = self.frame.is_some_and(|last| last + 1 >= frame);
        self.frame = Some(frame);
        if watched && !prefers_reduced_motion(ui.ctx()) {
            self.step((title, live), time);
        } else {
            *self = Self {
                shown: title.to_owned(),
                since: time,
                live,
                frame: self.frame,
                time,
                ..Self::default()
            };
        }
        if !prefers_reduced_motion(ui.ctx()) {
            self.ask(ui.ctx(), time);
        }

        let mut new = layout(ui, &self.shown, font, room);
        let place = |galley: &Galley| pos2(at.x, at.y - galley.size().y / 2.0);
        let width = new.size().x;
        let Some(before) = &self.old else {
            let strong = strong(&new, self.live);
            let light = self.light;
            paint(&mut new, |glyph, x| {
                let base = if strong[glyph] { 1.0 } else { 0.0 };
                (ink(inks, base, light.over(x, width)), Vec2::ZERO)
            });
            ui.painter().galley(place(&new), new, inks.weak);
            return width;
        };

        let mut old = layout(ui, &before.words, font, room);
        let share = ((time - self.since) / CHANGE) as f32;
        let goes = smooth(share / GOES);
        let comes = smooth((share - GOES) / (1.0 - GOES));
        let old_width = old.size().x;
        // What follows makes way before longer words come, and closes up
        // after longer ones are gone.
        let moves = if width > old_width { goes } else { comes };
        let now_wide = old_width + (width - old_width) * moves;
        let (start, end) = match (old.rows.first(), new.rows.first()) {
            (Some(old), Some(new)) => alike(&old.row, &new.row),
            _ => (0, 0),
        };
        let (olds, news) = (strong(&old, before.live), strong(&new, self.live));
        let strength = |strong: bool| if strong { 1.0 } else { 0.0 };
        let light = self.light;
        let old_end = olds.len() - end;
        let new_end = news.len() - end;
        paint(&mut old, |glyph, x| {
            let color = if (start..old_end).contains(&glyph) {
                ink(inks, strength(olds[glyph]), light.over(x, now_wide)).gamma_multiply(1.0 - goes)
            } else {
                // The new line draws the words that stay.
                Color32::TRANSPARENT
            };
            (color, vec2(0.0, -RISES * goes))
        });
        paint(&mut new, |glyph, x| {
            let by = if glyph < new_end {
                0.0
            } else {
                now_wide - width
            };
            let base = if (start..new_end).contains(&glyph) {
                strength(news[glyph])
            } else {
                let before = if glyph < start {
                    glyph
                } else {
                    glyph - new_end + old_end
                };
                let (from, to) = (strength(olds[before]), strength(news[glyph]));
                from + (to - from) * smooth(share)
            };
            let color = ink(inks, base, light.over(x + by, now_wide));
            if (start..new_end).contains(&glyph) {
                (
                    color.gamma_multiply(comes),
                    vec2(0.0, RISES * (1.0 - comes)),
                )
            } else {
                (color, vec2(by, 0.0))
            }
        });
        for galley in [old, new] {
            ui.painter().galley(place(&galley), galley, inks.weak);
        }
        now_wide
    }

    /// Move on to `time`, when the line should say `title`.
    fn step(&mut self, (title, live): (&str, bool), time: f64) {
        self.light.step(live, (time - self.time).max(0.0));
        self.time = time;
        // A clock that went back must not hold the line up.
        self.since = self.since.min(time);
        let since = time - self.since;
        if since >= CHANGE {
            self.old = None;
        } else if let Some(old) = &mut self.old {
            old.gone = since / CHANGE >= f64::from(GOES);
        }
        if title == self.shown {
            self.live = live;
            self.next = None;
            return;
        }
        let next = self.next.get_or_insert_with(|| Next {
            title: title.to_owned(),
            since: time,
            stale: time,
        });
        if next.title != title {
            title.clone_into(&mut next.title);
            next.since = time;
        }
        // The end of a step, and what waits for you, only wait for the words
        // to be at rest.
        if self.old.is_none() && (!live || self.wait(time) <= 0.0) {
            self.old = Some(Old {
                words: std::mem::replace(&mut self.shown, title.to_owned()),
                live: std::mem::replace(&mut self.live, live),
                gone: false,
            });
            self.since = time;
            self.next = None;
        }
    }

    /// How long until the line may say what's under way now.
    fn wait(&self, time: f64) -> f64 {
        let Some(next) = &self.next else {
            return 0.0;
        };
        let lasts = (next.since + LASTS).min(next.stale + STALE);
        lasts.max(self.since + READ) - time
    }

    /// Ask for the next frame this line needs, if it needs one.
    fn ask(&self, ctx: &egui::Context, time: f64) {
        let fades = !self.live && self.light.strength > 0.0;
        if self.old.is_some() || fades {
            ctx.request_repaint();
            return;
        }
        let after = |seconds: f64| {
            ctx.request_repaint_after(Duration::from_secs_f64(seconds.max(0.001)));
        };
        if self.next.is_some() {
            after(self.wait(time));
        }
        if self.live {
            after((RESTS - self.light.at).max(TICK));
        }
    }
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

/// Which glyphs of a line are in the strong ink: what each thing it lists
/// was done to. A line under way is weak all through, and the light picks it
/// out.
fn strong(galley: &Galley, live: bool) -> Vec<bool> {
    let Some(row) = galley.rows.first() else {
        return Vec::new();
    };
    let mut strong = false;
    let glyphs = row.row.glyphs.iter().map(|glyph| {
        match glyph.chr {
            PART => strong = !live,
            NEXT => strong = false,
            _ => {}
        }
        strong
    });
    glyphs.collect()
}

/// The ink that is `strong` of the way to the strong one, under `light`.
fn ink(inks: Inks, strong: f32, light: f32) -> Color32 {
    let base = mix(inks.weak, inks.strong, strong);
    if light > 0.0 {
        mix(base, inks.strong, light * LIGHT)
    } else {
        base
    }
}

/// Give each glyph of a line the color `look` says, and move it by as much.
/// `look` gets the glyph and where its middle is.
fn paint(galley: &mut Arc<Galley>, mut look: impl FnMut(usize, f32) -> (Color32, Vec2)) {
    let Some(row) = row(galley) else {
        return;
    };
    for glyph in 0..row.glyphs.len() {
        let at = &row.glyphs[glyph];
        let (color, by) = look(glyph, at.pos.x + at.advance_width / 2.0);
        for vertex in vertices(row, glyph..glyph + 1) {
            let vertex = &mut row.visuals.mesh.vertices[vertex];
            vertex.color = color;
            vertex.pos += by;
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
    // The space before what a step was done to is wider once it's done.
    let before = |row: &Row| {
        let at = row.glyphs.len() - end;
        at > start && glyph(row, at - 1).is_whitespace()
    };
    let word = if before(old) && before(new) {
        end
    } else {
        word
    };
    let whole = end == old.glyphs.len() - start || end == new.glyphs.len() - start;
    (start, if whole { end } else { word })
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
        // So do they when the space after them changes.
        assert_eq!(
            parts("Reading A.md", "Read\u{2002}A.md"),
            ["", "Reading ", "Read\u{2002}", "A.md"]
        );
    }

    const INKS: Inks = Inks {
        weak: Color32::from_gray(120),
        strong: Color32::from_gray(20),
    };

    /// A line on a screen of its own, at 60 frames a second.
    struct Screen {
        ctx: egui::Context,
        line: Line,
        time: f64,
        room: f32,
        /// How wide the line said it is, and what it should be at rest.
        width: f32,
        full: f32,
        /// When it wants the next frame.
        next: Duration,
        /// The galleys it drew, with their places.
        drawn: Vec<(Pos2, Arc<Galley>)>,
    }

    impl Screen {
        fn new() -> Self {
            let ctx = egui::Context::default();
            // egui asks for a few frames of its own at the start.
            for _ in 0..3 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
                output.textures_delta.clear();
            }
            Self {
                ctx,
                line: Line::default(),
                time: 10.0,
                room: 600.0,
                width: 0.0,
                full: 0.0,
                next: Duration::MAX,
                drawn: Vec::new(),
            }
        }

        fn frame(&mut self, title: &str, live: bool) -> &str {
            self.after(1.0 / 60.0, title, live)
        }

        /// Draw a frame `seconds` after the last one.
        fn after(&mut self, seconds: f64, title: &str, live: bool) -> &str {
            self.time += seconds;
            let input = egui::RawInput {
                time: Some(self.time),
                ..Default::default()
            };
            let font = FontId::proportional(14.0);
            let mut output = self.ctx.run_ui(input, |ui| {
                self.full = width(ui, title, &font, self.room);
                let place = (pos2(20.0, 20.0), self.room);
                self.width = self.line.show(ui, (title, live), place, &font, INKS);
            });
            output.textures_delta.clear();
            let viewport = &output.viewport_output[&egui::ViewportId::ROOT];
            self.next = viewport.repaint_delay;
            self.drawn = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some((text.pos, text.galley.clone())),
                    _ => None,
                })
                .collect();
            self.line.words()
        }

        /// Draw frames for `seconds`. Returns what the line said on each.
        fn play(&mut self, seconds: f64, title: &str, live: bool) -> Vec<String> {
            (0..(seconds * 60.0).round() as usize)
                .map(|_| self.frame(title, live).to_owned())
                .collect()
        }

        /// The characters that show, each galley's on its own, with how
        /// strong their ink is.
        fn seen(&self) -> Vec<(String, u8)> {
            let mut seen = Vec::new();
            for (_, galley) in &self.drawn {
                let row = &galley.rows[0].row;
                let mut text = (String::new(), 0);
                for glyph in 0..row.glyphs.len() {
                    let inks = vertices(row, glyph..glyph + 1)
                        .map(|vertex| row.visuals.mesh.vertices[vertex].color.a());
                    let ink = inks.max().unwrap_or(0);
                    if ink > 0 {
                        text.0.push(row.glyphs[glyph].chr);
                        text.1 = text.1.max(ink);
                    }
                }
                if !text.0.is_empty() {
                    seen.push(text);
                }
            }
            seen
        }

        /// The line reads as one that never changed.
        fn assert_rests(&mut self, title: &str) {
            // egui draws one frame more than it's asked for.
            self.frame(title, false);
            let mut other = Self::new();
            other.room = self.room;
            other.after(self.time - other.time, title, false);
            assert_eq!(self.line.words(), title);
            assert_eq!(self.width, self.full);
            assert_eq!(self.next, Duration::MAX, "it asks for no frames");
            let meshes = |screen: &Self| -> Vec<_> {
                let rows = screen.drawn.iter();
                rows.map(|(at, galley)| {
                    let vertices = &galley.rows[0].row.visuals.mesh.vertices;
                    let looks = vertices.iter().map(|vertex| (vertex.pos, vertex.color));
                    (*at, looks.collect::<Vec<_>>())
                })
                .collect()
            };
            assert_eq!(meshes(self), meshes(&other));
        }
    }

    #[test]
    fn the_first_words_are_there_at_once() {
        let mut screen = Screen::new();
        assert_eq!(screen.frame("Read 3 files", false), "Read 3 files");
        screen.assert_rests("Read 3 files");
    }

    #[test]
    fn what_ends_at_once_never_shows() {
        let mut screen = Screen::new();
        screen.play(2.0, "Thinking", true);
        let mut said = screen.play(0.1, "Reading A.md", true);
        said.extend(screen.play(2.0, "Searching the web", true));
        assert!(!said.contains(&"Reading A.md".to_owned()), "{said:?}");
        assert_eq!(said.last().unwrap(), "Searching the web");
        // Nor does anything move when the words come back.
        screen.play(0.1, "Reading A.md", true);
        for _ in 0..120 {
            screen.frame("Searching the web", true);
            assert!(screen.line.old.is_none());
        }
    }

    #[test]
    fn what_lasts_shows_within_a_second_and_stays() {
        let mut screen = Screen::new();
        screen.play(0.1, "Thinking", true);
        let said = screen.play(1.0, "Reading A.md", true);
        assert_eq!(said.last().unwrap(), "Reading A.md");
        // Many short ones in a row still move the line on, and each stays.
        let mut said = Vec::new();
        for file in 0..60 {
            said.extend(screen.play(0.1, &format!("Reading {file}.md"), true));
        }
        let stays: Vec<usize> = said.chunk_by(|a, b| a == b).map(<[_]>::len).collect();
        assert!(stays.len() > 2, "{stays:?}");
        let whole = &stays[1..stays.len() - 1];
        assert!(whole.iter().all(|frames| *frames > 35), "{stays:?}");
    }

    #[test]
    fn an_end_and_what_waits_for_you_show_promptly() {
        for title in ["Read\u{2002}3 files", "Run\u{2002}a command"] {
            let mut screen = Screen::new();
            screen.play(1.0, "Thinking", true);
            screen.play(0.35, "Reading A.md", true);
            assert!(screen.line.old.is_some(), "it's still changing");
            screen.play(0.6, title, false);
            screen.assert_rests(title);
        }
    }

    #[test]
    fn old_words_go_before_new_ones_come() {
        for (old, new) in [
            ("Thinking", "Searching the web"),
            ("Read 3 files", "Read 12 files"),
            ("Ran 2 commands \u{b7} Read 1 file", "Read 2 files"),
            ("Thinking", "Thinking \u{b7} Checking the dates"),
        ] {
            let mut screen = Screen::new();
            screen.play(1.0, old, false);
            let before = screen.width;
            screen.frame(new, false);
            assert_eq!(screen.line.words(), old);
            assert_eq!(screen.width, before);
            let letters = |text: &str| text.replace([' ', '\u{2002}'], "");
            let shown: String = screen.seen().into_iter().map(|(text, _)| text).collect();
            let mut shown: Vec<char> = letters(&shown).chars().collect();
            // egui draws some pairs of letters, such as `fi`, as one.
            let whole: Vec<char> = rows(old, old).0.rows[0]
                .row
                .glyphs
                .iter()
                .filter(|glyph| !glyph.uv_rect.is_nothing())
                .map(|glyph| glyph.chr)
                .collect();
            let mut wanted = whole;
            shown.sort_unstable();
            wanted.sort_unstable();
            assert_eq!(shown, wanted, "only the old words show");
            let mut last = before;
            while screen.line.old.is_some() {
                screen.frame(new, false);
                // These two have no word in common, so only one line shows.
                if new == "Searching the web" {
                    let seen = screen.seen();
                    assert!(seen.len() <= 1, "both show: {seen:?}");
                }
                assert!((screen.width - last).abs() < 60.0, "the width jumps");
                let (low, high) = (before.min(screen.full), before.max(screen.full));
                assert!((low..=high).contains(&screen.width));
                last = screen.width;
            }
            screen.assert_rests(new);
        }
    }

    #[test]
    fn words_that_change_all_the_time_end_on_the_last_ones() {
        let mut screen = Screen::new();
        for frame in 0..60 {
            screen.frame(&format!("Read {frame} files"), frame % 3 != 0);
        }
        screen.play(1.0, "Read 60 files", false);
        screen.assert_rests("Read 60 files");
    }

    #[test]
    fn with_less_motion_the_words_are_there_at_once() {
        for during in [false, true] {
            let mut screen = Screen::new();
            if during {
                screen.play(1.0, "Thinking", true);
                screen.play(0.3, "Searching the web", true);
                assert!(screen.line.old.is_some());
            }
            screen
                .ctx
                .all_styles_mut(|style| style.animation_time = 0.0);
            for title in ["Searching the web", "Reading A.md", "Read\u{2002}A.md"] {
                // A step under way has no light and asks for nothing either.
                assert_eq!(screen.frame(title, true), title);
                screen.frame(title, true);
                assert_eq!(screen.next, Duration::MAX);
                assert_eq!(screen.width, screen.full);
                assert_eq!(screen.frame(title, false), title);
                screen.assert_rests(title);
            }
        }
    }

    #[test]
    fn any_words_in_any_room_change_and_come_to_rest() {
        let titles = [
            "",
            "\u{1f331}",
            "Lu\u{a0}: «\u{a0}Jardin\u{a0}»",
            "البحث في الويب · قراءة",
            "Read\u{2002}3 files \u{b7} Ran\u{2002}a command",
            "\u{b7}\u{b7}",
            "\u{2002}",
            "霜の日を確認中",
            "a\nb",
            "e\u{301} \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            "Reading a file with a very long name that has no end.md",
        ];
        for room in [600.0, 90.0, 24.0, 1.0] {
            for old in titles {
                for new in titles {
                    let mut screen = Screen::new();
                    screen.room = room;
                    screen.frame(old, true);
                    screen.play(1.2, new, true);
                    screen.play(0.7, new, false);
                    screen.assert_rests(new);
                }
            }
        }
    }

    #[test]
    fn a_line_under_way_draws_now_and_then() {
        let mut screen = Screen::new();
        let (mut frames, mut lit) = (0, 0);
        let start = screen.time;
        screen.frame("Reading A.md", true);
        while screen.time < start + 10.0 {
            assert!(
                screen.next >= Duration::from_millis(30),
                "{:?}",
                screen.next
            );
            assert!(screen.next < Duration::from_secs(1), "it goes on");
            screen.after(screen.next.as_secs_f64(), "Reading A.md", true);
            frames += 1;
            let row = &screen.drawn[0].1.rows[0].row;
            let inks = row.visuals.mesh.vertices.iter().map(|vertex| vertex.color);
            lit += usize::from(inks.into_iter().any(|ink| ink != INKS.weak));
        }
        assert!(frames < 240, "{frames} frames in ten seconds");
        assert!(lit > 100, "the light passes: {lit}");
        // Once the step ends, it rests.
        screen.play(0.5, "Reading A.md", false);
        screen.assert_rests("Reading A.md");
    }
}
