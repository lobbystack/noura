//! The docked right side panel (like Antigravity, Obsidian, and OpenCode):
//! a full-height, resizable pane with its own tab strip, `+` quick-open menu,
//! an inner collapsible menu button (showing the active tab's own plugin
//! sidebar — Tasks views, Calendars, Projects, Chats — or a filterable file
//! browser for files), and a top-right toggle button.

use std::collections::BTreeSet;

use app_core::{
    App, EntryKind, SIDE_PANEL_MAX_WIDTH, SIDE_PANEL_MIN_WIDTH, TabContent, TabId, TreeRow,
};
use egui::{
    CornerRadius, FontId, Frame, Id, Margin, Panel, Popup, Rect, Response, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, accesskit::Role,
    containers::scroll_area::ScrollBarVisibility, pos2, vec2,
};

use crate::common::NodeBounds;
use crate::{
    NouraUi,
    common::{self, Btn, Size, Variant, muted},
    icons,
    tab_bar::BAR_HEIGHT,
    theme::{Palette, SIDEBAR_SIZE, Weight, font, radius},
    workspace,
};

/// Space above side tabs so they sit cleanly on the bar's bottom hairline.
const TAB_TOP: f32 = 6.0;
const TAB_RADIUS: u8 = 8;
const TAB_MIN_WIDTH: f32 = 96.0;
const TAB_MAX_WIDTH: f32 = 180.0;
const CLOSE_SIZE: f32 = 16.0;
const ICON_BTN_SIZE: f32 = 26.0;
const INNER_MENU_WIDTH: f32 = 204.0;

/// UI state remembered by the docked right side panel between frames.
#[derive(Default)]
pub(crate) struct SidePanelView {
    /// Whether the inner menu/browser drawer inside the side panel is open.
    menu_open: bool,
    /// Filter text for the side panel's file browser.
    file_filter: String,
    /// Folders expanded inside the side panel's own file browser (independent
    /// of the main left sidebar's open folders).
    expanded_folders: BTreeSet<String>,
}

/// Draw the crisp dock-right side panel toggle icon button (used in the main
/// tab bar when the panel is closed, and in the side panel's top-right corner
/// when open so the button never jumps).
pub(crate) fn toggle_button(ui: &mut Ui, app: &mut App) {
    let open = app.layout().side_panel_shown;
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ICON_BTN_SIZE, ICON_BTN_SIZE), Sense::click());
    let label = if open {
        "Hide side panel"
    } else {
        "Show side panel"
    };
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label(label);
    });
    if response.hovered() {
        ui.painter().rect_filled(rect, radius(0.75), palette.accent);
    }
    if response.has_focus() && common::focus_visible(ui.ctx()) {
        common::focus_ring(ui.painter(), rect, radius(0.75), &palette);
    }
    let color = if open || response.hovered() {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    paint_panel_icon(ui.painter(), rect.center(), color, open);
    if response.on_hover_text(label).clicked() {
        app.toggle_side_panel();
    }
}

/// Draw the compact inner menu toggle button inside the side panel's top bar
/// (toggles the active side tab's plugin sidebar or the side panel's file
/// browser, inspired by OpenCode's side-panel file-browser toggle).
fn menu_toggle_button(ui: &mut Ui, view: &mut SidePanelView) {
    let open = view.menu_open;
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ICON_BTN_SIZE, ICON_BTN_SIZE), Sense::click());
    let label = if open {
        "Hide side panel menu"
    } else {
        "Show side panel menu"
    };
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label(label);
    });
    if response.hovered() {
        ui.painter().rect_filled(rect, radius(0.75), palette.accent);
    }
    if response.has_focus() && common::focus_visible(ui.ctx()) {
        common::focus_ring(ui.painter(), rect, radius(0.75), &palette);
    }
    let color = if open || response.hovered() {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    paint_tree_menu_icon(ui.painter(), rect.center(), color, open);
    if response.on_hover_text(label).clicked() {
        view.menu_open = !view.menu_open;
    }
}

/// Paint a crisp tree-hierarchy nav menu glyph (vertical trunk on the left
/// branching into two stacked rectangular nodes on the right, subtly filled
/// when the side panel menu is open).
fn paint_tree_menu_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    color: egui::Color32,
    open: bool,
) {
    let bounds = Rect::from_center_size(center, vec2(14.0, 12.0));
    let trunk_x = bounds.left() + 1.5;
    let branch_end_x = bounds.left() + 4.5;
    let top_box = Rect::from_min_max(
        pos2(bounds.left() + 6.5, bounds.top() + 0.5),
        pos2(bounds.right() - 0.5, bounds.top() + 5.0),
    );
    let bottom_box = Rect::from_min_max(
        pos2(bounds.left() + 6.5, bounds.bottom() - 5.0),
        pos2(bounds.right() - 0.5, bounds.bottom() - 0.5),
    );
    let stroke = Stroke::new(1.3, color);
    // Vertical trunk from top edge down to the bottom branch.
    painter.vline(trunk_x, bounds.top()..=bottom_box.center().y, stroke);
    // Horizontal branches to the top and bottom nodes.
    painter.hline(trunk_x..=branch_end_x, top_box.center().y, stroke);
    painter.hline(trunk_x..=branch_end_x, bottom_box.center().y, stroke);
    for node in [top_box, bottom_box] {
        if open {
            painter.rect_filled(node, CornerRadius::same(1), color.gamma_multiply(0.32));
        }
        painter.rect_stroke(node, CornerRadius::same(1), stroke, StrokeKind::Inside);
    }
}

/// Paint a crisp 15x12 dock-right panel glyph (outer rounded box + right
/// divider, shaded on the right third when open).
fn paint_panel_icon(painter: &egui::Painter, center: egui::Pos2, color: egui::Color32, open: bool) {
    let box_rect = Rect::from_center_size(center, vec2(15.0, 12.0));
    let split_x = box_rect.right() - 5.0;
    if open {
        let pane = Rect::from_min_max(pos2(split_x, box_rect.top()), box_rect.max);
        painter.rect_filled(
            pane,
            CornerRadius {
                nw: 0,
                ne: 3,
                sw: 0,
                se: 3,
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

/// Draw the docked full-height right side panel.
pub(crate) fn show(state: &mut NouraUi, ui: &mut Ui, end_reach: f32) {
    let palette = Palette::of(ui.ctx());
    let width = state.app.layout().side_panel_width;
    let viewport_width = ui.ctx().viewport_rect().width();
    let max_width = (viewport_width * 0.65).clamp(SIDE_PANEL_MIN_WIDTH, SIDE_PANEL_MAX_WIDTH);
    let panel = Panel::right("side-panel")
        .resizable(true)
        .default_size(width.min(max_width))
        .size_range(SIDE_PANEL_MIN_WIDTH..=max_width)
        .frame(Frame::new().fill(palette.background))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            let builder = UiBuilder::new()
                .accessibility_role(Role::Complementary)
                .accessibility_label("Side panel");
            ui.bounded_scope(builder, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                header_bar(state, ui, end_reach);
                body(state, ui);
            });
        });
    let shown = panel.response.rect.width().round();
    if shown != width && !ui.input(|input| input.pointer.any_down()) {
        state.app.set_side_panel_width(shown);
    }
}

/// The side panel's top bar (`BAR_HEIGHT`): inner menu toggle on the left,
/// scrollable side tabs, `+` picker to open any page or open file, and the
/// top-right toggle button.
fn header_bar(state: &mut NouraUi, ui: &mut Ui, end_reach: f32) {
    let palette = Palette::of(ui.ctx());
    let (bar_rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), BAR_HEIGHT), Sense::hover());
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::ZERO, palette.sidebar);
    // Keep the panel's left resize grab zone free of window-drag handling.
    let mut title_bar = bar_rect;
    title_bar.min.x += ui.style().interaction.resize_grab_radius_side;
    common::title_bar_area(ui, title_bar, "side-panel-bar");

    let tabs: Vec<(TabId, String)> = state
        .app
        .side_tabs()
        .iter()
        .map(|tab| (tab.id(), tab.title().to_owned()))
        .collect();
    let active = state.app.active_side_tab().map(app_core::Tab::id);

    // Left menu toggle button (toggles the active tab's plugin sidebar or file browser).
    let left_rect = Rect::from_min_max(
        pos2(bar_rect.left() + 6.0, bar_rect.top()),
        pos2(bar_rect.left() + 6.0 + ICON_BTN_SIZE, bar_rect.bottom()),
    );
    let mut left_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(left_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    menu_toggle_button(&mut left_ui, &mut state.side_panel);

    let controls_width = ICON_BTN_SIZE * 2.0 + 16.0 + end_reach;
    let strip_left = left_rect.right() + 4.0;
    let strip_right = (bar_rect.right() - controls_width).max(strip_left);
    let strip_rect = Rect::from_min_max(
        pos2(strip_left, bar_rect.top()),
        pos2(strip_right, bar_rect.bottom()),
    );

    let mut activate = None;
    let mut close = None;
    let mut move_to_main = None;
    let mut active_rect = None;

    if !tabs.is_empty() {
        let mut strip_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(strip_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        strip_ui.style_mut().always_scroll_the_only_direction = true;
        let tab_width =
            (strip_rect.width() / tabs.len() as f32).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
        ScrollArea::horizontal()
            .id_salt("side-panel-tabs")
            .max_width(strip_rect.width())
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .show(&mut strip_ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (id, title) in &tabs {
                        let is_active = Some(*id) == active;
                        let (tab_resp, close_resp, rect) =
                            draw_side_tab(ui, *id, title, tab_width, is_active, &palette);
                        if is_active {
                            active_rect = Some(rect.intersect(ui.clip_rect()));
                        }
                        if close_resp.clicked() || tab_resp.middle_clicked() {
                            close = Some(*id);
                        } else if tab_resp.clicked() {
                            activate = Some(*id);
                        }
                        Popup::context_menu(&tab_resp)
                            .style(crate::theme::menu_style)
                            .show(|ui| {
                                if ui.button("Move to main").clicked() {
                                    move_to_main = Some(*id);
                                    ui.close();
                                }
                                if ui.button("Close").clicked() {
                                    close = Some(*id);
                                    ui.close();
                                }
                            });
                    }
                });
            });
    }

    // `+` menu button and toggle button pinned at the right of the header bar.
    let controls_rect = Rect::from_min_max(
        pos2(strip_right, bar_rect.top()),
        pos2(
            (bar_rect.right() - end_reach - 6.0).max(strip_right),
            bar_rect.bottom(),
        ),
    );
    let mut controls_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(controls_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    controls_ui.spacing_mut().item_spacing.x = 4.0;
    toggle_button(&mut controls_ui, &mut state.app);
    add_button(&mut controls_ui, &mut state.app);

    // Bottom hairline interrupted cleanly beneath the active side tab.
    crate::tab_bar::hairline(ui, bar_rect, active_rect);

    if let Some(id) = activate {
        state.app.activate_side_tab(id);
    }
    if let Some(id) = move_to_main {
        state.app.move_side_tab_to_main(id);
    }
    if let Some(id) = close {
        state.app.close_side_tab(id);
    }
}

/// One compact tab in the side panel's tab strip.
fn draw_side_tab(
    ui: &mut Ui,
    id: TabId,
    title: &str,
    width: f32,
    active: bool,
    palette: &Palette,
) -> (Response, Response, Rect) {
    let top = ui.max_rect().top() + TAB_TOP;
    let bottom = ui.max_rect().bottom();
    let (slot, _) =
        ui.allocate_exact_size(vec2(width, bottom - ui.max_rect().top()), Sense::hover());
    let rect = Rect::from_min_max(pos2(slot.left(), top), pos2(slot.right(), bottom));
    let close_rect = Rect::from_center_size(
        pos2(rect.right() - 14.0, rect.center().y),
        vec2(CLOSE_SIZE, CLOSE_SIZE),
    );
    // Register the tab surface first (taking drags too so the title bar under
    // it never drags the window) and the close button second so the close
    // button sits on top in egui's hit-testing and receives clicks cleanly.
    let tab_resp = ui.interact(
        rect,
        Id::unique(("side-tab", id)),
        Sense::CLICK | Sense::DRAG,
    );
    tab_resp.widget_info(|| egui::WidgetInfo::labeled(Role::Tab, true, title));
    ui.ctx().accesskit_node_builder(tab_resp.id, |node| {
        node.set_selected(active);
    });
    let close_label = format!("Close {title}");
    let close_resp = ui.interact(close_rect, Id::unique(("side-tab-close", id)), Sense::CLICK);
    close_resp.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, &close_label));
    let hovered = tab_resp.hovered() || close_resp.hovered();
    let corners = CornerRadius {
        nw: TAB_RADIUS,
        ne: TAB_RADIUS,
        sw: 0,
        se: 0,
    };
    if active {
        ui.painter().rect_filled(rect, corners, palette.background);
        ui.painter().rect_stroke(
            rect,
            corners,
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        // Erase the bottom stroke so tab and body read as one sheet.
        ui.painter().hline(
            (rect.left() + 1.0)..=(rect.right() - 1.0),
            rect.bottom() - 0.5,
            Stroke::new(1.5, palette.background),
        );
    } else if hovered {
        ui.painter()
            .rect_filled(rect.shrink2(vec2(2.0, 2.0)), radius(0.75), palette.accent);
    }
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + 10.0, rect.top()),
        pos2(close_rect.left() - 4.0, rect.bottom()),
    );
    let color = if active {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let mut job = egui::text::LayoutJob::single_section(
        title.to_owned(),
        egui::TextFormat {
            font_id: FontId::proportional(SIDEBAR_SIZE),
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: text_rect.width().max(1.0),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let galley = ui.painter().layout_job(job);
    let text_pos = pos2(
        text_rect.left(),
        text_rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(text_pos, galley, color);

    if active || hovered {
        if close_resp.hovered() {
            ui.painter()
                .rect_filled(close_rect, radius(0.5), palette.border);
        }
        let x_color = if close_resp.hovered() {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        icons::paint(
            ui.painter(),
            icons::CLOSE,
            Rect::from_center_size(close_rect.center(), vec2(11.0, 11.0)),
            x_color,
            false,
        );
    }
    (tab_resp, close_resp, rect)
}

/// `+` button that lets the user open any page or open file in the side panel.
fn add_button(ui: &mut Ui, app: &mut App) {
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ICON_BTN_SIZE, ICON_BTN_SIZE), Sense::click());
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label("Open in side panel");
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    if response.hovered() {
        ui.painter().rect_filled(rect, radius(0.75), palette.accent);
    }
    let color = if response.hovered() {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    icons::paint(
        ui.painter(),
        icons::PLUS,
        Rect::from_center_size(rect.center(), vec2(14.0, 14.0)),
        color,
        false,
    );
    let pages: Vec<(String, String)> = app
        .rail()
        .into_iter()
        .map(|page| (page.id.clone(), page.title.clone()))
        .collect();
    let files: Vec<(String, String)> = app
        .tabs()
        .iter()
        .filter_map(|tab| {
            let file = tab.file()?;
            Some((file.relative_path.clone(), file.name.clone()))
        })
        .collect();
    let mut open_page = None;
    let mut open_file = None;
    Popup::menu(&response)
        .width(220.0)
        .frame(common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_END)
        .gap(4.0)
        .show(|ui| {
            ui.set_width(212.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            common::menu_label(ui, "Pages");
            for (id, title) in &pages {
                if common::menu_item(ui, Some(page_icon(id)), title, None, false, true).clicked() {
                    open_page = Some(id.clone());
                    ui.close();
                }
            }
            if !files.is_empty() {
                common::menu_separator(ui);
                common::menu_label(ui, "Open files");
                for (path, name) in &files {
                    if common::menu_item(ui, Some(icons::NOTE), name, None, false, true).clicked() {
                        open_file = Some(path.clone());
                        ui.close();
                    }
                }
            }
        });
    if let Some(page_id) = open_page {
        app.open_page_in_side_panel(&page_id);
    }
    if let Some(path) = open_file {
        app.open_file_in_side_panel(&path);
    }
}

/// The body of the side panel: an optional collapsible inner menu (showing
/// the active tab's plugin sidebar or a filterable file browser) beside the
/// active side tab's content, or quick-open page buttons when empty.
fn body(state: &mut NouraUi, ui: &mut Ui) {
    let active = state
        .app
        .active_side_tab()
        .map(|tab| (tab.id(), tab.content().clone(), tab.place().clone()));

    let full = ui.available_rect_before_wrap();
    // Reserve the panel's full width and height in `ui` so egui's resizable
    // Panel::right keeps the exact dragged width without snapping back.
    ui.allocate_space(full.size());
    let show_menu = state.side_panel.menu_open && full.width() >= 240.0;
    let content_rect = if show_menu {
        let menu_w = INNER_MENU_WIDTH.min((full.width() * 0.45).max(150.0));
        let menu_rect = Rect::from_min_max(full.min, pos2(full.left() + menu_w, full.bottom()));
        let palette = Palette::of(ui.ctx());
        ui.painter()
            .rect_filled(menu_rect, CornerRadius::ZERO, palette.sidebar);
        ui.painter().vline(
            menu_rect.right() - 0.5,
            menu_rect.y_range(),
            Stroke::new(1.0, palette.border),
        );
        let mut menu_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    menu_rect.min,
                    pos2(menu_rect.right() - 1.0, menu_rect.bottom()),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inner_menu(state, &mut menu_ui, active.as_ref().map(|(_, c, _)| c));
        Rect::from_min_max(pos2(menu_rect.right(), full.top()), full.max)
    } else {
        full
    };

    let mut content_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let Some((id, content, place)) = active else {
        state.shown_side_tab = None;
        empty(state, &mut content_ui);
        return;
    };
    let page = matches!(content, TabContent::Page { .. });
    let margin = if page { 0 } else { 16 };
    Frame::new()
        .inner_margin(Margin::same(margin))
        .show(&mut content_ui, |ui| {
            workspace::render_tab_content(state, ui, id, &content, &place, true);
        });
}

/// The collapsible inner drawer inside the side panel: shows the active
/// plugin page's own sidebar menu (Tasks views, Calendars, Projects, Chats,
/// etc.), or a filterable workspace file browser when viewing a file or page
/// without its own sidebar.
fn inner_menu(state: &mut NouraUi, ui: &mut Ui, active: Option<&TabContent>) {
    let builder = UiBuilder::new()
        .accessibility_role(Role::Navigation)
        .accessibility_label("Side panel menu");
    let frame = state.plugin_frame.clone();
    let pass = crate::plugin_view::Pass {
        window: state.window,
        frame: &frame,
    };
    ui.bounded_scope(builder, |ui| {
        if let Some(TabContent::Page { page_id, .. }) = active
            && state.app.is_plugin_page(page_id)
            && frame.sidebar(page_id).is_some_and(|view| {
                view.as_ref()
                    .is_ok_and(|view| !view.root().children.is_empty())
            })
        {
            ScrollArea::vertical()
                .id_salt(("side-panel-plugin-menu", page_id))
                .auto_shrink(false)
                .show(ui, |ui| {
                    Frame::new().inner_margin(Margin::same(8)).show(ui, |ui| {
                        crate::plugin_view::show_sidebar(ui, &mut state.app, pass, page_id);
                    });
                });
            return;
        }
        file_browser(state, ui);
    });
}

/// Compact filterable workspace file browser inside the side panel. Clicking
/// any file opens it directly in the side panel.
fn file_browser(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let workspace_name = state
        .app
        .workspace()
        .map(|ws| ws.name())
        .unwrap_or_else(|| "Files".to_owned());
    Frame::new().inner_margin(Margin::same(8)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(
            RichText::new(&workspace_name)
                .font(font(ui.ctx(), SIDEBAR_SIZE, Weight::Semibold))
                .color(palette.foreground),
        );
        ui.add(
            TextEdit::singleline(&mut state.side_panel.file_filter)
                .hint_text("Filter files")
                .desired_width(ui.available_width()),
        )
        .accessible_name("Filter files");
        let query = state.side_panel.file_filter.trim().to_lowercase();
        let mut open_path = None;
        let mut toggle_folder = None;
        let entries =
            collect_browser_rows(state.app.tree(), &state.side_panel.expanded_folders, &query);
        ScrollArea::vertical()
            .id_salt("side-panel-files")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if entries.is_empty() {
                    muted(
                        ui,
                        if query.is_empty() {
                            "No files"
                        } else {
                            "No matches"
                        },
                    );
                    return;
                }
                let active_path = state
                    .app
                    .active_side_tab()
                    .and_then(|tab| tab.file())
                    .map(|file| file.relative_path.as_str());
                for (row, depth, expanded) in &entries {
                    let selected = active_path == Some(row.relative_path.as_str());
                    if draw_browser_row(ui, row, *depth, *expanded, selected, &palette).clicked() {
                        if row.kind == EntryKind::Folder {
                            toggle_folder = Some(row.relative_path.clone());
                        } else {
                            open_path = Some(row.relative_path.clone());
                        }
                    }
                }
            });
        if let Some(folder) = toggle_folder
            && !state.side_panel.expanded_folders.remove(&folder)
        {
            state.side_panel.expanded_folders.insert(folder);
        }
        if let Some(path) = open_path {
            state.app.open_file_in_side_panel(&path);
        }
    });
}

/// Collect visible file-browser rows for the side panel (hierarchical tree
/// when `query` is empty, flat filtered file list when searching).
fn collect_browser_rows(
    tree: Option<&app_core::FileTree>,
    expanded: &BTreeSet<String>,
    query: &str,
) -> Vec<(TreeRow, usize, bool)> {
    let Some(tree) = tree else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if query.is_empty() {
        walk_tree(tree, "", 0, expanded, &mut out);
    } else {
        walk_filtered(tree, "", query, &mut out);
    }
    out
}

fn walk_tree(
    tree: &app_core::FileTree,
    folder: &str,
    depth: usize,
    expanded: &BTreeSet<String>,
    out: &mut Vec<(TreeRow, usize, bool)>,
) {
    let Some(children) = tree.children(folder) else {
        return;
    };
    for child in children {
        let is_folder = child.kind == EntryKind::Folder;
        let is_open = is_folder && expanded.contains(&child.relative_path);
        let path = child.relative_path.clone();
        out.push((child, depth, is_open));
        if is_open {
            walk_tree(tree, &path, depth + 1, expanded, out);
        }
    }
}

fn walk_filtered(
    tree: &app_core::FileTree,
    folder: &str,
    query: &str,
    out: &mut Vec<(TreeRow, usize, bool)>,
) {
    let Some(children) = tree.children(folder) else {
        return;
    };
    for child in children {
        if child.kind == EntryKind::Folder {
            let path = child.relative_path.clone();
            walk_filtered(tree, &path, query, out);
        } else if child.name.to_lowercase().contains(query)
            || child.relative_path.to_lowercase().contains(query)
        {
            out.push((child, 0, false));
        }
    }
}

fn draw_browser_row(
    ui: &mut Ui,
    row: &TreeRow,
    depth: usize,
    expanded: bool,
    selected: bool,
    palette: &Palette,
) -> Response {
    let height = 24.0;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label(row.name.clone());
    });
    if selected {
        ui.painter()
            .rect_filled(rect, radius(0.75), palette.sidebar_accent);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, radius(0.75), palette.accent);
    }
    let indent = 6.0 + depth as f32 * 12.0;
    let icon_color = if selected {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let icon = if row.kind == EntryKind::Folder {
        if expanded {
            icons::CARET_DOWN
        } else {
            icons::CARET_RIGHT
        }
    } else if row.relative_path.to_lowercase().ends_with(".pdf") {
        icons::PDF
    } else {
        icons::NOTE
    };
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + indent + 6.0, rect.center().y),
        vec2(12.0, 12.0),
    );
    icons::paint(ui.painter(), icon, icon_rect, icon_color, false);

    let text_left = rect.left() + indent + 18.0;
    let text_color = if selected || response.hovered() {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let mut job = egui::text::LayoutJob::single_section(
        row.name.clone(),
        egui::TextFormat {
            font_id: FontId::proportional(SIDEBAR_SIZE),
            color: text_color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: (rect.right() - text_left - 6.0).max(1.0),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(text_left, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    response
}

/// Quick-open page buttons when no side tab is open yet.
fn empty(state: &mut NouraUi, ui: &mut Ui) {
    let pages: Vec<(String, String)> = state
        .app
        .rail()
        .into_iter()
        .map(|page| (page.id.clone(), page.title.clone()))
        .collect();
    let mut open_page = None;
    Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
        ui.add_space((ui.available_height() * 0.35).max(24.0));
        ui.vertical_centered(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (id, title) in &pages {
                    if Btn::new(title)
                        .icon(page_icon(id))
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                    {
                        open_page = Some(id.clone());
                    }
                }
            });
        });
    });
    if let Some(page_id) = open_page {
        state.app.open_page_in_side_panel(&page_id);
    }
}

pub(crate) fn page_icon(page_id: &str) -> icons::Icon {
    if page_id == app_core::FILES_PAGE {
        icons::FILES
    } else if page_id.contains("tasks") {
        icons::TASKS
    } else if page_id.contains("calendar") {
        icons::CALENDAR
    } else if page_id.contains("projects") {
        icons::PROJECTS
    } else if page_id.contains(":ai:") {
        icons::AI
    } else {
        icons::FILE
    }
}
