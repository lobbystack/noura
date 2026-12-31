//! The file tree widget. It draws only the rows in view and sends keys,
//! typing, clicks, drags and menu choices to `app-core`, which owns the
//! tree's state and carries out every change.

use std::time::Instant;

use app_core::{
    App, DropSpot, EntryKind, FILES_SECTION, FileTree, OpenAs, Platform, TreeAction, TreeKey,
    TreeRow,
};
use egui::{
    Align, Align2, Event, EventFilter, FontId, Id, Key, LayerId, Layout, Modifiers, Order,
    PopupKind, Pos2, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind, TextWrapMode, Ui,
    UiBuilder, WidgetInfo, WidgetText,
    accesskit::{Action, Role},
    pos2,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
    vec2,
};

use crate::{
    common::NodeBounds,
    icons,
    kit::{Input as KitInput, MenuItem, MenuSeparator, Popover},
    theme::{
        HAIRLINE, ICON_SMALL, ICON_XS, Palette, SIDEBAR_SIZE, SPACE_4, SPACE_6, SPACE_8, SPACE_12,
        SUPPORTING_SIZE, control_radius, control_sm_radius, margin_xy,
    },
};

/// The height of one row.
pub const ROW_HEIGHT: f32 = crate::theme::ROW_HEIGHT;
/// The caret before a section's title.
const HEADING_CARET: f32 = ICON_XS;
const INDENT: f32 = 12.0;

/// What the tree remembers between frames.
#[derive(Default)]
pub(crate) struct TreeView {
    /// The workspace this state belongs to.
    workspace: Option<String>,
    offset: f32,
    /// The rows that existed last frame, to find the row that has keyboard
    /// focus: the rows in view and the tree's current row.
    drawn: Vec<(Id, String)>,
    /// The open row menu.
    menu: Option<RowMenu>,
    /// The text of the row being renamed in place.
    rename: Option<RenameField>,
    /// Give the current row keyboard focus again, once a menu or a rename
    /// field closes.
    refocus: bool,
    /// Where the rows showed last frame, for scrolling during a drag.
    area: Option<Rect>,
}

impl TreeView {
    /// Give the tree's current row keyboard focus on the next frame.
    pub(crate) fn refocus(&mut self) {
        self.refocus = true;
    }

    /// Whether one of the rows drawn last frame has keyboard focus.
    pub(crate) fn has_focus(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|memory| memory.focused())
            .is_some_and(|focused| self.drawn.iter().any(|(id, _)| *id == focused))
    }
}

#[derive(Clone)]
struct RowMenu {
    relative_path: String,
    /// Where a right-click opened the menu. A menu opened from the keyboard
    /// opens below its row.
    at: Option<Pos2>,
    /// Give the first item keyboard focus, as a menu opened from the
    /// keyboard does.
    focus_first: bool,
}

struct RenameField {
    relative_path: String,
    text: String,
    /// The field needs keyboard focus: just opened, or a name was refused.
    focus: bool,
    /// Select the name, without a file's extension, so typing replaces it.
    select: bool,
}

/// A choice from a row's menu.
enum Command {
    OpenInNewTab(String),
    OpenInSidePanel(String),
    NewNote(String),
    NewFolder(String),
    Rename(String),
    Duplicate(String),
    Trash(String),
    Reveal(String),
    CopyPath(String),
}

/// What happened to the rename field this frame.
enum RenameOutcome {
    /// Enter: rename, and keep the field open if Noura refuses the name.
    Commit(String),
    /// Focus left the field: rename, or keep the old name and say why.
    Finish(String),
    Cancel,
}

fn row_id(relative_path: &str) -> Id {
    Id::unique(("file-tree-row", relative_path))
}

fn rename_id(relative_path: &str) -> Id {
    Id::unique(("file-tree-rename", relative_path))
}

/// Keys the tree takes while one of its rows has focus.
const KEY_FILTER: EventFilter = EventFilter {
    tab: false,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: false,
};

enum Input {
    Key(TreeKey),
    Text(String),
}

/// The tree key for a key press on `platform`, if the tree uses it.
fn tree_key(
    key: Key,
    physical: Option<Key>,
    modifiers: Modifiers,
    platform: Platform,
) -> Option<TreeKey> {
    let press = crate::keys::press(key, physical, modifiers, platform)?;
    TreeKey::for_press(&press, platform)
}

/// Take the tree's keys and typing out of this frame's input.
fn take_input(ui: &Ui, platform: Platform) -> Vec<Input> {
    ui.input_mut(|input| {
        let mut taken = Vec::new();
        input.events.retain(|event| {
            let found = match event {
                Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    modifiers,
                    ..
                } => tree_key(*key, *physical_key, *modifiers, platform).map(Input::Key),
                Event::Text(text) if !text.trim().is_empty() => Some(Input::Text(text.clone())),
                _ => None,
            };
            match found {
                Some(found) => {
                    taken.push(found);
                    false
                }
                None => true,
            }
        });
        taken
    })
}

/// The Files section's heading, which folds the section, with New folder
/// and Collapse all beside it. Returns whether the section is folded.
fn header(ui: &mut Ui, app: &mut App) -> bool {
    let lang = app.lang();
    ui.horizontal(|ui| {
        let spacing = crate::theme::spacing(ui.ctx()).gap_tight;
        let actions = 2.0 * ICON_SIZE + spacing + ui.spacing().item_spacing.x;
        let collapsed = section_heading(ui, app, (ui.available_width() - actions).max(0.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            if icon_button(
                ui,
                lang.pick("Collapse all", "Tout réduire", "Contraer todo"),
                icons::COLLAPSE,
            )
            .clicked()
            {
                app.collapse_all();
            }
            if icon_button(
                ui,
                lang.pick("New folder", "Nouveau dossier", "Nueva carpeta"),
                icons::NEW_FOLDER,
            )
            .clicked()
            {
                app.new_folder(None);
            }
        });
        collapsed
    })
    .inner
}

/// The name of the workspace's file tree.
fn files_label(lang: app_core::i18n::Lang) -> &'static str {
    lang.pick("Files", "Fichiers", "Archivos")
}

/// Height of the Files section heading, matching plugin sidebar headers.
const SECTION_HEIGHT: f32 = 24.0;

/// The Files heading: a button that folds and unfolds the section.
/// Returns whether the section is folded.
fn section_heading(ui: &mut Ui, app: &mut App, width: f32) -> bool {
    let title = files_label(app.lang());
    let collapsed = app.is_section_collapsed(FILES_SECTION);
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, SECTION_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(!collapsed));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_sm_radius();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(
                rect,
                corner,
                crate::common::mix(palette.sidebar_accent, palette.foreground, 0.05),
            );
        } else if response.hovered() {
            painter.rect_filled(rect, corner, palette.sidebar_accent);
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, corner, &palette);
        }
        // The legacy section label: a caret, then the title in 12 px
        // medium, faded.
        let caret = if collapsed {
            icons::CARET_RIGHT
        } else {
            icons::CARET_DOWN
        };
        let color = palette.muted_foreground;
        // The caret sits a row's inset in, and the title just after it.
        let inset = crate::theme::spacing(ui.ctx()).inset_row;
        let caret_rect = Rect::from_min_size(
            pos2(rect.left() + inset, rect.center().y - HEADING_CARET / 2.0),
            vec2(HEADING_CARET, HEADING_CARET),
        );
        icons::paint(painter, caret, caret_rect, color, false);
        painter.text(
            pos2(caret_rect.right() + SPACE_4, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            crate::theme::font(ui.ctx(), SUPPORTING_SIZE, crate::theme::Weight::Medium),
            color,
        );
    }
    if response.clicked() {
        app.toggle_section(FILES_SECTION);
    }
    collapsed
}

/// The size of the header's buttons.
const ICON_SIZE: f32 = 24.0;

/// A small button that shows an icon and names itself for screen readers
/// and in its tooltip.
fn icon_button(ui: &mut Ui, label: &str, icon: icons::Icon) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ICON_SIZE, ICON_SIZE), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let palette = Palette::of(ui.ctx());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_sm_radius();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(
                rect,
                corner,
                crate::common::mix(palette.sidebar_accent, palette.foreground, 0.05),
            );
        } else if response.hovered() {
            painter.rect_filled(rect, corner, palette.sidebar_accent);
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, corner, &palette);
        }
        let square = Rect::from_center_size(rect.center(), vec2(ICON_SMALL, ICON_SMALL));
        icons::paint(painter, icon, square, palette.muted_foreground, false);
    }
    response.on_hover_text(label)
}

pub(crate) fn show(ui: &mut Ui, app: &mut App, view: &mut TreeView) {
    // Another workspace starts at the top, with nothing focused.
    let workspace = app.workspace().map(|workspace| workspace.id().to_owned());
    let switched = view.workspace != workspace;
    if switched {
        *view = TreeView {
            workspace,
            ..TreeView::default()
        };
    }
    if header(ui, app) {
        return;
    }
    // Keep the heading a tight step above its rows.
    ui.add_space(-ui.spacing().item_spacing.y + crate::theme::spacing(ui.ctx()).gap_tight);
    follow_rename(app, view);

    // The tree has the keyboard when one of last frame's rows has focus, or
    // when a screen reader asks to focus one. A screen reader can focus any
    // row, as it can a row with tabindex -1 in the legacy tree. An open
    // menu keeps the keyboard.
    let asked = ui.input(|input| {
        view.drawn
            .iter()
            .find(|(id, _)| input.has_accesskit_action_request(*id, Action::Focus))
            .map(|(_, path)| path.clone())
    });
    let focused_path = asked.or_else(|| {
        ui.memory(|memory| memory.focused()).and_then(|focused| {
            view.drawn
                .iter()
                .find(|(id, _)| *id == focused)
                .map(|(_, path)| path.clone())
        })
    });
    let has_keyboard = focused_path.is_some() && view.menu.is_none();
    let mut reveal = false;
    if has_keyboard && let Some(path) = focused_path {
        if let Some(tree) = app.tree_mut()
            && let Some(row) = tree.find_row(&path)
        {
            tree.set_focus(row);
        }
        for input in take_input(ui, app.platform()) {
            reveal = true;
            match input {
                Input::Key(key) => {
                    if let Some(TreeAction::Menu { relative_path }) = app.press_tree_key(key) {
                        view.menu = Some(RowMenu {
                            relative_path,
                            at: None,
                            focus_first: true,
                        });
                    }
                }
                Input::Text(text) => {
                    if let Some(tree) = app.tree_mut() {
                        tree.type_ahead(&text, Instant::now());
                    }
                }
            }
        }
        follow_rename(app, view);
    }
    let open_path = app.document().map(|file| file.relative_path.clone());
    let platform = app.platform();
    let problem = app
        .renaming()
        .and_then(|rename| rename.problem.clone())
        .map(|problem| app.lang().message(&problem).into_owned());
    let Some(tree) = app.tree() else {
        return;
    };
    let rows = tree.rows();
    let focused = tree.focused();
    let dragging = tree.dragging().map(str::to_owned);
    let drop_target = tree.drop_target().map(str::to_owned);
    // Like the legacy tree's roving tabindex, only the current row, or the
    // first row when none is current, takes Tab focus. Tab and Shift+Tab
    // leave the tree instead of stepping through its rows.
    let tab_stop = focused.or((!rows.is_empty()).then_some(0));
    let palette = Palette::of(ui.ctx());

    let mut scroll = ScrollArea::vertical()
        .id_salt("file-tree")
        .auto_shrink(false);
    if switched {
        scroll = scroll.vertical_scroll_offset(0.0);
    } else if reveal && let Some(row) = focused {
        let viewport = ui.available_height();
        let top = row as f32 * ROW_HEIGHT;
        let offset = if top < view.offset {
            top
        } else if top + ROW_HEIGHT > view.offset + viewport {
            top + ROW_HEIGHT - viewport
        } else {
            view.offset
        };
        scroll = scroll.vertical_scroll_offset(offset);
    }
    let step = drag_scroll(ui, app, view);
    let end = view.area.map_or(0.0, |area| {
        (rows.len() as f32 * ROW_HEIGHT - area.height()).max(0.0)
    });
    let scrolled = (view.offset + step).clamp(0.0, end);
    if scrolled != view.offset {
        scroll = scroll.vertical_scroll_offset(scrolled);
        // Keep scrolling while the pointer rests at the edge.
        ui.ctx().request_repaint();
    }

    let mut clicked = None;
    let mut kept = None;
    let mut gained = None;
    let mut secondary = None;
    let mut drag_started = None;
    let mut command = None;
    let mut menu_closed = false;
    let mut renamed = None;
    let mut rects: Vec<(usize, Rect)> = Vec::new();
    let mut drawn = Vec::new();
    let menu = view.menu.clone();
    let rename = &mut view.rename;
    let show_extensions = app.preferences().show_file_extensions;
    let mut row_ui = |ui: &mut Ui, index: usize, rect: Rect| {
        let row = &rows[index];
        let id = row_id(&row.relative_path);
        let state = RowState {
            selected: open_path.as_deref() == Some(row.relative_path.as_str()),
            tab_stop: Some(index) == tab_stop,
            renaming: rename
                .as_ref()
                .is_some_and(|field| field.relative_path == row.relative_path),
            drop_target: drop_target.as_deref() == Some(row.relative_path.as_str()),
            dragged: dragging.as_deref() == Some(row.relative_path.as_str()),
            show_extensions,
        };
        let response = draw_row(ui, rect, id, row, &state, &palette);
        // A double-click keeps the preview tab the first click opened; avoid
        // firing `click_tree_row` a second time on the double-click's second
        // click so files that open in an external app only launch once.
        if row.kind == EntryKind::File && response.double_clicked() {
            kept = Some(row.relative_path.clone());
        } else if response.clicked() {
            // Cmd-click (Ctrl-click on Windows and Linux) opens a file in
            // a new tab, as Open in new tab does.
            let how = if ui.input(|input| input.modifiers.command) {
                OpenAs::Kept
            } else {
                OpenAs::Preview
            };
            clicked = Some((index, how));
        }
        if response.secondary_clicked() {
            secondary = Some((index, ui.input(|input| input.pointer.interact_pos())));
        }
        if response.drag_started() {
            drag_started = Some(index);
        }
        if response.gained_focus() {
            gained = Some(index);
            response.scroll_to_me(None);
        }
        if has_keyboard && Some(index) == focused && !response.has_focus() {
            response.request_focus();
        }
        if response.has_focus() {
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, KEY_FILTER));
        }
        if state.renaming
            && let Some(field) = rename.as_mut()
            && let Some(outcome) = rename_field(ui, rect, row, field, problem.as_deref())
        {
            renamed = Some(outcome);
        }
        if let Some(menu) = menu
            .as_ref()
            .filter(|menu| menu.relative_path == row.relative_path)
        {
            let shown = row_menu(&response, row, menu, platform);
            match shown {
                MenuOutcome::Open => {}
                MenuOutcome::Closed => menu_closed = true,
                MenuOutcome::Chose(chosen) => command = Some(chosen),
            }
        }
        rects.push((index, rect));
        drawn.push((id, row.relative_path.clone()));
    };
    let builder = UiBuilder::new()
        .accessibility_role(Role::Tree)
        .accessibility_label(files_label(app.lang()));
    // The tree's bounds are the rows in view.
    let output = ui
        .bounded_scope_by(builder, |ui| {
            if drop_target.as_deref() == Some("") {
                let lang = crate::common::lang(ui.ctx());
                ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                    node.set_description(drop_target_text(lang));
                });
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let output = scroll.show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
                // The current row exists even while it is scrolled out of
                // view, so it keeps keyboard focus and its place in the tab
                // order.
                let shown = ui.max_rect();
                let top = shown.top() - range.start as f32 * ROW_HEIGHT;
                let away = |index: usize| {
                    Rect::from_min_size(
                        pos2(shown.left(), top + index as f32 * ROW_HEIGHT),
                        vec2(shown.width(), ROW_HEIGHT),
                    )
                };
                if let Some(row) = tab_stop.filter(|row| *row < range.start) {
                    row_ui(ui, row, away(row));
                }
                for index in range.clone() {
                    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ROW_HEIGHT));
                    row_ui(ui, index, rect);
                }
                if let Some(row) = tab_stop.filter(|row| *row >= range.end) {
                    row_ui(ui, row, away(row));
                }
            });
            let area = output.inner_rect;
            (output, area)
        })
        .inner;
    view.offset = output.state.clamped_offset().y;
    view.drawn = drawn;
    let area = output.inner_rect;
    view.area = Some(area);
    if drop_target.as_deref() == Some("") {
        ui.painter().rect_stroke(
            area,
            control_sm_radius(),
            Stroke::new(1.5, palette.ring),
            StrokeKind::Inside,
        );
    }

    if let Some(chosen) = command {
        view.menu = None;
        run(app, chosen);
    } else if menu_closed {
        view.menu = None;
        view.refocus = true;
    }
    if let Some(outcome) = renamed {
        finish_rename(app, view, outcome);
    }

    let Some(tree) = app.tree_mut() else {
        return;
    };
    if let Some(row) = gained {
        tree.set_focus(row);
    }
    if let Some((row, at)) = secondary
        && let Some(path) = tree.rows().get(row).map(|row| row.relative_path.clone())
    {
        tree.set_focus(row);
        ui.memory_mut(|memory| memory.request_focus(row_id(&path)));
        view.menu = Some(RowMenu {
            relative_path: path,
            at,
            focus_first: false,
        });
    }
    if let Some((row, how)) = clicked {
        if let Some(path) = tree.rows().get(row).map(|row| row.relative_path.clone()) {
            ui.memory_mut(|memory| memory.request_focus(row_id(&path)));
        }
        app.click_tree_row(row, how);
    }
    if let Some(path) = kept
        && app.opens_in_tab(&path)
    {
        app.open_file(&path, OpenAs::Kept);
    }
    drag(ui, app, drag_started, &rects, area);
    files(ui, app, &rects, area);
    if view.refocus {
        view.refocus = false;
        if let Some(tree) = app.tree()
            && let Some(row) = tree.focused()
        {
            let path = tree.rows()[row].relative_path.clone();
            ui.memory_mut(|memory| memory.request_focus(row_id(&path)));
        }
    }
}

/// Keep the rename field in step with the row `app-core` is renaming.
fn follow_rename(app: &App, view: &mut TreeView) {
    match app.renaming() {
        None => view.rename = None,
        Some(rename) => {
            let current = view
                .rename
                .as_ref()
                .is_some_and(|field| field.relative_path == rename.relative_path);
            if !current {
                view.rename = Some(RenameField {
                    relative_path: rename.relative_path.clone(),
                    text: rename.name.clone(),
                    focus: true,
                    select: true,
                });
                view.menu = None;
            }
        }
    }
}

fn finish_rename(app: &mut App, view: &mut TreeView, outcome: RenameOutcome) {
    match outcome {
        RenameOutcome::Commit(name) => {
            if app.commit_rename(&name) {
                view.rename = None;
                view.refocus = true;
            } else if let Some(field) = &mut view.rename {
                field.focus = true;
            }
        }
        RenameOutcome::Finish(name) => {
            app.finish_rename(&name);
            view.rename = None;
        }
        RenameOutcome::Cancel => {
            app.cancel_rename();
            view.rename = None;
            view.refocus = true;
        }
    }
}

/// How deep the bands along the tree's top and bottom edges are where a
/// drag scrolls the tree.
const SCROLL_EDGE: f32 = 1.5 * ROW_HEIGHT;
/// How fast a drag scrolls the tree, in points a second: as it enters an
/// edge's band, and at the edge or past it.
const SCROLL_SLOWEST: f32 = 60.0;
const SCROLL_FASTEST: f32 = 1200.0;

/// How fast a drag at `from_top` points below the tree's top edge and
/// `from_bottom` above its bottom edge scrolls the tree, in points a
/// second: down when positive. Within [`SCROLL_EDGE`] of an edge it
/// scrolls toward that edge, faster the closer the pointer gets, and at
/// full speed on or past it, as the system file manager does.
pub(crate) fn edge_scroll_speed(from_top: f32, from_bottom: f32) -> f32 {
    let speed = |distance: f32| {
        let depth = ((SCROLL_EDGE - distance) / SCROLL_EDGE).clamp(0.0, 1.0);
        SCROLL_SLOWEST + (SCROLL_FASTEST - SCROLL_SLOWEST) * depth * depth
    };
    if from_top < SCROLL_EDGE && from_top <= from_bottom {
        -speed(from_top)
    } else if from_bottom < SCROLL_EDGE {
        speed(from_bottom)
    } else {
        0.0
    }
}

/// How far to scroll the tree this frame, in points, while you drag a row
/// or files from the file manager near its top or bottom edge, so a drop
/// can reach a folder scrolled out of view.
fn drag_scroll(ui: &Ui, app: &App, view: &TreeView) -> f32 {
    let dragging_row = app.tree().is_some_and(|tree| tree.dragging().is_some());
    let (pointer, files, dt) = ui.input(|input| {
        (
            input.pointer.latest_pos(),
            !input.raw.hovered_files.is_empty(),
            input.stable_dt,
        )
    });
    let (Some(area), Some(pointer)) = (view.area, pointer) else {
        return 0.0;
    };
    if !(dragging_row || files) || !area.x_range().contains(pointer.x) {
        return 0.0;
    }
    let speed = edge_scroll_speed(pointer.y - area.top(), area.bottom() - pointer.y);
    // A frame that took long, as after a stall, doesn't jump far.
    speed * dt.min(1.0 / 20.0)
}

/// Read by screen readers after a folder's name, and by tests, while a
/// drop would land in that folder.
fn drop_target_text(lang: app_core::i18n::Lang) -> &'static str {
    lang.pick("drop target", "cible du dépôt", "destino al soltar")
}

/// Where `pointer` is: over a row, over the blank part of the tree below
/// the rows, or away from the tree.
fn spot_at(pointer: Pos2, rects: &[(usize, Rect)], area: Rect) -> DropSpot {
    if !area.contains(pointer) {
        return DropSpot::Away;
    }
    rects
        .iter()
        .find(|(_, rect)| rect.contains(pointer))
        .map_or(DropSpot::Blank, |(row, _)| DropSpot::Row(*row))
}

/// Whether the tree takes the files dragged over the window this pass
/// because nothing says where the pointer is. It draws before the page.
pub(crate) fn takes_unplaced(ctx: &egui::Context) -> bool {
    let (id, pass) = (unplaced_id(ctx), ctx.cumulative_pass_nr());
    ctx.data(|data| data.get_temp::<u64>(id)) == Some(pass)
}

fn unplaced_id(ctx: &egui::Context) -> Id {
    Id::unique(("tree-takes-unplaced-files", ctx.viewport_id()))
}

/// Files dragged in from the file manager: the folder under the pointer
/// lights up, and dropped files are copied into it. When the window can't
/// tell where the pointer is, as on Linux, they go to the top of the
/// workspace.
fn files(ui: &Ui, app: &mut App, rects: &[(usize, Rect)], area: Rect) {
    let (hovering, dropped, pointer) = ui.input(|input| {
        let dropped: Vec<_> = input
            .raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_owned())
            .collect();
        (
            !input.raw.hovered_files.is_empty(),
            dropped,
            input.pointer.latest_pos(),
        )
    });
    if !hovering && dropped.is_empty() {
        app.files_left();
        return;
    }
    if pointer.is_none() {
        let (id, pass) = (unplaced_id(ui.ctx()), ui.ctx().cumulative_pass_nr());
        ui.data_mut(|data| data.insert_temp(id, pass));
    }
    let spot = pointer.map_or(DropSpot::Blank, |pointer| spot_at(pointer, rects, area));
    let now = Instant::now();
    if !dropped.is_empty() {
        app.drag_files_over(&dropped, spot, now);
        app.drop_files(&dropped);
        return;
    }
    let hovered: Vec<_> = ui.input(|input| {
        input
            .raw
            .hovered_files
            .iter()
            .filter_map(|file| file.path.clone())
            .collect()
    });
    app.drag_files_over(&hovered, spot, now);
    if let Some(open_at) = app.tree().and_then(FileTree::spring_open_at) {
        ui.ctx()
            .request_repaint_after(open_at.saturating_duration_since(now));
    }
}

/// Start, follow and drop a row drag. Over a folder the drop goes into it,
/// over a file into the file's folder, and over the blank part of the tree
/// to the top of the workspace. Past the window's edge `app-core` turns the
/// row into a native drag where the platform has one.
fn drag(ui: &mut Ui, app: &mut App, started: Option<usize>, rects: &[(usize, Rect)], area: Rect) {
    if let Some(row) = started {
        app.start_tree_drag(row);
    }
    let Some(dragged) = app
        .tree()
        .and_then(|tree| tree.dragging())
        .map(str::to_owned)
    else {
        return;
    };
    let (pointer, latest, released, window) = ui.input(|input| {
        (
            input.pointer.interact_pos(),
            input.pointer.latest_pos(),
            input.pointer.any_released(),
            input.viewport_rect(),
        )
    });
    let spot = pointer.map_or(DropSpot::Away, |pointer| spot_at(pointer, rects, area));
    let now = Instant::now();
    app.drag_tree_over(spot, now);
    if released {
        app.finish_tree_drag();
        return;
    }
    // Past the window's edge the row becomes a native drag, where the
    // platform has one, so it can land in the file manager.
    if latest.is_none_or(|pointer| !window.shrink(1.0).contains(pointer)) {
        app.drag_row_out();
    }
    let Some(tree) = app.tree() else {
        return;
    };
    if tree.dragging().is_none() {
        return;
    }
    if let Some(open_at) = tree.spring_open_at() {
        ui.ctx()
            .request_repaint_after(open_at.saturating_duration_since(now));
    }
    // The dragged row's name follows the pointer.
    if let Some(pointer) = pointer {
        let name = tree
            .find_row(&dragged)
            .map(|row| tree.rows()[row].name.clone())
            .unwrap_or_default();
        let palette = Palette::of(ui.ctx());
        let painter = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Tooltip, Id::unique("file-tree-drag")));
        let galley = WidgetText::from(name.as_str()).into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            180.0,
            FontId::proportional(SUPPORTING_SIZE),
        );
        let label =
            Rect::from_min_size(pointer + vec2(12.0, 8.0), galley.size()).expand2(vec2(8.0, 4.0));
        painter.rect_filled(label, control_radius(), palette.popover);
        painter.rect_stroke(
            label,
            control_radius(),
            Stroke::new(HAIRLINE, palette.border),
            StrokeKind::Inside,
        );
        painter.galley(label.min + vec2(8.0, 4.0), galley, palette.foreground);
    }
}

fn run(app: &mut App, command: Command) {
    match command {
        Command::OpenInNewTab(path) => app.open_file(&path, OpenAs::Kept),
        Command::OpenInSidePanel(path) => app.open_file_in_side_panel(&path),
        Command::NewNote(folder) => app.new_note(Some(&folder)),
        Command::NewFolder(folder) => app.new_folder(Some(&folder)),
        Command::Rename(path) => app.start_rename(&path),
        Command::Duplicate(path) => app.duplicate(&path),
        Command::Trash(path) => app.request_trash(&path),
        Command::Reveal(path) => app.reveal(&path),
        Command::CopyPath(path) => app.copy_path(&path),
    }
}

enum MenuOutcome {
    Open,
    Closed,
    Chose(Command),
}

/// The row's menu, below the row or where a right-click opened it.
fn row_menu(response: &Response, row: &TreeRow, menu: &RowMenu, platform: Platform) -> MenuOutcome {
    // The keys as the platform writes them, as in ⌘⌫ on macOS.
    let keys = |key: TreeKey| {
        key.menu_shortcut(platform)
            .map(|shortcut| crate::keys::shortcut_text(&shortcut, platform))
    };
    let rename_keys = keys(TreeKey::Rename);
    let trash_keys = keys(TreeKey::Trash);
    let mut open = true;
    let lang = crate::common::lang(&response.ctx);
    let reveal_label = platform.reveal_label_in(lang);
    let mut chosen = None;
    let at = menu
        .at
        .unwrap_or_else(|| response.rect.left_bottom() + vec2(24.0, 0.0));
    let path = row.relative_path.clone();
    let measure = |label: &str, shortcut: Option<&str>| {
        let font = crate::theme::font(
            &response.ctx,
            crate::theme::BODY_SIZE,
            crate::theme::Weight::Regular,
        );
        let painter = response.ctx.layer_painter(LayerId::background());
        let label_w = painter
            .layout_no_wrap(label.to_owned(), font, egui::Color32::PLACEHOLDER)
            .size()
            .x;
        let shortcut_w = shortcut.map_or(0.0, |keys| {
            SPACE_12
                + painter
                    .layout_no_wrap(
                        keys.to_owned(),
                        crate::theme::font(
                            &response.ctx,
                            SUPPORTING_SIZE,
                            crate::theme::Weight::Regular,
                        ),
                        egui::Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
        });
        crate::theme::spacing(&response.ctx).inset_row * 2.0 + label_w + shortcut_w + SPACE_8
    };
    let open_tab_label = lang.pick(
        "Open in new tab",
        "Ouvrir dans un nouvel onglet",
        "Abrir en pestaña nueva",
    );
    let open_side_label = lang.pick(
        "Open in side panel",
        "Ouvrir dans le panneau latéral",
        "Abrir en el panel lateral",
    );
    let new_note_label = lang.pick("New note", "Nouvelle note", "Nueva nota");
    let new_folder_label = lang.pick("New folder", "Nouveau dossier", "Nueva carpeta");
    let rename_label = lang.pick("Rename\u{2026}", "Renommer\u{2026}", "Renombrar\u{2026}");
    let duplicate_label = lang.pick("Duplicate", "Dupliquer", "Duplicar");
    let copy_path_label = lang.pick("Copy path", "Copier le chemin", "Copiar ruta");
    let trash_label = lang.pick(
        "Move to Trash",
        "Mettre à la corbeille",
        "Mover a la papelera",
    );
    let menu_width = [
        measure(open_tab_label, None),
        measure(open_side_label, None),
        measure(new_note_label, None),
        measure(new_folder_label, None),
        measure(rename_label, rename_keys.as_deref()),
        measure(duplicate_label, None),
        measure(reveal_label, None),
        measure(copy_path_label, None),
        measure(trash_label, trash_keys.as_deref()),
    ]
    .into_iter()
    .fold(180.0_f32, f32::max)
    .ceil()
        + SPACE_8;
    Popover::from_response(response)
        .id(response.id.with("menu"))
        .kind(PopupKind::Menu)
        .layout(Layout::top_down_justified(Align::Min))
        .at_position(at)
        .open_bool(&mut open)
        .accessible_name(app_core::format_in!(
            lang,
            "Actions for {}",
            "Actions pour {}",
            "Acciones para {}",
            row.name
        ))
        .width(menu_width)
        .show(|ui| {
            let mut first = true;
            let mut item = |ui: &mut Ui, label: &str, shortcut: Option<&str>| {
                let response = MenuItem::new(label)
                    .shortcut(shortcut)
                    .role(Role::Button)
                    .show(ui);
                if first && menu.focus_first && !response.has_focus() {
                    response.request_focus();
                }
                first = false;
                response.clicked()
            };
            // A click on the row already opens it, so the menu offers only
            // a tab of its own.
            if row.kind == EntryKind::File {
                if item(ui, open_tab_label, None) {
                    chosen = Some(Command::OpenInNewTab(path.clone()));
                }
                if item(ui, open_side_label, None) {
                    chosen = Some(Command::OpenInSidePanel(path.clone()));
                }
                MenuSeparator.show(ui);
            }
            if row.kind == EntryKind::Folder {
                if item(ui, new_note_label, None) {
                    chosen = Some(Command::NewNote(path.clone()));
                }
                if item(ui, new_folder_label, None) {
                    chosen = Some(Command::NewFolder(path.clone()));
                }
                MenuSeparator.show(ui);
            }
            if item(ui, rename_label, rename_keys.as_deref()) {
                chosen = Some(Command::Rename(path.clone()));
            }
            // A file that isn't downloaded has nothing on this device to copy.
            if row.kind == EntryKind::File && !row.not_downloaded && item(ui, duplicate_label, None)
            {
                chosen = Some(Command::Duplicate(path.clone()));
            }
            MenuSeparator.show(ui);
            if item(ui, reveal_label, None) {
                chosen = Some(Command::Reveal(path.clone()));
            }
            if item(ui, copy_path_label, None) {
                chosen = Some(Command::CopyPath(path.clone()));
            }
            MenuSeparator.show(ui);
            if item(ui, trash_label, trash_keys.as_deref()) {
                chosen = Some(Command::Trash(path.clone()));
            }
        });
    // The caller forgets the open menu, which closes the popup. Closing
    // `ui` here would close the nearest closable parent instead, or warn
    // when there is none.
    if let Some(chosen) = chosen {
        return MenuOutcome::Chose(chosen);
    }
    if open {
        MenuOutcome::Open
    } else {
        MenuOutcome::Closed
    }
}

/// The text field that renames `row` in place, over the row's name.
fn rename_field(
    ui: &mut Ui,
    rect: Rect,
    row: &TreeRow,
    field: &mut RenameField,
    problem: Option<&str>,
) -> Option<RenameOutcome> {
    let lang = crate::common::lang(ui.ctx());
    let id = rename_id(&row.relative_path);
    // The field keeps a selection only while it has focus, so select once
    // focus arrives.
    if field.select && ui.memory(|memory| memory.has_focus(id)) {
        field.select = false;
        // Select the name without a file's extension, as the system file manager does.
        let end = match (row.kind, field.text.rfind('.')) {
            (EntryKind::File, Some(dot)) if dot > 0 => dot,
            _ => field.text.len(),
        };
        let end = field.text[..end].chars().count();
        let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(end))));
        state.store(ui.ctx(), id);
    }
    // The legacy rename field: 24 px high where the name was, after the
    // icon, with 12 px text.
    let left = rect.left() + 8.0 + row.depth as f32 * INDENT + 24.0 - 6.0;
    let text_rect = Rect::from_min_max(
        pos2(left, rect.center().y - 12.0),
        pos2(rect.right() - 8.0, rect.center().y + 12.0),
    );
    let rename_label = app_core::format_in!(
        lang,
        "New name for {}",
        "Nouveau nom de {0}",
        "Nuevo nombre de {0}",
        row.name
    );
    let response = KitInput::new(&mut field.text)
        .id(id)
        .font(FontId::proportional(SIDEBAR_SIZE))
        .margin(margin_xy(SPACE_6, SPACE_4)) // half-step: rename field inset
        .min_size(vec2(0.0, 24.0))
        .width(text_rect.width())
        .accessible_name(&rename_label)
        .show_in(ui, text_rect);
    if let Some(problem) = problem {
        let problem = problem.to_owned();
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(problem.clone()));
        Popover::from_response(&response)
            .id(id.with("problem"))
            .open(true)
            .show(|ui| {
                ui.set_max_width(240.0);
                let palette = Palette::of(ui.ctx());
                ui.label(egui::RichText::new(problem).color(palette.destructive));
            });
    }
    if field.focus {
        field.focus = false;
        response.request_focus();
    }
    if !response.lost_focus() {
        return None;
    }
    // `App::escape` cancels the rename before the field draws. Escape
    // reaches the field only while a popup kept it from app-core, and
    // still keeps the old name.
    let (escape, enter) = ui.input(|input| {
        (
            input.key_pressed(Key::Escape),
            input.key_pressed(Key::Enter),
        )
    });
    Some(if escape {
        RenameOutcome::Cancel
    } else if enter {
        RenameOutcome::Commit(field.text.clone())
    } else {
        RenameOutcome::Finish(field.text.clone())
    })
}

/// How a row looks this frame.
struct RowState {
    /// The row's file is open in the document area.
    selected: bool,
    /// Only the tab stop takes Tab focus; every row takes clicks.
    tab_stop: bool,
    renaming: bool,
    /// A drag would drop into this folder.
    drop_target: bool,
    dragged: bool,
    show_extensions: bool,
}

fn display_name(row: &TreeRow, show_extensions: bool) -> &str {
    if show_extensions && row.kind == EntryKind::File {
        row.relative_path
            .rsplit_once('/')
            .map_or(row.relative_path.as_str(), |(_, name)| name)
    } else {
        row.name.as_str()
    }
}

/// One row at `rect`.
fn draw_row(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    row: &TreeRow,
    state: &RowState,
    palette: &Palette,
) -> Response {
    let lang = crate::common::lang(ui.ctx());
    let sense = if state.tab_stop {
        Sense::click_and_drag()
    } else {
        Sense::CLICK | Sense::DRAG
    };
    let name = display_name(row, state.show_extensions);
    let mut response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::TreeItem, true, name));
    let description = row_description(row, state.drop_target, crate::common::lang(ui.ctx()));
    ui.ctx().accesskit_node_builder(id, |node| {
        node.add_action(Action::Focus);
        node.set_level(row.depth);
        if let Some(expanded) = row.expanded {
            node.set_expanded(expanded);
        }
        if state.selected {
            node.set_selected(true);
        }
        if let Some(description) = description {
            node.set_description(description);
        }
    });
    if row.not_downloaded {
        response =
            response.on_hover_text(lang.pick("Not downloaded", "Non téléchargé", "No descargado"));
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    // Horizontal inset keeps 3 px focus halos inside the scroll clip rect.
    let inner = rect.shrink2(vec2(SPACE_4, 1.0));
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        painter.rect_filled(
            inner,
            corner,
            crate::common::mix(palette.sidebar_accent, palette.foreground, 0.05),
        );
    } else if state.selected || state.drop_target {
        painter.rect_filled(inner, corner, palette.sidebar_accent);
    } else if response.hovered() {
        painter.rect_filled(inner, corner, palette.accent);
    }
    if state.drop_target {
        painter.rect_stroke(
            inner,
            corner,
            Stroke::new(2.0, palette.ring),
            StrokeKind::Inside,
        );
    } else if response.has_focus() {
        crate::common::focus_ring(painter, inner, corner, palette);
    }
    let left = inner.left() + 8.0 + row.depth as f32 * INDENT;
    let center_y = rect.center().y;
    let icon = row_icon(row.expanded, &row.relative_path);
    let icon_rect = Rect::from_min_size(
        pos2(left, center_y - ICON_SMALL / 2.0),
        vec2(ICON_SMALL, ICON_SMALL),
    );
    let icon_color = if state.selected && !row.not_downloaded && !state.dragged {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    icons::paint(painter, icon, icon_rect, icon_color, false);
    let mut right = inner.right() - SPACE_12;
    if let Some(expanded) = row.expanded {
        let caret = if expanded {
            icons::CARET_DOWN
        } else {
            icons::CARET_RIGHT
        };
        right = inner.right() - SPACE_8;
        let caret_rect = Rect::from_min_size(
            pos2(right - ICON_SMALL, center_y - ICON_SMALL / 2.0),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        icons::paint(painter, caret, caret_rect, palette.muted_foreground, false);
        right -= ICON_SMALL + SPACE_8;
    }
    if state.renaming {
        return response;
    }
    let text_left = left + ICON_SMALL + SPACE_8;
    let width = (right - text_left).max(0.0);
    let galley = WidgetText::from(name).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        width,
        FontId::proportional(SIDEBAR_SIZE),
    );
    let text_rect = Align2::LEFT_CENTER.anchor_size(pos2(text_left, center_y), galley.size());
    let color = if row.not_downloaded || state.dragged {
        palette.muted_foreground
    } else {
        palette.foreground
    };
    painter.galley(text_rect.min, galley, color);
    response
}

/// What a screen reader hears after the row's name. A file cloud storage
/// hasn't downloaded says so. On macOS a folder also says whether it is
/// open: accesskit_macos 0.27 doesn't pass a row's expanded state or level
/// to VoiceOver, while the Windows and Linux adapters do.
/// A row's icon: a folder, open or closed; a PDF; an image; a note, text
/// or code file, which opens in the editor; or another file, which opens
/// in the system's app for it.
fn row_icon(expanded: Option<bool>, relative_path: &str) -> icons::Icon {
    match expanded {
        Some(true) => icons::FOLDER_OPEN,
        Some(false) => icons::FOLDER,
        None if relative_path.to_ascii_lowercase().ends_with(".pdf") => icons::PDF,
        None if app_core::is_image(relative_path) => icons::IMAGE,
        None if app_core::opens_in_tab(relative_path) => icons::NOTE,
        None => icons::FILE,
    }
}

fn row_description(row: &TreeRow, drop_target: bool, lang: app_core::i18n::Lang) -> Option<String> {
    let mut parts = Vec::new();
    if cfg!(target_os = "macos")
        && let Some(expanded) = row.expanded
    {
        parts.push(if expanded {
            lang.pick("expanded", "développé", "expandida")
        } else {
            lang.pick("collapsed", "réduit", "contraída")
        });
    }
    if row.not_downloaded {
        parts.push(lang.pick("not downloaded", "non téléchargé", "no descargado"));
    }
    if drop_target {
        parts.push(drop_target_text(lang));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    #[test]
    fn each_kind_of_file_has_its_icon() {
        for (expanded, path, icon) in [
            (Some(true), "Design", icons::FOLDER_OPEN),
            (Some(false), "Design", icons::FOLDER),
            (None, "Design/Plan.md", icons::NOTE),
            (None, "notes.txt", icons::NOTE),
            (None, "Scans/Lease.PDF", icons::PDF),
            (None, "Photos/Garden.png", icons::IMAGE),
            (None, "Photos/Garden.JPEG", icons::IMAGE),
            (None, "logo.svg", icons::IMAGE),
            (None, "Archive.zip", icons::FILE),
        ] {
            assert_eq!(row_icon(expanded, path), icon, "{path}");
        }
    }
}
