//! Menus on list items, table rows and buttons, with egui's popup menus:
//! disabled items show but can't be chosen, separators draw as lines, and
//! the arrow keys move between items. Choosing an item sends its node ID.

use app_core::{ButtonIcon, PluginEvent, ViewKind, ViewNode};
use egui::{
    Align, Align2, Event, Key, Layout, Modifiers, Popup, PopupKind, Pos2, Rect, Response, Sense,
    Stroke, Ui, WidgetInfo,
    accesskit::{HasPopup, Role},
    pos2, vec2,
};

use super::Kit;
use crate::{
    common::{Btn, Size, Variant},
    icons,
    theme::{
        HAIRLINE, ICON_SMALL, Palette, SIDEBAR_SIZE, SPACE_8, SUPPORTING_SIZE, Weight,
        control_sm_radius, font, popover_frame,
    },
};

/// What happened to an open menu this frame.
pub(super) enum Outcome {
    Open,
    Closed,
    /// The menu item with this node ID was chosen.
    Chose(String),
}

/// The menu `menu` of the widget behind `response`, below the widget or
/// at `at`. `focus_first` gives its first item the keyboard, as a menu
/// opened from the keyboard does; it clears once the item has it.
pub(super) fn show(
    ui: &mut Ui,
    response: &Response,
    menu: &ViewNode,
    at: Option<Pos2>,
    focus_first: &mut bool,
) -> Outcome {
    let ViewKind::Menu { label } = &menu.kind else {
        return Outcome::Closed;
    };
    let label_font = font(ui.ctx(), crate::theme::BODY_SIZE, Weight::Regular);
    let widest_label = menu
        .children
        .iter()
        .filter_map(|item| match &item.kind {
            ViewKind::MenuItem { label, .. } => Some(
                ui.painter()
                    .layout_no_wrap(
                        label.clone(),
                        label_font.clone(),
                        egui::Color32::PLACEHOLDER,
                    )
                    .size()
                    .x,
            ),
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    let inner_width = (widest_label + 44.0).ceil().clamp(160.0, 260.0);
    let popup_width = inner_width + SPACE_8;
    let mut open = true;
    let mut chosen = None;
    let mut popup = Popup::from_response(response)
        .id(response.id.with("menu"))
        .kind(PopupKind::Menu)
        .width(popup_width)
        .layout(Layout::top_down_justified(Align::Min))
        .style(crate::theme::menu_style)
        .frame(popover_frame(ui.ctx()))
        .open_bool(&mut open)
        .accessible_name(label.clone());
    if let Some(at) = at {
        popup = popup.at_position(at);
    }
    popup.show(|ui| {
        ui.set_width(inner_width);
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut first = true;
        for item in &menu.children {
            match &item.kind {
                ViewKind::MenuItem { label, enabled } => {
                    let response = crate::common::menu_item(ui, None, label, None, false, *enabled);
                    if first && *enabled && *focus_first {
                        response.request_focus();
                        *focus_first = false;
                    }
                    if *enabled {
                        first = false;
                    }
                    if response.clicked() {
                        chosen = Some(item.id.clone());
                    }
                }
                ViewKind::Separator => {
                    crate::common::menu_separator(ui);
                }
                _ => {}
            }
        }
    });
    // The caller forgets the open menu, which closes the popup. Closing
    // `ui` here would close the nearest closable parent instead, such as
    // the Settings window a plugin's page sits in.
    if let Some(chosen) = chosen {
        return Outcome::Chose(chosen);
    }
    if open { Outcome::Open } else { Outcome::Closed }
}

/// Whether a key that opens a menu from the keyboard, the context-menu key
/// or Shift-F10, is in this frame's input. Takes it out when `take` is set.
pub(super) fn menu_key(ui: &Ui, take: bool) -> bool {
    let is_menu_key = |event: &Event| {
        matches!(
            event,
            Event::Key { key: Key::Menu, pressed: true, modifiers, .. } if !modifiers.any()
        ) || matches!(
            event,
            Event::Key { key: Key::F10, pressed: true, modifiers, .. }
                if modifiers.matches_exact(Modifiers::SHIFT)
        )
    };
    ui.input_mut(|input| {
        let found = input.events.iter().any(is_menu_key);
        if found && take {
            input.events.retain(|event| !is_menu_key(event));
        }
        found
    })
}

/// A menu button's state between frames.
#[derive(Clone, Copy)]
struct Opened {
    focus_first: bool,
}

/// A button. One that holds a menu opens it on a press, the context-menu
/// key or Shift-F10, and sends the chosen item; any other sends its press.
pub(super) fn button(ui: &mut Ui, node: &ViewNode, label: &str, kit: &mut Kit) {
    let look = if matches!(kit.place, super::Place::Sidebar(_)) {
        Look::Sidebar
    } else if super::panel::leads(node, kit) {
        Look::Primary
    } else if kit.quiet || matches!(kit.place, super::Place::Panel(_)) {
        Look::Small
    } else {
        Look::Plain
    };
    styled_button(ui, node, label, look, kit);
}

/// How a plugin's button looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    /// The legacy outline button.
    Plain,
    /// The one action that stands out, as a page heading's first button.
    Primary,
    /// A subtle secondary/outline button matching [`Look::Primary`]'s size,
    /// as a follow-up action in a stacked empty state.
    Secondary,
    /// No fill until hovered, as a page heading's other buttons.
    Ghost,
    /// [`Look::Primary`] and [`Look::Ghost`] in a page heading without room
    /// for them: a button that creates something shows its plus alone.
    PrimaryShort,
    GhostShort,
    /// Muted text, as a section heading's buttons.
    Quiet,
    /// A small outline pill, as a conversation's Resume or a suggested
    /// reply.
    Small,
    /// A row as wide as the sidebar, like the sidebar's own items.
    Sidebar,
}

/// What the button `node`, named `label`, is for, which picks its icon: as
/// the plugin said, or else as its label reads. One that opens a menu
/// needs the menu.
pub(super) fn purpose(node: &ViewNode, label: &str) -> ButtonIcon {
    match node.icon.unwrap_or_else(|| guessed(label)) {
        ButtonIcon::More | ButtonIcon::Repeat if node.children.is_empty() => ButtonIcon::Plain,
        icon => icon,
    }
}

/// What a button named `label` is for, as far as its words tell in Noura's
/// languages. Only for a plugin that says nothing about the button, such
/// as one built before it could.
fn guessed(label: &str) -> ButtonIcon {
    const CREATES: [&str; 9] = [
        "New ",
        "Add ",
        "Nouveau ",
        "Nouvel ",
        "Nouvelle ",
        "Ajouter ",
        "Nuevo ",
        "Nueva ",
        "Agregar ",
    ];
    if CREATES.iter().any(|start| label.starts_with(start)) {
        return ButtonIcon::Create;
    }
    match label {
        "More" | "Plus" | "Más" => return ButtonIcon::More,
        "Repeat" | "Répétition" | "Répéter" | "Repetición" | "Repetir" => {
            return ButtonIcon::Repeat;
        }
        _ => {}
    }
    match label.split_once(' ').map(|(first, rest)| {
        let last = rest.rsplit(' ').next().unwrap_or(rest);
        (first, last)
    }) {
        Some(("Previous", _) | (_, "précédent" | "précédente" | "anterior")) => {
            ButtonIcon::Previous
        }
        Some(("Next", _) | (_, "suivant" | "suivante" | "siguiente")) => ButtonIcon::Next,
        _ => ButtonIcon::Plain,
    }
}

/// The arrow of a heading's button that steps to the period before or
/// after.
fn step(purpose: ButtonIcon) -> Option<icons::Icon> {
    match purpose {
        ButtonIcon::Previous => Some(icons::CARET_LEFT),
        ButtonIcon::Next => Some(icons::CARET_RIGHT),
        _ => None,
    }
}

/// Measure the natural width of the button `node`, named `label`, for
/// `look`.
pub(super) fn measure_button(ui: &Ui, node: &ViewNode, label: &str, look: Look) -> f32 {
    let purpose = purpose(node, label);
    let creates = purpose == ButtonIcon::Create;
    match look {
        Look::PrimaryShort | Look::GhostShort if creates => Btn::icon_only(icons::PLUS, label)
            .size(Size::Sm)
            .measure(ui),
        Look::Primary | Look::PrimaryShort => {
            let button = Btn::new(label).variant(Variant::Default).size(Size::Sm);
            if creates {
                button.icon(icons::PLUS).measure(ui)
            } else {
                button.measure(ui)
            }
        }
        Look::Secondary | Look::Small => Btn::new(label)
            .variant(Variant::Secondary)
            .size(Size::Sm)
            .measure(ui),
        Look::Ghost | Look::GhostShort => match step(purpose) {
            Some(icon) => Btn::icon_only(icon, label).size(Size::Sm).measure(ui),
            None => Btn::new(label)
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .measure(ui),
        },
        _ => Btn::new(label).measure(ui),
    }
}

/// How wide a page heading draws the button `node`, named `label`.
pub(super) fn measure_heading_button(ui: &Ui, node: &ViewNode, label: &str, look: Look) -> f32 {
    if matches!(purpose(node, label), ButtonIcon::More | ButtonIcon::Repeat) {
        return Btn::icon_only(icons::MORE, label)
            .size(Size::Sm)
            .measure(ui);
    }
    measure_button(ui, node, label, look)
}

/// A plugin's button drawn the way `look` says.
pub(super) fn styled_button(ui: &mut Ui, node: &ViewNode, label: &str, look: Look, kit: &mut Kit) {
    styled_button_with_width(ui, node, label, look, None, kit);
}

/// A plugin's button drawn the way `look` says, stretched to `width` with
/// centered text when `width` is `Some`.
pub(super) fn styled_button_with_width(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    look: Look,
    width: Option<f32>,
    kit: &mut Kit,
) {
    // As in the legacy app, a heading's Previous and Next show as arrows,
    // and a button that creates something starts with a plus.
    let purpose = purpose(node, label);
    let step = step(purpose);
    let creates = purpose == ButtonIcon::Create;
    // The rest of the actions show as an ellipsis, and a repeat menu as a
    // loop of arrows.
    let more = purpose == ButtonIcon::More;
    let repeat = purpose == ButtonIcon::Repeat;
    fn sized<'a>(button: Btn<'a>, width: Option<f32>) -> Btn<'a> {
        match width {
            Some(width) => button.width(width).centered(),
            None => button,
        }
    }
    let draw = |ui: &mut Ui| match (look, step) {
        _ if more => Btn::icon_only(icons::MORE, label).size(Size::Sm).show(ui),
        _ if repeat => Btn::icon_only(icons::ARROWS_CLOCKWISE, label)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(ui),
        // Its name shows on hover, for two may stand in one row.
        (Look::PrimaryShort, _) if creates => Btn::icon_only(icons::PLUS, label)
            .variant(Variant::Default)
            .size(Size::Sm)
            .show(ui)
            .on_hover_text(label),
        (Look::GhostShort, _) if creates => Btn::icon_only(icons::PLUS, label)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(ui)
            .on_hover_text(label),
        (Look::Ghost | Look::GhostShort, Some(icon)) => {
            Btn::icon_only(icon, label).size(Size::Sm).show(ui)
        }
        (Look::Plain, _) => sized(Btn::new(label), width).show(ui),
        (Look::Primary | Look::PrimaryShort, _) => {
            let button = sized(
                Btn::new(label).variant(Variant::Default).size(Size::Sm),
                width,
            );
            if creates {
                button.icon(icons::PLUS).show(ui)
            } else {
                button.show(ui)
            }
        }
        (Look::Secondary, _) => sized(
            Btn::new(label).variant(Variant::Secondary).size(Size::Sm),
            width,
        )
        .show(ui),
        (Look::Ghost | Look::GhostShort, None) => sized(
            Btn::new(label).variant(Variant::Ghost).size(Size::Sm),
            width,
        )
        .show(ui),
        (Look::Quiet, _) => quiet_link(ui, label),
        (Look::Small, _) => sized(Btn::new(label).size(Size::Sm), width).show(ui),
        (Look::Sidebar, _) => sidebar_action_button(ui, label, creates),
    };
    let menu = node
        .children
        .first()
        .filter(|child| matches!(child.kind, ViewKind::Menu { .. }));
    let Some(menu) = menu else {
        let response = draw(ui);
        kit.anchor(&node.id, response.rect, false);
        if response.clicked() {
            kit.events.push(PluginEvent::Pressed(node.id.clone()));
        }
        return;
    };
    let id = kit.id(&node.id);
    let mut opened: Option<Opened> = ui.data(|data| data.get_temp(id));
    kit.popup_open |= opened.is_some();
    let response = draw(ui);
    kit.anchor(&node.id, response.rect, false);
    let from_keys =
        ui.input(|input| input.key_pressed(Key::Enter) || input.key_pressed(Key::Space));
    if response.has_focus() && opened.is_none() && menu_key(ui, true) {
        opened = Some(Opened { focus_first: true });
    } else if response.clicked() {
        opened = match opened {
            Some(_) => None,
            None => Some(Opened {
                focus_first: from_keys,
            }),
        };
    }
    let expanded = opened.is_some();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(HasPopup::Menu);
        node.set_expanded(expanded);
    });
    if let Some(state) = &mut opened {
        match show(ui, &response, menu, None, &mut state.focus_first) {
            Outcome::Open => {}
            Outcome::Closed => {
                opened = None;
                response.request_focus();
            }
            Outcome::Chose(item) => {
                opened = None;
                kit.events.push(PluginEvent::Chosen(item));
                response.request_focus();
            }
        }
    }
    ui.data_mut(|data| match opened {
        Some(state) => {
            data.insert_temp(id, state);
        }
        None => data.remove::<Opened>(id),
    });
}

/// A link-like button in 12 px muted text that turns the foreground color
/// and underlines on hover, as the legacy section links did.
/// A sidebar action row aligned with list rows and section headers:
/// 28 px tall, muted at rest, brightening on hover, with an 8 px row inset.
fn sidebar_action_button(ui: &mut Ui, label: &str, creates: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), crate::tree::ROW_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_sm_radius();
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        if pressed {
            painter.rect_filled(
                rect,
                corner,
                crate::common::mix(palette.sidebar_accent, palette.foreground, 0.05),
            );
        } else if hovered {
            painter.rect_filled(rect, corner, palette.sidebar_accent);
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, corner, &palette);
        }
        let color = if hovered || pressed {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        let inset = crate::theme::spacing(ui.ctx()).inset_row;
        let text_left = if creates {
            let icon_rect = Rect::from_min_size(
                pos2(rect.left() + inset, rect.center().y - ICON_SMALL / 2.0),
                vec2(ICON_SMALL, ICON_SMALL),
            );
            icons::paint(painter, icons::PLUS, icon_rect, color, false);
            icon_rect.right() + SPACE_8
        } else {
            rect.left() + inset
        };
        let room = (rect.right() - inset - text_left).max(0.0);
        let galley = egui::WidgetText::from(egui::RichText::new(label).font(font(
            ui.ctx(),
            SIDEBAR_SIZE,
            Weight::Regular,
        )))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            room,
            egui::TextStyle::Button,
        );
        painter.galley(
            Align2::LEFT_CENTER
                .anchor_size(pos2(text_left, rect.center().y), galley.size())
                .min,
            galley,
            color,
        );
    }
    response
}

fn quiet_link(ui: &mut Ui, label: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(SUPPORTING_SIZE),
        egui::Color32::PLACEHOLDER,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        let color = if pressed {
            palette.foreground.gamma_multiply(0.75)
        } else if hovered {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        ui.painter().galley(rect.min, galley, color);
        if hovered || pressed {
            ui.painter()
                .hline(rect.x_range(), rect.bottom(), Stroke::new(HAIRLINE, color));
        }
        if response.has_focus() {
            crate::common::focus_ring(
                ui.painter(),
                rect.expand(2.0),
                control_sm_radius(),
                &palette,
            );
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(label: &str, icon: Option<ButtonIcon>, menu: bool) -> ButtonIcon {
        let menu = menu.then(|| ViewNode {
            id: "menu".into(),
            kind: ViewKind::Menu {
                label: label.into(),
            },
            icon: None,
            children: Vec::new(),
        });
        let node = ViewNode {
            id: "button".into(),
            kind: ViewKind::Button {
                label: label.into(),
            },
            icon,
            children: menu.into_iter().collect(),
        };
        purpose(&node, label)
    }

    #[test]
    fn a_button_keeps_the_icon_its_plugin_gave_whatever_its_label() {
        for label in ["New task", "Neue Aufgabe", "Previous week", "More", "Plus"] {
            for icon in [
                ButtonIcon::Create,
                ButtonIcon::Previous,
                ButtonIcon::Next,
                ButtonIcon::More,
                ButtonIcon::Repeat,
                ButtonIcon::Plain,
            ] {
                assert_eq!(button(label, Some(icon), true), icon, "{label}");
            }
        }
    }

    #[test]
    fn a_button_without_an_icon_gets_the_one_its_label_reads_as() {
        for (labels, icon) in [
            (
                ["New task", "Nouvelle tâche", "Nueva tarea"],
                ButtonIcon::Create,
            ),
            (
                ["Previous week", "Semaine précédente", "Semana anterior"],
                ButtonIcon::Previous,
            ),
            (
                ["Next month", "Mois suivant", "Mes siguiente"],
                ButtonIcon::Next,
            ),
            (["More", "Plus", "Más"], ButtonIcon::More),
            (["Repeat", "Répéter", "Repetir"], ButtonIcon::Repeat),
            (["Today", "Aujourd'hui", "Hoy"], ButtonIcon::Plain),
        ] {
            for label in labels {
                assert_eq!(button(label, None, true), icon, "{label}");
            }
        }
    }

    #[test]
    fn a_button_without_a_menu_never_shows_a_menus_icon() {
        assert_eq!(button("More", None, false), ButtonIcon::Plain);
        assert_eq!(
            button("Autres", Some(ButtonIcon::More), false),
            ButtonIcon::Plain
        );
    }
}
