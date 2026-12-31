//! The rail: a narrow column of pages, such as Files and the Inbox, with
//! the workspace switcher and Settings buttons at the bottom. A click
//! shows a page, and you reorder pages by dragging them or with Alt-Up
//! and Alt-Down. `app-core` owns the pages and their order.

use app_core::{App, OpenAs, command_id};
use egui::{
    Align, Align2, Color32, CursorIcon, FontId, Id, Key, Layout, Modifiers, PointerButton, Rect,
    Sense, Stroke, StrokeKind, Theme, Ui, UiBuilder, WidgetInfo,
    accesskit::{Action, AriaCurrent, HasPopup, Role},
    pos2, vec2,
};

use crate::{
    NouraUi,
    common::NodeBounds,
    icons, keys,
    kit::{MenuItem, MenuSeparator, Popover},
    platform_metrics::{MAC_WINDOW_BUTTON_FIRST_CENTER, MAC_WINDOW_BUTTON_PITCH},
    theme::{
        HAIRLINE, ICON as ICON_SIZE, Palette, RAIL_ITEM as ITEM_SIZE, SPACE_0, SPACE_4, SPACE_8,
        TITLE_SIZE, Weight, anim_time, contrast_ink, control_radius, font, pill, surface_shadow,
    },
};

/// The space between two items.
const ITEM_GAP: f32 = SPACE_4;
/// The space above the first item and below the last, as far as the
/// sidebar's first row sits under the title bar row.
const END_INSET: f32 = SPACE_8;

/// Where the window's close, minimize and zoom buttons go on macOS, in
/// points of the screen from the window's top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowButtons {
    /// The middle of the three buttons.
    pub center: egui::Pos2,
    /// The distance from one button's center to the next one's.
    pub pitch: f32,
}

/// Where the window's buttons go on macOS at the zoom factor `zoom`:
/// across, where AppKit puts them, which doesn't zoom; down, centered on
/// the title bar row, which does.
pub fn window_buttons(zoom: f32) -> WindowButtons {
    WindowButtons {
        center: pos2(
            MAC_WINDOW_BUTTON_FIRST_CENTER + MAC_WINDOW_BUTTON_PITCH,
            crate::theme::TITLE_BAR_HEIGHT * zoom / 2.0,
        ),
        pitch: MAC_WINDOW_BUTTON_PITCH,
    }
}

/// The Settings button's ID, so focus can return to it when Settings
/// closes.
pub(crate) fn settings_button_id() -> Id {
    Id::unique("rail-settings")
}

/// Live drag state stored in egui memory while reordering the rail.
#[derive(Clone, Debug, Default)]
struct RailDrag {
    page_id: String,
    from: usize,
    target: usize,
    grab_offset_y: f32,
    current_y: f32,
}

fn drag_state_id() -> Id {
    Id::unique("rail-drag")
}

fn item_id(page_id: &str) -> Id {
    Id::unique(("rail-page", page_id))
}

fn reorder_offset_id(id: Id) -> Id {
    id.with("reorder-offset")
}

/// Vertical displacement for a non-dragged rail item at `index` while
/// dragging `from -> target`.
fn reorder_offset(index: usize, from: usize, target: usize, pitch: f32) -> f32 {
    if from < target && index > from && index <= target {
        -pitch
    } else if target < from && index >= target && index < from {
        pitch
    } else {
        0.0
    }
}

fn target_index(current_y: f32, first_center_y: f32, pitch: f32, count: usize) -> usize {
    let max_index = count.saturating_sub(1) as f32;
    ((current_y - first_center_y) / pitch)
        .round()
        .clamp(0.0, max_index) as usize
}

fn set_visual_bounds(ctx: &egui::Context, id: Id, rect: Rect) {
    ctx.accesskit_node_builder(id, |node| {
        node.set_bounds(egui::accesskit::Rect {
            x0: rect.min.x.into(),
            y0: rect.min.y.into(),
            x1: rect.max.x.into(),
            y1: rect.max.y.into(),
        });
    });
}

struct RailItem<'a> {
    index: usize,
    page_id: &'a str,
    title: &'a str,
    /// Its page's icon, or none to show its title's first letter.
    icon: Option<icons::Icon>,
    id: Id,
    slot: Rect,
    rect: Rect,
    response: egui::Response,
    is_current: bool,
    badge: Option<app_core::RailBadge>,
}

/// Whether one of the rail's pages has keyboard focus.
pub(crate) fn has_focus(ctx: &egui::Context, app: &App) -> bool {
    ctx.memory(|memory| memory.focused())
        .is_some_and(|focused| app.rail().iter().any(|page| item_id(&page.id) == focused))
}

/// Draw a page's symbol in `rect`: its icon, filled while it shows, or
/// else the first letter of its title.
fn paint_symbol(
    painter: &egui::Painter,
    icon: Option<icons::Icon>,
    title: &str,
    rect: Rect,
    color: Color32,
    current: bool,
) {
    if let Some(icon) = icon {
        let square = Rect::from_center_size(rect.center(), vec2(ICON_SIZE, ICON_SIZE));
        icons::paint(painter, icon, square, color, current);
        return;
    }
    let letter: String = title
        .chars()
        .next()
        .map(|letter| letter.to_uppercase().collect())
        .unwrap_or_default();
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        FontId::proportional(TITLE_SIZE),
        color,
    );
}

/// A page's badge on its symbol's top right corner: contrasting digits on an
/// orange pill for waiting items, or a small blue dot for finished unread runs.
fn paint_badge(painter: &egui::Painter, rect: Rect, badge: app_core::RailBadge, cutout: Color32) {
    match badge {
        app_core::RailBadge::Waiting(count) => {
            let text = if count > 99 {
                "99+".to_owned()
            } else {
                count.to_string()
            };
            let orange = crate::theme::plugin_color(painter.ctx(), app_core::PluginColor::Orange);
            let ink = contrast_ink(orange);
            let galley =
                painter.layout_no_wrap(text, font(painter.ctx(), 10.0, Weight::Semibold), ink);
            let height = 14.0;
            let width = (galley.size().x + SPACE_8).max(height);
            let max_center_x = rect.right() + SPACE_8 - HAIRLINE - width / 2.0;
            let chip = Rect::from_center_size(
                pos2((rect.right() - 5.0).min(max_center_x), rect.top() + 6.0),
                vec2(width, height),
            );
            painter.rect_filled(chip.expand(1.5), pill(), cutout);
            painter.rect_filled(chip, pill(), orange);
            painter.galley(chip.center() - galley.size() / 2.0, galley, ink);
        }
        app_core::RailBadge::Finished => {
            let blue = crate::theme::plugin_color(painter.ctx(), app_core::PluginColor::Blue);
            let center = pos2(rect.right() - 4.0, rect.top() + 6.0);
            painter.circle_filled(center, 5.5, cutout);
            painter.circle_filled(center, 4.0, blue);
        }
    }
}

fn paint_item(
    ui: &Ui,
    item: &RailItem<'_>,
    paint_rect: Rect,
    palette: &Palette,
    interactive: bool,
) {
    if !ui.is_rect_visible(paint_rect) {
        return;
    }
    let time = anim_time(ui.ctx(), 0.14);
    let hovered = interactive && item.response.hovered();
    let active_t = if time == 0.0 {
        f32::from(item.is_current)
    } else {
        ui.ctx()
            .animate_bool_with_time(item.id.with("active"), item.is_current, time)
    };
    let hover_t = if time == 0.0 {
        f32::from(hovered)
    } else {
        ui.ctx()
            .animate_bool_with_time(item.id.with("hover"), hovered, time)
    };
    let painter = ui.painter();
    let corner = control_radius();
    let pressed = interactive && item.response.is_pointer_button_down_on();
    if pressed {
        painter.rect_filled(
            paint_rect,
            corner,
            crate::common::mix(palette.sidebar_accent, palette.foreground, 0.06),
        );
    } else {
        let base = crate::common::mix(
            Color32::TRANSPARENT,
            palette.sidebar_accent.gamma_multiply(0.75),
            hover_t,
        );
        let fill = crate::common::mix(base, palette.sidebar_accent, active_t);
        if fill.a() > 0 {
            painter.rect_filled(paint_rect, corner, fill);
        }
    }
    if active_t > 0.01 {
        let cue = Rect::from_center_size(
            pos2(item.slot.left() + 1.5, paint_rect.center().y),
            vec2(3.0, 14.0 * active_t),
        );
        painter.rect_filled(cue, pill(), palette.brand.gamma_multiply(active_t));
    }
    if item.response.has_focus() {
        crate::common::focus_ring(painter, paint_rect, corner, palette);
    }
    let lit = active_t.max(hover_t).max(f32::from(pressed));
    let color = crate::common::mix(palette.muted_foreground, palette.foreground, lit);
    paint_symbol(
        painter,
        item.icon,
        item.title,
        paint_rect,
        color,
        item.is_current,
    );
    if let Some(badge) = item.badge {
        paint_badge(painter, paint_rect, badge, palette.sidebar);
    }
}

fn paint_dragged_item(ui: &Ui, item: &RailItem<'_>, paint_rect: Rect, palette: &Palette) {
    if !ui.is_rect_visible(paint_rect) {
        return;
    }
    let dark = ui.ctx().theme() == Theme::Dark;
    let time = anim_time(ui.ctx(), 0.14);
    let active_t = if time == 0.0 {
        f32::from(item.is_current)
    } else {
        ui.ctx()
            .animate_bool_with_time(item.id.with("active"), item.is_current, time)
    };
    let painter = ui.painter();
    let corner = control_radius();
    let fill = if dark {
        palette.sidebar_accent
    } else {
        palette.surface
    };
    painter.add(surface_shadow(dark).as_shape(paint_rect, corner));
    painter.rect(
        paint_rect,
        corner,
        fill,
        Stroke::new(HAIRLINE, palette.border),
        StrokeKind::Inside,
    );
    if active_t > 0.01 {
        let cue = Rect::from_center_size(
            pos2(item.slot.left() + 1.5, paint_rect.center().y),
            vec2(3.0, 14.0 * active_t),
        );
        painter.rect_filled(cue, pill(), palette.brand.gamma_multiply(active_t));
    }
    paint_symbol(
        painter,
        item.icon,
        item.title,
        paint_rect,
        palette.foreground,
        item.is_current,
    );
    if let Some(badge) = item.badge {
        paint_badge(painter, paint_rect, badge, fill);
    }
}

pub(crate) fn show(ui: &mut Ui, state: &mut NouraUi) {
    let lang = state.app.lang();
    let pages: Vec<(String, String)> = state
        .app
        .rail()
        .iter()
        .map(|page| {
            let title = crate::common::page_title(&page.id, &page.title, lang);
            (page.id.clone(), title)
        })
        .collect();
    let current = state.app.current_page().to_owned();
    // A page's badge, such as what waits for you or finished unread in Chat
    // or Orbs, sits on its symbol.
    let badges: Vec<Option<app_core::RailBadge>> = pages
        .iter()
        .map(|(id, _)| state.app.rail_badge(id))
        .collect();
    let palette = Palette::of(ui.ctx());
    let mut open = None;
    let mut open_side = None;
    let mut hide_page = None;
    let mut moved = None;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Navigation)
        .accessibility_label(lang.pick("Pages", "Pages", "Páginas"));
    // The rail starts under the title bar row.
    // Items sit `ITEM_GAP` apart and nothing more.
    ui.spacing_mut().item_spacing.y = SPACE_0;
    ui.bounded_scope(builder, |ui| {
        ui.add_space(END_INSET);
        let mut items = Vec::with_capacity(pages.len());
        for (index, (page_id, title)) in pages.iter().enumerate() {
            let (_, slot) = ui.allocate_space(vec2(ui.available_width(), ITEM_SIZE));
            ui.add_space(ITEM_GAP);
            let rect = Rect::from_center_size(slot.center(), vec2(ITEM_SIZE, ITEM_SIZE));
            let id = item_id(page_id);
            let response = ui.interact(rect, id, Sense::click_and_drag());
            response.widget_info(|| WidgetInfo::labeled(Role::Link, true, title));
            let is_current = *page_id == current;
            let badge = badges[index];
            ui.ctx().accesskit_node_builder(id, |node| {
                node.add_action(Action::Focus);
                if is_current {
                    node.set_aria_current(AriaCurrent::Page);
                }
                // Screen readers read the badge after the page's name.
                match badge {
                    Some(app_core::RailBadge::Waiting(count)) => {
                        node.set_description(count.to_string());
                    }
                    Some(app_core::RailBadge::Finished) => {
                        node.set_description(lang.pick("Unread", "Non lu", "Sin leer"));
                    }
                    None => {}
                }
            });
            items.push(RailItem {
                index,
                page_id,
                title,
                icon: icons::of_page(&state.app, page_id),
                id,
                slot,
                rect,
                response,
                is_current,
                badge,
            });
        }

        let drag_id = drag_state_id();
        let mut drag = ui
            .ctx()
            .data(|data| data.get_temp::<RailDrag>(drag_id))
            .and_then(|mut active| {
                let from = items
                    .iter()
                    .position(|item| item.page_id == active.page_id)?;
                active.from = from;
                Some(active)
            });

        if drag.is_none() && items.len() > 1 {
            for item in &items {
                if item.response.drag_started_by(PointerButton::Primary) {
                    let origin = ui.input(|input| {
                        input
                            .pointer
                            .press_origin()
                            .or_else(|| input.pointer.interact_pos())
                            .or_else(|| input.pointer.latest_pos())
                    });
                    let grab_offset_y = origin.map_or(0.0, |pos| pos.y - item.rect.center().y);
                    drag = Some(RailDrag {
                        page_id: item.page_id.to_owned(),
                        from: item.index,
                        target: item.index,
                        grab_offset_y,
                        current_y: item.rect.center().y,
                    });
                    break;
                }
            }
        }

        let pitch = ITEM_SIZE + ITEM_GAP;
        let first_slot_center_y = items.first().map_or(0.0, |item| item.rect.center().y);
        let last_slot_center_y = items.last().map_or(0.0, |item| item.rect.center().y);
        let slot_center_x = items.first().map_or(0.0, |item| item.rect.center().x);

        let mut committed_drag: Option<RailDrag> = None;
        let had_drag = drag.is_some();
        if let Some(mut active) = drag.take() {
            let escaped = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
            if !escaped {
                let pointer = ui.input(|input| {
                    input
                        .pointer
                        .interact_pos()
                        .or_else(|| input.pointer.latest_pos())
                });
                if let Some(pointer) = pointer {
                    active.current_y = (pointer.y - active.grab_offset_y)
                        .clamp(first_slot_center_y, last_slot_center_y);
                    active.target =
                        target_index(active.current_y, first_slot_center_y, pitch, items.len());
                }
                let released = ui.input(|input| {
                    input.pointer.primary_released() || !input.pointer.primary_down()
                });
                if released {
                    if active.target != active.from {
                        moved = Some((active.page_id.clone(), Move::To(active.target)));
                        committed_drag = Some(active);
                    }
                } else {
                    drag = Some(active);
                }
            }
        }

        if let Some(active) = &drag {
            ui.ctx()
                .data_mut(|data| data.insert_temp(drag_id, active.clone()));
            crate::escape::keep(ui.ctx(), ui.layer_id());
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else {
            ui.ctx()
                .data_mut(|data| data.remove_temp::<RailDrag>(drag_id));
        }

        let drag_active = had_drag || drag.is_some() || committed_drag.is_some();
        for item in &items {
            if !drag_active {
                item.response.clone().on_hover_text(item.title);
                // A page opens in a new tab with Cmd-click (Ctrl-click on
                // Windows and Linux), a middle-click or its menu.
                if item.response.clicked() {
                    let command = ui.input(|input| input.modifiers.command);
                    let how = if command {
                        OpenAs::Kept
                    } else {
                        OpenAs::Preview
                    };
                    open = Some((item.page_id.to_owned(), how));
                } else if item.response.middle_clicked() {
                    open = Some((item.page_id.to_owned(), OpenAs::Kept));
                }
            }
            let open_tab_label = lang.pick(
                "Open in new tab",
                "Ouvrir dans un nouvel onglet",
                "Abrir en nueva pestaña",
            );
            let open_side_label = lang.pick(
                "Open in side panel",
                "Ouvrir dans le panneau latéral",
                "Abrir en el panel lateral",
            );
            let hide_label = lang.pick(
                "Hide from rail",
                "Masquer de la barre",
                "Ocultar de la barra",
            );
            let menu_width = [
                MenuItem::new(open_tab_label).measure(ui),
                MenuItem::new(open_side_label).measure(ui),
                MenuItem::new(hide_label).measure(ui),
            ]
            .into_iter()
            .fold(180.0_f32, f32::max)
            .ceil()
                + SPACE_8;
            Popover::context_menu(&item.response)
                .width(menu_width)
                .show(|ui| {
                    if MenuItem::new(open_tab_label)
                        .role(Role::Button)
                        .show(ui)
                        .clicked()
                    {
                        open = Some((item.page_id.to_owned(), OpenAs::Kept));
                        ui.close();
                    }
                    if MenuItem::new(open_side_label)
                        .role(Role::Button)
                        .show(ui)
                        .clicked()
                    {
                        open_side = Some(item.page_id.to_owned());
                        ui.close();
                    }
                    if item.page_id != app_core::FILES_PAGE {
                        MenuSeparator.show(ui);
                        if MenuItem::new(hide_label)
                            .role(Role::Button)
                            .show(ui)
                            .clicked()
                        {
                            hide_page = Some(item.page_id.to_owned());
                            ui.close();
                        }
                    }
                });
            if !drag_active && item.response.has_focus() {
                let step = ui.input_mut(|input| {
                    if input.consume_key(Modifiers::ALT, Key::ArrowUp) {
                        Some(-1)
                    } else if input.consume_key(Modifiers::ALT, Key::ArrowDown) {
                        Some(1)
                    } else {
                        None
                    }
                });
                if let Some(step) = step {
                    moved = Some((item.page_id.to_owned(), Move::By(step)));
                }
            }
        }

        let time = anim_time(ui.ctx(), 0.14);
        if let Some(active) = &drag {
            for item in &items {
                if item.index == active.from {
                    ui.ctx()
                        .animate_value_with_time(reorder_offset_id(item.id), 0.0, 0.0);
                    continue;
                }
                let target_offset = reorder_offset(item.index, active.from, active.target, pitch);
                let offset = ui.ctx().animate_value_with_time(
                    reorder_offset_id(item.id),
                    target_offset,
                    time,
                );
                let paint_rect = item.rect.translate(vec2(0.0, offset));
                if offset != 0.0 {
                    set_visual_bounds(ui.ctx(), item.id, paint_rect);
                }
                paint_item(ui, item, paint_rect, &palette, false);
            }
            if let Some(dragged_item) = items.get(active.from) {
                let dragged_rect = Rect::from_center_size(
                    pos2(slot_center_x, active.current_y),
                    vec2(ITEM_SIZE, ITEM_SIZE),
                );
                if dragged_rect != dragged_item.rect {
                    set_visual_bounds(ui.ctx(), dragged_item.id, dragged_rect);
                }
                paint_dragged_item(ui, dragged_item, dragged_rect, &palette);
            }
        } else if let Some(committed) = &committed_drag {
            // Paint this release frame at the committed slots, then snap all
            // reorder offsets back to 0 so the next frame (with updated
            // indices from `app-core`) doesn't double-shift.
            for item in &items {
                let paint_rect = if item.index == committed.from {
                    Rect::from_center_size(
                        pos2(
                            slot_center_x,
                            first_slot_center_y + committed.target as f32 * pitch,
                        ),
                        vec2(ITEM_SIZE, ITEM_SIZE),
                    )
                } else {
                    let offset =
                        reorder_offset(item.index, committed.from, committed.target, pitch);
                    item.rect.translate(vec2(0.0, offset))
                };
                if paint_rect != item.rect {
                    set_visual_bounds(ui.ctx(), item.id, paint_rect);
                }
                paint_item(ui, item, paint_rect, &palette, false);
                ui.ctx()
                    .animate_value_with_time(reorder_offset_id(item.id), 0.0, 0.0);
            }
        } else {
            for item in &items {
                let offset =
                    ui.ctx()
                        .animate_value_with_time(reorder_offset_id(item.id), 0.0, time);
                let paint_rect = item.rect.translate(vec2(0.0, offset));
                if offset != 0.0 {
                    set_visual_bounds(ui.ctx(), item.id, paint_rect);
                }
                paint_item(ui, item, paint_rect, &palette, true);
            }
        }
    });

    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(END_INSET);
        if settings_button(ui, &state.app).clicked() {
            state.app.open_settings();
        }
        ui.add_space(ITEM_GAP);
        crate::workspace::show_switcher(state, ui);
        if state.app.updates().show_in_rail() {
            ui.add_space(ITEM_GAP);
            crate::updates::rail_button(ui, &mut state.app);
        }
    });

    if let Some((page_id, how)) = open {
        state.app.open_page(&page_id, how);
    }
    if let Some(page_id) = open_side {
        state.app.open_page_in_side_panel(&page_id);
    }
    if let Some(page_id) = hide_page {
        state.app.set_rail_page_visible(&page_id, false);
    }
    match moved {
        Some((page_id, Move::By(step))) => state.app.move_page_by(&page_id, step),
        Some((page_id, Move::To(index))) => {
            state.app.move_page(&page_id, index);
            ui.ctx().request_repaint();
        }
        None => {}
    }
}

enum Move {
    By(isize),
    To(usize),
}

/// The shortcut of the command `id`, as the platform writes it.
fn shortcut_text(app: &App, id: &str) -> Option<String> {
    app.shortcut_of(id)
        .map(|shortcut| keys::shortcut_text(&shortcut, app.platform()))
}

/// A button at the foot of the rail that opens a dialog. Its tooltip
/// shows the shortcut of the command `command`.
fn foot_button(
    ui: &mut Ui,
    app: &App,
    id: Id,
    label: &str,
    command: &str,
    icon: icons::Icon,
) -> egui::Response {
    let shortcut = shortcut_text(app, command);
    let rect = ui.allocate_space(vec2(ITEM_SIZE, ITEM_SIZE)).1;
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(HasPopup::Dialog);
        if let Some(shortcut) = &shortcut {
            node.set_keyboard_shortcut(shortcut.clone());
        }
    });
    let palette = Palette::of(ui.ctx());
    if ui.is_rect_visible(rect) {
        let time = anim_time(ui.ctx(), 0.14);
        let hovered = response.hovered();
        let hover_t = if time == 0.0 {
            f32::from(hovered)
        } else {
            ui.ctx()
                .animate_bool_with_time(id.with("hover"), hovered, time)
        };
        let painter = ui.painter();
        let corner = control_radius();
        let pressed = response.is_pointer_button_down_on();
        if pressed {
            painter.rect_filled(
                rect,
                corner,
                crate::common::mix(palette.sidebar_accent, palette.foreground, 0.06),
            );
        } else if hover_t > 0.01 {
            painter.rect_filled(
                rect,
                corner,
                crate::common::mix(Color32::TRANSPARENT, palette.sidebar_accent, hover_t),
            );
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, corner, &palette);
        }
        let color = crate::common::mix(
            palette.muted_foreground,
            palette.foreground,
            hover_t.max(f32::from(pressed)),
        );
        let square = Rect::from_center_size(rect.center(), vec2(ICON_SIZE, ICON_SIZE));
        icons::paint(painter, icon, square, color, false);
    }
    let tooltip = match &shortcut {
        Some(shortcut) => format!("{label} ({shortcut})"),
        None => label.to_owned(),
    };
    response.on_hover_text(tooltip)
}

/// The Settings button: a gear.
fn settings_button(ui: &mut Ui, app: &App) -> egui::Response {
    foot_button(
        ui,
        app,
        settings_button_id(),
        app.lang().pick("Settings", "Réglages", "Ajustes"),
        command_id::SETTINGS,
        icons::SETTINGS,
    )
}
