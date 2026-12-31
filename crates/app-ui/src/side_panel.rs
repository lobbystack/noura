//! The docked right side panel: a full-height, resizable pane with its own
//! tab strip, `+` quick-open menu, an inner collapsible menu button
//! (showing the active tab's own plugin sidebar — Tasks views, Calendars,
//! Projects, Chats — or a filterable file browser for files), and a
//! top-right toggle button.

use app_core::{
    App, EntryKind, SIDE_PANEL_MAX_WIDTH, SIDE_PANEL_MIN_WIDTH, SideFileRow, TabContent,
};
use egui::{
    CornerRadius, FontId, Frame, Panel, Rect, Response, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, accesskit::Role, containers::scroll_area::ScrollBarVisibility, pos2,
    vec2,
};

use crate::theme::{
    HAIRLINE, SPACE_0, SPACE_4, SPACE_6, SPACE_8, SPACE_16, SPACE_24, control_sm_radius, margin,
};
use crate::{
    NouraUi,
    common::{self, NodeBounds},
    icons,
    kit::{
        Button, Input, ListRow, MenuItem, MenuSeparator, Popover, Size, Variant, empty_state_with,
        menu_label, muted,
    },
    tab_bar::{BAR_HEIGHT, Look, Shown, draw_tab},
    theme::{ICON_SMALL, ICON_XS, Palette, SIDEBAR_SIZE, Weight, font},
    workspace,
};

const TAB_MIN_WIDTH: f32 = 96.0;
const TAB_MAX_WIDTH: f32 = 168.0;
/// The side of the panel bar's icon buttons, as the title bar row's.
const ICON_BTN_SIZE: f32 = crate::theme::TITLE_BUTTON;
const INNER_MENU_WIDTH: f32 = 208.0;

/// UI state remembered by the docked right side panel between frames.
#[derive(Default)]
pub(crate) struct SidePanelView {
    /// Whether the inner menu/browser drawer inside the side panel is open.
    menu_open: bool,
    /// What the file browser's filter field holds, as you type it.
    file_filter: String,
}

/// Draw the crisp dock-right side panel toggle icon button (used in the main
/// tab bar when the panel is closed, and in the side panel's top-right corner
/// when open so the button never jumps).
pub(crate) fn toggle_button(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let open = app.layout().side_panel_shown;
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ICON_BTN_SIZE, ICON_BTN_SIZE), Sense::click());
    let label = if open {
        lang.pick(
            "Hide side panel",
            "Masquer le panneau latéral",
            "Ocultar panel lateral",
        )
    } else {
        lang.pick(
            "Show side panel",
            "Afficher le panneau latéral",
            "Mostrar panel lateral",
        )
    };
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label(label);
    });
    let visual = rect.shrink(SPACE_4);
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        ui.painter().rect_filled(
            visual,
            corner,
            common::mix(palette.accent, palette.foreground, 0.06),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(visual, corner, palette.accent);
    }
    if response.has_focus() && common::focus_visible(ui.ctx()) {
        common::focus_ring(ui.painter(), visual, corner, &palette);
    }
    let color = if open || response.hovered() || pressed {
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
/// browser).
fn menu_toggle_button(ui: &mut Ui, view: &mut SidePanelView) {
    let lang = crate::common::lang(ui.ctx());
    let open = view.menu_open;
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ICON_BTN_SIZE, ICON_BTN_SIZE), Sense::click());
    let label = if open {
        lang.pick(
            "Hide side panel navigation",
            "Masquer la navigation du panneau latéral",
            "Ocultar navegación del panel lateral",
        )
    } else {
        lang.pick(
            "Show side panel navigation",
            "Afficher la navigation du panneau latéral",
            "Mostrar navegación del panel lateral",
        )
    };
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label(label);
    });
    let visual = rect.shrink(SPACE_4);
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        ui.painter().rect_filled(
            visual,
            corner,
            common::mix(palette.accent, palette.foreground, 0.06),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(visual, corner, palette.accent);
    } else if open {
        ui.painter()
            .rect_filled(visual, corner, palette.sidebar_accent);
    }
    if response.has_focus() && common::focus_visible(ui.ctx()) {
        common::focus_ring(ui.painter(), visual, corner, &palette);
    }
    let color = if open || response.hovered() || pressed {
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
pub(crate) fn show(state: &mut NouraUi, ui: &mut Ui, end_reach: f32, left_width: f32) {
    let lang = state.app.lang();
    let palette = Palette::of(ui.ctx());
    let width = state.app.layout().side_panel_width;
    let viewport_width = ui.ctx().viewport_rect().width();
    let max_width = (viewport_width - left_width - crate::workspace::MIN_CENTER_WIDTH)
        .min(viewport_width * 0.65)
        .clamp(SIDE_PANEL_MIN_WIDTH, SIDE_PANEL_MAX_WIDTH);
    let panel = Panel::right("side-panel")
        .resizable(true)
        .default_size(width.min(max_width))
        .size_range(SIDE_PANEL_MIN_WIDTH..=max_width)
        .show_separator_line(false)
        // kit-ok: docked side panel background frame
        .frame(Frame::new().fill(palette.background))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            let rect = ui.max_rect();
            let builder = UiBuilder::new()
                .accessibility_role(Role::Complementary)
                .accessibility_label(lang.pick("Side panel", "Panneau latéral", "Panel lateral"));
            ui.bounded_scope(builder, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                header_bar(state, ui, end_reach);
                body(state, ui);
            });
            ui.painter().vline(
                rect.left() + HAIRLINE / 2.0,
                rect.y_range(),
                Stroke::new(HAIRLINE, palette.border),
            );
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
    if state.window_controls.is_some() {
        let band = crate::window_controls::RESIZE_BAND;
        title_bar.min.y += band;
        title_bar.max.x -= band;
    }
    common::title_bar_area(ui, title_bar, "side-panel-bar");

    let lang = state.app.lang();
    let tabs: Vec<Shown> = state
        .app
        .side_tabs()
        .iter()
        .map(|tab| Shown {
            id: tab.id(),
            title: common::tab_title(tab, lang),
            preview: tab.is_preview(),
        })
        .collect();
    let active = state.app.active_side_tab().map(app_core::Tab::id);

    // Left menu toggle button (toggles the active tab's plugin sidebar or file browser).
    let left_rect = Rect::from_min_max(
        pos2(bar_rect.left() + SPACE_8, bar_rect.top()),
        pos2(bar_rect.left() + SPACE_8 + ICON_BTN_SIZE, bar_rect.bottom()),
    );
    let mut left_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(left_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    menu_toggle_button(&mut left_ui, &mut state.side_panel);

    let controls_width = ICON_BTN_SIZE * 2.0 + crate::theme::SPACE_16 + end_reach;
    let strip_left = left_rect.right() + SPACE_4;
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
                    ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_tight;
                    for tab in &tabs {
                        let id = &tab.id;
                        let is_active = Some(*id) == active;
                        // The active tab is the one Tab focus reaches, as
                        // in the tab bar. Every side tab can close.
                        let look = Look {
                            active: is_active,
                            tab_stop: is_active,
                            dragging: false,
                            closable: true,
                        };
                        let drawn = draw_tab(ui, tab, tab_width, look, &palette);
                        let (tab_resp, rect) = (drawn.tab, drawn.rect);
                        if is_active {
                            active_rect = Some(rect.intersect(ui.clip_rect()));
                        }
                        let close_clicked = drawn.close.as_ref().is_some_and(Response::clicked);
                        if close_clicked || tab_resp.middle_clicked() {
                            close = Some(*id);
                        } else if tab_resp.clicked() {
                            activate = Some(*id);
                        }
                        let move_label = lang.pick(
                            "Move to main",
                            "Déplacer vers la zone principale",
                            "Mover al área principal",
                        );
                        let close_label = lang.pick("Close", "Fermer", "Cerrar");
                        let menu_width = MenuItem::new(move_label)
                            .measure(ui)
                            .max(MenuItem::new(close_label).measure(ui))
                            .max(160.0)
                            .ceil()
                            + SPACE_8;
                        Popover::context_menu(&tab_resp)
                            .width(menu_width)
                            .show(|ui| {
                                if MenuItem::new(move_label)
                                    .role(Role::Button)
                                    .show(ui)
                                    .clicked()
                                {
                                    move_to_main = Some(*id);
                                    ui.close();
                                }
                                if MenuItem::new(close_label)
                                    .role(Role::Button)
                                    .show(ui)
                                    .clicked()
                                {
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
            (bar_rect.right() - end_reach - SPACE_8).max(strip_right),
            bar_rect.bottom(),
        ),
    );
    let mut controls_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(controls_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    controls_ui.spacing_mut().item_spacing.x = SPACE_4;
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

/// `+` button that opens any page or open file in a new side tab.
fn add_button(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ICON_BTN_SIZE, ICON_BTN_SIZE), Sense::click());
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::Button);
        node.set_label(lang.pick(
            "New side tab",
            "Nouvel onglet latéral",
            "Nueva pestaña lateral",
        ));
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    let visual = rect.shrink(SPACE_4);
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        ui.painter().rect_filled(
            visual,
            corner,
            common::mix(palette.accent, palette.foreground, 0.06),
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
    icons::paint(
        ui.painter(),
        icons::PLUS,
        Rect::from_center_size(rect.center(), vec2(ICON_SMALL, ICON_SMALL)),
        color,
        false,
    );
    let response = response.on_hover_text(lang.pick(
        "New side tab",
        "Nouvel onglet latéral",
        "Nueva pestaña lateral",
    ));
    let lang = app.lang();
    let pages: Vec<(String, String)> = app
        .all_pages()
        .into_iter()
        .map(|page| {
            (
                page.id.clone(),
                common::page_title(&page.id, &page.title, lang),
            )
        })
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
    Popover::menu(&response)
        .width(220.0)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(SPACE_4)
        .show(|ui| {
            menu_label(ui, lang.pick("Pages", "Pages", "Páginas"));
            for (id, title) in &pages {
                if MenuItem::new(title)
                    .icon(Some(page_icon(app, id)))
                    .show(ui)
                    .clicked()
                {
                    open_page = Some(id.clone());
                    ui.close();
                }
            }
            if !files.is_empty() {
                MenuSeparator.show(ui);
                menu_label(
                    ui,
                    lang.pick("Open tabs", "Onglets ouverts", "Pestañas abiertas"),
                );
                for (path, name) in &files {
                    if MenuItem::new(name)
                        .icon(Some(icons::NOTE))
                        .show(ui)
                        .clicked()
                    {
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
            Stroke::new(HAIRLINE, palette.sidebar_border),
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
    let content_margin = if page { SPACE_0 } else { SPACE_16 };
    ListRow::inset(&mut content_ui, margin(content_margin), |ui| {
        workspace::render_tab_content(state, ui, id, &content, &place, true);
    });
}

/// The collapsible inner drawer inside the side panel: shows the active
/// plugin page's own sidebar menu (Tasks views, Calendars, Projects, Chats,
/// etc.), or a filterable workspace file browser when viewing a file or page
/// without its own sidebar.
fn inner_menu(state: &mut NouraUi, ui: &mut Ui, active: Option<&TabContent>) {
    let lang = state.app.lang();
    let builder = UiBuilder::new()
        .accessibility_role(Role::Navigation)
        .accessibility_label(lang.pick(
            "Side panel navigation",
            "Navigation du panneau latéral",
            "Navegación del panel lateral",
        ));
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
                    ListRow::inset(ui, margin(SPACE_8), |ui| {
                        crate::plugin_view::show_sidebar(ui, &mut state.app, pass, page_id);
                    });
                });
            return;
        }
        file_browser(state, ui);
    });
}

/// Height of a file browser row, before the gap between rows.
const BROWSER_ROW_HEIGHT: f32 = crate::theme::ROW_HEIGHT;

/// Compact filterable workspace file browser inside the side panel. Clicking
/// any file opens it directly in the side panel. `app-core` keeps the rows
/// and filters them; only the rows in view are drawn.
fn file_browser(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let lang = state.app.lang();
    let workspace_name = state
        .app
        .workspace()
        .map(|ws| ws.name())
        .unwrap_or_else(|| lang.pick("Files", "Fichiers", "Archivos").to_owned());
    ListRow::inset(ui, margin(SPACE_8), |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_6; // half-step: the side panel's stacked rows
        ui.label(
            RichText::new(&workspace_name)
                .font(font(ui.ctx(), SIDEBAR_SIZE, Weight::Semibold))
                .color(palette.foreground),
        );
        let filter_label = lang.pick("Filter files", "Filtrer les fichiers", "Filtrar archivos");
        let filter = Input::new(&mut state.side_panel.file_filter)
            .hint(filter_label)
            .fill_width()
            .accessible_name(filter_label)
            .show(ui);
        if filter.changed() {
            state
                .app
                .set_side_files_filter(&state.side_panel.file_filter);
        }
        let filtering = !state.app.side_files_filter().trim().is_empty();
        let active_path = state
            .app
            .active_side_tab()
            .and_then(|tab| tab.file())
            .map(|file| file.relative_path.clone());
        let mut open_path = None;
        let mut toggle_folder = None;
        let show_extensions = state.app.preferences().show_file_extensions;
        let rows = state.app.side_files();
        if rows.is_empty() {
            muted(
                ui,
                if filtering {
                    lang.pick("No matches", "Aucun résultat", "Sin resultados")
                } else {
                    lang.pick("No files", "Aucun fichier", "No hay archivos")
                },
            );
            return;
        }
        ui.spacing_mut().item_spacing.y = SPACE_0;
        let tree = UiBuilder::new()
            .accessibility_role(Role::Tree)
            .accessibility_label(lang.pick(
                "Side panel files",
                "Fichiers du panneau latéral",
                "Archivos del panel lateral",
            ));
        ui.bounded_scope(tree, |ui| {
            ScrollArea::vertical()
                .id_salt("side-panel-files")
                .auto_shrink(false)
                .show_rows(ui, BROWSER_ROW_HEIGHT, rows.len(), |ui, range| {
                    for row in &rows[range] {
                        let selected = active_path.as_deref() == Some(row.relative_path.as_str());
                        if draw_browser_row(ui, row, selected, show_extensions, &palette).clicked()
                        {
                            if row.kind == EntryKind::Folder {
                                toggle_folder = Some(row.relative_path.clone());
                            } else {
                                open_path = Some(row.relative_path.clone());
                            }
                        }
                    }
                });
        });
        if let Some(folder) = toggle_folder {
            state.app.toggle_side_folder(&folder);
        }
        if let Some(path) = open_path {
            state.app.open_file_in_side_panel(&path);
        }
    });
}

fn draw_browser_row(
    ui: &mut Ui,
    row: &SideFileRow,
    selected: bool,
    show_extensions: bool,
    palette: &Palette,
) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, BROWSER_ROW_HEIGHT), Sense::click());
    let name = if show_extensions && row.kind == EntryKind::File {
        row.relative_path
            .rsplit_once('/')
            .map_or(row.relative_path.as_str(), |(_, name)| name)
    } else {
        row.name.as_str()
    };
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::TreeItem);
        node.set_label(name.to_owned());
        node.set_level(row.depth);
        if row.kind == EntryKind::Folder {
            node.set_expanded(row.expanded);
        }
        if selected {
            node.set_selected(true);
        }
    });
    // Horizontal inset keeps 3 px focus halos inside the scroll clip rect.
    let inner = rect.shrink2(vec2(SPACE_4, 0.0));
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        ui.painter().rect_filled(
            inner,
            corner,
            common::mix(palette.sidebar_accent, palette.foreground, 0.05),
        );
    } else if selected {
        ui.painter()
            .rect_filled(inner, corner, palette.sidebar_accent);
    } else if response.hovered() {
        ui.painter().rect_filled(inner, corner, palette.accent);
    }
    if response.has_focus() {
        common::focus_ring(ui.painter(), inner, corner, palette);
    }
    let indent = 6.0 + row.depth as f32 * 12.0;
    let icon_color = if selected {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let icon = if row.kind == EntryKind::Folder {
        if row.expanded {
            icons::CARET_DOWN
        } else {
            icons::CARET_RIGHT
        }
    } else if row.pdf {
        icons::PDF
    } else {
        icons::NOTE
    };
    let icon_rect = Rect::from_center_size(
        pos2(inner.left() + indent + 6.0, inner.center().y),
        vec2(ICON_XS, ICON_XS),
    );
    icons::paint(ui.painter(), icon, icon_rect, icon_color, false);

    let text_left = inner.left() + indent + 18.0;
    let text_color = if selected || response.hovered() {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let mut job = egui::text::LayoutJob::single_section(
        name.to_owned(),
        egui::TextFormat {
            font_id: FontId::proportional(SIDEBAR_SIZE),
            color: text_color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: (inner.right() - text_left - 6.0).max(1.0),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(text_left, inner.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    response
}

/// Quick-open page buttons when no side tab is open yet.
fn empty(state: &mut NouraUi, ui: &mut Ui) {
    let lang = state.app.lang();
    let pages: Vec<(String, String)> = state
        .app
        .rail()
        .into_iter()
        .map(|page| {
            (
                page.id.clone(),
                common::page_title(&page.id, &page.title, lang),
            )
        })
        .collect();
    let mut open_page = None;
    ListRow::inset(ui, margin(SPACE_24), |ui| {
        empty_state_with(
            ui,
            Some(icons::FILES),
            lang.pick("Open a page", "Ouvrir une page", "Abrir una página"),
            None,
            Some(|ui: &mut Ui| {
                let gap = SPACE_8;
                let max_row_width = ui.available_width().max(0.0);
                let mut rows: Vec<(Vec<(&str, &str)>, f32)> = Vec::new();
                for (id, title) in &pages {
                    let width = Button::new(title)
                        .icon(page_icon(&state.app, id))
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .measure(ui);
                    match rows.last_mut() {
                        Some((items, row_width)) if *row_width + gap + width <= max_row_width => {
                            *row_width += gap + width;
                            items.push((id.as_str(), title.as_str()));
                        }
                        _ => rows.push((vec![(id.as_str(), title.as_str())], width)),
                    }
                }
                ui.spacing_mut().item_spacing = vec2(gap, gap);
                for (items, row_width) in rows {
                    ui.allocate_ui_with_layout(
                        vec2(row_width.min(max_row_width), crate::theme::ROW_HEIGHT),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (id, title) in items {
                                if Button::new(title)
                                    .icon(page_icon(&state.app, id))
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .show(ui)
                                    .clicked()
                                {
                                    open_page = Some(id.to_owned());
                                }
                            }
                        },
                    );
                }
            }),
        );
    });
    if let Some(page_id) = open_page {
        state.app.open_page_in_side_panel(&page_id);
    }
}

/// The icon of the page `page_id` in a menu: another plugin's page whose
/// manifest names no icon shows a page.
pub(crate) fn page_icon(app: &App, page_id: &str) -> icons::Icon {
    icons::of_page(app, page_id).unwrap_or(icons::FILE)
}
