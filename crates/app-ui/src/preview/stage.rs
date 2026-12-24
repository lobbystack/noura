//! What a clip is painted with: a small stage 320 by 180 points, the
//! app's own type, icons and controls on it, and a clock.

use egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2,
    emath::TSTransform, pos2, vec2,
};

use crate::{
    common::mix,
    icons::{self, Icon},
    recording_pill::{Look, RecordingPill, WINDOW},
    theme::{BODY_SIZE, HAIRLINE, Palette, Weight, font, tracking},
};

/// The stage's size in points, at full scale.
pub(super) const SIZE: Vec2 = vec2(320.0, 180.0);

/// Let `add` paint something of the app at its own size from `corner`, on
/// `painter`'s layer and within the rectangle it gets, and then shrink that
/// by `scale` with the stage.
pub(super) fn shrunk(
    ctx: &egui::Context,
    painter: &Painter,
    corner: Pos2,
    scale: f32,
    add: impl FnOnce(Rect),
) {
    let shrink = TSTransform::from_translation(corner.to_vec2())
        * TSTransform::from_scaling(scale)
        * TSTransform::from_translation(-corner.to_vec2());
    let layer = painter.layer_id();
    let next = || ctx.graphics_mut(|list| list.entry(layer).next_idx());
    let from = next();
    add(shrink.inverse() * painter.clip_rect());
    let to = next();
    ctx.graphics_mut(|list| list.entry(layer).transform_range(from, to, shrink));
}

/// A clip's picture at one moment. Positions and sizes are in the stage's
/// points; the stage scales them, text included, so a smaller card's clip
/// stays sharp.
pub(super) struct Stage<'a> {
    painter: Painter,
    ui: &'a Ui,
    origin: Pos2,
    scale: f32,
    /// Seconds since the clip began.
    pub(super) time: f32,
    pub(super) palette: Palette,
    opacity: f32,
}

impl<'a> Stage<'a> {
    pub(super) fn new(ui: &'a Ui, rect: Rect, time: f32) -> Self {
        Self {
            painter: ui.painter_at(rect),
            ui,
            origin: rect.min,
            scale: rect.width() / SIZE.x,
            time,
            palette: Palette::of(ui.ctx()),
            opacity: 1.0,
        }
    }

    pub(super) fn ctx(&self) -> &egui::Context {
        self.ui.ctx()
    }

    pub(super) fn dark(&self) -> bool {
        self.ui.visuals().dark_mode
    }

    /// Paint what `add` paints at `opacity`.
    pub(super) fn faded(&mut self, opacity: f32, add: impl FnOnce(&mut Self)) {
        if opacity <= 0.0 {
            return;
        }
        let before = self.opacity;
        self.opacity = before * opacity.min(1.0);
        add(self);
        self.opacity = before;
    }

    /// How far along something is that starts at `from` and takes `over`
    /// seconds, from 0 to 1, slowing into its end.
    pub(super) fn eased(&self, from: f32, over: f32) -> f32 {
        egui::emath::easing::cubic_out(((self.time - from) / over).clamp(0.0, 1.0))
    }

    /// Whether the clock is between `from` and `to`.
    pub(super) fn within(&self, from: f32, to: f32) -> bool {
        (from..to).contains(&self.time)
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    pub(super) fn rect(&self, rect: Rect, radius: f32, fill: Color32, edge: Option<Color32>) {
        let rect = Rect::from_min_max(
            self.at(rect.left(), rect.top()),
            self.at(rect.right(), rect.bottom()),
        );
        self.painter.rect(
            rect,
            CornerRadius::same((radius * self.scale).round() as u8),
            fill.gamma_multiply(self.opacity),
            edge.map_or(Stroke::NONE, |color| {
                Stroke::new(HAIRLINE, color.gamma_multiply(self.opacity))
            }),
            egui::StrokeKind::Inside,
        );
    }

    /// A soft shadow under `rect`, as a card or a popover has.
    pub(super) fn shadow(&self, rect: Rect, radius: u8, shadow: egui::Shadow) {
        let rect = Rect::from_min_max(
            self.at(rect.left(), rect.top()),
            self.at(rect.right(), rect.bottom()),
        );
        let shadow = egui::Shadow {
            color: shadow.color.gamma_multiply(self.opacity),
            ..shadow
        };
        self.painter
            .add(shadow.as_shape(rect, CornerRadius::same(radius)));
    }

    /// `text` from `x`, centered on `middle`. Returns where it ends.
    pub(super) fn text(&self, x: f32, middle: f32, text: &str, style: Text) -> f32 {
        let galley = self.galley(text, style, f32::INFINITY);
        let size = galley.size();
        let at = match style.align {
            Align2::RIGHT_CENTER => self.at(x, middle) - vec2(size.x, size.y / 2.0),
            Align2::CENTER_CENTER => self.at(x, middle) - size / 2.0,
            _ => self.at(x, middle) - vec2(0.0, size.y / 2.0),
        };
        self.painter
            .galley(at, galley, style.color.gamma_multiply(self.opacity));
        x + size.x / self.scale
    }

    /// `text` from its top left corner, wrapped at `width`. Returns its
    /// height.
    pub(super) fn paragraph(&self, x: f32, y: f32, width: f32, text: &str, style: Text) -> f32 {
        let galley = self.galley(text, style, width * self.scale);
        let height = galley.size().y / self.scale;
        self.painter.galley(
            self.at(x, y),
            galley,
            style.color.gamma_multiply(self.opacity),
        );
        height
    }

    /// The part of a [`Self::paragraph`] that has arrived when its words
    /// come one after another from `from`, `pace` seconds apart. The whole
    /// text sets the lines, so no word jumps to another as it comes.
    pub(super) fn streamed(&self, at: Pos2, width: f32, text: &str, style: Text, beat: (f32, f32)) {
        let size = style.size * self.scale;
        let (from, pace) = beat;
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width * self.scale;
        for (index, word) in text.split_inclusive(' ').enumerate() {
            let shown = self.eased(from + pace * index as f32, 0.25);
            job.append(
                word,
                0.0,
                egui::TextFormat {
                    font_id: font(self.ui.ctx(), size, style.weight),
                    color: style.color.gamma_multiply(shown * self.opacity),
                    extra_letter_spacing: tracking(size),
                    ..Default::default()
                },
            );
        }
        let galley = self.painter.layout_job(job);
        self.painter
            .galley(self.at(at.x, at.y), galley, style.color);
    }

    /// The recording pill itself, its window's top left at `at`, as it is
    /// `time` seconds after it began to follow `look`.
    pub(super) fn recording_pill<'l>(&self, at: Pos2, time: f32, look: impl Fn(f32) -> Look<'l>) {
        let corner = self.at(at.x, at.y);
        let mut painter = self.painter.clone();
        painter.multiply_opacity(self.opacity);
        shrunk(self.ctx(), &painter.clone(), corner, self.scale, |clip| {
            painter.set_clip_rect(clip);
            RecordingPill::replay(&painter, Rect::from_min_size(corner, WINDOW), time, look);
        });
    }

    /// A turning ring for something at work.
    pub(super) fn spinner(&self, x: f32, y: f32, radius: f32, color: Color32) {
        let points = (0..=20)
            .map(|step| {
                let turn = self.time * 5.5 + step as f32 / 20.0 * 4.4;
                self.at(x + radius * turn.cos(), y + radius * turn.sin())
            })
            .collect();
        let ink = color.gamma_multiply(self.opacity);
        self.painter
            .add(Shape::line(points, Stroke::new(1.6 * self.scale, ink)));
    }

    /// The caret after typed text, lit while `typing` and blinking at rest.
    pub(super) fn caret(&self, x: f32, middle: f32, typing: bool) {
        if typing || (self.time * 1.8).fract() < 0.6 {
            let area = Rect::from_min_max(pos2(x, middle - 8.0), pos2(x + 1.2, middle + 8.0));
            self.rect(area, 0.0, self.palette.brand, None);
        }
    }

    /// How wide `text` draws.
    pub(super) fn measure(&self, text: &str, style: Text) -> f32 {
        self.galley(text, style, f32::INFINITY).size().x / self.scale
    }

    fn galley(&self, text: &str, style: Text, width: f32) -> std::sync::Arc<egui::Galley> {
        let size = style.size * self.scale;
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width;
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: font(self.ui.ctx(), size, style.weight),
                color: Color32::PLACEHOLDER,
                extra_letter_spacing: tracking(size),
                ..Default::default()
            },
        );
        self.painter.layout_job(job)
    }

    pub(super) fn line(&self, from: Pos2, to: Pos2, color: Color32) {
        self.painter.line_segment(
            [self.at(from.x, from.y), self.at(to.x, to.y)],
            Stroke::new(HAIRLINE, color.gamma_multiply(self.opacity)),
        );
    }

    pub(super) fn dot(&self, x: f32, y: f32, radius: f32, color: Color32) {
        self.painter.circle_filled(
            self.at(x, y),
            radius * self.scale,
            color.gamma_multiply(self.opacity),
        );
    }

    /// `icon` with its center at `x`, `y`.
    pub(super) fn icon(&self, icon: Icon, x: f32, y: f32, side: f32, color: Color32) {
        let rect = Rect::from_center_size(self.at(x, y), Vec2::splat(side * self.scale));
        let color = color.gamma_multiply(self.opacity);
        icons::paint(&self.painter, icon, rect, color, false);
    }

    /// The app's main button with a plus, ending at `right`.
    pub(super) fn add_button(&self, right: f32, middle: f32, label: &str, state: Press) {
        let ink = self.palette.primary_foreground;
        let style = Text::body(ink).medium();
        let width = self.measure(label, style) + 42.0;
        let left = right - width;
        let fill = match state {
            Press::Rest => self.palette.primary,
            Press::Over => self.palette.primary.gamma_multiply(0.86),
            Press::Down => self.palette.primary.gamma_multiply(0.74),
        };
        self.rect(
            Rect::from_min_max(pos2(left, middle - 16.0), pos2(right, middle + 16.0)),
            8.0,
            fill,
            None,
        );
        self.icon(icons::PLUS, left + 16.0, middle, 16.0, ink);
        self.text(left + 30.0, middle, label, style);
    }

    /// A task's checkbox, checked by `amount` from 0 to 1.
    pub(super) fn checkbox(&self, x: f32, y: f32, over: bool, amount: f32) {
        let palette = &self.palette;
        let square = Rect::from_center_size(pos2(x, y), Vec2::splat(16.0));
        let edge = if over {
            palette.brand
        } else {
            palette.box_edge
        };
        self.rect(square, 6.0, palette.control, Some(edge));
        if amount <= 0.0 {
            return;
        }
        let grown = Rect::from_center_size(pos2(x, y), Vec2::splat(10.0 + 6.0 * amount));
        self.rect(grown, 6.0, palette.brand.gamma_multiply(amount), None);
        // The tick draws itself along its two strokes.
        let [start, corner, end] = [
            square.left_center() + vec2(3.5, 0.0),
            square.center_bottom() + vec2(-1.0, -4.0),
            square.right_top() + vec2(-3.5, 4.0),
        ];
        let first = (amount / 0.4).min(1.0);
        let second = ((amount - 0.4) / 0.6).max(0.0);
        let mut points = vec![start, start.lerp(corner, first)];
        if second > 0.0 {
            points.push(corner.lerp(end, second));
        }
        let points = points
            .into_iter()
            .map(|point| self.at(point.x, point.y))
            .collect();
        let ink = palette.primary_foreground.gamma_multiply(self.opacity);
        self.painter
            .add(Shape::line(points, Stroke::new(1.6 * self.scale, ink)));
    }

    /// How much of `text` is typed when it starts at `from`, at an even
    /// hand's pace: a breath after each word.
    pub(super) fn typed<'t>(&self, text: &'t str, from: f32) -> &'t str {
        let mut at = from;
        for (index, letter) in text.char_indices() {
            if self.time < at {
                return &text[..index];
            }
            // Fast and slow letters alternate, as a hand's do.
            at += 0.055 + 0.022 * (index % 3) as f32;
            if letter == ' ' {
                at += 0.05;
            }
        }
        text
    }

    /// The pointer, resting at each of `path`'s places from the time it
    /// names, and moving between two in the time between them.
    pub(super) fn pointer(&self, path: &[Leg]) {
        self.arrow(self.pointer_at(path));
    }

    /// Where the pointer is on `path` now.
    pub(super) fn pointer_at(&self, path: &[Leg]) -> Pos2 {
        self.pointer_when(path, self.time)
    }

    pub(super) fn pointer_when(&self, path: &[Leg], time: f32) -> Pos2 {
        let mut place = path.first().map_or(Pos2::ZERO, |leg| leg.to);
        for leg in path {
            if time < leg.leaves {
                break;
            }
            let along = ((time - leg.leaves) / leg.takes.max(0.001)).clamp(0.0, 1.0);
            // A hand starts and stops gently, and swings a little wide.
            let eased = along * along * along * (along * (along * 6.0 - 15.0) + 10.0);
            let across = leg.to - place;
            let swing = vec2(-across.y, across.x) * 0.10 * (eased * std::f32::consts::PI).sin();
            place = place + across * eased + swing;
        }
        place
    }

    pub(super) fn arrow(&self, place: Pos2) {
        // An arrow's outline: tip, left edge, the notch, the tail.
        const HEAD: [[f32; 2]; 3] = [[0.0, 0.0], [0.0, 14.2], [10.1, 10.1]];
        const TAIL: [[f32; 2]; 4] = [[2.6, 9.6], [5.3, 8.5], [8.3, 15.4], [5.5, 16.6]];
        let points = |shape: &[[f32; 2]]| -> Vec<Pos2> {
            shape
                .iter()
                .map(|[x, y]| self.at(place.x + x, place.y + y))
                .collect()
        };
        let edge = Stroke::new(
            2.6 * self.scale,
            Color32::WHITE.gamma_multiply(self.opacity),
        );
        let ink = Color32::from_rgb(0x16, 0x16, 0x1a).gamma_multiply(self.opacity);
        for shape in [&HEAD[..], &TAIL[..]] {
            self.painter.add(Shape::closed_line(points(shape), edge));
        }
        for shape in [&HEAD[..], &TAIL[..]] {
            self.painter
                .add(Shape::convex_polygon(points(shape), ink, Stroke::NONE));
        }
    }

    /// The color of a row under the pointer.
    pub(super) fn hover(&self) -> Color32 {
        mix(self.palette.background, self.palette.foreground, 0.035)
    }
}

/// A move of the pointer: when it leaves, how long it takes, and where it
/// stops.
#[derive(Clone, Copy)]
pub(super) struct Leg {
    pub(super) leaves: f32,
    pub(super) takes: f32,
    pub(super) to: Pos2,
}

pub(super) const fn leg(leaves: f32, takes: f32, x: f32, y: f32) -> Leg {
    Leg {
        leaves,
        takes,
        to: pos2(x, y),
    }
}

/// A button's state under the clip's pointer.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Press {
    Rest,
    Over,
    Down,
}

/// How a line of the stage's text looks.
#[derive(Clone, Copy)]
pub(super) struct Text {
    size: f32,
    weight: Weight,
    color: Color32,
    align: Align2,
}

impl Text {
    pub(super) fn body(color: Color32) -> Self {
        Self {
            size: BODY_SIZE,
            weight: Weight::Regular,
            color,
            align: Align2::LEFT_CENTER,
        }
    }

    pub(super) fn sized(self, size: f32) -> Self {
        Self { size, ..self }
    }

    pub(super) fn medium(self) -> Self {
        Self {
            weight: Weight::Medium,
            ..self
        }
    }

    pub(super) fn semibold(self) -> Self {
        Self {
            weight: Weight::Semibold,
            ..self
        }
    }

    pub(super) fn right(self) -> Self {
        Self {
            align: Align2::RIGHT_CENTER,
            ..self
        }
    }

    pub(super) fn centered(self) -> Self {
        Self {
            align: Align2::CENTER_CENTER,
            ..self
        }
    }
}
