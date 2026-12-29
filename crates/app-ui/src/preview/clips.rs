//! The clips: one short moment of each plugin that ships with Noura.
//!
//! Each shows only what its plugin does today, with its page's own words.

use app_core::{PluginColor, i18n::Lang};
use egui::{Color32, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::stage::{Leg, Press, SIZE, Stage, Text, leg};
use crate::{
    common::{lang, mix},
    icons,
    recording_pill::{Edge, Look, Phase},
    theme::{
        HAIRLINE, LARGE_TITLE_SIZE, Palette, SUPPORTING_SIZE, control_radius, plugin_color,
        popup_shadow, surface_shadow,
    },
};

/// Which plugin a clip shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Clip {
    Tasks,
    Projects,
    Calendar,
    Graph,
    Dictation,
    Transcription,
    Chat,
    Orbs,
}

impl Clip {
    /// How long the clip runs before it starts over, its last still
    /// second included.
    pub(crate) fn length(self) -> f32 {
        match self {
            Self::Tasks => tasks::LENGTH,
            Self::Projects => projects::LENGTH,
            Self::Calendar => calendar::LENGTH,
            Self::Graph => graph::LENGTH,
            Self::Dictation => dictation::LENGTH,
            Self::Transcription => transcription::LENGTH,
            Self::Chat => chat::LENGTH,
            Self::Orbs => orbs::LENGTH,
        }
    }

    /// The moment that shows the most on its own, for Reduce Motion.
    fn still(self) -> f32 {
        match self {
            Self::Tasks => tasks::STILL,
            Self::Projects => projects::STILL,
            Self::Calendar => calendar::STILL,
            Self::Graph => graph::STILL,
            Self::Dictation => dictation::STILL,
            Self::Transcription => transcription::STILL,
            Self::Chat => chat::STILL,
            Self::Orbs => orbs::STILL,
        }
    }
}

/// Paint `clip` in `rect`, `time` seconds after its card opened, or its
/// still picture when nothing should move.
pub(super) fn paint(ui: &mut Ui, rect: Rect, clip: Clip, time: Option<f32>) {
    let moving = time.is_some();
    let time = time.map_or(clip.still(), |time| time % clip.length());
    let palette = Palette::of(ui.ctx());
    let mut stage = Stage::new(ui, rect, time);
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    stage.rect(whole, 8.0, palette.background, None);
    let words = lang(ui.ctx());
    match clip {
        Clip::Tasks => tasks::paint(&mut stage, words, moving),
        Clip::Projects => projects::paint(&mut stage, words, moving),
        Clip::Calendar => calendar::paint(&mut stage, words, moving),
        Clip::Graph => {
            graph::paint(ui, rect, words, time);
            if moving {
                graph::hand(&mut Stage::new(ui, rect, time));
            }
        }
        Clip::Dictation => dictation::paint(&mut stage, words),
        Clip::Transcription => transcription::paint(&mut stage, words),
        Clip::Chat => chat::paint(&mut stage, words),
        Clip::Orbs => orbs::paint(&mut stage, words),
    }
    ui.painter().rect_stroke(
        rect,
        control_radius(),
        Stroke::new(HAIRLINE, palette.border),
        StrokeKind::Inside,
    );
}

/// The page's heading and the line under it.
fn heading(stage: &Stage<'_>, title: &str) {
    let palette = &stage.palette;
    let style = Text::body(palette.foreground)
        .sized(LARGE_TITLE_SIZE)
        .semibold();
    stage.text(16.0, 26.0, title, style);
    stage.line(pos2(0.0, 51.5), pos2(SIZE.x, 51.5), palette.border);
}

/// Tasks: New task, a name, Enter. The task lands in Today with its date.
/// A click checks it off and it leaves the list, which is then the list
/// the clip began with, so it starts over without a cut.
mod tasks {
    use super::*;

    const OVER_BUTTON: f32 = 1.0;
    const OPENS: f32 = 1.2;
    const TYPES: f32 = 1.55;
    const ENTER: f32 = 3.15;
    const REACHES: f32 = 4.35;
    const CHECKS: f32 = 4.6;
    const LEAVES: f32 = 5.35;
    pub(super) const LENGTH: f32 = 7.0;
    pub(super) const STILL: f32 = 5.1;

    /// A row's height, and the middle of the list's first row.
    const ROW: f32 = 30.0;
    const FIRST: f32 = 76.0;
    /// How far the name field pushes the list down.
    const FIELD: f32 = 40.0;

    pub(super) fn paint(stage: &mut Stage<'_>, lang: Lang, moving: bool) {
        heading(stage, lang.pick("Today", "Aujourd'hui", "Hoy"));
        let press = if stage.within(OPENS - 0.12, OPENS + 0.06) {
            Press::Down
        } else if stage.within(OVER_BUTTON - 0.1, OPENS + 0.5) {
            Press::Over
        } else {
            Press::Rest
        };
        let new = lang.pick("New task", "Nouvelle tâche", "Nueva tarea");
        stage.add_button(SIZE.x - 12.0, 26.0, new, press);

        let field = stage.eased(OPENS, 0.2) - stage.eased(ENTER, 0.2);
        let kept = [
            lang.pick(
                "Water the plants",
                "Arroser les plantes",
                "Regar las plantas",
            ),
            lang.pick(
                "Return the library books",
                "Rendre les livres",
                "Devolver los libros",
            ),
        ];
        for (index, name) in kept.into_iter().enumerate() {
            row(
                stage,
                lang,
                FIRST + ROW * index as f32 + FIELD * field,
                name,
                false,
                0.0,
            );
        }

        let name = lang.pick(
            "Order the cake",
            "Commander le gâteau",
            "Encargar el pastel",
        );
        // It shows only while the list leaves it room.
        let shown = stage.eased(OPENS + 0.06, 0.14) - stage.eased(ENTER - 0.06, 0.06);
        stage.faded(shown, |stage| {
            let middle = FIRST - 1.0;
            let area = Rect::from_min_max(pos2(12.0, middle - 16.0), pos2(308.0, middle + 16.0));
            let palette = stage.palette;
            stage.rect(
                area.expand(2.0),
                10.0,
                palette.ring.gamma_multiply(0.25),
                None,
            );
            stage.rect(area, 8.0, palette.control, Some(palette.ring));
            let typed = stage.typed(name, TYPES);
            let end = stage.text(24.0, middle, typed, Text::body(palette.foreground));
            let typing = stage.time > TYPES && typed.len() < name.len();
            stage.caret(end, middle, typing);
        });

        // Its date comes with it: a task made in Today is due today.
        let arrives = stage.eased(ENTER + 0.05, 0.22);
        let leaves = stage.eased(LEAVES, 0.25);
        let middle = FIRST + ROW * 2.0 + FIELD * field;
        let checked = stage.eased(CHECKS, 0.22);
        let over = stage.within(REACHES - 0.08, LEAVES) && moving;
        stage.faded(arrives * (1.0 - leaves), |stage| {
            row(stage, lang, middle, name, over, checked);
        });

        if moving {
            let caught = button_middle(new, stage);
            let from = stage.eased(0.0, 0.25) - stage.eased(LENGTH - 0.3, 0.3);
            stage.faded(from, |stage| {
                stage.pointer(&[
                    leg(0.0, 0.0, 214.0, 148.0),
                    leg(0.35, 0.65, caught, 30.0),
                    leg(1.6, 0.5, caught - 6.0, 62.0),
                    leg(3.5, 0.8, 25.0, FIRST + ROW * 2.0 + 1.0),
                    leg(5.7, 0.8, 214.0, 148.0),
                ]);
            });
        }
    }

    /// Where the pointer meets the New task button: near its middle, at
    /// any label's width.
    fn button_middle(label: &str, stage: &Stage<'_>) -> f32 {
        let style = Text::body(stage.palette.foreground).medium();
        SIZE.x - 12.0 - (stage.measure(label, style) + 42.0) * 0.42
    }

    fn row(stage: &Stage<'_>, lang: Lang, middle: f32, name: &str, over: bool, checked: f32) {
        let palette = &stage.palette;
        if over {
            let area = Rect::from_min_max(pos2(8.0, middle - 14.0), pos2(312.0, middle + 14.0));
            stage.rect(area, 6.0, stage.hover(), None);
        }
        stage.checkbox(25.0, middle, over, checked);
        let ink = mix(palette.foreground, palette.muted_foreground, checked);
        let end = stage.text(43.0, middle, name, Text::body(ink));
        if checked > 0.0 {
            let struck = 43.0 + (end - 43.0) * checked;
            stage.line(pos2(43.0, middle + 1.0), pos2(struck, middle + 1.0), ink);
        }
        let day = lang.pick("Today", "Aujourd'hui", "Hoy");
        let quiet = Text::body(palette.muted_foreground).sized(SUPPORTING_SIZE);
        stage.text(300.0, middle, day, quiet.right());
    }
}

/// What a clip's last moment fades by, so the next run starts from its
/// first picture without a cut.
const CLEARS: f32 = 0.35;

impl Stage<'_> {
    /// How much of what this run added still shows.
    fn kept(&self, length: f32) -> f32 {
        1.0 - self.eased(length - CLEARS, CLEARS)
    }

    /// The pointer on `path`, coming in and going out with the clip.
    fn hand(&mut self, length: f32, path: &[Leg]) {
        let shown = self.eased(0.0, 0.25) - self.eased(length - 0.3, 0.3);
        self.faded(shown, |stage| stage.pointer(path));
    }
}

/// Projects: a card dragged from To do to In progress. The column lights
/// up under it, and both counts follow.
mod projects {
    use super::*;

    const GRABS: f32 = 1.05;
    const LEAVES: f32 = 1.3;
    const DROPS: f32 = 2.75;
    pub(super) const LENGTH: f32 = 6.2;
    pub(super) const STILL: f32 = 2.05;

    const WIDTH: f32 = 152.0;
    const CARD: egui::Vec2 = vec2(WIDTH - 12.0, 36.0);
    /// Where the pointer holds the card.
    const GRIP: egui::Vec2 = vec2(88.0, 20.0);
    const FROM: egui::Pos2 = pos2(11.0, 50.0);
    const TO: egui::Pos2 = pos2(169.0, 92.0);

    pub(super) fn paint(stage: &mut Stage<'_>, lang: Lang, moving: bool) {
        let palette = stage.palette;
        let path = [
            leg(0.0, 0.0, 150.0, 156.0),
            leg(0.25, 0.7, FROM.x + GRIP.x, FROM.y + GRIP.y),
            leg(LEAVES, 1.2, TO.x + GRIP.x + 5.0, TO.y + GRIP.y + 3.0),
            leg(DROPS + 0.5, 0.8, 262.0, 160.0),
        ];
        let hand = stage.pointer_at(&path);
        let held = stage.within(GRABS, DROPS);
        let over = held && hand.x > 163.0;
        let done = stage.time >= DROPS;
        let clears = 1.0 - stage.kept(LENGTH);

        let columns = [
            (
                lang.pick("To do", "À faire", "Por hacer"),
                PluginColor::Gray,
                if done { "1" } else { "2" },
            ),
            (
                lang.pick("In progress", "En cours", "En curso"),
                PluginColor::Blue,
                if done { "2" } else { "1" },
            ),
        ];
        for (index, (name, color, count)) in columns.into_iter().enumerate() {
            let x = 5.0 + (WIDTH + 6.0) * index as f32;
            let area = Rect::from_min_size(pos2(x, 10.0), vec2(WIDTH, 190.0));
            let lit = index == 1 && over;
            let edge = if lit {
                palette.brand.gamma_multiply(0.5)
            } else {
                palette.border
            };
            stage.rect(area, 12.0, palette.muted, Some(edge));
            if lit {
                stage.rect(area, 12.0, palette.brand_soft, None);
            }
            let ink = Text::body(palette.foreground).medium();
            stage.dot(x + 14.0, 29.0, 4.0, stage.plugin(color));
            stage.text(x + 25.0, 29.0, name, ink);
            let quiet = Text::body(palette.muted_foreground).sized(SUPPORTING_SIZE);
            // The next run counts from the start again.
            let turns = if done { 1.0 - clears } else { 1.0 };
            stage.faded(turns, |stage| {
                stage.text(x + WIDTH - 14.0, 29.0, count, quiet.right());
            });
        }

        let moved = lang.pick("Paint the fence", "Peindre la clôture", "Pintar la cerca");
        let soil = lang.pick("Order the soil", "Acheter la terre", "Pedir la tierra");
        let beds = lang.pick("Build the beds", "Monter les bacs", "Armar el bancal");
        // The card under it takes its place once it's gone, and gives it
        // back for the next run.
        let up = stage.eased(DROPS, 0.25) * (1.0 - clears);
        card(stage, pos2(FROM.x, 92.0 - 42.0 * up), soil, Look::Rest);
        card(stage, pos2(TO.x, 50.0), beds, Look::Rest);
        if held {
            card(stage, FROM, moved, Look::Away);
        } else if !done {
            card(stage, FROM, moved, Look::Rest);
        } else {
            let lands = stage.eased(DROPS, 0.2);
            let from = hand_at_drop(stage, &path) - GRIP;
            let at = from.lerp(TO, lands);
            stage.faded(1.0 - clears, |stage| card(stage, at, moved, Look::Rest));
            stage.faded(clears, |stage| card(stage, FROM, moved, Look::Rest));
        }
        if held {
            card(stage, hand - GRIP, moved, Look::Held);
        }
        if moving {
            stage.hand(LENGTH, &path);
        } else {
            stage.arrow(hand);
        }
    }

    fn hand_at_drop(stage: &Stage<'_>, path: &[Leg]) -> egui::Pos2 {
        stage.pointer_when(path, DROPS)
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Look {
        Rest,
        /// Its place while it's on the move.
        Away,
        Held,
    }

    fn card(stage: &Stage<'_>, at: egui::Pos2, name: &str, look: Look) {
        let palette = &stage.palette;
        let area = Rect::from_min_size(at, CARD);
        let (fill, edge, ink) = match look {
            Look::Rest => (palette.surface, palette.border, palette.foreground),
            Look::Away => (
                palette.muted,
                palette.border,
                palette.muted_foreground.gamma_multiply(0.6),
            ),
            Look::Held => (palette.surface, palette.brand, palette.foreground),
        };
        match look {
            Look::Rest => stage.shadow(area, 8, surface_shadow(stage.dark())),
            Look::Held => stage.shadow(area, 8, popup_shadow(stage.dark())),
            Look::Away => {}
        }
        stage.rect(area, 8.0, fill, Some(edge));
        stage.text(at.x + 12.0, at.y + 18.0, name, Text::body(ink).medium());
    }
}

/// Calendar: a click on an event opens it beside its day, and a click on
/// its calendar moves it to another, whose color it takes.
mod calendar {
    use super::*;

    const OPENS: f32 = 1.15;
    const LISTS: f32 = 2.45;
    const PICKS: f32 = 3.45;
    pub(super) const LENGTH: f32 = 6.6;
    pub(super) const STILL: f32 = 3.2;

    pub(super) fn paint(stage: &mut Stage<'_>, lang: Lang, moving: bool) {
        let palette = stage.palette;
        let width = SIZE.x / 4.0;
        let picnic = lang.pick("Picnic", "Chalet", "Pícnic");
        let selected = stage.eased(OPENS, 0.12) * stage.kept(LENGTH);
        let on = Rect::from_min_max(pos2(3.0, 127.0), pos2(width - 3.0, 147.0));
        if stage.within(OPENS - 0.25, OPENS) {
            stage.rect(on, 5.0, stage.hover(), None);
        }
        stage.faded(selected, |stage| {
            stage.rect(on, 5.0, palette.muted, None);
        });
        month(stage, lang);
        let family = stage.plugin(PluginColor::Green);
        let friends = stage.plugin(PluginColor::Blue);
        let turned = stage.eased(PICKS, 0.2) * stage.kept(LENGTH);
        let color = mix(family, friends, turned);
        let ink = Text::body(palette.foreground).sized(SUPPORTING_SIZE);
        stage.dot(8.0, 137.0, 2.5, color);
        stage.text(14.0, 137.0, picnic, ink);
        stage.dot(8.0, 58.0, 2.5, stage.plugin(PluginColor::Purple));
        stage.text(
            14.0,
            58.0,
            lang.pick("Dentist", "Dentiste", "Dentista"),
            ink,
        );

        let names = [
            (lang.pick("Family", "Famille", "Familia"), family),
            (lang.pick("Friends", "Amis", "Amigos"), friends),
        ];
        let chosen = usize::from(stage.time >= PICKS);
        let opens = stage.eased(OPENS, 0.18);
        stage.faded(opens * stage.kept(LENGTH), |stage| {
            let y = 4.0 + 5.0 * (1.0 - opens);
            details(stage, lang, y, picnic, names[chosen]);
        });
        let lists = stage.eased(LISTS, 0.14) - stage.eased(PICKS + 0.08, 0.12);
        stage.faded(lists, |stage| {
            let menu = Rect::from_min_size(pos2(106.0, 102.0), vec2(112.0, 60.0));
            stage.shadow(menu, 8, popup_shadow(stage.dark()));
            stage.rect(menu, 8.0, palette.popover, Some(palette.border));
            for (index, (name, color)) in names.into_iter().enumerate() {
                let middle = 119.0 + 26.0 * index as f32;
                let under = if index == 1 {
                    stage.time > PICKS - 0.4
                } else {
                    stage.time < PICKS - 0.4
                };
                if under {
                    let row =
                        Rect::from_min_max(pos2(110.0, middle - 13.0), pos2(214.0, middle + 13.0));
                    stage.rect(row, 5.0, palette.control_hover, None);
                }
                stage.dot(121.0, middle, 4.0, color);
                stage.text(132.0, middle, name, Text::body(palette.foreground));
            }
        });
        let path = [
            leg(0.0, 0.0, 196.0, 158.0),
            leg(0.3, 0.75, 44.0, 138.0),
            leg(1.6, 0.7, 146.0, 90.0),
            leg(2.75, 0.5, 156.0, 146.0),
            leg(4.3, 0.8, 250.0, 158.0),
        ];
        if moving {
            stage.hand(LENGTH, &path);
        } else {
            stage.pointer(&path);
        }
    }

    fn month(stage: &Stage<'_>, lang: Lang) {
        let palette = &stage.palette;
        let width = SIZE.x / 4.0;
        let days = lang.pick("Mon Tue Wed Thu", "Lun Mar Mer Jeu", "Lun Mar Mié Jue");
        let quiet = Text::body(palette.muted_foreground).sized(SUPPORTING_SIZE);
        for (index, day) in days.split(' ').enumerate() {
            let right = width * (index + 1) as f32;
            stage.text(right - 8.0, 13.0, day, quiet.right());
            if index > 0 {
                let x = right - width;
                stage.line(pos2(x, 26.0), pos2(x, 180.0), palette.border);
            }
            for (week, top) in [(0, 26.0), (1, 105.0)] {
                stage.line(pos2(right - width, top), pos2(right, top), palette.border);
                let number = (9 + index + week * 7).to_string();
                let ink = Text::body(palette.foreground).sized(13.0);
                stage.text(right - 8.0, top + 13.0, &number, ink.right());
            }
        }
    }

    /// The event's popover from `top`, in the calendar `of`.
    fn details(stage: &Stage<'_>, lang: Lang, top: f32, title: &str, of: (&str, Color32)) {
        let palette = &stage.palette;
        let area = Rect::from_min_size(pos2(94.0, top), vec2(214.0, 134.0));
        stage.shadow(area, 12, popup_shadow(stage.dark()));
        stage.rect(area, 12.0, palette.popover, Some(palette.border));
        let name = Text::body(palette.foreground).sized(16.0).semibold();
        stage.text(110.0, top + 24.0, title, name);
        let chip = Text::body(palette.foreground).medium();
        let quiet = palette.muted_foreground;
        let middle = top + 55.0;
        stage.icon(icons::CALENDAR, 118.0, middle, 16.0, palette.foreground);
        let day = lang.pick("Nov 16", "16 nov.", "16 nov");
        let end = stage.text(130.0, middle, day, chip);
        let end = stage.text(end + 16.0, middle, "12:00", chip);
        stage.icon(icons::CARET_DOWN, end + 9.0, middle, 12.0, quiet);
        let middle = top + 84.0;
        let (calendar, color) = of;
        if stage.within(LISTS - 0.2, PICKS + 0.1) {
            let width = stage.measure(calendar, chip) + 46.0;
            let under = Rect::from_min_size(pos2(107.0, middle - 13.0), vec2(width, 26.0));
            stage.rect(under, 6.0, palette.control_hover, None);
        }
        stage.dot(118.0, middle, 4.0, color);
        let end = stage.text(130.0, middle, calendar, chip);
        stage.icon(icons::CARET_DOWN, end + 9.0, middle, 12.0, quiet);
        let notes = lang.pick(
            "Bring the blanket",
            "Apporter la couverture",
            "Llevar la manta",
        );
        stage.text(110.0, top + 112.0, notes, Text::body(quiet));
    }
}

/// Graph: the pointer comes to a dot and its links light up. The picture
/// grows around it, and the dots linked to it follow as it's pulled. The
/// Graph page's own code lights, moves and draws them.
mod graph {
    use std::sync::Arc;

    use app_core::graph::{Dot, DotKind, GraphPicture, Picture, Point};
    use egui::{Id, Pos2, UiBuilder, mutex::Mutex};

    use super::{super::stage::shrunk, *};
    use crate::graph::GraphView;

    const REACHES: f32 = 1.35;
    const GROWS: f32 = 1.75;
    const GROWN: f32 = 2.6;
    const HOLDS: f32 = 3.15;
    const PULLED: f32 = 4.1;
    const LETS_GO: f32 = 4.5;
    pub(super) const LENGTH: f32 = 7.4;
    pub(super) const STILL: f32 = 4.4;

    /// How close the picture is before and after it grows.
    const FAR: f32 = 1.0;
    const NEAR: f32 = 1.2;
    /// The dot it's about, and how far the pointer pulls it.
    const GARDEN: usize = 0;
    const PULL: egui::Vec2 = vec2(28.0, 7.0);
    /// The longest step the picture moves by at once.
    const STEP: f32 = 1.0 / 60.0;

    /// The dots: where each is from the middle of the picture, its kind and
    /// its name.
    const DOTS: [(Point, u32, [&str; 3]); 10] = [
        ([-34.0, 8.0], 2, ["Garden", "Jardin", "Jardín"]),
        (
            [-88.0, -38.0],
            1,
            ["Paint the fence", "Peindre la clôture", "Pintar la cerca"],
        ),
        (
            [-104.0, 26.0],
            1,
            ["Order the soil", "Acheter la terre", "Pedir la tierra"],
        ),
        ([-50.0, 54.0], 0, ["Garlic", "Ail", "Ajo"]),
        (
            [-24.0, -50.0],
            0,
            [
                "Letter to Grandma",
                "Lettre à grand-maman",
                "Carta a la abuela",
            ],
        ),
        ([40.0, -8.0], 3, ["Picnic", "Chalet", "Pícnic"]),
        ([60.0, -58.0], 3, ["Birthday", "Fête", "Cumpleaños"]),
        (
            [88.0, 16.0],
            0,
            ["Lemon cake", "Gâteau au citron", "Pastel de limón"],
        ),
        ([42.0, 54.0], 0, ["Recipes", "Recettes", "Recetas"]),
        (
            [106.0, -38.0],
            1,
            [
                "Order the cake",
                "Commander le gâteau",
                "Encargar el pastel",
            ],
        ),
    ];
    const LINES: [(u32, u32); 12] = [
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (0, 5),
        (3, 8),
        (4, 5),
        (5, 7),
        (6, 7),
        (6, 9),
        (7, 8),
        (7, 9),
    ];

    /// The graph between frames, `time` seconds into the clip.
    struct Run {
        lang: Lang,
        time: f32,
        view: GraphView,
    }

    fn picture(lang: Lang) -> GraphPicture {
        // The colors the Graph plugin gives these kinds.
        let kinds = [
            None,
            Some(PluginColor::Orange),
            Some(PluginColor::Green),
            Some(PluginColor::Blue),
        ];
        let kinds = kinds.into_iter().enumerate().map(|(index, color)| DotKind {
            id: index.to_string(),
            label: String::new(),
            color,
            shown: true,
        });
        let dots = DOTS.iter().map(|(_, kind, [en, fr, es])| Dot {
            id: (*en).to_owned(),
            label: lang.pick(en, fr, es).to_owned(),
            kind: *kind,
            path: None,
            faint: false,
        });
        GraphPicture::new(Arc::new(Picture {
            kinds: kinds.collect(),
            dots: dots.collect(),
            lines: LINES.to_vec(),
        }))
    }

    /// Where the dot it's about is while nothing pulls it, from the
    /// stage's top left corner. The picture grows around it.
    fn garden() -> Pos2 {
        let [x, y] = DOTS[GARDEN].0;
        (SIZE / 2.0 + vec2(x, y) * FAR).to_pos2()
    }

    /// The hand on the graph: it comes to the dot, pulls it and leaves.
    fn path() -> [Leg; 4] {
        let at = garden() + vec2(1.5, 1.0);
        let pulled = at + PULL;
        [
            leg(0.0, 0.0, 236.0, 164.0),
            leg(0.55, REACHES - 0.55, at.x, at.y),
            leg(HOLDS + 0.1, PULLED - HOLDS - 0.1, pulled.x, pulled.y),
            leg(LETS_GO + 0.75, 0.8, 262.0, 166.0),
        ]
    }

    pub(super) fn hand(stage: &mut Stage<'_>) {
        stage.hand(LENGTH, &path());
    }

    /// Bring the graph in `rect` to `time` and draw it.
    pub(super) fn paint(ui: &mut Ui, rect: Rect, lang: Lang, time: f32) {
        let ctx = ui.ctx().clone();
        let kept = ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<Arc<Mutex<Option<Run>>>>(Id::unique("preview-graph"))
                .clone()
        });
        let mut kept = kept.lock();
        // A new round, or another card's, starts from the beginning.
        if kept
            .as_ref()
            .is_none_or(|run| run.lang != lang || run.time > time)
        {
            *kept = None;
        }
        let run = kept.get_or_insert_with(|| Run {
            lang,
            time: 0.0,
            view: GraphView::arriving(picture(lang), DOTS.iter().map(|dot| dot.0).collect()),
        });
        let page = Rect::from_min_size(rect.min, SIZE);
        let stage = Stage::new(ui, page, time);
        let fades = stage.kept(LENGTH);
        let passed = time - run.time;
        while run.time < time {
            let seconds = (time - run.time).min(STEP);
            run.time = if seconds < STEP {
                time
            } else {
                run.time + STEP
            };
            let along = ((run.time - GROWS) / (GROWN - GROWS)).clamp(0.0, 1.0);
            let zoom = egui::lerp(FAR..=NEAR, along * along * (3.0 - 2.0 * along));
            let [x, y] = DOTS[GARDEN].0;
            let center = [x - x * FAR / zoom, y - y * FAR / zoom];
            let pointer = page.min + stage.pointer_when(&path(), run.time).to_vec2();
            let holds = (HOLDS..LETS_GO).contains(&run.time);
            run.view
                .play(ui, page, (center, zoom), (pointer, holds), seconds);
        }
        let painter = ui.painter_at(rect);
        let scale = rect.width() / SIZE.x;
        shrunk(&ctx, &painter, rect.min, scale, |clip| {
            let mut ui = ui.new_child(UiBuilder::new().max_rect(page));
            ui.set_clip_rect(clip);
            ui.multiply_opacity(fades);
            run.view.paint(&mut ui, passed);
        });
    }
}

/// Dictation: the shortcut goes down, the pill that shows above every app
/// follows the voice, and the words land in the note once the keys come up.
mod dictation {
    use super::*;

    const HOLDS: f32 = 0.8;
    const LETS_GO: f32 = 3.5;
    const LANDS: f32 = 4.4;
    pub(super) const LENGTH: f32 = 7.6;
    pub(super) const STILL: f32 = 2.75;

    pub(super) fn paint(stage: &mut Stage<'_>, lang: Lang) {
        let palette = stage.palette;
        let title = lang.pick(
            "Letter to Grandma",
            "Lettre à grand-maman",
            "Carta a la abuela",
        );
        let style = Text::body(palette.foreground)
            .sized(LARGE_TITLE_SIZE)
            .semibold();
        stage.text(20.0, 68.0, title, style);
        let words = lang.pick(
            "The garden is in bloom. Come and see it on Sunday, and I’ll make lemon cake.",
            "Le jardin est enfin en fleurs. Viens le voir dimanche, je ferai le gâteau au citron.",
            "El jardín por fin floreció. Ven a verlo el domingo y haré el pastel de limón.",
        );
        if stage.time < LANDS {
            stage.caret(20.0, 99.0, false);
        }
        let landed = stage.eased(LANDS, 0.18) * stage.kept(LENGTH);
        stage.faded(landed, |stage| {
            stage.paragraph(20.0, 90.0, 280.0, words, Text::body(palette.foreground));
        });
        let down = stage.eased(HOLDS, 0.1) - stage.eased(LETS_GO, 0.14);
        keys(stage, lang, down);
        if stage.time > HOLDS {
            // At the top of the screen, where it shows until you move it.
            stage.recording_pill(pos2(0.0, -8.0), stage.time - HOLDS, look);
        }
    }

    /// The shortcut's keys, pressed by `down`.
    fn keys(stage: &Stage<'_>, lang: Lang, down: f32) {
        let palette = &stage.palette;
        let keys = if cfg!(target_os = "macos") {
            [
                lang.pick("Option", "Option", "Opción"),
                lang.pick("Space", "Espace", "Espacio"),
            ]
        } else {
            ["Ctrl", lang.pick("Space", "Espace", "Espacio")]
        };
        let mut x = 20.0;
        for key in keys {
            let ink = Text::body(palette.foreground).sized(13.0).medium();
            let width = (stage.measure(key, ink) + 18.0).max(28.0);
            let area = Rect::from_min_size(pos2(x, 143.0 + 1.5 * down), vec2(width, 26.0));
            if down < 0.5 {
                stage.shadow(area, 6, surface_shadow(stage.dark()));
            }
            let fill = mix(palette.control, palette.brand_soft, down);
            let edge = mix(palette.box_edge.gamma_multiply(0.6), palette.brand, down);
            stage.rect(area, 6.0, palette.control, None);
            stage.rect(area, 6.0, fill, Some(edge));
            stage.text(area.center().x, area.center().y, key, ink.centered());
            x += width + 6.0;
        }
    }

    /// What the pill shows `time` seconds after the keys went down.
    fn look(time: f32) -> Look<'static> {
        let phase = if time < 0.2 {
            Phase::Starting
        } else if time < LETS_GO - HOLDS {
            Phase::Listening { level: voice(time) }
        } else if time < LANDS - HOLDS {
            Phase::Transcribing
        } else {
            Phase::Gone
        };
        Look {
            phase,
            hands_free: None,
            next: false,
            label: None,
            edge: Edge::Top,
        }
    }

    /// How loud someone is who says two short sentences.
    fn voice(time: f32) -> f32 {
        let sentence = |from: f32, to: f32| ((time - from) * (to - time) * 6.0).clamp(0.0, 1.0);
        let said = sentence(0.25, 1.1) + sentence(1.35, 2.6);
        said * (0.62 + 0.3 * (time * 9.0).sin() * (time * 3.1).cos())
    }
}

/// Transcription: what each side says, line after line, under the timer.
mod transcription {
    use super::*;

    const LINES: [f32; 3] = [0.7, 2.4, 4.1];
    pub(super) const LENGTH: f32 = 7.4;
    pub(super) const STILL: f32 = 6.0;

    pub(super) fn paint(stage: &mut Stage<'_>, lang: Lang) {
        let palette = stage.palette;
        let title = Text::body(palette.foreground).sized(16.0).semibold();
        let heading = lang.pick("Transcript", "Transcription", "Transcripción");
        stage.text(16.0, 26.0, heading, title);
        let stop = lang.pick("Stop", "Arrêter", "Detener");
        let ink = Text::body(palette.foreground).medium();
        let width = stage.measure(stop, ink) + 24.0;
        let area = Rect::from_min_size(pos2(308.0 - width, 10.0), vec2(width, 32.0));
        stage.rect(area, 8.0, palette.control, Some(palette.border));
        stage.text(area.center().x, 26.0, stop, ink.centered());
        let clock = format!("0:{:02}", 4 + stage.time as u32);
        let quiet = Text::body(palette.muted_foreground);
        let left = area.left() - 12.0;
        stage.faded(stage.eased(0.0, 0.25) * stage.kept(LENGTH), |stage| {
            stage.text(left, 26.0, &clock, quiet.right());
        });
        stage.line(pos2(0.0, 51.5), pos2(SIZE.x, 51.5), palette.border);

        let you = lang.pick("You", "Vous", "Tú");
        let them = lang.pick("Others", "Autres", "Otros");
        let lines = [
            (
                you,
                lang.pick(
                    "Can we open the hall at nine?",
                    "On peut ouvrir la salle à neuf heures\u{a0}?",
                    "¿Podemos abrir la sala a las nueve?",
                ),
            ),
            (
                them,
                lang.pick(
                    "Yes. I’ll bring the keys.",
                    "Oui. J’apporterai les clés.",
                    "Sí. Yo llevo las llaves.",
                ),
            ),
            (
                you,
                lang.pick(
                    "Then I’ll set up the chairs.",
                    "Je placerai les chaises.",
                    "Entonces yo pongo las sillas.",
                ),
            ),
        ];
        for (index, (who, said)) in lines.into_iter().enumerate() {
            let comes = stage.eased(LINES[index], 0.35);
            stage.faded(comes * stage.kept(LENGTH), |stage| {
                let y = 68.0 + 39.0 * index as f32 + 5.0 * (1.0 - comes);
                let name = quiet.sized(SUPPORTING_SIZE).medium();
                stage.text(16.0, y, who, name);
                stage.text(16.0, y + 17.0, said, Text::body(palette.foreground));
            });
        }
    }
}

/// Chat: a question typed and sent, the note it reads, and the answer as
/// it arrives.
mod chat {
    use super::*;

    const TYPES: f32 = 0.7;
    const SENDS: f32 = 3.0;
    const READS: f32 = 3.35;
    const HAS_READ: f32 = 4.15;
    const ANSWERS: f32 = 4.35;
    pub(super) const LENGTH: f32 = 8.0;
    pub(super) const STILL: f32 = 7.0;

    pub(super) fn paint(stage: &mut Stage<'_>, lang: Lang) {
        let palette = stage.palette;
        let asked = lang.pick(
            "When did I plant the garlic?",
            "Quand ai-je planté l’ail\u{a0}?",
            "¿Cuándo planté el ajo?",
        );
        let ink = Text::body(palette.foreground);
        let quiet = Text::body(palette.muted_foreground);
        let comes = stage.eased(SENDS, 0.25);
        stage.faded(comes * stage.kept(LENGTH), |stage| {
            let width = stage.measure(asked, ink) + 24.0;
            let top = 12.0 + 14.0 * (1.0 - comes);
            let area = Rect::from_min_size(pos2(304.0 - width, top), vec2(width, 32.0));
            stage.rect(area, 10.0, palette.muted, Some(palette.border));
            stage.text(area.left() + 12.0, area.center().y, asked, ink);
        });
        let reads = stage.eased(READS, 0.2) * stage.kept(LENGTH);
        stage.faded(reads, |stage| {
            let line = if stage.time < HAS_READ {
                stage.spinner(24.0, 62.0, 5.5, palette.muted_foreground);
                lang.pick("Reading Garden", "Lecture de Jardin", "Leyendo Jardín")
            } else {
                stage.icon(icons::NOTE, 24.0, 62.0, 16.0, palette.muted_foreground);
                lang.pick("Read Garden", "Lu\u{a0}: Jardin", "Leído: Jardín")
            };
            stage.text(38.0, 62.0, line, quiet);
        });
        let answer = lang.pick(
            "On October 12, along the south fence. Your note says to harvest it in July.",
            "Le 12 octobre, le long de la clôture sud. Votre note prévoit la récolte en juillet.",
            "El 12 de octubre, junto a la cerca sur. Tu nota dice que se cosecha en julio.",
        );
        stage.faded(stage.kept(LENGTH), |stage| {
            stage.streamed(pos2(16.0, 78.0), 288.0, answer, ink, (ANSWERS, 0.09));
        });

        let area = Rect::from_min_max(pos2(12.0, 134.0), pos2(308.0, 168.0));
        stage.shadow(area, 10, surface_shadow(stage.dark()));
        stage.rect(area, 10.0, palette.surface, Some(palette.border));
        let typed = if stage.time < SENDS {
            stage.typed(asked, TYPES)
        } else {
            ""
        };
        if typed.is_empty() {
            let hint = lang.pick(
                "Ask anything",
                "Posez votre question",
                "Pregunta lo que quieras",
            );
            stage.text(24.0, 151.0, hint, quiet);
        }
        let end = stage.text(24.0, 151.0, typed, ink);
        if stage.time < SENDS {
            stage.caret(end, 151.0, !typed.is_empty() && typed.len() < asked.len());
        }
        let ready = !typed.is_empty();
        let fill = if ready {
            palette.primary
        } else {
            palette.muted
        };
        let send = Rect::from_center_size(pos2(291.0, 151.0), vec2(24.0, 24.0));
        stage.rect(send, 7.0, fill, None);
        let color = if ready {
            palette.primary_foreground
        } else {
            palette.muted_foreground
        };
        stage.icon(icons::SEND, 291.0, 151.0, 14.0, color);
    }
}

/// Orbs: its time comes, it works, and what it wrote stays on its page.
mod orbs {
    use super::*;

    const STARTS: f32 = 0.6;
    const WRITES: f32 = 2.3;
    const ENDS: f32 = 4.2;
    pub(super) const LENGTH: f32 = 7.4;
    pub(super) const STILL: f32 = 6.0;

    pub(super) fn paint(stage: &mut Stage<'_>, lang: Lang) {
        let palette = stage.palette;
        let name = lang.pick("Morning plan", "Plan du matin", "Plan de la mañana");
        let ink = Text::body(palette.foreground);
        let wide = stage.measure(name, ink.medium()) + 42.0;
        let pill = Rect::from_min_size(pos2((SIZE.x - wide) / 2.0, 12.0), vec2(wide, 28.0));
        stage.rect(pill, 14.0, palette.control, Some(palette.border));
        let orb = stage.plugin(PluginColor::Orange);
        let left = pill.left();
        stage.dot(left + 17.0, 26.0, 6.5, orb);
        stage.dot(left + 15.0, 23.8, 1.7, Color32::from_white_alpha(200));
        stage.text(left + 30.0, 26.0, name, ink.medium());

        let comes = stage.eased(STARTS, 0.3);
        stage.faded(comes * stage.kept(LENGTH), |stage| {
            let top = 52.0 + 6.0 * (1.0 - comes);
            let card = Rect::from_min_size(pos2(16.0, top), vec2(288.0, 48.0));
            stage.shadow(card, 10, surface_shadow(stage.dark()));
            stage.rect(card, 10.0, palette.surface, Some(palette.border));
            let when = lang.pick(
                "Weekdays at 8:00",
                "En semaine à 8:00",
                "Entre semana a las 8:00",
            );
            stage.text(50.0, top + 15.0, when, ink.medium());
            let status = if stage.time < ENDS {
                stage.spinner(34.0, top + 24.0, 6.0, palette.muted_foreground);
                lang.pick("Running", "En cours", "En ejecución")
            } else {
                let green = stage.plugin(PluginColor::Green);
                stage.icon(icons::DONE, 34.0, top + 24.0, 16.0, green);
                lang.pick("Done", "Terminé", "Listo")
            };
            let quiet = Text::body(palette.muted_foreground).sized(SUPPORTING_SIZE);
            stage.text(50.0, top + 33.0, status, quiet);
        });
        let said = lang.pick(
            "Three tasks are due today. Pick up the cake first, because the bakery closes at noon.",
            "Vous avez trois tâches aujourd’hui. Passez d’abord prendre le gâteau, car la pâtisserie ferme à midi.",
            "Tienes tres tareas para hoy. Recoge primero el pastel, porque la pastelería cierra a mediodía.",
        );
        stage.faded(stage.kept(LENGTH), |stage| {
            stage.streamed(pos2(16.0, 114.0), 288.0, said, ink, (WRITES, 0.11));
        });
    }
}

impl Stage<'_> {
    fn plugin(&self, color: PluginColor) -> Color32 {
        plugin_color(self.ctx(), color)
    }
}
