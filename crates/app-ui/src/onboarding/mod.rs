//! The dialog that opens before any workspace: it creates one or opens a
//! folder, then offers the plugins. It also shows when the last workspace
//! can't open.
//!
//! This only draws. Each frame it takes a [`View`] and hands back the
//! [`Action`] a press asked for; `app-core` decides what a name or a
//! folder allows and writes to disk, once, after the last button.
//!
//! The dialog sits in the window itself and not in a modal layer, so the
//! window's own buttons and its title bar keep working around it.

mod backdrop;
mod copy;
pub(crate) mod flow;

use app_core::{RecentWorkspace, i18n::Lang};
use egui::{
    Align, CentralPanel, Color32, Frame, Id, Key, Layout, Rect, Response, RichText, ScrollArea,
    Sense, Stroke, TextEdit, TextureHandle, Ui, UiBuilder, WidgetInfo, accesskit::Role, pos2, vec2,
};

pub(crate) use copy::{OFFERS, default_name};

use crate::{
    common::{Btn, NodeBounds, SWITCH, Size, Variant, focus_ring, mix, paint_switch},
    icons::{self, Icon},
    preview,
    theme::{
        BODY_SIZE, HAIRLINE, ICON, ICON_SMALL, LARGE_TITLE_SIZE, Palette, SPACE_0, SPACE_4,
        SPACE_8, SPACE_12, SPACE_16, SPACE_24, SPACE_32, SUPPORTING_SIZE, Weight, card_radius,
        control_radius, font, modal_frame, prefers_reduced_motion, surface_shadow,
    },
};

/// The dialog's width, and its content's.
const WIDTH: f32 = 440.0;

/// Below this height the dialog tightens, down to the smallest window.
const ROOMY: f32 = 560.0;

/// How long the dialog takes to arrive, and a step to take its place.
const ARRIVE: f32 = 0.24;
const TURN: f32 = 0.2;

/// What the dialog shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Step<'a> {
    /// Create or open, with the recent workspaces when there are some.
    Start,
    /// The last workspace can't open, and why.
    Problem { name: &'a str, why: &'a str },
    /// The new workspace's name and place.
    Create {
        /// Where it goes: its folder with its name, as people read it.
        path: &'a str,
        place: Place<'a>,
    },
    /// The plugins, for a new workspace or for a folder that's there.
    Plugins { for_folder: bool },
}

/// Whether the new workspace can go where it's asked to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Place<'a> {
    Free,
    /// The name is still empty.
    Unnamed,
    /// A folder with that name is there already. It can open instead.
    Taken,
    /// The name or the folder can't be used, and why.
    Refused(&'a str),
}

/// What the dialog draws from.
pub(crate) struct View<'a> {
    pub(crate) step: Step<'a>,
    pub(crate) recents: &'a [RecentWorkspace],
    pub(crate) name: &'a mut String,
    /// Whether each of [`OFFERS`] is on.
    pub(crate) plugins: &'a mut [bool; OFFERS.len()],
    /// Why the last button's work failed.
    pub(crate) problem: Option<&'a str>,
    /// A workspace is opening or being made, so nothing else can start.
    pub(crate) busy: bool,
    /// A press waits for the disk.
    pub(crate) waiting: bool,
}

/// What a press asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    New,
    OpenFolder,
    OpenSynced,
    OpenRecent(String),
    TryAgain,
    ChangePlace,
    /// Open the folder that has the new workspace's name.
    OpenTaken,
    Back,
    Continue,
    /// The last button: create or open the workspace.
    Finish,
}

/// Draw the dialog over the picture of the app, and return what was
/// pressed.
pub(crate) fn show(ui: &mut Ui, lang: Lang, view: &mut View<'_>) -> Option<Action> {
    let ctx = ui.ctx().clone();
    let escaped = !preview::take_escape(&ctx)
        && matches!(view.step, Step::Create { .. } | Step::Plugins { .. })
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape));
    let mut action = escaped.then_some(Action::Back);
    CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
        ui.set_panel_bounds();
        let window = ui.max_rect();
        backdrop::paint(ui.painter(), window, ui.visuals().dark_mode);
        if let Some(pressed) = dialog(ui, window, lang, view, 1.0) {
            action = Some(pressed);
        }
    });
    if action.is_some() {
        preview::close(&ctx);
    }
    action
}

/// Forget the dialog's step and place, so it arrives anew the next time.
fn forget(ctx: &egui::Context) {
    let id = turn_id(ctx);
    ctx.data_mut(|data| data.remove::<Turn>(id));
    preview::close(ctx);
}

fn turn_id(ctx: &egui::Context) -> Id {
    Id::unique(("onboarding", ctx.viewport_id()))
}

/// What the dialog remembers between frames.
#[derive(Debug, Clone, Copy)]
struct Turn {
    /// The step that shows, by its place in the flow.
    step: u8,
    /// When it took its place, and when the dialog first showed.
    since: f64,
    opened: f64,
    /// The dialog's height when the step changed, and its content's.
    from: f32,
    height: f32,
    /// Whether this step already has its keyboard focus.
    focused: bool,
}

fn order(step: &Step<'_>) -> u8 {
    match step {
        Step::Start | Step::Problem { .. } => 0,
        Step::Create { .. } => 1,
        Step::Plugins { .. } => 2,
    }
}

/// Draw the dialog in the middle of `window`, `strength` opaque.
fn dialog(
    ui: &mut Ui,
    window: Rect,
    lang: Lang,
    view: &mut View<'_>,
    strength: f32,
) -> Option<Action> {
    let ctx = ui.ctx().clone();
    let now = ui.input(|input| input.time);
    let id = turn_id(&ctx);
    let step = order(&view.step);
    let mut turn: Turn = ctx.data(|data| data.get_temp(id)).unwrap_or(Turn {
        step,
        since: f64::NEG_INFINITY,
        opened: now,
        from: 0.0,
        height: 0.0,
        focused: false,
    });
    let still = prefers_reduced_motion(&ctx);
    let part = |since: f64, over: f32| {
        if still {
            1.0
        } else {
            egui::emath::easing::cubic_out((((now - since) as f32) / over).clamp(0.0, 1.0))
        }
    };
    if turn.step != step {
        // A change in the middle of another starts from where it is.
        turn.from = egui::lerp(turn.from..=turn.height, part(turn.since, TURN));
        turn = Turn {
            step,
            since: now,
            height: 0.0,
            focused: false,
            ..turn
        };
    }
    let arrived = part(turn.opened, ARRIVE);
    let turned = part(turn.since, TURN);

    let roomy = window.height() >= ROOMY;
    let edge = if roomy { SPACE_32 } else { SPACE_12 };
    let inset = if roomy { SPACE_24 } else { SPACE_16 };
    let width = WIDTH.min(window.width() - edge * 2.0);
    let tallest = window.height() - edge * 2.0;
    let known = turn.height > 0.0;
    let height = if known {
        let from = if turn.from > 0.0 {
            turn.from
        } else {
            turn.height
        };
        egui::lerp(from..=turn.height, turned)
    } else if turn.from > 0.0 {
        turn.from
    } else {
        tallest
    };
    let rise = (1.0 - arrived) * SPACE_12;
    let center = window.center() + vec2(0.0, rise);
    let rect = Rect::from_center_size(center, vec2(width, height.min(tallest)));

    let mut action = None;
    let mut used = height;
    let builder = UiBuilder::new()
        .max_rect(rect)
        .accessibility_role(Role::Dialog)
        .accessibility_label(title(&view.step, view.recents, lang));
    ui.bounded_scope(builder, |ui| {
        ui.set_opacity(if known { arrived * strength } else { 0.0 });
        let dark = ui.visuals().dark_mode;
        let frame = modal_frame(ui.ctx());
        let corner = egui::CornerRadius::same(16);
        ui.painter().add(frame.shadow.as_shape(rect, corner));
        ui.painter()
            .add(surface_shadow(dark).as_shape(rect, corner));
        ui.painter().rect(
            rect,
            corner,
            frame.fill,
            frame.stroke,
            egui::StrokeKind::Outside,
        );
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        ui.multiply_opacity(turned);
        let inner = Rect::from_min_size(
            rect.min + vec2(inset, inset),
            vec2(width - inset * 2.0, tallest - inset * 2.0),
        );
        let mut ui = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        ui.spacing_mut().item_spacing.y = SPACE_0;
        let mut screen = Screen {
            lang,
            roomy,
            panel: rect,
            busy: view.busy,
            waiting: view.waiting,
            focus: !turn.focused && known,
        };
        action = match view.step {
            Step::Start if view.recents.is_empty() => screen.welcome(&mut ui),
            Step::Start => screen.recents(&mut ui, view.recents, None),
            Step::Problem { name, why } => screen.recents(&mut ui, view.recents, Some((name, why))),
            Step::Create { path, place } => screen.create(&mut ui, view.name, path, place),
            Step::Plugins { for_folder } => {
                screen.plugins(&mut ui, view.plugins, for_folder, view.problem)
            }
        };
        used = (ui.min_rect().height() + inset * 2.0).min(tallest);
    });
    if known {
        turn.focused = true;
    }
    if (used - turn.height).abs() > 0.5 {
        if known {
            // The same step grew, as a message appeared: follow it.
            turn.from = height;
            turn.since = turn.since.max(now - f64::from(TURN) * 0.5);
        }
        turn.height = used;
        ctx.request_discard("onboarding: the dialog measured its height");
    }
    if arrived < 1.0 || turned < 1.0 {
        ctx.request_repaint();
    }
    ctx.data_mut(|data| data.insert_temp(id, turn));
    action
}

fn title(step: &Step<'_>, recents: &[RecentWorkspace], lang: Lang) -> String {
    match step {
        Step::Start if recents.is_empty() => lang.pick(
            "Welcome to Noura",
            "Bienvenue dans Noura",
            "Te damos la bienvenida a Noura",
        ),
        Step::Start => lang.pick(
            "Open a workspace",
            "Ouvrir un espace de travail",
            "Abrir un espacio de trabajo",
        ),
        Step::Problem { name, .. } => {
            return match lang {
                Lang::En => format!("Can\u{2019}t open {name}"),
                Lang::Fr => format!("Impossible d\u{2019}ouvrir {name}"),
                Lang::Es => format!("No se puede abrir {name}"),
            };
        }
        Step::Create { .. } => lang.pick(
            "New workspace",
            "Nouvel espace de travail",
            "Nuevo espacio de trabajo",
        ),
        Step::Plugins { .. } => lang.pick(
            "Choose your plugins",
            "Choisissez vos extensions",
            "Elige tus complementos",
        ),
    }
    .to_owned()
}

/// One frame of a step.
struct Screen {
    lang: Lang,
    roomy: bool,
    /// The dialog's rectangle.
    panel: Rect,
    busy: bool,
    waiting: bool,
    /// The step just took its place, so its first control takes the
    /// keyboard.
    focus: bool,
}

impl Screen {
    fn gap(&self) -> f32 {
        if self.roomy { SPACE_24 } else { SPACE_12 }
    }

    /// Give `response` the keyboard when the step starts.
    fn start_on(&mut self, response: &Response) {
        if self.focus {
            response.request_focus();
            self.focus = false;
        }
    }

    fn welcome(&mut self, ui: &mut Ui) -> Option<Action> {
        let lang = self.lang;
        let mut action = None;
        if self.roomy {
            ui.add_space(SPACE_16);
        }
        mark(ui, if self.roomy { 64.0 } else { 40.0 });
        ui.add_space(if self.roomy { SPACE_16 } else { SPACE_8 });
        heading(ui, &title(&Step::Start, &[], lang));
        ui.add_space(self.gap());
        let new = option_row(
            ui,
            icons::NEW_FOLDER,
            new_label(lang),
            lang.pick(
                "Start fresh in a folder of its own",
                "Commencez à neuf, dans son propre dossier",
                "Empieza de cero, en su propia carpeta",
            ),
            !self.busy,
        );
        self.start_on(&new);
        if new.clicked() {
            action = Some(Action::New);
        }
        ui.add_space(SPACE_8);
        let open = option_row(
            ui,
            icons::FOLDER_OPEN,
            open_label(lang),
            lang.pick(
                "Keep going with notes you already have",
                "Continuez avec les notes que vous avez déjà",
                "Sigue con las notas que ya tienes",
            ),
            !self.busy,
        );
        if open.clicked() {
            action = Some(Action::OpenFolder);
        }
        ui.add_space(if self.roomy { SPACE_16 } else { SPACE_8 });
        ui.vertical_centered(|ui| {
            let synced = Btn::new(lang.pick(
                "Open a synced workspace",
                "Ouvrir un espace synchronisé",
                "Abrir un espacio sincronizado",
            ))
            .variant(Variant::Ghost)
            .quiet()
            .enabled(!self.busy);
            if synced.show(ui).clicked() {
                action = Some(Action::OpenSynced);
            }
        });
        action
    }

    fn recents(
        &mut self,
        ui: &mut Ui,
        recents: &[RecentWorkspace],
        problem: Option<(&str, &str)>,
    ) -> Option<Action> {
        let lang = self.lang;
        let palette = Palette::of(ui.ctx());
        let mut action = None;
        if self.roomy {
            ui.add_space(SPACE_8);
        }
        match problem {
            None => {
                mark(ui, if self.roomy { 48.0 } else { 32.0 });
                ui.add_space(if self.roomy { SPACE_12 } else { SPACE_8 });
                heading(ui, &title(&Step::Start, recents, lang));
            }
            Some((name, why)) => {
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    let ink = palette.destructive;
                    ui.painter()
                        .circle_filled(rect.center(), 20.0, ink.gamma_multiply(0.1));
                    let glyph = Rect::from_center_size(rect.center(), vec2(ICON, ICON));
                    icons::paint(ui.painter(), icons::WARNING, glyph, ink, false);
                });
                ui.add_space(SPACE_12);
                heading(ui, &title(&Step::Problem { name, why }, recents, lang));
                ui.add_space(SPACE_8);
                centered_text(ui, why);
                ui.add_space(SPACE_16);
                let again = Btn::new(lang.pick("Try again", "Réessayer", "Reintentar"))
                    .variant(Variant::Default)
                    .size(Size::Lg)
                    .width(ui.available_width())
                    .centered()
                    .enabled(!self.busy)
                    .show(ui);
                self.start_on(&again);
                if again.clicked() {
                    action = Some(Action::TryAgain);
                }
            }
        }
        ui.add_space(self.gap());
        if !recents.is_empty() {
            if problem.is_some() {
                small_label(ui, lang.pick("Recent", "Récents", "Recientes"));
                ui.add_space(SPACE_8);
            }
            let footer = 40.0 + SPACE_12;
            self.scrolling(ui, footer, |screen, ui| {
                group(ui, recents.len(), |ui, index, joins| {
                    let recent = &recents[index];
                    let row = recent_row(ui, recent, joins, !screen.busy);
                    if index == 0 {
                        screen.start_on(&row);
                    }
                    if row.clicked() {
                        action = Some(Action::OpenRecent(recent.workspace_id.clone()));
                    }
                });
            });
            ui.add_space(SPACE_12);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            let width = (ui.available_width() - SPACE_8) / 2.0;
            for (icon, label, asked) in [
                (icons::NEW_FOLDER, new_label(lang), Action::New),
                (icons::FOLDER_OPEN, open_label(lang), Action::OpenFolder),
            ] {
                let button = Btn::new(label)
                    .icon(icon)
                    .size(Size::Lg)
                    .width(width)
                    .centered()
                    .enabled(!self.busy);
                if button.show(ui).clicked() {
                    action = Some(asked);
                }
            }
        });
        action
    }

    fn create(
        &mut self,
        ui: &mut Ui,
        name: &mut String,
        path: &str,
        place: Place<'_>,
    ) -> Option<Action> {
        let lang = self.lang;
        let palette = Palette::of(ui.ctx());
        let mut action = None;
        if self.header(ui, &title(&Step::Create { path, place }, &[], lang)) {
            action = Some(Action::Back);
        }
        ui.add_space(self.gap());
        let label = small_label(ui, lang.pick("Name", "Nom", "Nombre"));
        ui.add_space(SPACE_8);
        let field = ui
            .add_enabled(
                !self.busy,
                TextEdit::singleline(name)
                    .desired_width(f32::INFINITY)
                    .min_size(vec2(0.0, 40.0))
                    .align(egui::Align2::LEFT_CENTER),
            )
            .labelled_by(label.id);
        if self.focus {
            field.request_focus();
            self.focus = false;
            let mut state = TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
            let end = egui::text::CCursor::new(name.chars().count());
            let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), end);
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), field.id);
        }
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        ui.add_space(SPACE_16);
        small_label(ui, lang.pick("Location", "Emplacement", "Ubicación"));
        ui.add_space(SPACE_8);
        if place_row(ui, path, lang, !self.busy) {
            action = Some(Action::ChangePlace);
        }
        let ready = place == Place::Free;
        match place {
            Place::Free | Place::Unnamed => {}
            Place::Taken => {
                ui.add_space(SPACE_12);
                let open = lang.pick("Open it", "Ouvrir", "Abrirla");
                let why = lang.pick(
                    "A folder with this name is already here.",
                    "Un dossier porte déjà ce nom à cet endroit.",
                    "Ya hay una carpeta con este nombre aquí.",
                );
                if message(ui, why, palette.foreground, Some(open)) {
                    action = Some(Action::OpenTaken);
                }
            }
            Place::Refused(why) => {
                ui.add_space(SPACE_12);
                message(ui, why, palette.destructive, None);
            }
        }
        ui.add_space(self.gap());
        let next = lang.pick("Continue", "Continuer", "Continuar");
        if self.main_button(ui, next, ready).clicked() || (entered && ready) {
            action = Some(Action::Continue);
        }
        action
    }

    fn plugins(
        &mut self,
        ui: &mut Ui,
        on: &mut [bool; OFFERS.len()],
        for_folder: bool,
        problem: Option<&str>,
    ) -> Option<Action> {
        let lang = self.lang;
        let palette = Palette::of(ui.ctx());
        let mut action = None;
        if self.header(ui, &title(&Step::Plugins { for_folder }, &[], lang)) {
            action = Some(Action::Back);
        }
        ui.add_space(SPACE_4);
        let line = if for_folder {
            lang.pick(
                "Noura adds a .noura folder. Your files stay as they are.",
                "Noura ajoute un dossier .noura. Vos fichiers restent tels quels.",
                "Noura agrega una carpeta .noura. Tus archivos quedan como están.",
            )
        } else {
            lang.pick(
                "You can change these later in Settings.",
                "Vous pourrez les changer plus tard dans les réglages.",
                "Puedes cambiarlos más tarde en Ajustes.",
            )
        };
        centered_text(ui, line);
        ui.add_space(if self.roomy { SPACE_16 } else { SPACE_12 });
        let said = problem.map_or(0.0, |why| {
            let width = ui.available_width() - ICON_SMALL - SPACE_8;
            let why = galley(ui, why, 13.0, Weight::Regular, width, true);
            why.size().y.max(ICON_SMALL) + SPACE_12
        });
        let below = 40.0 + SPACE_16 + said;
        self.scrolling(ui, below, |screen, ui| {
            group(ui, OFFERS.len(), |ui, index, joins| {
                plugin_row(ui, &OFFERS[index], &mut on[index], joins, screen);
            });
        });
        if let Some(why) = problem {
            ui.add_space(SPACE_12);
            message(ui, why, palette.destructive, None);
        }
        ui.add_space(SPACE_16);
        let label = if for_folder {
            lang.pick("Open folder", "Ouvrir le dossier", "Abrir carpeta")
        } else {
            lang.pick(
                "Create workspace",
                "Créer l’espace de travail",
                "Crear espacio de trabajo",
            )
        };
        let finish = self.main_button(ui, label, true);
        self.start_on(&finish);
        preview::yield_to(ui.ctx(), finish.rect);
        if finish.clicked() {
            action = Some(Action::Finish);
        }
        action
    }

    /// The title between Back and the same room at the other end. Returns
    /// whether Back was pressed.
    fn header(&self, ui: &mut Ui, title: &str) -> bool {
        let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 32.0));
        let label = self.lang.pick("Back", "Retour", "Atrás");
        // Back sits by the dialog's corner, its icon in line with the
        // content below.
        let place = row.translate(vec2(-SPACE_8, 0.0));
        let back = Btn::icon_only(icons::BACK, label)
            .quiet()
            .enabled(!self.busy)
            .show(&mut ui.new_child(UiBuilder::new().max_rect(place)))
            .clicked();
        let title = title_galley(ui, title, row.width() - 80.0);
        let id = ui.scope_id().with("title");
        let response = ui.interact(row.shrink2(vec2(40.0, 0.0)), id, Sense::hover());
        let text = title.text().to_owned();
        response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, &text));
        let at = row.center() - title.size() / 2.0;
        ui.painter()
            .galley(at, title, Palette::of(ui.ctx()).foreground);
        ui.advance_cursor_after_rect(row);
        back
    }

    /// The dialog's one main button, across its width.
    fn main_button(&self, ui: &mut Ui, label: &str, ready: bool) -> Response {
        let button = Btn::new(label)
            .variant(Variant::Default)
            .size(Size::Lg)
            .width(ui.available_width())
            .centered()
            .enabled(ready && !self.busy && !self.waiting);
        if self.busy || self.waiting {
            button.icon(icons::SPINNER).show(ui)
        } else {
            button.show(ui)
        }
    }

    /// Draw `add` in what's left of the dialog above `below` points, and
    /// scroll it when it's taller.
    fn scrolling(&mut self, ui: &mut Ui, below: f32, add: impl FnOnce(&mut Self, &mut Ui)) {
        let room = (ui.max_rect().bottom() - ui.cursor().top() - below).max(80.0);
        // The rows' shadow and focus ring draw past their edges.
        ScrollArea::vertical()
            .max_height(room)
            .auto_shrink([false, true])
            .content_margin(egui::Margin::ZERO)
            .show(ui, |ui| add(self, ui));
    }
}

fn new_label(lang: Lang) -> &'static str {
    lang.pick("New workspace", "Nouvel espace", "Nuevo espacio")
}

fn open_label(lang: Lang) -> &'static str {
    lang.pick("Open a folder", "Ouvrir un dossier", "Abrir una carpeta")
}

/// Noura's mark, `side` points large.
fn mark(ui: &mut Ui, side: f32) {
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let pixels = (side * ui.pixels_per_point()).round() as u32;
        if let Some(texture) = mark_texture(ui.ctx(), pixels) {
            let size = egui::Vec2::splat(pixels as f32 / ui.pixels_per_point());
            let corner = egui::emath::GuiRounding::round_to_pixels(rect.min, ui.pixels_per_point());
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(
                texture.id(),
                Rect::from_min_size(corner, size),
                whole,
                Color32::WHITE,
            );
        }
    });
}

/// The mark at exactly `side` pixels, so it stays sharp.
fn mark_texture(ctx: &egui::Context, side: u32) -> Option<TextureHandle> {
    let id = Id::unique(("onboarding-mark", side));
    if let Some(kept) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return Some(kept);
    }
    let bytes = include_bytes!("../../assets/brand/noura-mark.png");
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let image = image::imageops::resize(&image, side, side, image::imageops::FilterType::Lanczos3);
    let size = [side as usize, side as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    let texture = ctx.load_texture("onboarding-mark", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}

fn title_galley(ui: &Ui, text: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(crate::theme::text(
        ui.ctx(),
        text,
        LARGE_TITLE_SIZE,
        Weight::Semibold,
    ))
    .into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        egui::TextStyle::Heading,
    )
}

fn heading(ui: &mut Ui, text: &str) {
    let galley = title_galley(ui, text, ui.available_width());
    ui.vertical_centered(|ui| {
        let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
        ui.painter()
            .galley(rect.min, galley, Palette::of(ui.ctx()).foreground);
    });
}

fn centered_text(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui.ctx());
    ui.vertical_centered(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .size(BODY_SIZE)
                    .color(palette.muted_foreground),
            )
            .wrap()
            .halign(Align::Center),
        );
    });
}

fn small_label(ui: &mut Ui, text: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium))
            .color(palette.muted_foreground),
    )
}

/// A card's fill for a row the pointer is on.
fn row_fill(response: &Response, enabled: bool, palette: &Palette) -> Option<Color32> {
    if enabled && response.is_pointer_button_down_on() {
        Some(mix(palette.control_hover, palette.foreground, 0.03))
    } else if enabled && response.hovered() {
        Some(palette.control_hover)
    } else {
        None
    }
}

/// A choice that leads on: an icon, its name, a line and a chevron, in a
/// card of its own.
fn option_row(ui: &mut Ui, icon: Icon, name: &str, line: &str, enabled: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let pad = SPACE_16;
    let tile = 40.0;
    let room = width - pad * 2.0 - tile - SPACE_12 * 2.0 - ICON_SMALL;
    let title = galley(ui, name, BODY_SIZE + 1.0, Weight::Medium, room, false);
    let detail = galley(ui, line, 13.0, Weight::Regular, room, true);
    let text = title.size().y + SPACE_4 / 2.0 + detail.size().y;
    let height = (text + pad * 2.0).max(72.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(line));
    let painter = ui.painter();
    let corner = egui::CornerRadius::same(12);
    let dark = ui.visuals().dark_mode;
    painter.add(surface_shadow(dark).as_shape(rect, corner));
    let fill = row_fill(&response, enabled, &palette).unwrap_or(palette.surface);
    painter.rect(
        rect,
        corner,
        fill,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
    if response.has_focus() {
        focus_ring(painter, rect, corner, &palette);
    }
    let square = Rect::from_min_size(
        pos2(rect.left() + pad, rect.center().y - tile / 2.0),
        vec2(tile, tile),
    );
    painter.rect_filled(square, card_radius(), palette.brand_soft);
    let glyph = Rect::from_center_size(square.center(), vec2(ICON, ICON));
    icons::paint(painter, icon, glyph, palette.brand, false);
    let x = square.right() + SPACE_12;
    let y = rect.center().y - text / 2.0;
    let below = y + title.size().y + SPACE_4 / 2.0;
    painter.galley(pos2(x, y), title, palette.foreground);
    painter.galley(pos2(x, below), detail, palette.muted_foreground);
    chevron(painter, rect, pad, &palette);
    response
}

fn chevron(painter: &egui::Painter, rect: Rect, pad: f32, palette: &Palette) {
    let glyph = Rect::from_center_size(
        pos2(rect.right() - pad - ICON_SMALL / 2.0, rect.center().y),
        vec2(ICON_SMALL, ICON_SMALL),
    );
    let ink = palette.muted_foreground.gamma_multiply(0.7);
    icons::paint(painter, icons::CARET_RIGHT, glyph, ink, false);
}

fn galley(
    ui: &Ui,
    text: &str,
    size: f32,
    weight: Weight,
    width: f32,
    wrap: bool,
) -> std::sync::Arc<egui::Galley> {
    let mode = if wrap {
        egui::TextWrapMode::Wrap
    } else {
        egui::TextWrapMode::Truncate
    };
    egui::WidgetText::from(RichText::new(text).font(font(ui.ctx(), size, weight))).into_galley(
        ui,
        Some(mode),
        width,
        egui::TextStyle::Body,
    )
}

/// `text` in one line of `width`, with its middle left out when it's
/// longer: a path's start and its end both tell where it is.
fn path_galley(ui: &Ui, text: &str, size: f32, width: f32) -> std::sync::Arc<egui::Galley> {
    let lay = |text: &str| galley(ui, text, size, Weight::Regular, f32::INFINITY, false);
    let whole = lay(text);
    if whole.size().x <= width {
        return whole;
    }
    let letters: Vec<char> = text.chars().collect();
    let cut = |kept: usize| {
        let start = kept / 3;
        let end = letters.len() - (kept - start);
        let first: String = letters[..start].iter().collect();
        let last: String = letters[end..].iter().collect();
        format!("{first}\u{2026}{last}")
    };
    let (mut fits, mut over) = (0, letters.len());
    while over - fits > 1 {
        let middle = usize::midpoint(fits, over);
        if lay(&cut(middle)).size().x <= width {
            fits = middle;
        } else {
            over = middle;
        }
    }
    lay(&cut(fits))
}

/// Which of a card's ends a row touches.
#[derive(Clone, Copy)]
struct Joins {
    top: bool,
    bottom: bool,
}

impl Joins {
    fn corners(self) -> egui::CornerRadius {
        let end = |at: bool| if at { 12 } else { 0 };
        egui::CornerRadius {
            nw: end(self.top),
            ne: end(self.top),
            sw: end(self.bottom),
            se: end(self.bottom),
        }
    }
}

/// `count` rows in one card, a hairline between them.
fn group(ui: &mut Ui, count: usize, mut row: impl FnMut(&mut Ui, usize, Joins)) {
    let palette = Palette::of(ui.ctx());
    let corner = egui::CornerRadius::same(12);
    let under = ui.painter().add(egui::Shape::Noop);
    let over = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_0;
        for index in 0..count {
            if index > 0 {
                let y = ui.cursor().top();
                let x = ui.max_rect().x_range();
                let line = Stroke::new(HAIRLINE, palette.border);
                ui.painter().hline(x, y, line);
            }
            let joins = Joins {
                top: index == 0,
                bottom: index + 1 == count,
            };
            row(ui, index, joins);
        }
    });
    let rect = over.response.rect;
    ui.painter().set(
        under,
        egui::Shape::rect_filled(rect, corner, palette.surface),
    );
    ui.painter().rect_stroke(
        rect,
        corner,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
}

/// A recent workspace: its initial, its name and its folder.
fn recent_row(ui: &mut Ui, recent: &RecentWorkspace, joins: Joins, enabled: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let pad = SPACE_12;
    let tile = 32.0;
    let room = width - pad * 2.0 - tile - SPACE_12 * 2.0 - ICON_SMALL;
    let name = galley(ui, &recent.name, BODY_SIZE, Weight::Medium, room, false);
    let path = path_galley(ui, &recent.path, SUPPORTING_SIZE, room);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let text = name.size().y + path.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, text + SPACE_12 * 2.0), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &recent.name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_description(recent.path.as_str());
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let corners = joins.corners();
    if let Some(fill) = row_fill(&response, enabled, &palette) {
        painter.rect_filled(rect, corners, fill);
    }
    if response.has_focus() {
        focus_ring(painter, rect.shrink(HAIRLINE), corners, &palette);
    }
    let square = Rect::from_min_size(
        pos2(rect.left() + pad, rect.center().y - tile / 2.0),
        vec2(tile, tile),
    );
    let initial = recent
        .name
        .chars()
        .next()
        .map(|letter| letter.to_uppercase());
    painter.rect(
        square,
        control_radius(),
        palette.muted,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.text(
        square.center(),
        egui::Align2::CENTER_CENTER,
        initial.into_iter().flatten().collect::<String>(),
        font(ui.ctx(), BODY_SIZE, Weight::Semibold),
        palette.foreground,
    );
    let x = square.right() + SPACE_12;
    let y = rect.center().y - text / 2.0;
    let below = y + name.size().y;
    painter.galley(pos2(x, y), name, palette.foreground);
    painter.galley(pos2(x, below), path, palette.muted_foreground);
    chevron(painter, rect, pad, &palette);
    response
}

/// Where the workspace goes, with Change. Returns whether it was pressed.
fn place_row(ui: &mut Ui, path: &str, lang: Lang, enabled: bool) -> bool {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, path));
    ui.painter().rect(
        rect,
        control_radius(),
        palette.surface,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
    let button = Btn::new(lang.pick("Change\u{2026}", "Modifier\u{2026}", "Cambiar\u{2026}"))
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .enabled(enabled);
    let wide = button.measure(ui);
    let place = Rect::from_min_size(
        pos2(
            rect.right() - wide - SPACE_4 - SPACE_4 / 2.0,
            rect.center().y - 14.0,
        ),
        vec2(wide, 28.0),
    );
    let glyph = Rect::from_center_size(
        pos2(rect.left() + SPACE_12 + ICON_SMALL / 2.0, rect.center().y),
        vec2(ICON_SMALL, ICON_SMALL),
    );
    icons::paint(
        ui.painter(),
        icons::FOLDER,
        glyph,
        palette.muted_foreground,
        false,
    );
    let x = glyph.right() + SPACE_8;
    let text = path_galley(ui, path, BODY_SIZE, place.left() - SPACE_8 - x);
    let at = pos2(x, rect.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, palette.foreground);
    let mut end = ui.new_child(UiBuilder::new().max_rect(place));
    button.show(&mut end).clicked()
}

/// What stands in the way, with `open` as a way out. Returns whether that
/// was pressed.
fn message(ui: &mut Ui, text: &str, ink: Color32, open: Option<&str>) -> bool {
    let mut pressed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let button = open.map(|label| Btn::new(label).size(Size::Sm));
        let wide = button
            .as_ref()
            .map_or(0.0, |button| button.measure(ui) + SPACE_8);
        let (icon, _) = ui.allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover());
        icons::paint(ui.painter(), icons::WARNING, icon, ink, false);
        let width = ui.available_width() - wide;
        let text = galley(ui, text, 13.0, Weight::Regular, width, true);
        let (rect, response) = ui.allocate_exact_size(vec2(width, text.size().y), Sense::hover());
        let said = text.text().to_owned();
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_live(egui::accesskit::Live::Polite);
        });
        ui.painter().galley(rect.min, text, ink);
        if let Some(button) = button {
            pressed = button.show(ui).clicked();
        }
    });
    pressed
}

/// A plugin: its icon, its name with the information button beside it, a
/// line, and a switch. The whole row turns it on and off.
fn plugin_row(ui: &mut Ui, offer: &copy::Offer, on: &mut bool, joins: Joins, screen: &Screen) {
    let lang = screen.lang;
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let pad = SPACE_16;
    let x = pad + ICON + SPACE_12;
    let room = width - x - SPACE_16 - SWITCH.x - pad;
    let name = copy::name(offer.clip, lang);
    let title = galley(ui, name, BODY_SIZE, Weight::Medium, room - 28.0, false);
    let mut lines = vec![(copy::line(offer.clip, lang), palette.muted_foreground)];
    if let Some(line) = copy::sends(offer.sends, lang) {
        lines.push((line, palette.muted_foreground));
    }
    let said = lines
        .iter()
        .map(|(line, _)| *line)
        .collect::<Vec<_>>()
        .join(". ");
    let lines: Vec<_> = lines
        .into_iter()
        .map(|(line, ink)| {
            let line = galley(ui, line, SUPPORTING_SIZE, Weight::Regular, room, true);
            (line, ink)
        })
        .collect();
    let gap = SPACE_4 / 2.0;
    let text = title.size().y
        + lines
            .iter()
            .map(|(line, _)| line.size().y + gap)
            .sum::<f32>();
    // half-step: rows this many need to sit closer than two lines' padding
    let height = text + 10.0 * 2.0;
    let enabled = !screen.busy;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), sense);
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let checked = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, checked, name));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(said));
    let top = rect.center().y - text / 2.0;
    let name_center = top + title.size().y / 2.0;
    let name_end = rect.left() + x + title.size().x;
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corners = joins.corners();
        if let Some(fill) = row_fill(&response, enabled, &palette) {
            painter.rect_filled(rect, corners, fill);
        }
        let glyph = Rect::from_min_size(
            pos2(rect.left() + pad, rect.center().y - ICON / 2.0),
            vec2(ICON, ICON),
        );
        icons::paint(painter, offer.icon, glyph, palette.foreground, false);
        painter.galley(pos2(rect.left() + x, top), title, palette.foreground);
        let mut y = name_center * 2.0 - top;
        for (line, ink) in lines {
            y += gap;
            let height = line.size().y;
            painter.galley(pos2(rect.left() + x, y), line, ink);
            y += height;
        }
        let switch = Rect::from_center_size(
            pos2(rect.right() - pad - SWITCH.x / 2.0, rect.center().y),
            SWITCH,
        );
        paint_switch(ui, switch, &response, checked, enabled);
        if response.has_focus() {
            focus_ring(ui.painter(), rect.shrink(HAIRLINE), corners, &palette);
        }
    }
    let center = pos2(name_end + SPACE_4 + 12.0, name_center);
    preview::info_button(
        ui,
        center,
        offer.clip,
        &copy::about_name(offer.clip, lang),
        &copy::about(offer.clip, lang),
        rect,
        screen.panel,
    );
}

#[cfg(test)]
mod tests;
