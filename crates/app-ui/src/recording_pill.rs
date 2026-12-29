//! The pill that shows a recording from any app: a ribbon in Noura's
//! lavender that moves with your voice, then curls into a ring while your
//! words become text. It draws in a small transparent window of its own,
//! above the other apps, and decides nothing: [`Look`] says what to show.
//!
//! Everything that moves sits on a spring, so a state that changes midway
//! goes on from where the last one was. With less motion, the pill fades
//! in place and the ribbon keeps one shape, which fills with color while
//! Noura hears you.

use egui::{
    Align2, Color32, Mesh, Painter, Pos2, Rect, Shadow, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};

use crate::common::mix;
use crate::theme::{HAIRLINE, Palette, SPACE_16, Weight, font, prefers_reduced_motion};

/// The window the pill draws in, in points: the widest pill with room for
/// its shadow.
pub const WINDOW: Vec2 = vec2(320.0, 84.0);
/// From the window's edge at the screen's edge to the pill.
pub const INSET: f32 = SPACE_16;

const HEIGHT: f32 = 36.0;
/// The ribbon's length.
const RIBBON: f32 = 68.0;
/// How far the ribbon swings from its middle at the loudest.
const SWING: f32 = 11.5;
const POINTS: usize = 72;

/// The edge of the screen the pill sits at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

/// Where the recording is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase<'a> {
    /// The microphone is opening: the ribbon shows, still and grey.
    Starting,
    /// The microphone's sound arrives. `level` is how loud your voice is,
    /// from 0 to 1.
    Listening { level: f32 },
    /// Noura turns what you said into text.
    Transcribing,
    /// Why no text comes, in two or three words.
    Message { text: &'a str, problem: bool },
    /// Over: the pill leaves.
    Gone,
}

/// What the pill shows now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look<'a> {
    pub phase: Phase<'a>,
    /// Seconds recorded, for a recording that goes on with the keys up.
    pub hands_free: Option<u32>,
    /// Another recording waits for this one's text.
    pub next: bool,
    /// A word in place of the time, as for a preview.
    pub label: Option<&'a str>,
    pub edge: Edge,
}

/// A value that moves to its target without overshooting.
#[derive(Debug, Clone, Copy)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    const fn new(at: f32) -> Self {
        Self { at, speed: 0.0 }
    }

    /// Move toward `target` for `dt` seconds. `response` is about how long
    /// the whole way takes.
    fn step(&mut self, target: f32, response: f32, dt: f32) {
        let omega = std::f32::consts::TAU / response;
        let away = self.at - target;
        let push = (self.speed + omega * away) * dt;
        let fall = (-omega * dt).exp();
        self.at = target + (away + push) * fall;
        self.speed = (self.speed - omega * push) * fall;
    }
}

/// The pill between frames.
#[derive(Debug, Clone)]
pub struct RecordingPill {
    presence: Spring,
    width: Spring,
    /// 0 for the ribbon laid flat, 1 for the ring.
    curl: Spring,
    /// 0 for a grey ribbon, 1 for a lavender one.
    lit: Spring,
    level: Spring,
    /// How much of the ribbon's length shows.
    reach: Spring,
    /// How much of the time, the label or the message shows.
    words: Spring,
    next: Spring,
    problem: f32,
    flow: f32,
    turn: f32,
    /// The words that show, kept while they fade.
    said: String,
    /// The width the pill moves to.
    toward: f32,
    shown: bool,
}

impl Default for RecordingPill {
    fn default() -> Self {
        Self {
            presence: Spring::new(0.0),
            width: Spring::new(96.0),
            curl: Spring::new(0.0),
            lit: Spring::new(0.0),
            level: Spring::new(0.0),
            reach: Spring::new(1.0),
            words: Spring::new(0.0),
            next: Spring::new(0.0),
            problem: 0.0,
            flow: 0.0,
            turn: 0.0,
            said: String::new(),
            toward: 96.0,
            shown: false,
        }
    }
}

/// The ribbon's colors: its two ends, and the side that faces away.
struct Ink {
    deep: Color32,
    pale: Color32,
    back: Color32,
    quiet: Color32,
}

impl Ink {
    fn of(dark: bool, palette: &Palette) -> Self {
        let rgb = Color32::from_rgb;
        if dark {
            Self {
                deep: rgb(0x85, 0x70, 0xff),
                pale: rgb(0xd9, 0xc8, 0xff),
                back: rgb(0x5b, 0x48, 0xd6),
                quiet: mix(palette.surface, palette.muted_foreground, 0.6),
            }
        } else {
            Self {
                deep: rgb(0x62, 0x4b, 0xe6),
                pale: rgb(0xa9, 0x86, 0xf7),
                back: rgb(0x9b, 0x8c, 0xf2),
                quiet: mix(palette.surface, palette.muted_foreground, 0.5),
            }
        }
    }
}

impl RecordingPill {
    /// Draw the pill as `look` says, `dt` seconds after the last frame.
    /// Returns whether it still shows, so the window can go once it
    /// doesn't.
    pub fn show(&mut self, ui: &egui::Ui, look: &Look<'_>, dt: f32) -> bool {
        let shows = self.step(ui.painter(), look, dt);
        if shows {
            self.paint(ui.painter(), ui.max_rect(), look);
        }
        shows
    }

    /// Draw the pill in `area` as it is `time` seconds after it began to
    /// follow `look`, for a picture that keeps nothing between frames.
    pub(crate) fn replay<'a>(
        painter: &Painter,
        area: Rect,
        time: f32,
        look: impl Fn(f32) -> Look<'a>,
    ) {
        const FRAME: f32 = 1.0 / 60.0;
        let mut pill = Self::default();
        let mut shows = false;
        let frames = (time / FRAME).round() as usize;
        for frame in 1..=frames {
            shows = pill.step(painter, &look(frame as f32 * FRAME), FRAME);
        }
        if shows {
            pill.paint(painter, area, &look(frames as f32 * FRAME));
        }
    }

    /// Move on by `dt` seconds. Returns whether the pill still shows.
    fn step(&mut self, painter: &Painter, look: &Look<'_>, dt: f32) -> bool {
        let still = prefers_reduced_motion(painter.ctx());
        let dt = dt.clamp(0.0, 0.05);
        let gone = look.phase == Phase::Gone;
        if !self.shown && !gone {
            *self = Self {
                shown: true,
                ..Self::default()
            };
        }

        let time = look.hands_free.map(clock);
        let words = match look.phase {
            Phase::Message { text, .. } => Some(text.to_owned()),
            Phase::Starting | Phase::Listening { .. } => {
                look.label.map(str::to_owned).or_else(|| time.clone())
            }
            _ => None,
        };
        if let Some(words) = &words {
            self.said.clone_from(words);
        }
        let said_width = if ticking(look) {
            digits_width(&self.said)
        } else {
            self.text_width(painter)
        };

        let (level, lit, curl, reach) = match look.phase {
            Phase::Starting => (0.0, 0.0, 0.0, 1.0),
            Phase::Listening { level } => (level.clamp(0.0, 1.0), 1.0, 0.0, 1.0),
            Phase::Transcribing => (0.0, 1.0, 1.0, 1.0),
            Phase::Message { .. } => (0.0, 0.0, 0.0, 0.16),
            Phase::Gone => (0.0, self.lit.at, self.curl.at.round(), self.reach.at),
        };
        let width = match look.phase {
            Phase::Transcribing if look.next => HEIGHT + 16.0,
            Phase::Transcribing => HEIGHT,
            Phase::Message { .. } => 14.0 + RIBBON * 0.16 + 8.0 + said_width + 16.0,
            Phase::Gone => self.width.at,
            _ if words.is_some() => 14.0 + RIBBON + 10.0 + said_width + 16.0,
            _ => 14.0 + RIBBON + 14.0,
        };

        // It comes quickly, since you just pressed a key, and leaves a
        // little slower than that.
        self.presence.step(
            if gone { 0.0 } else { 1.0 },
            if gone { 0.26 } else { 0.2 },
            dt,
        );
        let quick = |spring: &mut Spring, target: f32, response: f32| {
            if still {
                *spring = Spring::new(target);
            } else {
                spring.step(target, response, dt);
            }
        };
        if self.presence.at < 0.02 && !gone {
            self.width = Spring::new(width);
        }
        self.toward = width;
        quick(&mut self.width, width, 0.34);
        quick(&mut self.curl, curl, 0.38);
        quick(&mut self.reach, reach, 0.3);
        // A voice jumps up and settles down.
        let louder = level > self.level.at;
        self.level.step(level, if louder { 0.11 } else { 0.34 }, dt);
        let heard = if still && matches!(look.phase, Phase::Listening { .. }) {
            0.35 + 0.65 * (self.level.at * 2.2).min(1.0)
        } else {
            lit
        };
        self.lit.step(heard, 0.24, dt);
        self.words
            .step(if words.is_some() { 1.0 } else { 0.0 }, 0.22, dt);
        self.next.step(if look.next { 1.0 } else { 0.0 }, 0.26, dt);
        let problem = matches!(look.phase, Phase::Message { problem: true, .. });
        if !gone {
            let toward = if problem { 1.0 } else { 0.0 };
            self.problem += (toward - self.problem) * (1.0 - (-dt / 0.06).exp());
        }
        if !still {
            // The wave runs on while you speak and nearly rests in between.
            self.flow += dt * (1.1 + 6.4 * self.level.at);
            if curl > 0.5 {
                self.turn += dt * 4.6 * (self.curl.at * 2.0 - 1.0).clamp(0.0, 1.0);
            } else {
                // A ring that opens turns on to where the ribbon lies flat.
                let level = (self.turn / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                self.turn += (level - self.turn) * (1.0 - (-dt / 0.07).exp());
            }
        }

        if gone && self.presence.at < 0.01 {
            *self = Self::default();
            return false;
        }
        true
    }

    fn text_width(&self, painter: &Painter) -> f32 {
        let id = font(painter.ctx(), 13.0, Weight::Medium);
        painter
            .layout_no_wrap(self.said.clone(), id, Color32::WHITE)
            .size()
            .x
    }

    fn paint(&self, painter: &Painter, area: Rect, look: &Look<'_>) {
        let ctx = painter.ctx();
        let still = prefers_reduced_motion(ctx);
        let presence = self.presence.at.clamp(0.0, 1.0);
        let ticking = ticking(look);
        let palette = Palette::of(ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        let ink = Ink::of(dark, &palette);

        // It grows from the edge it sits at.
        let size = if still { 1.0 } else { 0.9 + 0.1 * presence };
        let slide = if still { 0.0 } else { (1.0 - presence) * 8.0 };
        let middle = match look.edge {
            Edge::Top => area.top() + INSET + HEIGHT / 2.0 - slide,
            Edge::Bottom => area.bottom() - INSET - HEIGHT / 2.0 + slide,
        };
        let center = pos2(area.center().x, middle);
        let shown = Rect::from_center_size(center, vec2(self.width.at, HEIGHT) * size);
        let radius = shown.height() / 2.0;
        let fade = |color: Color32| color.gamma_multiply(presence);

        for (offset, blur, alpha) in if dark {
            [(6, 18, 90), (1, 3, 70)]
        } else {
            [(6, 18, 34), (1, 3, 26)]
        } {
            let shadow = Shadow {
                offset: [0, offset],
                blur,
                spread: 0,
                color: Color32::from_black_alpha((alpha as f32 * presence) as u8),
            };
            painter.add(shadow.as_shape(shown, radius));
        }
        let fill = if dark {
            palette.surface
        } else {
            palette.control
        };
        painter.rect_filled(shown, radius, fade(fill));
        let edge = if dark {
            Color32::from_white_alpha(34)
        } else {
            Color32::from_black_alpha(22)
        };
        painter.rect_stroke(
            shown,
            radius,
            Stroke::new(HAIRLINE, fade(edge)),
            StrokeKind::Inside,
        );

        // The ribbon sits in the middle, or left of its words or of the
        // mark that says another recording waits.
        let curl = self.curl.at.clamp(0.0, 1.0);
        let reach = self.reach.at.clamp(0.0, 1.0);
        let beside = shown.left() + (14.0 + RIBBON * reach / 2.0) * size;
        let alone = shown.center().x - 8.0 * self.next.at * size;
        let words = self.words.at.clamp(0.0, 1.0);
        let ribbon = pos2(alone + (beside - alone) * words, center.y);
        self.ribbon(painter, ribbon, size, presence, &ink, &palette, still);

        if self.next.at > 0.01 {
            let grown = self.next.at.clamp(0.0, 1.0);
            painter.circle_filled(
                pos2(ribbon.x + 21.0 * size, center.y),
                2.5 * size * (0.6 + 0.4 * grown),
                fade(ink.quiet).gamma_multiply(grown * curl),
            );
        }

        // Words come once the pill has room for them.
        let room = ((self.width.at / self.toward - 0.82) / 0.14).clamp(0.0, 1.0);
        let words = (words * 1.6 - 0.6).max(0.0) * room;
        if words > 0.0 && !self.said.is_empty() {
            let gap = if ticking { 10.0 } else { 9.0 };
            let left = pos2(
                shown.left() + (14.0 + RIBBON * reach + gap) * size,
                center.y,
            );
            let clip = painter.with_clip_rect(shown.shrink2(vec2(6.0, 0.0)));
            if ticking {
                let color = fade(palette.muted_foreground).gamma_multiply(words);
                digits(&clip, ctx, left, &self.said, color);
            } else {
                let color = if look.label.is_some() {
                    palette.muted_foreground
                } else {
                    palette.foreground
                };
                clip.text(
                    left,
                    Align2::LEFT_CENTER,
                    &self.said,
                    font(ctx, 13.0, Weight::Medium),
                    fade(color).gamma_multiply(words),
                );
            }
        }
    }

    /// The ribbon around `center`: two edges that swing past each other,
    /// with the front in a gradient and the back a shade apart where they
    /// cross, or the ring they close into.
    #[allow(clippy::too_many_arguments)]
    fn ribbon(
        &self,
        painter: &Painter,
        center: Pos2,
        size: f32,
        presence: f32,
        ink: &Ink,
        palette: &Palette,
        still: bool,
    ) {
        let curl = self.curl.at.clamp(0.0, 1.0);
        let lit = self.lit.at.clamp(0.0, 1.0);
        // Halfway to a ring, a ribbon this long would reach past the pill.
        let gather = 1.0 - 0.42 * (curl * std::f32::consts::PI).sin();
        let length = RIBBON * self.reach.at.clamp(0.0, 1.0) * gather;
        let level = if still {
            0.5
        } else {
            self.level.at.clamp(0.0, 1.0)
        };
        // The short mark beside a message lies straight.
        let flat = (1.0 - curl).powi(2) * ((self.reach.at - 0.2) / 0.8).clamp(0.0, 1.0);
        // At rest the edges lie a breath apart, so the line still reads as
        // a ribbon.
        let swing = SWING * flat * (0.1 * lit + 0.9 * level.powf(0.62));
        let quiet = mix(ink.quiet, palette.destructive, self.problem);

        let bend = curl * std::f32::consts::TAU / length.max(1.0);
        let mut line = Vec::with_capacity(POINTS);
        for index in 0..POINTS {
            let s = index as f32 / (POINTS - 1) as f32 * 2.0 - 1.0;
            let along = s * length / 2.0;
            let (point, normal) = if bend < 1e-4 {
                (vec2(along, 0.0), vec2(0.0, 1.0))
            } else {
                let angle = bend * along;
                (
                    vec2(angle.sin() / bend, (1.0 - angle.cos()) / bend),
                    vec2(-angle.sin(), angle.cos()),
                )
            };
            line.push((s, point, normal));
        }
        let deepest = line.iter().map(|(_, point, _)| point.y).fold(0.0, f32::max);
        let drop = deepest / 2.0;
        let (sin, cos) = self.turn.sin_cos();
        let turned = |v: Vec2| vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);

        let mut front = Vec::with_capacity(POINTS);
        let mut back = Vec::with_capacity(POINTS);
        let mut colors = Vec::with_capacity(POINTS);
        let mut widths = Vec::with_capacity(POINTS);
        for (s, point, normal) in line {
            // Still at both ends, fullest in the middle.
            let hold = (1.0 - s * s).max(0.0).powf(1.3);
            let one = (s * 4.1 - self.flow).sin() + 0.32 * (s * 7.3 - self.flow * 1.7 + 0.8).sin();
            let two =
                (s * 4.1 - self.flow - 1.45).sin() * 0.82 - 0.3 * (s * 6.1 - self.flow * 1.3).sin();
            let place = |offset: f32| {
                let spot = vec2(point.x, point.y - drop) + normal * offset;
                center + turned(spot) * size
            };
            front.push(place(one * hold * swing / 1.2));
            back.push(place(two * hold * swing / 1.2));
            let t = (s + 1.0) / 2.0;
            // In the ring the ribbon fades behind its bright end.
            let trail = 1.0 - curl * (1.0 - t.powf(1.4)) * 0.94;
            let color = mix(quiet, mix(ink.deep, ink.pale, t), lit);
            colors.push(color.gamma_multiply(presence * trail));
            widths.push((1.25 + curl * (0.35 * t + 0.1)) * size);
        }

        let backs: Vec<Color32> = colors
            .iter()
            .map(|color| {
                mix(
                    *color,
                    ink.back.gamma_multiply(presence),
                    0.75 * lit * (1.0 - curl),
                )
            })
            .collect();
        if swing > 0.5 {
            painter.add(Shape::mesh(between(&front, &back, &colors, &backs)));
        }
        let pixel = 1.0 / painter.ctx().pixels_per_point();
        painter.add(Shape::mesh(strip(&back, &widths, &backs, pixel)));
        painter.add(Shape::mesh(strip(&front, &widths, &colors, pixel)));
        for end in [0, POINTS - 1] {
            painter.circle_filled(front[end], widths[end], colors[end]);
        }
    }
}

/// The surface between a ribbon's two edges. It shows its front where
/// `front` runs above `back`, and its back past each crossing.
fn between(front: &[Pos2], back: &[Pos2], faces: &[Color32], backs: &[Color32]) -> Mesh {
    let mut mesh = Mesh::default();
    for index in 0..front.len() - 1 {
        let facing = front[index].y + front[index + 1].y <= back[index].y + back[index + 1].y;
        let (color, next) = if facing {
            (faces[index], faces[index + 1])
        } else {
            (backs[index], backs[index + 1])
        };
        let base = mesh.vertices.len() as u32;
        let near = if facing { 0.92 } else { 0.8 };
        let far = if facing { 0.55 } else { 0.62 };
        mesh.colored_vertex(front[index], color.gamma_multiply(near));
        mesh.colored_vertex(back[index], color.gamma_multiply(far));
        mesh.colored_vertex(front[index + 1], next.gamma_multiply(near));
        mesh.colored_vertex(back[index + 1], next.gamma_multiply(far));
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 2, base + 1, base + 3);
    }
    mesh
}

/// A line through `points` with a width and a color at each, softened by
/// a pixel at both sides.
fn strip(points: &[Pos2], widths: &[f32], colors: &[Color32], pixel: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let last = points.len() - 1;
    for index in 0..=last {
        let along = points[(index + 1).min(last)] - points[index.saturating_sub(1)];
        let side = along.normalized().rot90();
        let (inner, outer) = (
            (widths[index] - pixel / 2.0).max(0.0),
            widths[index] + pixel / 2.0,
        );
        for (offset, color) in [
            (-outer, Color32::TRANSPARENT),
            (-inner, colors[index]),
            (inner, colors[index]),
            (outer, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(points[index] + side * offset, color);
        }
        if index > 0 {
            let base = (index as u32 - 1) * 4;
            for lane in 0..3 {
                let [a, b] = [base + lane, base + lane + 1];
                mesh.add_triangle(a, b, a + 4);
                mesh.add_triangle(a + 4, b, b + 4);
            }
        }
    }
    mesh
}

/// Whether the words are the time, which counts.
fn ticking(look: &Look<'_>) -> bool {
    look.label.is_none() && !matches!(look.phase, Phase::Message { .. })
}

/// `seconds` as minutes and seconds.
fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

const DIGIT: f32 = 7.8;
const COLON: f32 = 4.2;

fn digits_width(text: &str) -> f32 {
    text.chars()
        .map(|c| if c == ':' { COLON } else { DIGIT })
        .sum()
}

/// `text` with every digit as wide as the next, so the time doesn't shake
/// as it counts.
fn digits(painter: &Painter, ctx: &egui::Context, left: Pos2, text: &str, color: Color32) {
    let mut x = left.x;
    for c in text.chars() {
        let width = if c == ':' { COLON } else { DIGIT };
        painter.text(
            pos2(x + width / 2.0, left.y),
            Align2::CENTER_CENTER,
            c,
            font(ctx, 13.0, Weight::Medium),
            color,
        );
        x += width;
    }
}
