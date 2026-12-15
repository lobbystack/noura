//! The workspace screen: the title bar row across the window, the rail
//! and the sidebar under it, and the document area.

use app_core::{FILES_PAGE, Platform, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH, TabContent, TabPlace};
use egui::{
    CentralPanel, Color32, CornerRadius, Frame, Id, IdSalt, Margin, Panel, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
    accesskit::Role,
    containers::panel::PanelState,
    pos2,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2,
};

use crate::{
    NouraUi,
    common::{self, Btn, NodeBounds, Variant, muted},
    inbox,
    platform_metrics::MAC_WINDOW_BUTTONS_END,
    rail,
    tab_bar::{self},
    theme::{
        HAIRLINE, ICON, Palette, RAIL_WIDTH, SPACE_0, SPACE_4, SPACE_6, SPACE_8, SPACE_16,
        SPACE_24, TITLE_BAR_HEIGHT, TITLE_BUTTON, TITLE_SIZE, Weight, centered, font, margin,
        radius,
    },
    tree,
};

/// The widest the workspace switcher grows with the sidebar hidden.
const SWITCHER_MAX_WIDTH: f32 = 200.0;
/// The up-and-down chevron at the switcher's end.
const CHEVRON: f32 = 12.0;
/// The switcher's name.
const SWITCHER_NAME_SIZE: f32 = 14.0;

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
    pub switcher: Rect,
    pub toggle: Rect,
    /// Where the tabs start.
    pub tabs: f32,
}

/// Place the switcher, the sidebar toggle and the tabs in `row`. With the
/// sidebar shown, `zone_end` is where the sidebar ends: the switcher fills
/// the zone up to the toggle, which sits at the zone's end. With it
/// hidden, the toggle comes first and the switcher takes `natural` width.
pub(crate) fn row_places(row: Rect, start: f32, zone_end: Option<f32>, natural: f32) -> RowPlaces {
    let at = |left: f32, width: f32| {
        Rect::from_min_size(
            pos2(left, row.top() + centered(TITLE_BAR_HEIGHT, TITLE_BUTTON)),
            vec2(width, TITLE_BUTTON),
        )
    };
    match zone_end {
        Some(end) => {
            let toggle = at(end - SPACE_8 - TITLE_BUTTON, TITLE_BUTTON);
            let switcher_end = (toggle.left() - SPACE_4).max(start);
            RowPlaces {
                switcher: at(start, switcher_end - start),
                toggle,
                tabs: end + SPACE_8,
            }
        }
        None => {
            let toggle = at(start, TITLE_BUTTON);
            let switcher = at(toggle.right() + SPACE_4, natural);
            RowPlaces {
                switcher,
                toggle,
                tabs: switcher.right() + SPACE_8,
            }
        }
    }
}

pub(crate) fn show(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let (_, end_reach) = controls_reach(state);
    // The side panel keeps the window's whole height, and its own bar
    // carries the title bar row on to the window's end.
    if state.app.layout().side_panel_shown {
        crate::side_panel::show(state, ui, end_reach);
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
            rail::show(ui, &mut state.app);
        });
    if state.app.layout().sidebar_shown {
        sidebar(state, ui);
    }
    // The tabs come after the sidebar, so the Tab key reaches them from
    // the file tree.
    title_bar_end(state, ui, row);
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
/// at the start, the workspace switcher and the sidebar toggle at the
/// sidebar's end. Its empty parts move the window. [`title_bar_end`]
/// draws the rest.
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
            common::title_bar_area(ui, row, "title-bar");
            if let Some(controls) = state.window_controls.clone() {
                crate::window_controls::show_start(ui, &controls);
            }
            let natural = switcher_width(state, ui);
            let places = row_places(
                row,
                row.left() + start,
                zone_end.map(|end| row.left() + end),
                natural,
            );
            if sidebar_shown {
                switcher(state, ui, places.switcher);
                sidebar_toggle_button(ui, &mut state.app, places.toggle);
            } else {
                sidebar_toggle_button(ui, &mut state.app, places.toggle);
                switcher(state, ui, places.switcher);
            }
            Row {
                rect: row,
                tabs: places.tabs,
            }
        })
        .inner
}

/// The title bar row's second pass: the tabs, then the side panel toggle
/// and the window's buttons at the row's end, and the row's hairline.
fn title_bar_end(state: &mut NouraUi, ui: &mut Ui, row: Row) {
    let side_panel_shown = state.app.layout().side_panel_shown;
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
        crate::window_controls::show_end(ui, &controls);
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
        let pressed = common::dialog_footer(
            ui,
            vec![
                Btn::new("Cancel"),
                Btn::new("Move to Trash").variant(Variant::Destructive),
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

/// The resizable sidebar under the title bar row: a plugin page's own
/// section, then the Files section.
fn sidebar(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let width = state.app.layout().sidebar_width;
    let panel = Panel::left(SIDEBAR_ID)
        .resizable(true)
        .default_size(width)
        .size_range(SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH)
        .frame(Frame::new().fill(palette.sidebar))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            Frame::new()
                .inner_margin(margin(crate::theme::spacing(ui.ctx()).inset_row))
                .show(ui, |ui| {
                    let files = state.app.sidebar_shows_files(&state.plugin_frame);
                    plugin_section(state, ui, files);
                    if files {
                        tree::show(ui, &mut state.app, &mut state.tree);
                    }
                });
        });
    // Save the width once a resize ends.
    let shown = panel.response.rect.width().round();
    if shown != width && !ui.input(|input| input.pointer.any_down()) {
        state.app.set_sidebar_width(shown);
    }
}

/// The icon button in `rect` that hides or shows the left sidebar.
fn sidebar_toggle_button(ui: &mut Ui, app: &mut app_core::App, rect: Rect) {
    let open = app.layout().sidebar_shown;
    let palette = Palette::of(ui.ctx());
    // A drag that starts on the button doesn't move the window.
    let response = ui.interact(rect, Id::unique("sidebar-toggle"), Sense::click_and_drag());
    let label = if open { "Hide sidebar" } else { "Show sidebar" };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if response.hovered() {
        ui.painter().rect_filled(rect, radius(0.8), palette.accent);
    }
    if response.has_focus() && common::focus_visible(ui.ctx()) {
        common::focus_ring(ui.painter(), rect, radius(0.8), &palette);
    }
    let color = if response.hovered() {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    paint_sidebar_icon(ui.painter(), rect.center(), color, open);
    if response.on_hover_text(label).clicked() {
        app.toggle_sidebar();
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

/// The workspace's name on one line in the switcher's font, truncated
/// with an ellipsis to `width` when one is given.
fn switcher_name(
    ui: &Ui,
    name: &str,
    color: Color32,
    width: Option<f32>,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        name.to_owned(),
        TextFormat::simple(font(ui.ctx(), SWITCHER_NAME_SIZE, Weight::Medium), color),
    );
    if let Some(width) = width {
        job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    }
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// How wide the switcher is with the sidebar hidden: its square, its name
/// and its chevron, up to [`SWITCHER_MAX_WIDTH`].
fn switcher_width(state: &NouraUi, ui: &Ui) -> f32 {
    let Some(workspace) = state.app.workspace() else {
        return 0.0;
    };
    let roles = crate::theme::spacing(ui.ctx());
    let name = switcher_name(ui, &workspace.name(), Color32::WHITE, None);
    let width = SPACE_6 // half-step: centers the square on the rail's icons
        + ICON
        + roles.gap_icon
        + name.size().x
        + SPACE_16
        + CHEVRON
        + SPACE_8;
    width.min(SWITCHER_MAX_WIDTH)
}

/// Paint the up-and-down chevron centered on `center`.
fn paint_chevron(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let (half, rise, apart) = (3.0, 2.5, 1.5);
    for direction in [-1.0, 1.0] {
        let tip = center + vec2(0.0, direction * (apart + rise));
        let base = center.y + direction * apart;
        painter.line_segment([pos2(center.x - half, base), tip], stroke);
        painter.line_segment([tip, pos2(center.x + half, base)], stroke);
    }
}

/// The workspace switcher in `rect`: the workspace's square, its name and
/// an up-and-down chevron at the end. It opens a menu of recent
/// workspaces and workspace actions under it.
fn switcher(state: &mut NouraUi, ui: &mut Ui, rect: Rect) {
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
    let mut create = false;
    let mut reveal = false;
    let reveal_label = state.app.platform().reveal_label();
    let label = format!("Workspace: {name}");
    let palette = Palette::of(ui.ctx());
    let roles = crate::theme::spacing(ui.ctx());

    // A drag that starts on the switcher doesn't move the window.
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
        if trigger.hovered() || menu_open {
            painter.rect_filled(rect, radius(1.0), palette.sidebar_accent);
        }
        if trigger.has_focus() && common::focus_visible(ui.ctx()) {
            common::focus_ring(painter, rect, radius(1.0), &palette);
        }
        // The square sits as far in from the switcher's start as from its
        // top and bottom.
        let inset = centered(rect.height(), ICON);
        let square = Rect::from_min_size(
            pos2(rect.left() + inset, rect.top() + inset),
            vec2(ICON, ICON),
        );
        common::paint_mark(painter, square, &mark);
        let chevron = Rect::from_center_size(
            pos2(rect.right() - SPACE_8 - CHEVRON / 2.0, rect.center().y),
            vec2(CHEVRON, CHEVRON),
        );
        paint_chevron(painter, chevron.center(), palette.muted_foreground);
        let name_left = square.right() + roles.gap_icon;
        let room = chevron.left() - SPACE_8 - name_left;
        let galley = switcher_name(ui, &name, palette.foreground, Some(room));
        let at = pos2(name_left, rect.center().y - galley.size().y / 2.0);
        ui.painter()
            .with_clip_rect(rect)
            .galley(at, galley, palette.foreground);
    }
    let trigger = trigger.on_hover_text(&name);

    egui::Popup::menu(&trigger)
        .width(320.0)
        .frame(common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_START)
        .gap(roles.inset_popover)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(312.0);
            ui.spacing_mut().item_spacing.y = SPACE_0;
            common::menu_label(ui, "Workspaces");
            for recent in &recents {
                let is_current = recent.workspace_id == current;
                let recent_mark = app_core::workspace_mark(&recent.name);
                let (item, options) = if is_current {
                    let item = common::menu_item_with(
                        ui,
                        common::Leading::Mark(&recent_mark),
                        &recent.name,
                        Some(&recent.path),
                        true,
                        false,
                    );
                    (item, None)
                } else {
                    let label = format!("Options for {}", recent.name);
                    let active = options_for.as_deref() == Some(recent.workspace_id.as_str());
                    let (item, options) = common::menu_item_with_action(
                        ui,
                        common::Leading::Mark(&recent_mark),
                        &recent.name,
                        Some(&recent.path),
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
                                    "Remove from recents",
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
                Some(crate::icons::FOLDER_OPEN),
                "Open folder\u{2026}",
                None,
                false,
                !busy,
            )
            .clicked()
            {
                pick = true;
                ui.close();
            }
            if common::menu_item(
                ui,
                Some(crate::icons::FOLDER_PLUS),
                "New workspace\u{2026}",
                None,
                false,
                !busy,
            )
            .clicked()
            {
                create = true;
                ui.close();
            }
            if common::menu_item(
                ui,
                Some(crate::icons::REVEAL),
                reveal_label,
                None,
                false,
                true,
            )
            .clicked()
            {
                reveal = true;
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
    if pick {
        state.pick_and_open();
    }
    if create {
        state.pick_and_create();
    }
    if reveal {
        state.app.reveal_workspace();
    }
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
        TabContent::Page { .. } if is_inbox => inbox::show(ui, &mut state.app, pass),
        TabContent::Page { title, page_id } => {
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
    let active = state
        .app
        .active_tab()
        .map(|tab| (tab.id(), tab.content().clone(), tab.place().clone()));
    let builder = UiBuilder::new()
        .accessibility_role(Role::Region)
        .accessibility_label("Document");
    ui.bounded_scope(builder, |ui| {
        let Some((id, content, place)) = active else {
            // With every tab closed, Files' empty state shows the Inbox.
            state.shown_tab = None;
            let frame = state.plugin_frame.clone();
            let pass = crate::plugin_view::Pass {
                window: state.window,
                frame: &frame,
            };
            ScrollArea::vertical()
                .id_salt("empty-inbox")
                .auto_shrink(false)
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(margin(SPACE_24))
                        .show(ui, |ui| inbox::show(ui, &mut state.app, pass));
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
    let is_inbox = matches!(
        content,
        TabContent::Page { page_id, .. } if page_id == FILES_PAGE
    );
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
    // A plugin page's header sits in the top 56 px, as the legacy page
    // header did; the Files/Inbox overview and other pages keep 24 px all round.
    let margin = match content {
        TabContent::Page { page_id, .. }
            if state.app.is_plugin_page(page_id)
                && crate::plugin_view::has_page_heading(&state.plugin_frame, page_id) =>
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
