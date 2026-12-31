//! The access menu: how far an Orb goes before it asks you, as one button
//! in a composer's row that opens a menu of three levels upward. A plugin
//! places it with an `orb-capabilities` host node; Noura draws it and
//! answers it, and the plugin hears nothing of what you do in it. In a
//! panel the same levels open from a setting's line: see
//! `crate::orb_capabilities`.

use app_core::{AccessLevel, App, CapabilityChoice, i18n::Lang};
use egui::{
    Id, Key, Popup, PopupCloseBehavior, PopupKind, Rect, RectAlign, Response, Sense, TextStyle,
    TextWrapMode, Ui, WidgetInfo, WidgetText,
    accesskit::{HasPopup, Role, Toggled},
    pos2, vec2,
};

use super::{
    Kit,
    grouped_picker::{self, FRAME},
};
use crate::{
    ai::alert,
    common::mix,
    icons,
    theme::{
        BODY_SIZE, ICON_SMALL, ICON_XS, Palette, ROW_HEIGHT, SPACE_2, SPACE_4, SPACE_6, SPACE_8,
        SPACE_12, SPACE_16, SUPPORTING_SIZE, Weight, control_radius, font, popover_frame,
    },
};

/// How wide the menu is, its frame included, when the window has room.
pub(crate) const WIDTH: f32 = 320.0;

/// Room at a row's end for its check.
const CHECK_ROOM: f32 = SPACE_8 + ICON_SMALL + SPACE_8;

const LEVELS: [AccessLevel; 3] = [AccessLevel::Ask, AccessLevel::Auto, AccessLevel::Full];

/// The button's name for screen readers and the menu's.
pub(crate) fn title(lang: Lang) -> &'static str {
    lang.pick("Access", "Accès", "Acceso")
}

pub(crate) fn name(level: AccessLevel, lang: Lang) -> &'static str {
    match level {
        AccessLevel::Ask => lang.pick("Ask first", "Demander d'abord", "Preguntar primero"),
        AccessLevel::Auto => lang.pick("Auto", "Auto", "Auto"),
        AccessLevel::Full => lang.pick("Full access", "Accès complet", "Acceso total"),
    }
}

/// What `level` asks about, as `app_core::approvals` decides it: Ask also
/// asks before the consequential calls Auto asks about.
fn line(level: AccessLevel, lang: Lang) -> &'static str {
    match level {
        AccessLevel::Ask => lang.pick(
            "Asks before changes and risky steps",
            "Demande avant les modifications et les étapes risquées",
            "Pregunta antes de los cambios y los pasos arriesgados",
        ),
        AccessLevel::Auto => lang.pick(
            "Asks only before risky steps",
            "Demande seulement avant les étapes risquées",
            "Pregunta solo antes de los pasos arriesgados",
        ),
        AccessLevel::Full => lang.pick(
            "Acts without asking, outside the workspace too.",
            "Agit sans demander, même hors de l'espace de travail.",
            "Actúa sin preguntar, también fuera del espacio de trabajo.",
        ),
    }
}

/// What the open menu remembers between frames, in egui's memory under
/// the node's ID. The menu is closed while there is none.
#[derive(Clone, Default)]
struct Open {
    /// Opened with a key, so the level in use takes the keyboard.
    focus: bool,
    /// The message box, when it had the keyboard as the menu opened: it
    /// gets it back.
    back: Option<Id>,
    /// Why the last pick changed nothing.
    problem: Option<String>,
}

/// Where the menu sits in a composer.
pub(super) struct Composed {
    /// The composer's message box.
    pub(super) text: Id,
    /// The message box had the keyboard as the frame began.
    pub(super) typing: bool,
    /// The room for the button. It shows its icon alone when its words
    /// don't fit.
    pub(super) room: f32,
}

/// The access menu of the Orb `orb`, under the node `node`. Returns
/// whether its button shrank to its icon.
pub(super) fn in_composer(
    ui: &mut Ui,
    node: &str,
    orb: &str,
    kit: &mut Kit,
    composed: &Composed,
) -> bool {
    let shown = match kit.app.orb_capabilities(orb) {
        Ok(shown) => shown,
        Err(error) => {
            let palette = Palette::of(ui.ctx());
            let text = egui::RichText::new(crate::common::message(ui.ctx(), &error.message))
                .size(SUPPORTING_SIZE)
                .color(palette.destructive);
            ui.scope(|ui| {
                ui.set_max_width(composed.room);
                ui.add(egui::Label::new(text).truncate());
            });
            return false;
        }
    };
    let level = shown.access();
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    let browser = shown.browser;
    let lang = kit.app.lang();
    let id = kit.id(node);
    let mut state: Option<Open> = ui.data(|data| data.get_temp(id));
    kit.popup_open |= state.is_some();
    let (response, small) = button(ui, level, lang, composed.room, state.is_some());
    if response.clicked() {
        let keys = ui.input(|input| input.key_pressed(Key::Enter) || input.key_pressed(Key::Space));
        state = match state {
            Some(_) => None,
            None => Some(Open {
                focus: keys,
                back: composed.typing.then_some(composed.text),
                problem: None,
            }),
        };
    }
    let expanded = state.is_some();
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_role(Role::ComboBox);
        builder.set_label(title(lang));
        builder.set_value(name(level, lang));
        builder.set_has_popup(HasPopup::Menu);
        builder.set_expanded(expanded);
    });
    let response = if small && !expanded {
        response.on_hover_text(name(level, lang))
    } else {
        response
    };
    let Some(mut menu) = state else {
        ui.data_mut(|data| data.remove::<Open>(id));
        return small;
    };
    let width = WIDTH.min(ui.ctx().content_rect().width() - SPACE_16);
    let mut open = true;
    let mut picked = None;
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    let mut toggled_browser = false;
    let escaped = ui.input(|input| input.key_pressed(Key::Escape));
    Popup::from_response(&response)
        .id(id.with("menu"))
        .kind(PopupKind::Menu)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .style(crate::theme::menu_style)
        .frame(popover_frame(ui.ctx()))
        .align(RectAlign::TOP_START)
        .align_alternatives(&[])
        .gap(SPACE_4)
        .width(width)
        .open_bool(&mut open)
        .accessible_name(title(lang).to_owned())
        .show(|ui| {
            ui.set_width(width - SPACE_8);
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(problem) = &menu.problem {
                alert(ui, problem);
                ui.add_space(SPACE_4);
            }
            picked = levels(ui, level, lang, |shown, row| {
                if shown == level && std::mem::take(&mut menu.focus) {
                    row.request_focus();
                }
            });
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            {
                crate::common::menu_separator(ui);
                if browser_row(ui, browser, lang).clicked() {
                    toggled_browser = true;
                }
            }
        });
    // A click elsewhere takes the keyboard there.
    let keyed = picked.is_some() || escaped;
    if let Some(picked) = picked {
        // A pick that fails keeps the menu open to say why.
        menu.problem = change(kit.app, orb, level, picked).err();
        open = menu.problem.is_some();
    }
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    if toggled_browser {
        menu.problem = kit
            .app
            .choose_orb_capability(orb, &CapabilityChoice::Browser(!browser))
            .err()
            .map(|error| error.message);
        open = true;
    }
    if open {
        ui.data_mut(|data| data.insert_temp(id, menu));
    } else {
        ui.data_mut(|data| data.remove::<Open>(id));
        if keyed {
            match menu.back {
                Some(text) => ui.memory_mut(|memory| memory.request_focus(text)),
                None => response.request_focus(),
            }
        }
    }
    small
}

/// Set the Orb's level to `picked`, and say why when it can't be.
fn change(app: &mut App, orb: &str, level: AccessLevel, picked: AccessLevel) -> Result<(), String> {
    if picked == level {
        return Ok(());
    }
    app.choose_orb_capability(orb, &CapabilityChoice::Access(picked))
        .map_err(|error| error.message)
}

/// The button: the level and a caret, or a key when `room` is too small
/// for them. Every level looks the same. Returns its response and whether
/// it shows the key.
fn button(ui: &mut Ui, level: AccessLevel, lang: Lang, room: f32, open: bool) -> (Response, bool) {
    let palette = Palette::of(ui.ctx());
    let color = palette.muted_foreground;
    let text = grouped_picker::line(
        ui,
        name(level, lang),
        font(ui.ctx(), BODY_SIZE, Weight::Medium),
        f32::INFINITY,
    );
    let width = FRAME + text.size().x;
    let small = width > room;
    let (rect, response) =
        grouped_picker::composer_button(ui, if small { ROW_HEIGHT } else { width }, open);
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, title(lang)));
    if !ui.is_rect_visible(rect) {
        return (response, small);
    }
    let painter = ui.painter();
    if small {
        let mark = Rect::from_center_size(rect.center(), vec2(ICON_SMALL, ICON_SMALL));
        icons::paint(painter, icons::KEY, mark, color, false);
        return (response, small);
    }
    let at = pos2(
        rect.left() + SPACE_12,
        rect.center().y - text.size().y / 2.0,
    );
    painter.galley(at, text, color);
    let caret = Rect::from_center_size(
        pos2(rect.right() - SPACE_8 - ICON_XS / 2.0, rect.center().y),
        vec2(ICON_XS, ICON_XS),
    );
    icons::paint(painter, icons::CARET_DOWN, caret, color, false);
    (response, small)
}

/// A row for each level, with a check at `level`, the one in use. Tells
/// `drawn` about each, and returns the one you picked.
pub(crate) fn levels(
    ui: &mut Ui,
    level: AccessLevel,
    lang: Lang,
    mut drawn: impl FnMut(AccessLevel, &Response),
) -> Option<AccessLevel> {
    let mut picked = None;
    for shown in LEVELS {
        let row = row(ui, name(shown, lang), line(shown, lang), shown == level);
        drawn(shown, &row);
        if row.clicked() {
            picked = Some(shown);
        }
    }
    picked
}

/// A level's row: its name over its line, and a check when it's the one
/// in use.
fn row(ui: &mut Ui, name: &str, line: &str, checked: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let room = (width - SPACE_8 - CHECK_ROOM).max(0.0);
    let title = grouped_picker::line(ui, name, font(ui.ctx(), BODY_SIZE, Weight::Medium), room);
    let detail = WidgetText::from(egui::RichText::new(line).size(SUPPORTING_SIZE)).into_galley(
        ui,
        Some(TextWrapMode::Wrap),
        room,
        TextStyle::Small,
    );
    let top = SPACE_6; // half-step: a menu row's padding over two lines
    let between = SPACE_2; // half-step: a menu row's name sits close to its line
    let height = top + title.size().y + between + detail.size().y + top;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::MenuItemRadio, true, checked, name));
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_description(line);
        builder.set_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        });
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if response.is_pointer_button_down_on() {
        let fill = mix(palette.accent, palette.foreground, 0.05);
        painter.rect_filled(rect, control_radius(), fill);
    } else if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, control_radius(), palette.accent);
    }
    let left = rect.left() + SPACE_8;
    let below = rect.top() + top + title.size().y + between;
    if checked {
        let mark = Rect::from_center_size(
            pos2(
                rect.right() - SPACE_16,
                rect.top() + top + title.size().y / 2.0,
            ),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        icons::paint(painter, icons::CHECK, mark, palette.foreground, false);
    }
    painter.galley(pos2(left, rect.top() + top), title, palette.foreground);
    painter.galley(pos2(left, below), detail, palette.muted_foreground);
    response
}

/// The Browser toggle row inside Chat's access menu.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn browser_row(ui: &mut Ui, on: bool, lang: Lang) -> Response {
    let palette = Palette::of(ui.ctx());
    let label = lang.pick("Browser", "Navigateur", "Navegador");
    let width = ui.available_width();
    let room = (width - SPACE_8 - CHECK_ROOM).max(0.0);
    let title = grouped_picker::line(ui, label, font(ui.ctx(), BODY_SIZE, Weight::Medium), room);
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::MenuItemCheckBox, true, on, label));
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_toggled(if on { Toggled::True } else { Toggled::False });
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if response.is_pointer_button_down_on() {
        let fill = mix(palette.accent, palette.foreground, 0.05);
        painter.rect_filled(rect, control_radius(), fill);
    } else if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, control_radius(), palette.accent);
    }
    let left = rect.left() + SPACE_8;
    if on {
        let mark = Rect::from_center_size(
            pos2(rect.right() - SPACE_16, rect.center().y),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        icons::paint(painter, icons::CHECK, mark, palette.foreground, false);
    }
    painter.galley(
        pos2(left, rect.center().y - title.size().y / 2.0),
        title,
        palette.foreground,
    );
    response
}

#[cfg(test)]
mod tests;
