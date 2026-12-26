//! The workspace screen: the title bar row across the window, the rail
//! and the sidebar under it, and the document area.

use std::time::Instant;

use app_core::{
    CommandSource, CreateIcon, FILES_PAGE, Platform, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH,
    TabContent, TabPlace, command_id,
};
use egui::{
    CentralPanel, CornerRadius, Frame, Id, IdSalt, Margin, Panel, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, accesskit::Role,
    containers::panel::PanelState, pos2, vec2,
};

use crate::{
    NouraUi,
    common::{self, Btn, NodeBounds, Variant, muted},
    inbox,
    platform_metrics::MAC_WINDOW_BUTTONS_END,
    rail,
    tab_bar::{self},
    theme::{
        HAIRLINE, ICON, ICON_SMALL, Palette, RAIL_ITEM, RAIL_WIDTH, ROW_HEIGHT, SIDEBAR_SIZE,
        SPACE_0, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16, SPACE_24, SUPPORTING_SIZE,
        TITLE_BAR_HEIGHT, TITLE_BUTTON, TITLE_SIZE, Weight, centered, control_radius,
        control_sm_radius, font, margin, margin_xy,
    },
    tree,
};

/// How far in from the window's start and end edges the window's own
/// buttons reach, with the space after them, when the window draws them.
fn controls_reach(state: &NouraUi) -> (f32, f32) {
    let reach = |controls: &[crate::WindowControl]| {
        let reach = crate::window_controls::reach(controls);
        if reach > 0.0 {
            reach + crate::window_controls::GAP
        } else {
            0.0
        }
    };
    state
        .window_controls
        .as_ref()
        .map_or((0.0, 0.0), |controls| {
            (reach(&controls.start), reach(&controls.end))
        })
}

/// Where the title bar row's own controls start, from the window's left
/// edge: `SPACE_16` after the macOS window buttons, which don't zoom,
/// `SPACE_8` after window buttons Noura draws at the start, or else
/// `SPACE_8` from the edge, level with the rail's items.
pub(crate) fn row_start(platform: Platform, zoom: f32, fullscreen: bool, start_reach: f32) -> f32 {
    if platform == Platform::MacOs && !fullscreen {
        MAC_WINDOW_BUTTONS_END / zoom + SPACE_16
    } else if start_reach > 0.0 {
        start_reach
    } else {
        SPACE_8
    }
}

/// Where the title bar row puts its controls, from the window's left edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RowPlaces {
    pub toggle: Rect,
    pub new_button: Rect,
    /// Where the tabs start.
    pub tabs: f32,
}

/// Place the sidebar toggle, the universal New button, and the tabs in `row`.
/// The toggle stays anchored at `start`. With the sidebar shown, `zone_end` is
/// where the sidebar ends, New sits right-aligned at `zone_end - SPACE_4 - TITLE_BUTTON`
/// so its centered 16 px icon edge aligns flush with the Search bar at `zone_end - SPACE_12`,
/// and tabs start `SPACE_8` after `zone_end`; with the sidebar hidden, New sits
/// `SPACE_4` after the toggle and tabs start `SPACE_8` after New.
pub(crate) fn row_places(row: Rect, start: f32, zone_end: Option<f32>) -> RowPlaces {
    let top = row.top() + centered(TITLE_BAR_HEIGHT, TITLE_BUTTON);
    let toggle = Rect::from_min_size(pos2(start, top), vec2(TITLE_BUTTON, TITLE_BUTTON));
    let (new_left, tabs) = match zone_end {
        Some(end) => (
            (end - SPACE_4 - TITLE_BUTTON).max(toggle.right() + SPACE_4),
            end + SPACE_8,
        ),
        None => {
            let left = toggle.right() + SPACE_4;
            (left, left + TITLE_BUTTON + SPACE_8)
        }
    };
    let new_button = Rect::from_min_size(pos2(new_left, top), vec2(TITLE_BUTTON, TITLE_BUTTON));
    RowPlaces {
        toggle,
        new_button,
        tabs,
    }
}

/// Minimum width reserved for the center pane when sizing side panels.
pub(crate) const MIN_CENTER_WIDTH: f32 = 360.0;

pub(crate) fn show(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let (_, end_reach) = controls_reach(state);
    // Snapshot before drawing the side panel so clicking Hide side panel inside
    // `side_panel::show` does not draw a 1-frame Show side panel button in the
    // shrunk title bar during the same frame.
    let side_panel_shown = state.app.layout().side_panel_shown;
    let left_width = RAIL_WIDTH
        + if state.app.layout().sidebar_shown {
            sidebar_width(state, ui)
        } else {
            0.0
        };
    // The side panel keeps the window's whole height, and its own bar
    // carries the title bar row on to the window's end.
    if side_panel_shown {
        crate::side_panel::show(state, ui, end_reach, left_width);
    }
    let row = title_bar(state, ui);
    Panel::left("rail")
        .resizable(false)
        .exact_size(RAIL_WIDTH)
        // The rail draws its own divider over its last point, so its items
        // center on its whole width.
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.sidebar))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            let rect = ui.max_rect();
            ui.painter().vline(
                rect.right() - HAIRLINE / 2.0,
                rect.y_range(),
                Stroke::new(HAIRLINE, palette.sidebar_border),
            );
            rail::show(ui, state);
        });
    if state.app.layout().sidebar_shown {
        sidebar(state, ui);
    }
    // The tabs come after the sidebar, so the Tab key reaches them from
    // the file tree.
    title_bar_end(state, ui, row, side_panel_shown);
    // A page — or the Inbox empty state when no tab is open — scrolls edge
    // to edge, so its header's line runs the page's whole width; its contents
    // keep the 24 px margin inside.
    let edge_to_edge = state
        .app
        .active_tab()
        .is_none_or(|tab| matches!(tab.content(), TabContent::Page { .. }));
    let page_margin = if edge_to_edge { SPACE_0 } else { SPACE_24 };
    CentralPanel::default()
        .frame(
            Frame::new()
                .fill(palette.background)
                .inner_margin(margin(page_margin)),
        )
        .show(ui, |ui| {
            ui.set_panel_bounds();
            common::notice(state, ui);
            content(state, ui);
        });
    trash_dialog(state, ui);
}

/// The sidebar's width, as it showed in the last frame while you resize
/// it, or as the layout keeps it.
fn sidebar_width(state: &NouraUi, ui: &Ui) -> f32 {
    let id = ui.scope_id().with_salt(IdSalt::new(SIDEBAR_ID));
    PanelState::load(ui.ctx(), id)
        .map(|panel| panel.size().x)
        .unwrap_or(state.app.layout().sidebar_width)
}

const SIDEBAR_ID: &str = "sidebar";

/// Where the title bar row's tabs start and end, between the row's two
/// passes.
#[derive(Clone, Copy)]
struct Row {
    rect: Rect,
    tabs: f32,
}

/// The title bar row across the window, first pass: the window's buttons
/// at the start and the sidebar toggle right after them. Its empty parts
/// move the window. [`title_bar_end`] draws the rest.
fn title_bar(state: &mut NouraUi, ui: &mut Ui) -> Row {
    let palette = Palette::of(ui.ctx());
    let sidebar_shown = state.app.layout().sidebar_shown;
    let (start_reach, _) = controls_reach(state);
    let zone_end = sidebar_shown.then(|| RAIL_WIDTH + sidebar_width(state, ui));
    let (zoom, fullscreen) = (
        ui.ctx().zoom_factor(),
        ui.input(|input| input.viewport().fullscreen == Some(true)),
    );
    let start = row_start(state.app.platform(), zoom, fullscreen, start_reach);
    Panel::top("title-bar")
        .resizable(false)
        .exact_size(TITLE_BAR_HEIGHT)
        // The row draws its own hairline, which the active tab interrupts.
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.sidebar))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            let row = ui.max_rect();
            let drag_rect = if state.window_controls.is_some() {
                let band = crate::window_controls::RESIZE_BAND;
                Rect::from_min_max(
                    pos2(row.left() + band, row.top() + band),
                    pos2(row.right() - band, row.bottom()),
                )
            } else {
                row
            };
            common::title_bar_area(ui, drag_rect, "title-bar");
            if let Some(controls) = state.window_controls.clone() {
                crate::window_controls::show_start(ui, state.window, &controls);
            }
            let places = row_places(
                row,
                row.left() + start,
                zone_end.map(|end| row.left() + end),
            );
            sidebar_toggle_button(ui, &mut state.app, places.toggle);
            new_button(ui, &mut state.app, places.new_button);
            Row {
                rect: row,
                tabs: places.tabs,
            }
        })
        .inner
}

/// The title bar row's second pass: the tabs, then the side panel toggle
/// and the window's buttons at the row's end, and the row's hairline.
fn title_bar_end(state: &mut NouraUi, ui: &mut Ui, row: Row, side_panel_shown: bool) {
    let (_, end_reach) = controls_reach(state);
    let window = ui.ctx().viewport_rect();
    let Row { rect: row, tabs } = row;
    let mut ui = ui.new_child(UiBuilder::new().max_rect(row));
    let ui = &mut ui;
    // The side panel toggle sits at the row's end, before the window's
    // buttons.
    let right = if side_panel_shown {
        row.right()
    } else if end_reach > 0.0 {
        window.right() - end_reach
    } else {
        row.right() - SPACE_8
    };
    let toggle = (!side_panel_shown).then(|| {
        Rect::from_min_size(
            pos2(
                right - TITLE_BUTTON,
                row.top() + centered(TITLE_BAR_HEIGHT, TITLE_BUTTON),
            ),
            vec2(TITLE_BUTTON, TITLE_BUTTON),
        )
    });
    let end = match toggle {
        Some(toggle) => toggle.left(),
        None => row.right() - SPACE_8,
    };
    let strip = Rect::from_min_max(pos2(tabs.min(end), row.top()), pos2(end, row.bottom()));
    let mut tabs_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(strip)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let active = tab_bar::show(&mut tabs_ui, &mut state.app, &mut state.tab_bar, end);
    if let Some(toggle) = toggle {
        let mut toggle_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(toggle)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        crate::side_panel::toggle_button(&mut toggle_ui, &mut state.app);
    }
    if let Some(controls) = state.window_controls.clone() {
        crate::window_controls::show_end(ui, state.window, &controls);
    }
    tab_bar::hairline(ui, row, active);
}

/// Ask before a folder goes to the trash, and say where it goes, as the
/// legacy alert dialog did: its question, what happens, then Cancel and
/// the destructive Move to Trash on the right.
fn trash_dialog(state: &mut NouraUi, ui: &mut Ui) {
    let Some((_, question)) = state.app.pending_trash() else {
        return;
    };
    let question = question.clone();
    let mut confirm = false;
    let mut cancel = false;
    let id = Id::unique("trash-folder");
    let modal = common::dialog(ui.ctx(), id).show(ui.ctx(), |ui| {
        ui.set_width(400.0);
        ui.spacing_mut().item_spacing.y = SPACE_6; // half-step: a dialog's title over its text
        common::dialog_title(ui, &question.title);
        common::description(ui, &question.message);
        let lang = state.app.lang();
        let pressed = common::dialog_footer(
            ui,
            vec![
                Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                Btn::new(lang.pick(
                    "Move to Trash",
                    "Mettre à la corbeille",
                    "Mover a la papelera",
                ))
                .variant(Variant::Destructive),
            ],
        );
        cancel = pressed[0].clicked();
        confirm = pressed[1].clicked();
    });
    if confirm {
        state.app.confirm_trash();
        state.tree.refocus();
    } else if cancel || common::clicked_outside(&modal) {
        state.app.cancel_trash();
        state.tree.refocus();
    }
}

/// The resizable sidebar under the title bar row: the Search bar, a
/// plugin page's own section, then the Files section.
fn sidebar(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let width = state.app.layout().sidebar_width;
    let max_width =
        (ui.available_width() - MIN_CENTER_WIDTH).clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
    let panel = Panel::left(SIDEBAR_ID)
        .resizable(true)
        .default_size(width.min(max_width))
        .size_range(SIDEBAR_MIN_WIDTH..=max_width)
        // Draw the divider inside the sidebar's filled frame rather than in
        // egui's outer margin, where a translucent border would sit over the
        // viewport clear color.
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.sidebar))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            let rect = ui.max_rect();
            Frame::new()
                .inner_margin(margin_xy(SPACE_12, SPACE_8))
                .show(ui, |ui| {
                    sidebar_search_bar(ui, &mut state.app);
                    let files = state.app.sidebar_shows_files(&state.plugin_frame);
                    plugin_section(state, ui, files);
                    if files {
                        tree::show(ui, &mut state.app, &mut state.tree);
                    }
                });
            ui.painter().vline(
                rect.right() - HAIRLINE / 2.0,
                rect.y_range(),
                Stroke::new(HAIRLINE, palette.sidebar_border),
            );
        });
    // Save the width once a resize ends.
    let shown = panel.response.rect.width().round();
    if shown != width && !ui.input(|input| input.pointer.any_down()) {
        state.app.set_sidebar_width(shown);
    }
}

/// The full-width search bar at the top of the sidebar, which opens the
/// command palette.
fn sidebar_search_bar(ui: &mut Ui, app: &mut app_core::App) {
    let search = app.lang().pick("Search", "Rechercher", "Buscar");
    let shortcut = app
        .shortcut_of(command_id::COMMAND_PALETTE)
        .map(|shortcut| crate::keys::shortcut_text(&shortcut, app.platform()));
    let prev_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = SPACE_0;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ROW_HEIGHT));
    ui.add_space(SPACE_8);
    ui.spacing_mut().item_spacing.y = prev_y;

    let response = ui.interact(rect, Id::unique("sidebar-search"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, search));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Dialog);
        if let Some(shortcut) = &shortcut {
            node.set_keyboard_shortcut(shortcut.clone());
        }
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let palette = Palette::of(ui.ctx());
        let roles = crate::theme::spacing(ui.ctx());
        let corner = control_sm_radius();
        let fill = if response.is_pointer_button_down_on() {
            common::mix(palette.control_hover, palette.foreground, 0.05)
        } else if response.hovered() {
            palette.control_hover
        } else {
            palette.control
        };
        painter.rect(
            rect,
            corner,
            fill,
            Stroke::new(HAIRLINE, palette.border),
            StrokeKind::Inside,
        );
        if response.has_focus() && common::focus_visible(ui.ctx()) {
            common::focus_ring(painter, rect, corner, &palette);
        }
        let icon_rect = Rect::from_min_size(
            pos2(
                rect.left() + roles.inset_row,
                rect.center().y - ICON_SMALL / 2.0,
            ),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        crate::icons::paint(
            painter,
            crate::icons::SEARCH,
            icon_rect,
            palette.muted_foreground,
            false,
        );
        let label_left = icon_rect.right() + roles.gap_icon;
        let label = painter.layout_no_wrap(
            search.to_owned(),
            font(ui.ctx(), SIDEBAR_SIZE, Weight::Regular),
            palette.muted_foreground,
        );
        let label_right = label_left + label.size().x;
        let clipped = painter.with_clip_rect(rect);
        clipped.galley(
            pos2(label_left, rect.center().y - label.size().y / 2.0),
            label,
            palette.muted_foreground,
        );
        if let Some(shortcut_str) = &shortcut {
            let shortcut_galley = painter.layout_no_wrap(
                shortcut_str.clone(),
                font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular),
                palette.muted_foreground,
            );
            let shortcut_left = rect.right() - roles.inset_row - shortcut_galley.size().x;
            if shortcut_left >= label_right + roles.gap_inline {
                clipped.galley(
                    pos2(
                        shortcut_left,
                        rect.center().y - shortcut_galley.size().y / 2.0,
                    ),
                    shortcut_galley,
                    palette.muted_foreground,
                );
            }
        }
    }
    if response.clicked() {
        app.run_command(
            command_id::COMMAND_PALETTE,
            CommandSource::Button,
            Instant::now(),
        );
    }
}

/// The icon button in `rect` that hides or shows the left sidebar.
fn sidebar_toggle_button(ui: &mut Ui, app: &mut app_core::App, rect: Rect) {
    let lang = app.lang();
    let open = app.layout().sidebar_shown;
    let palette = Palette::of(ui.ctx());
    // A drag that starts on the button doesn't move the window.
    let response = ui.interact(rect, Id::unique("sidebar-toggle"), Sense::click_and_drag());
    let label = if open {
        lang.pick(
            "Hide sidebar",
            "Masquer la barre latérale",
            "Ocultar barra lateral",
        )
    } else {
        lang.pick(
            "Show sidebar",
            "Afficher la barre latérale",
            "Mostrar barra lateral",
        )
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let visual = rect.shrink(SPACE_4);
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        ui.painter().rect_filled(
            visual,
            corner,
            common::mix(palette.accent, palette.foreground, 0.05),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(visual, corner, palette.accent);
    }
    if response.has_focus() && common::focus_visible(ui.ctx()) {
        common::focus_ring(ui.painter(), visual, corner, &palette);
    }
    let color = if response.hovered() || pressed {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    paint_sidebar_icon(ui.painter(), rect.center(), color, open);
    if response.on_hover_text(label).clicked() {
        app.toggle_sidebar();
    }
}

pub(crate) fn create_action_icon(icon: CreateIcon) -> crate::icons::Icon {
    match icon {
        CreateIcon::Note => crate::icons::NOTE,
        CreateIcon::Task => crate::icons::TASKS,
        CreateIcon::Project => crate::icons::FOLDER,
        CreateIcon::Event => crate::icons::CALENDAR,
        CreateIcon::Orb => crate::icons::AI,
        CreateIcon::Chat => crate::icons::CHAT,
        CreateIcon::Transcription => crate::icons::MICROPHONE,
        CreateIcon::Other => crate::icons::PLUS,
    }
}

/// The universal New button in `rect`, opening a menu of workspace creation
/// actions (Note plus every enabled plugin's `new-*` command).
fn new_button(ui: &mut Ui, app: &mut app_core::App, rect: Rect) {
    let lang = app.lang();
    let new_label = lang.pick("New", "Nouveau", "Nuevo");
    let palette = Palette::of(ui.ctx());
    // A drag that starts on the button doesn't move the window.
    let response = ui.interact(rect, Id::unique("sidebar-new"), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, new_label));
    let menu_id = egui::Popup::default_response_id(&response);
    let menu_open = egui::Popup::is_id_open(ui.ctx(), menu_id);
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        node.set_expanded(menu_open);
    });
    let visual = rect.shrink(SPACE_4);
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        ui.painter().rect_filled(
            visual,
            corner,
            common::mix(palette.accent, palette.foreground, 0.05),
        );
    } else if response.hovered() || menu_open {
        ui.painter().rect_filled(visual, corner, palette.accent);
    }
    if response.has_focus() && common::focus_visible(ui.ctx()) {
        common::focus_ring(ui.painter(), visual, corner, &palette);
    }
    let color = if response.hovered() || pressed || menu_open {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    crate::icons::paint(
        ui.painter(),
        crate::icons::NEW_NOTE,
        Rect::from_center_size(rect.center(), vec2(ICON_SMALL, ICON_SMALL)),
        color,
        false,
    );
    let trigger = response.on_hover_text(new_label);
    let actions = app.create_actions();
    let mut chosen: Option<String> = None;
    egui::Popup::menu(&trigger)
        .width(196.0)
        .frame(common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_START)
        .align_alternatives(&[egui::RectAlign::BOTTOM_START, egui::RectAlign::BOTTOM_END])
        .gap(SPACE_4)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(188.0);
            ui.spacing_mut().item_spacing.y = SPACE_0;
            let builder = UiBuilder::new()
                .accessibility_role(Role::Menu)
                .accessibility_label(new_label);
            ui.bounded_scope(builder, |ui| {
                for action in &actions {
                    if common::menu_item(
                        ui,
                        Some(create_action_icon(action.icon)),
                        &action.label,
                        None,
                        false,
                        true,
                    )
                    .clicked()
                    {
                        chosen = Some(action.command_id.clone());
                        ui.close();
                    }
                }
            });
        });
    if let Some(command_id) = chosen {
        app.run_command(&command_id, CommandSource::Menu, Instant::now());
    }
}

/// Paint the left-sidebar toggle glyph (outer rounded box + left divider,
/// subtly shaded on the left third when open).
fn paint_sidebar_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    color: egui::Color32,
    open: bool,
) {
    let box_rect = egui::Rect::from_center_size(center, vec2(15.0, 12.0));
    let split_x = box_rect.left() + 5.0;
    if open {
        let pane = egui::Rect::from_min_max(box_rect.min, pos2(split_x, box_rect.bottom()));
        painter.rect_filled(
            pane,
            CornerRadius {
                nw: 3,
                ne: 0,
                sw: 3,
                se: 0,
            },
            color.gamma_multiply(0.32),
        );
    }
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(3),
        Stroke::new(1.3, color),
        StrokeKind::Inside,
    );
    painter.vline(split_x, box_rect.y_range(), Stroke::new(1.2, color));
}

/// The section the plugin page in the active tab adds to the sidebar while
/// the page shows. Above the file tree, when `files` shows it too, it
/// scrolls on its own once it is taller than half the sidebar.
fn plugin_section(state: &mut NouraUi, ui: &mut Ui, files: bool) {
    let Some(page_id) = state.app.active_tab().and_then(|tab| match tab.content() {
        TabContent::Page { page_id, .. } if state.app.is_plugin_page(page_id) => {
            Some(page_id.clone())
        }
        _ => None,
    }) else {
        return;
    };
    // A page without a section of its own leaves the file tree where it
    // is on every other page.
    let frame = state.plugin_frame.clone();
    let empty = frame.sidebar(&page_id).is_none_or(|view| {
        view.as_ref()
            .is_ok_and(|view| view.root().children.is_empty())
    });
    if empty {
        return;
    }
    let pass = crate::plugin_view::Pass {
        window: state.window,
        frame: &frame,
    };
    let height = if files {
        ui.available_height() / 2.0
    } else {
        ui.available_height()
    };
    let drawn = ScrollArea::vertical()
        .id_salt(("plugin-sidebar", &page_id))
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            crate::plugin_view::show_sidebar(ui, &mut state.app, pass, &page_id)
        })
        .inner;
    if drawn && files {
        ui.separator();
    }
}

/// The workspace switcher at the foot of the rail: the workspace's mark
/// centered in a square button. It opens a menu of recent workspaces and
/// workspace actions beside the rail.
pub(crate) fn show_switcher(state: &mut NouraUi, ui: &mut Ui) {
    let lang = state.app.lang();
    let Some(workspace) = state.app.workspace() else {
        return;
    };
    let current = workspace.id().to_owned();
    let name = workspace.name();
    let mark = workspace.mark();
    let recents = state.app.recents().to_vec();
    let busy = state.app.is_busy();
    let mut open = None;
    let mut remove = None;
    let mut pick = false;
    let mut new = false;
    let label = app_core::format_in!(
        lang,
        "Workspace: {name}",
        "Espace de travail : {name}",
        "Espacio de trabajo: {name}"
    );
    let palette = Palette::of(ui.ctx());
    let roles = crate::theme::spacing(ui.ctx());

    let rect = ui.allocate_space(vec2(RAIL_ITEM, RAIL_ITEM)).1;
    let trigger = ui.interact(
        rect,
        Id::unique("workspace-switcher"),
        Sense::click_and_drag(),
    );
    trigger.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    ui.ctx().accesskit_node_builder(trigger.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    let menu_open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&trigger));
    if !menu_open {
        state.switcher_options = None;
    }
    let mut options_for = state.switcher_options.take();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_radius();
        let pressed = trigger.is_pointer_button_down_on();
        if pressed {
            painter.rect_filled(
                rect,
                corner,
                common::mix(palette.sidebar_accent, palette.foreground, 0.06),
            );
        } else if trigger.hovered() || menu_open {
            painter.rect_filled(rect, corner, palette.sidebar_accent);
        }
        if trigger.has_focus() && common::focus_visible(ui.ctx()) {
            common::focus_ring(painter, rect, corner, &palette);
        }
        let square = Rect::from_center_size(rect.center(), vec2(ICON, ICON));
        common::paint_mark(painter, square, &mark);
    }
    let trigger = trigger.on_hover_text(&name);

    egui::Popup::menu(&trigger)
        .width(320.0)
        .frame(common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::RIGHT_END)
        .align_alternatives(&[egui::RectAlign::RIGHT_END, egui::RectAlign::TOP_START])
        .gap(roles.inset_popover)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(312.0);
            ui.spacing_mut().item_spacing.y = SPACE_0;
            common::menu_label(
                ui,
                lang.pick("Workspaces", "Espaces de travail", "Espacios de trabajo"),
            );
            let home = app_core::user_home();
            for recent in &recents {
                let place = short_path(ui, &recent.path, home.as_deref(), PATH_WIDTH);
                let is_current = recent.workspace_id == current;
                let recent_mark = app_core::workspace_mark(&recent.name);
                let (item, options) = if is_current {
                    let item = common::menu_item_with(
                        ui,
                        common::Leading::Mark(&recent_mark),
                        &recent.name,
                        Some(&place),
                        true,
                        false,
                    );
                    (item, None)
                } else {
                    let label = app_core::format_in!(
                        lang,
                        "Options for {}",
                        "Options pour {0}",
                        "Opciones para {0}",
                        recent.name
                    );
                    let active = options_for.as_deref() == Some(recent.workspace_id.as_str());
                    let (item, options) = common::menu_item_with_action(
                        ui,
                        common::Leading::Mark(&recent_mark),
                        &recent.name,
                        Some(&place),
                        !busy,
                        common::MenuAction {
                            icon: crate::icons::MORE,
                            label: &label,
                            enabled: !busy,
                            active,
                        },
                    );
                    (item, Some(options))
                };
                let path = recent.path.clone();
                ui.ctx()
                    .accesskit_node_builder(item.id, |node| node.set_description(path));
                let item = item.on_hover_text(&recent.path);
                let mut options_clicked = false;
                if let Some(options) = options {
                    options_clicked = options.clicked();
                    if options_clicked {
                        options_for =
                            if options_for.as_deref() == Some(recent.workspace_id.as_str()) {
                                None
                            } else {
                                Some(recent.workspace_id.clone())
                            };
                    }
                    let options_open = options_for.as_deref() == Some(recent.workspace_id.as_str());
                    ui.ctx().accesskit_node_builder(options.id, |node| {
                        node.set_has_popup(egui::accesskit::HasPopup::Menu);
                        node.set_expanded(options_open);
                    });
                    if options_open {
                        let mut options_open = true;
                        egui::Popup::menu(&options)
                            .width(220.0)
                            .frame(common::menu_frame(ui.ctx()))
                            .align(egui::RectAlign::RIGHT_START)
                            .align_alternatives(&[
                                egui::RectAlign::RIGHT_START,
                                egui::RectAlign::LEFT_START,
                                egui::RectAlign::BOTTOM_END,
                            ])
                            .gap(SPACE_4)
                            .open_bool(&mut options_open)
                            .show(|ui| {
                                ui.set_width(212.0);
                                ui.spacing_mut().item_spacing.y = SPACE_0;
                                if common::menu_item(
                                    ui,
                                    Some(crate::icons::CLOSE),
                                    lang.pick(
                                        "Remove from recents",
                                        "Retirer des récents",
                                        "Quitar de recientes",
                                    ),
                                    None,
                                    false,
                                    !busy,
                                )
                                .clicked()
                                {
                                    remove = Some(recent.workspace_id.clone());
                                    options_for = None;
                                    ui.close();
                                }
                            });
                        if !options_open {
                            options_for = None;
                        }
                    }
                }
                if item.clicked() && !options_clicked {
                    open = Some(recent.workspace_id.clone());
                    ui.close();
                }
            }
            common::menu_separator(ui);
            if common::menu_item(
                ui,
                Some(crate::icons::NEW_FOLDER),
                lang.pick(
                    "New workspace\u{2026}",
                    "Nouvel espace de travail\u{2026}",
                    "Nuevo espacio de trabajo\u{2026}",
                ),
                None,
                false,
                !busy,
            )
            .clicked()
            {
                new = true;
                ui.close();
            }
            if common::menu_item(
                ui,
                Some(crate::icons::FOLDER_OPEN),
                lang.pick(
                    "Open folder\u{2026}",
                    "Ouvrir un dossier\u{2026}",
                    "Abrir carpeta\u{2026}",
                ),
                None,
                false,
                !busy,
            )
            .clicked()
            {
                pick = true;
                ui.close();
            }
            if remove.is_some() {
                ui.close();
            }
        });
    state.switcher_options = options_for;
    if let Some(workspace_id) = open {
        state.app.open_recent(&workspace_id);
    }
    if let Some(workspace_id) = remove {
        state.app.remove_recent(&workspace_id);
    }
    if new {
        let name = crate::onboarding::default_name(lang);
        state.app.start_new_workspace(name);
    }
    if pick {
        state.pick_and_open();
    }
}

/// The most a workspace's path takes in the workspace menu.
const PATH_WIDTH: f32 = 230.0;

/// `path` in at most `width` points where its shortest form fits, by its
/// [`path_forms`].
fn short_path(ui: &Ui, path: &str, home: Option<&std::path::Path>, width: f32) -> String {
    let mut forms = path_forms(path, home);
    let font = egui::FontId::proportional(crate::theme::SUPPORTING_SIZE);
    let fits = forms.iter().position(|form| {
        let line =
            ui.painter()
                .layout_no_wrap(form.clone(), font.clone(), egui::Color32::PLACEHOLDER);
        line.size().x <= width
    });
    forms.swap_remove(fits.unwrap_or(forms.len() - 1))
}

/// The ways to write `path`, longest first: whole, with `~` for the home
/// folder, then with more and more of its middle left out. Its end stays,
/// which tells two workspaces apart.
fn path_forms(path: &str, home: Option<&std::path::Path>) -> Vec<String> {
    let in_home = home
        .and_then(|home| std::path::Path::new(path).strip_prefix(home).ok())
        .and_then(|rest| rest.to_str())
        .filter(|rest| !rest.is_empty());
    let slash = std::path::MAIN_SEPARATOR;
    let whole = in_home.map_or_else(|| path.to_owned(), |rest| format!("~{slash}{rest}"));
    let parts: Vec<&str> = whole.split(slash).collect();
    let mut forms = vec![whole.clone()];
    forms.extend((2..parts.len()).map(|from| {
        format!(
            "{}{slash}\u{2026}{slash}{}",
            parts[0],
            parts[from..].join(&slash.to_string())
        )
    }));
    forms
}

/// What a tab shows that no viewer draws: a file's name and path, the
/// Inbox, or a page's title and its plugin's view.
fn page_content(state: &mut NouraUi, ui: &mut Ui, content: &TabContent, is_inbox: bool) {
    let frame = state.plugin_frame.clone();
    let pass = crate::plugin_view::Pass {
        window: state.window,
        frame: &frame,
    };
    match content {
        TabContent::File { file, .. } => {
            ui.label(RichText::new(&file.name).font(crate::theme::font(
                ui.ctx(),
                TITLE_SIZE,
                crate::theme::Weight::Medium,
            )));
            muted(ui, &file.relative_path);
        }
        TabContent::Page { .. } if is_inbox => {
            inbox::show(ui, &mut state.app, &mut state.gallery, pass)
        }
        TabContent::Page { title, page_id } => {
            if let Some(run) = crate::browser_pane::run_of_page(page_id) {
                crate::browser_pane::larger(ui, &mut state.app, run);
                return;
            }
            // A plugin page that draws its own heading gets no other.
            let plugin = state.app.is_plugin_page(page_id);
            if !(plugin && crate::plugin_view::has_page_heading(&frame, page_id)) {
                ui.label(RichText::new(title).font(crate::theme::font(
                    ui.ctx(),
                    TITLE_SIZE,
                    crate::theme::Weight::Medium,
                )));
                ui.add_space(SPACE_8);
            }
            if plugin {
                crate::plugin_view::show(ui, &mut state.app, pass, page_id);
                crate::plugin_view::answer_attach(ui.ctx(), &mut state.app, state.picker.as_mut());
            }
        }
    }
}

/// What the active tab shows: a PDF in the PDF viewer, an image in the
/// image viewer, a Markdown, text or code file in the note editor, any
/// other file's name and workspace-relative path, the Inbox, or another
/// page's title, which the page's own view replaces. Each tab keeps its
/// scroll position; the viewers and a note's editor keep their own.
fn content(state: &mut NouraUi, ui: &mut Ui) {
    let lang = state.app.lang();
    let active = state
        .app
        .active_tab()
        .map(|tab| (tab.id(), tab.content().clone(), tab.place().clone()));
    let builder = UiBuilder::new()
        .accessibility_role(Role::Region)
        .accessibility_label(lang.pick("Document", "Document", "Documento"));
    ui.bounded_scope(builder, |ui| {
        let Some((id, content, place)) = active else {
            // With every tab closed, Files' empty state shows the Inbox.
            state.shown_tab = None;
            let frame = state.plugin_frame.clone();
            let pass = crate::plugin_view::Pass {
                window: state.window,
                frame: &frame,
            };
            let inbox_margin = Margin {
                top: crate::theme::SPACE_12 as i8,
                ..margin(SPACE_24)
            };
            ScrollArea::vertical()
                .id_salt("empty-inbox")
                .auto_shrink(false)
                .show(ui, |ui| {
                    Frame::new().inner_margin(inbox_margin).show(ui, |ui| {
                        inbox::show(ui, &mut state.app, &mut state.gallery, pass)
                    });
                });
            return;
        };
        render_tab_content(state, ui, id, &content, &place, false);
    });
}

/// Render a tab's document or page content, shared by the main workspace pane
/// and the docked right side panel.
pub(crate) fn render_tab_content(
    state: &mut NouraUi,
    ui: &mut Ui,
    id: app_core::TabId,
    content: &TabContent,
    place: &TabPlace,
    in_side_panel: bool,
) {
    let shown_slot = if in_side_panel {
        &mut state.shown_side_tab
    } else {
        &mut state.shown_tab
    };
    if matches!(content, TabContent::File { .. })
        && (crate::pdf_view::show(ui, &mut state.app, &mut state.pdfs, state.window, id)
            || crate::image_view::show(ui, &mut state.app, &mut state.images, id)
            || crate::note::show(ui, &mut state.app, &mut state.notes, state.window, id))
    {
        *shown_slot = Some(id);
        return;
    }
    if let TabContent::Page { page_id, .. } = content {
        if crate::plugin_view::holds_graph(&state.plugin_frame, page_id) {
            *shown_slot = Some(id);
            let frame = state.plugin_frame.clone();
            let pass = crate::plugin_view::Pass {
                window: state.window,
                frame: &frame,
            };
            let graph = state.graphs.of(id);
            crate::plugin_view::show_graph(ui, &mut state.app, graph, pass, page_id);
            return;
        }
        state.graphs.forget(id);
    }
    let is_inbox = matches!(
        content,
        TabContent::Page { page_id, .. } if page_id == FILES_PAGE
    );
    let fills = matches!(
        content,
        TabContent::Page { page_id, .. }
            if state.app.is_plugin_page(page_id)
                && crate::plugin_view::fills_viewport(&state.plugin_frame, page_id)
    );
    if fills {
        *shown_slot = Some(id);
        let top = match content {
            TabContent::Page { page_id, .. }
                if crate::plugin_view::has_page_heading(&state.plugin_frame, page_id) =>
            {
                crate::theme::SPACE_12 as i8
            }
            _ => SPACE_24 as i8,
        };
        let margin = Margin {
            top,
            left: SPACE_24 as i8,
            right: SPACE_24 as i8,
            bottom: 0,
        };
        Frame::new()
            .inner_margin(margin)
            .show(ui, |ui| page_content(state, ui, content, false));
        return;
    }
    // The Inbox's text wraps to the window, so it scrolls only down.
    let scroll = if is_inbox {
        ScrollArea::vertical()
    } else {
        ScrollArea::both()
    };
    let salt = if in_side_panel {
        ("side-document", id)
    } else {
        ("document", id)
    };
    let mut scroll = scroll.id_salt(salt).auto_shrink(false);
    if *shown_slot != Some(id) {
        *shown_slot = Some(id);
        scroll = scroll.scroll_offset(vec2(place.scroll[0], place.scroll[1]));
    }
    // Pages with a page header (Files, Tasks, Calendar, etc.) sit in the top
    // 56 px; other pages keep 24 px all round.
    let margin = match content {
        TabContent::Page { page_id, .. }
            if is_inbox
                || (state.app.is_plugin_page(page_id)
                    && crate::plugin_view::has_page_heading(&state.plugin_frame, page_id)) =>
        {
            Margin {
                top: crate::theme::SPACE_12 as i8,
                ..margin(SPACE_24)
            }
        }
        TabContent::Page { .. } => margin(SPACE_24),
        _ => Margin::ZERO,
    };
    let output = scroll.show(ui, |ui| {
        Frame::new()
            .inner_margin(margin)
            .show(ui, |ui| page_content(state, ui, content, is_inbox));
    });
    let offset = output.state.clamped_offset();
    if [offset.x, offset.y] != place.scroll {
        state.app.set_tab_place(
            id,
            TabPlace {
                scroll: [offset.x, offset.y],
                view: place.view.clone(),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn a_long_path_loses_its_middle_and_keeps_its_end() {
        let home = std::path::Path::new("/Users/ada");
        assert_eq!(
            super::path_forms("/Users/ada/Documents/Work/Garden", Some(home)),
            [
                "~/Documents/Work/Garden",
                "~/\u{2026}/Work/Garden",
                "~/\u{2026}/Garden",
            ]
        );
        assert_eq!(
            super::path_forms("/Volumes/Disk/Garden", Some(home)),
            [
                "/Volumes/Disk/Garden",
                "/\u{2026}/Disk/Garden",
                "/\u{2026}/Garden"
            ]
        );
        assert_eq!(
            super::path_forms("/Users/ada", Some(home)),
            ["/Users/ada", "/\u{2026}/ada"]
        );
    }

    use super::*;

    #[test]
    fn row_places_pins_new_button_inside_sidebar_when_shown() {
        let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, TITLE_BAR_HEIGHT));
        let places = row_places(row, 8.0, Some(272.0));
        assert_eq!(places.toggle.left(), 8.0);
        assert_eq!(places.toggle.size(), vec2(TITLE_BUTTON, TITLE_BUTTON));
        assert_eq!(places.new_button.right(), 272.0 - SPACE_4);
        assert_eq!(places.new_button.size(), vec2(TITLE_BUTTON, TITLE_BUTTON));
        assert_eq!(places.tabs, 272.0 + SPACE_8);
    }

    #[test]
    fn row_places_shifts_tabs_after_new_button_when_sidebar_hidden() {
        let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, TITLE_BAR_HEIGHT));
        let places = row_places(row, 76.0, None);
        assert_eq!(places.toggle.left(), 76.0);
        assert_eq!(places.new_button.left(), places.toggle.right() + SPACE_4);
        assert_eq!(places.tabs, places.new_button.right() + SPACE_8);
    }
}
