//! The clips: one short moment of each plugin that ships with Noura.
//!
//! Each shows only what its plugin does today, with its page's own words.

use app_core::{PluginColor, i18n::Lang};
use egui::{Color32, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::stage::{Press, SIZE, Stage, Text, leg};
use crate::{
    common::{lang, mix},
    icons,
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
    Dictation,
    Transcription,
    Chat,
    Orbs,
}

impl Clip {
    /// How long the clip runs before it starts over, its last still
    /// second included.
    pub(super) fn length(self) -> f32 {
        match self {
            Self::Tasks => tasks::LENGTH,
            _ => 6.0,
        }
    }

    /// The moment that shows the most on its own, for Reduce Motion.
    fn still(self) -> f32 {
        match self {
            Self::Tasks => tasks::STILL,
            _ => 0.0,
        }
    }
}

/// Paint `clip` in `rect`, `time` seconds after its card opened, or its
/// still picture when nothing should move.
pub(super) fn paint(ui: &Ui, rect: Rect, clip: Clip, time: Option<f32>) {
    let moving = time.is_some();
    let time = time.map_or(clip.still(), |time| time % clip.length());
    let palette = Palette::of(ui.ctx());
    let mut stage = Stage::new(ui, rect, time);
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    stage.rect(whole, 8.0, palette.background, None);
    let words = lang(ui.ctx());
    match clip {
        Clip::Tasks => tasks::paint(&mut stage, words, moving),
        Clip::Projects => projects(&stage, words),
        Clip::Calendar => calendar(&stage, words),
        Clip::Dictation => dictation(&stage, words),
        Clip::Transcription => transcription(&stage, words),
        Clip::Chat => chat(&stage, words),
        Clip::Orbs => orbs(&stage, words),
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
            // The caret stays lit while typing and blinks at rest.
            let typing = stage.time > TYPES && typed.len() < name.len();
            if typing || (stage.time * 1.8).fract() < 0.6 {
                let caret =
                    Rect::from_min_max(pos2(end, middle - 8.0), pos2(end + 1.2, middle + 8.0));
                stage.rect(caret, 0.0, palette.brand, None);
            }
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

/// Projects: a card on its way from To do to In progress.
fn projects(stage: &Stage<'_>, lang: Lang) {
    let palette = &stage.palette;
    let columns = [
        (
            lang.pick("To do", "À faire", "Por hacer"),
            PluginColor::Gray,
            "2",
        ),
        (
            lang.pick("In progress", "En cours", "En curso"),
            PluginColor::Blue,
            "1",
        ),
    ];
    let width = 152.0;
    let card = |x: f32, y: f32, name: &str, lifted: bool| {
        let area = Rect::from_min_size(pos2(x, y), vec2(width - 12.0, 36.0));
        if !lifted {
            stage.shadow(area, 8, surface_shadow(stage.dark()));
        }
        let fill = if lifted {
            palette.muted
        } else {
            palette.surface
        };
        stage.rect(area, 8.0, fill, Some(palette.border));
        let ink = if lifted {
            palette.muted_foreground.gamma_multiply(0.6)
        } else {
            palette.foreground
        };
        stage.text(x + 12.0, y + 18.0, name, Text::body(ink).medium());
    };
    for (index, (name, color, count)) in columns.into_iter().enumerate() {
        let x = 5.0 + (width + 6.0) * index as f32;
        let area = Rect::from_min_size(pos2(x, 10.0), vec2(width, 190.0));
        let target = index == 1;
        let edge = if target {
            palette.brand.gamma_multiply(0.5)
        } else {
            palette.border
        };
        stage.rect(area, 12.0, palette.muted, Some(edge));
        if target {
            stage.rect(area, 12.0, palette.brand_soft, None);
        }
        stage.dot(x + 14.0, 29.0, 4.0, stage.plugin(color));
        stage.text(
            x + 25.0,
            29.0,
            name,
            Text::body(palette.foreground).medium(),
        );
        let quiet = Text::body(palette.muted_foreground).sized(SUPPORTING_SIZE);
        stage.text(x + width - 14.0, 29.0, count, quiet.right());
    }
    let moved = lang.pick("Paint the fence", "Peindre la clôture", "Pintar la cerca");
    card(11.0, 50.0, moved, true);
    card(
        11.0,
        92.0,
        lang.pick("Order the soil", "Commander la terre", "Pedir la tierra"),
        false,
    );
    card(
        169.0,
        50.0,
        lang.pick("Build the beds", "Monter les bacs", "Armar los bancales"),
        false,
    );
    let held = Rect::from_min_size(pos2(146.0, 101.0), vec2(width - 12.0, 36.0));
    stage.shadow(held, 8, popup_shadow(stage.dark()));
    stage.rect(held, 8.0, palette.surface, Some(palette.brand));
    stage.text(158.0, 119.0, moved, Text::body(palette.foreground).medium());
    stage.arrow(pos2(238.0, 122.0));
}

/// Calendar: an event's popover, open beside it in the month.
fn calendar(stage: &Stage<'_>, lang: Lang) {
    let palette = &stage.palette;
    let width = SIZE.x / 4.0;
    let days = lang.pick("Mon Tue Wed Thu", "Lun Mar Mer Jeu", "Lun Mar Mié Jue");
    let quiet = Text::body(palette.muted_foreground).sized(SUPPORTING_SIZE);
    for (index, day) in days.split(' ').enumerate() {
        let right = width * (index + 1) as f32;
        stage.text(right - 8.0, 13.0, day, quiet.right());
        if index > 0 {
            stage.line(
                pos2(right - width, 26.0),
                pos2(right - width, 180.0),
                palette.border,
            );
        }
        for (week, top) in [(0, 26.0), (1, 105.0)] {
            stage.line(pos2(right - width, top), pos2(right, top), palette.border);
            let number = (9 + index + week * 7).to_string();
            let ink = Text::body(palette.foreground).sized(13.0);
            stage.text(right - 8.0, top + 13.0, &number, ink.right());
        }
    }
    let event = |column: f32, y: f32, name: &str, color: PluginColor| {
        let x = column * width;
        stage.dot(x + 8.0, y, 2.5, stage.plugin(color));
        let ink = Text::body(palette.foreground).sized(SUPPORTING_SIZE);
        stage.text(x + 14.0, y, name, ink);
    };
    let picnic = lang.pick("Picnic", "Pique-nique", "Pícnic");
    event(
        0.0,
        58.0,
        lang.pick("Dentist", "Dentiste", "Dentista"),
        PluginColor::Purple,
    );
    event(0.0, 137.0, picnic, PluginColor::Green);
    let area = Rect::from_min_size(pos2(94.0, 34.0), vec2(214.0, 134.0));
    stage.shadow(area, 12, popup_shadow(stage.dark()));
    stage.rect(area, 12.0, palette.popover, Some(palette.border));
    let name = Text::body(palette.foreground).sized(16.0).semibold();
    stage.text(110.0, 58.0, picnic, name);
    let chip = Text::body(palette.foreground).medium();
    stage.icon(icons::CALENDAR, 118.0, 89.0, 16.0, palette.foreground);
    let day = lang.pick("Mon, Nov 16", "Lun. 16 nov.", "Lun, 16 nov");
    let end = stage.text(130.0, 89.0, day, chip);
    let end = stage.text(end + 16.0, 89.0, "12:00", chip);
    stage.icon(
        icons::CARET_DOWN,
        end + 9.0,
        89.0,
        12.0,
        palette.muted_foreground,
    );
    let notes = lang.pick(
        "Bring the blanket",
        "Apporter la couverture",
        "Llevar la manta",
    );
    stage.dot(118.0, 118.0, 4.0, stage.plugin(PluginColor::Green));
    stage.text(
        130.0,
        118.0,
        lang.pick("Family", "Famille", "Familia"),
        chip,
    );
    stage.text(110.0, 146.0, notes, Text::body(palette.muted_foreground));
    stage.arrow(pos2(176.0, 93.0));
}

/// Dictation: what you say, in a note, while the shortcut is held.
fn dictation(stage: &Stage<'_>, lang: Lang) {
    let palette = &stage.palette;
    let title = lang.pick(
        "Letter to Grandma",
        "Lettre à grand-maman",
        "Carta a la abuela",
    );
    let style = Text::body(palette.foreground)
        .sized(LARGE_TITLE_SIZE)
        .semibold();
    stage.text(20.0, 30.0, title, style);
    let words = lang.pick(
        "The garden is finally in bloom. Come and see it on Sunday, and I’ll make the lemon cake.",
        "Le jardin est enfin en fleurs. Viens le voir dimanche, je ferai le gâteau au citron.",
        "El jardín por fin floreció. Ven a verlo el domingo y haré el pastel de limón.",
    );
    stage.paragraph(20.0, 54.0, 280.0, words, Text::body(palette.foreground));
    let mac = cfg!(target_os = "macos");
    let keys = if mac {
        ["Option", "Space"]
    } else {
        ["Ctrl", "Space"]
    };
    let mut x = 20.0;
    for key in keys {
        let key = match key {
            "Space" => lang.pick("Space", "Espace", "Espacio"),
            "Option" => lang.pick("Option", "Option", "Opción"),
            key => key,
        };
        let ink = Text::body(palette.foreground).sized(13.0).medium();
        let width = (stage.measure(key, ink) + 18.0).max(28.0);
        let area = Rect::from_min_size(pos2(x, 136.0), vec2(width, 26.0));
        stage.shadow(area, 6, surface_shadow(stage.dark()));
        stage.rect(
            area,
            6.0,
            palette.control,
            Some(palette.box_edge.gamma_multiply(0.6)),
        );
        stage.text(area.center().x, 149.0, key, ink.centered());
        x += width + 6.0;
    }
    stage.icon(icons::MICROPHONE, x + 14.0, 149.0, 16.0, palette.brand);
    for (index, height) in [6.0, 12.0, 18.0, 9.0, 15.0, 20.0, 11.0, 6.0]
        .into_iter()
        .enumerate()
    {
        let left = x + 30.0 + 5.0 * index as f32;
        let bar = Rect::from_min_max(
            pos2(left, 149.0 - height / 2.0),
            pos2(left + 2.5, 149.0 + height / 2.0),
        );
        stage.rect(bar, 1.0, palette.brand, None);
    }
}

/// Transcription: a meeting's lines arriving under its timer.
fn transcription(stage: &Stage<'_>, lang: Lang) {
    let palette = &stage.palette;
    let title = Text::body(palette.foreground).sized(16.0).semibold();
    stage.text(
        16.0,
        26.0,
        lang.pick("Transcript", "Transcription", "Transcripción"),
        title,
    );
    let stop = lang.pick("Stop", "Arrêter", "Detener");
    let ink = Text::body(palette.foreground).medium();
    let width = stage.measure(stop, ink) + 24.0;
    let area = Rect::from_min_size(pos2(308.0 - width, 10.0), vec2(width, 32.0));
    stage.rect(area, 8.0, palette.control, Some(palette.border));
    stage.text(area.center().x, 26.0, stop, ink.centered());
    stage.text(
        area.left() - 12.0,
        26.0,
        "12:08",
        Text::body(palette.muted_foreground).right(),
    );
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
        let y = 68.0 + 39.0 * index as f32;
        let name = Text::body(palette.muted_foreground)
            .sized(SUPPORTING_SIZE)
            .medium();
        stage.text(16.0, y, who, name);
        stage.text(16.0, y + 17.0, said, Text::body(palette.foreground));
    }
}

/// Chat: a question, the note it read, and the answer.
fn chat(stage: &Stage<'_>, lang: Lang) {
    let palette = &stage.palette;
    let asked = lang.pick(
        "When did I plant the garlic?",
        "Quand ai-je planté l’ail\u{a0}?",
        "¿Cuándo planté el ajo?",
    );
    let ink = Text::body(palette.foreground);
    let width = stage.measure(asked, ink) + 24.0;
    let area = Rect::from_min_size(pos2(304.0 - width, 16.0), vec2(width, 34.0));
    stage.rect(area, 10.0, palette.muted, Some(palette.border));
    stage.text(area.left() + 12.0, 33.0, asked, ink);
    let read = lang.pick("Read Garden", "Lu : Jardin", "Leído: Jardín");
    stage.icon(icons::NOTE, 24.0, 74.0, 16.0, palette.muted_foreground);
    stage.text(38.0, 74.0, read, Text::body(palette.muted_foreground));
    let answer = lang.pick(
        "On October 12, along the south fence. Your note says to harvest it in July.",
        "Le 12 octobre, le long de la clôture sud. Votre note prévoit la récolte en juillet.",
        "El 12 de octubre, junto a la cerca sur. Tu nota dice que se cosecha en julio.",
    );
    stage.paragraph(16.0, 94.0, 288.0, answer, ink);
}

/// Orbs: a scheduled run, done, with what it wrote.
fn orbs(stage: &Stage<'_>, lang: Lang) {
    let palette = &stage.palette;
    let name = lang.pick("Morning plan", "Plan du matin", "Plan de la mañana");
    let ink = Text::body(palette.foreground);
    let wide = stage.measure(name, ink.medium()) + 42.0;
    let pill = Rect::from_min_size(pos2((SIZE.x - wide) / 2.0, 12.0), vec2(wide, 28.0));
    stage.rect(pill, 14.0, palette.control, Some(palette.border));
    let orb = stage.plugin(PluginColor::Orange);
    stage.dot(pill.left() + 17.0, 26.0, 6.5, orb);
    stage.dot(
        pill.left() + 15.0,
        23.8,
        1.7,
        Color32::from_white_alpha(200),
    );
    stage.text(pill.left() + 30.0, 26.0, name, ink.medium());

    let card = Rect::from_min_size(pos2(16.0, 52.0), vec2(288.0, 48.0));
    stage.shadow(card, 10, surface_shadow(stage.dark()));
    stage.rect(card, 10.0, palette.surface, Some(palette.border));
    stage.icon(
        icons::DONE,
        34.0,
        76.0,
        16.0,
        stage.plugin(PluginColor::Green),
    );
    let when = lang.pick(
        "Weekdays at 8:00",
        "En semaine à 8:00",
        "Entre semana a las 8:00",
    );
    stage.text(50.0, 67.0, when, ink.medium());
    let quiet = Text::body(palette.muted_foreground).sized(SUPPORTING_SIZE);
    stage.text(50.0, 85.0, lang.pick("Done", "Terminé", "Hecho"), quiet);
    let said = lang.pick(
        "Three tasks are due today. Pick up the cake first. The bakery closes at noon.",
        "Trois tâches pour aujourd’hui. Passez d’abord prendre le gâteau. La pâtisserie ferme à midi.",
        "Tienes tres tareas para hoy. Primero recoge el pastel. La pastelería cierra a mediodía.",
    );
    stage.paragraph(16.0, 114.0, 288.0, said, ink);
}

impl Stage<'_> {
    fn plugin(&self, color: PluginColor) -> Color32 {
        plugin_color(self.ctx(), color)
    }
}
