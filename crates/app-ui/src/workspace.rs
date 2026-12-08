//! The workspace screen: the rail, the sidebar with the workspace switcher
//! and the file tree, the tab bar, and the document area.

use app_core::{FILES_PAGE, Platform, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH, TabContent, TabPlace};
use egui::{
    Button, CentralPanel, CornerRadius, Frame, Id, Margin, Modal, Panel, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, accesskit::Role, pos2, vec2,
};

use crate::common::{ModalBounds, NodeBounds};
use crate::{
    NouraUi,
    common::{self, Btn, Size, Variant, muted},
    inbox, rail,
    tab_bar::{self, BAR_HEIGHT},
    theme::{Palette, TITLE_SIZE, radius},
    tree,
};

/// The tab bar's space at each end.
const TAB_BAR_MARGIN: i8 = 8;
/// Width and height of the left-sidebar toggle icon button.
const SIDEBAR_TOGGLE_SIZE: f32 = 26.0;

/// How far the workspace switcher sits from the start of the title bar
/// row, so its folder icon lines up with the sidebar's rows under it. On
/// macOS and Linux the window's buttons sit in the title bar row; on
/// Windows they sit in the system's own title bar.
fn switcher_inset(platform: Platform) -> f32 {
    match platform {
        Platform::MacOs | Platform::Linux => 8.0,
        Platform::Windows => 24.0,
    }
}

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

pub(crate) fn show(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    Panel::left("rail")
        .resizable(false)
        .exact_size(rail::width(state.app.platform(), ui.ctx().zoom_factor()))
        .frame(Frame::new().fill(palette.sidebar))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            rail::show(ui, &mut state.app);
        });
    if state.app.layout().sidebar_shown {
        sidebar(state, ui);
    }
    let sidebar_shown = state.app.layout().sidebar_shown;
    let side_panel_shown = state.app.layout().side_panel_shown;
    let platform = state.app.platform();
    let window = ui.ctx().viewport_rect();
    let (start_reach, end_reach) = controls_reach(state);
    if side_panel_shown {
        crate::side_panel::show(state, ui, end_reach);
    }
    Panel::top("tab-bar")
        .resizable(false)
        .exact_size(BAR_HEIGHT)
        // The bar draws its own hairline, which the active tab interrupts.
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(palette.sidebar)
                .inner_margin(Margin::symmetric(TAB_BAR_MARGIN, 0)),
        )
        .show(ui, |ui| {
            ui.set_panel_bounds();
            // The bar is the title bar row: its empty part moves the
            // window.
            let rect = ui.max_rect().expand2(vec2(f32::from(TAB_BAR_MARGIN), 0.0));
            // The sidebar's resize edge reaches into the row's start, and
            // takes its drags there as it does below the row.
            let mut title_bar = rect;
            if sidebar_shown {
                title_bar.min.x += ui.style().interaction.resize_grab_radius_side;
            }
            if side_panel_shown {
                title_bar.max.x -= ui.style().interaction.resize_grab_radius_side;
            }
            common::title_bar_area(ui, title_bar, "tab-bar");
            // When the side panel is hidden, reserve room at the row's end
            // for the top-right toggle button (before any window controls).
            let toggle_reserve = if side_panel_shown { 0.0 } else { 32.0 };
            let right_edge = if !side_panel_shown && end_reach > 0.0 {
                window.right() - end_reach
            } else {
                ui.max_rect().right()
            };
            let end = (right_edge - toggle_reserve).max(ui.max_rect().left());
            let active = ui.horizontal_centered(|ui| {
                // The window's own buttons may take the row's start.
                let start = window.left() + start_reach - ui.cursor().left();
                // With the sidebar hidden, its toggle button and switcher move here.
                if !sidebar_shown {
                    let inset = switcher_inset(platform) - f32::from(TAB_BAR_MARGIN);
                    ui.add_space(inset.max(start));
                    sidebar_toggle_button(ui, &mut state.app);
                    ui.add_space(4.0);
                    ui.scope(|ui| {
                        ui.set_max_width(200.0);
                        switcher(state, ui);
                    });
                } else if start > 0.0 {
                    ui.add_space(start);
                }
                tab_bar::show(ui, &mut state.app, &mut state.tab_bar, end)
            });
            if !side_panel_shown {
                let toggle_rect = egui::Rect::from_min_max(
                    egui::pos2(end, rect.top()),
                    egui::pos2(right_edge, rect.bottom()),
                );
                let mut toggle_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(toggle_rect)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                crate::side_panel::toggle_button(&mut toggle_ui, &mut state.app);
            }
            tab_bar::hairline(ui, rect, active.inner);
        });
    // A page — or the Inbox empty state when no tab is open — scrolls edge
    // to edge, so its header's line runs the page's whole width; its contents
    // keep the 24 px margin inside.
    let edge_to_edge = state
        .app
        .active_tab()
        .is_none_or(|tab| matches!(tab.content(), TabContent::Page { .. }));
    let margin = if edge_to_edge { 0 } else { 24 };
    CentralPanel::default()
        .frame(
            Frame::new()
                .fill(palette.background)
                .inner_margin(Margin::same(margin)),
        )
        .show(ui, |ui| {
            ui.set_panel_bounds();
            common::notice(state, ui);
            content(state, ui);
        });
    trash_dialog(state, ui);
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
    let modal = Modal::new(id)
        .frame(common::dialog_frame(ui.ctx()))
        .backdrop_color(common::BACKDROP)
        .show_bounded(ui.ctx(), id, |ui| {
            ui.set_width(400.0);
            ui.spacing_mut().item_spacing.y = 6.0;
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

/// The resizable sidebar: the workspace switcher and the Files section.
fn sidebar(state: &mut NouraUi, ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let width = state.app.layout().sidebar_width;
    let panel = Panel::left("sidebar")
        .resizable(true)
        .default_size(width)
        .size_range(SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH)
        .frame(Frame::new().fill(palette.sidebar))
        .show(ui, |ui| {
            ui.set_panel_bounds();
            // The header: the switcher in the title bar row, over a line.
            let header = egui::Rect::from_min_size(
                ui.max_rect().min,
                vec2(ui.max_rect().width(), common::TITLE_BAR_HEIGHT),
            );
            common::title_bar_area(ui, header, "sidebar");
            ui.painter().hline(
                header.x_range(),
                header.bottom() - 0.5,
                egui::Stroke::new(1.0, palette.sidebar_border),
            );
            // The window's own buttons may take the row's start.
            let (start_reach, _) = controls_reach(state);
            let window = ui.ctx().viewport_rect();
            let inset = switcher_inset(state.app.platform())
                .max(window.left() + start_reach - header.left());
            let toggle_rect = egui::Rect::from_min_max(
                pos2(header.right() - 8.0 - SIDEBAR_TOGGLE_SIZE, header.top()),
                pos2(header.right() - 8.0, header.bottom()),
            );
            let switcher_rect = egui::Rect::from_min_max(
                header.min + vec2(inset, 4.0),
                pos2(
                    (toggle_rect.left() - 4.0).max(header.left() + inset),
                    header.bottom() - 4.0,
                ),
            );
            let mut header_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(switcher_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            switcher(state, &mut header_ui);
            let mut toggle_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(toggle_rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            sidebar_toggle_button(&mut toggle_ui, &mut state.app);
            ui.add_space(common::TITLE_BAR_HEIGHT);
            Frame::new().inner_margin(Margin::same(8)).show(ui, |ui| {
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

/// Compact toggle icon button for hiding or showing the left sidebar.
fn sidebar_toggle_button(ui: &mut Ui, app: &mut app_core::App) {
    let open = app.layout().sidebar_shown;
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        vec2(SIDEBAR_TOGGLE_SIZE, SIDEBAR_TOGGLE_SIZE),
        Sense::click(),
    );
    let label = if open { "Hide sidebar" } else { "Show sidebar" };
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

/// The workspace switcher: the current workspace's name, opening a menu of
/// recent workspaces and workspace actions.
fn switcher(state: &mut NouraUi, ui: &mut Ui) {
    let Some(workspace) = state.app.workspace() else {
        return;
    };
    let current = workspace.id().to_owned();
    let name = workspace.name();
    let recents = state.app.recents().to_vec();
    let busy = state.app.is_busy();
    let mut open = None;
    let mut remove = None;
    let mut pick = false;
    let mut create = false;
    let mut reveal = false;
    let reveal_label = state.app.platform().reveal_label();
    let label = format!("Workspace: {name}");
    let trigger = Btn::new(&name)
        .icon(crate::icons::FOLDER_OPEN)
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .width(ui.available_width())
        .show(ui);
    ui.ctx().accesskit_node_builder(trigger.id, |node| {
        node.set_label(label);
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    egui::Popup::menu(&trigger)
        .width(320.0)
        .frame(common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_START)
        .gap(4.0)
        .show(|ui| {
            ui.set_width(312.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            common::menu_label(ui, "Workspaces");
            for recent in &recents {
                let is_current = recent.workspace_id == current;
                let item = common::menu_item(
                    ui,
                    Some(crate::icons::FOLDER_OPEN),
                    &recent.name,
                    Some(&recent.path),
                    is_current,
                    !is_current && !busy,
                );
                let path = recent.path.clone();
                ui.ctx()
                    .accesskit_node_builder(item.id, |node| node.set_description(path));
                if item.on_hover_text(&recent.path).clicked() {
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
            let others: Vec<_> = recents
                .iter()
                .filter(|recent| recent.workspace_id != current)
                .collect();
            if !others.is_empty() {
                let button = Button::new("Remove from recents");
                egui::containers::menu::SubMenuButton::from_button(button).ui(ui, |ui| {
                    for recent in others {
                        if common::menu_item(ui, None, &recent.name, None, false, !busy).clicked() {
                            remove = Some(recent.workspace_id.clone());
                            ui.close();
                        }
                    }
                });
            }
        });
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
                ui.add_space(8.0);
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
                        .inner_margin(Margin::same(24))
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
                left: 24,
                right: 24,
                top: 12,
                bottom: 24,
            }
        }
        TabContent::Page { .. } => Margin::same(24),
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
