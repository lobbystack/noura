//! Lists, virtual lists and tables: rows you select by click or the arrow
//! keys, Home and End, and open with Enter or a double-click, or with one
//! click in a list that opens its items as links do. A row's menu
//! opens by right-click, the context-menu key or Shift-F10. Selection
//! follows the keyboard, as in a list box, and each list is one stop in
//! the Tab order, on its selected row.
//!
//! Only the rows in view are drawn, plus the row with the keyboard, which
//! keeps its focus while it is scrolled away. A virtual list asks
//! `app-core` for the rows it draws, which fetches them from the plugin.
//!
//! You can drag the items of a list the plugin lets you reorder. A drop
//! sends one move event, and the list shows the order the plugin draws.
//!
//! An item may carry a checkbox, which a click on it or the space bar on
//! its row checks or unchecks, and a warning at the row's end, which
//! screen readers read with the label. An item may show a name field in
//! its place, as for a rename. A list follows the item the plugin shows
//! selected whenever the plugin draws another one.

use std::{collections::HashMap, ops::Range};

use app_core::{
    Column, ColumnPress, ItemIcon, ItemStatus, PluginAvatar, PluginCheck, PluginColor, PluginEvent,
    PluginMove, SortOrder, Target, ViewKind, ViewNode,
};
use egui::{
    Align2, Color32, CursorIcon, Event, EventFilter, FontId, Id, Key, LayerId, Modifiers, Order,
    PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextWrapMode, Theme, Ui,
    UiBuilder, WidgetInfo, WidgetText,
    accesskit::{Action, HasPopup, Role, SortDirection},
    pos2, vec2,
};

use super::{Kit, menu};
use crate::common::{NodeBounds, mix};
use crate::theme::{
    BODY_SIZE, HAIRLINE, ICON_SMALL, Palette, SPACE_16, SUPPORTING_SIZE, anim_time,
    control_sm_radius, surface_shadow,
};

/// The height of a row and of a table's header.
pub(super) const ROW_HEIGHT: f32 = 28.0;

/// Keys a list takes while one of its rows has focus. A board takes the
/// left and right arrows as well.
pub(super) const fn key_filter(horizontal: bool) -> EventFilter {
    EventFilter {
        tab: false,
        horizontal_arrows: horizontal,
        vertical_arrows: true,
        escape: false,
    }
}

#[derive(Clone, Copy)]
pub(super) enum ListKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Activate,
    Select,
    Menu,
}

fn list_key(key: Key, modifiers: Modifiers, horizontal: bool) -> Option<ListKey> {
    if modifiers.matches_exact(Modifiers::SHIFT) {
        return (key == Key::F10).then_some(ListKey::Menu);
    }
    if modifiers.any() {
        return None;
    }
    Some(match key {
        Key::ArrowUp => ListKey::Up,
        Key::ArrowDown => ListKey::Down,
        Key::ArrowLeft if horizontal => ListKey::Left,
        Key::ArrowRight if horizontal => ListKey::Right,
        Key::Home => ListKey::Home,
        Key::End => ListKey::End,
        Key::Enter => ListKey::Activate,
        Key::Space => ListKey::Select,
        Key::Menu => ListKey::Menu,
        _ => return None,
    })
}

/// Take the list's keys out of this frame's input, so neither egui's focus
/// moves nor a click on the focused row sees them. `horizontal` takes the
/// left and right arrows too. Holding Space presses it once: a box it
/// checks may leave another row in its place.
pub(super) fn take_keys(ui: &Ui, horizontal: bool) -> Vec<ListKey> {
    ui.input_mut(|input| {
        let mut taken = Vec::new();
        input.events.retain(|event| {
            let (key, repeat) = match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => (list_key(*key, *modifiers, horizontal), *repeat),
                _ => (None, false),
            };
            match key {
                Some(ListKey::Select) if repeat => false,
                Some(key) => {
                    taken.push(key);
                    false
                }
                None => true,
            }
        });
        taken
    })
}

/// One row as a list or a table draws it.
struct Row<'a> {
    id: String,
    label: String,
    detail: Option<String>,
    /// The item's checkbox, checked or not, when it has one.
    checked: Option<bool>,
    /// The color of its checkbox, or of a dot before its label.
    color: Option<PluginColor>,
    /// The avatar before its label, in the dot's place.
    avatar: Option<PluginAvatar>,
    /// The dot at its end that says how it stands.
    status: Option<ItemStatus>,
    /// The warning after the label.
    warning: Option<String>,
    /// Subtle inline icon beside the due date/detail (e.g. repeating task).
    item_icon: Option<ItemIcon>,
    cells: Vec<String>,
    menu: Option<&'a ViewNode>,
    /// The name field the item shows in its place, as for a rename.
    name_field: Option<&'a ViewNode>,
}

impl<'a> Row<'a> {
    fn of(node: &'a ViewNode) -> Self {
        let mut row = Self {
            id: node.id.clone(),
            label: String::new(),
            detail: None,
            checked: None,
            color: None,
            avatar: None,
            status: None,
            warning: None,
            item_icon: None,
            cells: Vec::new(),
            menu: node
                .children
                .iter()
                .find(|child| matches!(child.kind, ViewKind::Menu { .. })),
            name_field: node
                .children
                .iter()
                .find(|child| matches!(child.kind, ViewKind::NameField { .. })),
        };
        match &node.kind {
            ViewKind::Item {
                label,
                detail,
                checked,
                warning,
                color,
                avatar,
                status,
            } => {
                row.label.clone_from(label);
                row.detail.clone_from(detail);
                row.checked = *checked;
                row.color = *color;
                row.avatar.clone_from(avatar);
                row.status.clone_from(status);
                row.warning.clone_from(warning);
            }
            ViewKind::Row { cells } => {
                row.label = row_label(cells);
                row.cells.clone_from(cells);
            }
            _ => {}
        }
        row
    }

    /// The name screen readers give the row: its label, then its status,
    /// its warning, and whether it repeats.
    fn spoken(&self, lang: app_core::i18n::Lang) -> String {
        let mut spoken = self.label.clone();
        let repeats = self
            .item_icon
            .map(|ItemIcon::Repeat| lang.pick("Repeats", "Se répète", "Se repite"));
        for said in [
            self.status.as_ref().map(|status| status.label.as_str()),
            self.warning.as_deref(),
            repeats,
        ]
        .into_iter()
        .flatten()
        {
            spoken.push_str(", ");
            spoken.push_str(said);
        }
        spoken
    }

    /// Whether something comes before its label: a checkbox, a dot or an
    /// avatar.
    fn leads(&self) -> bool {
        self.checked.is_some() || self.color.is_some() || self.avatar.is_some()
    }
}

/// Where a list's rows come from.
enum Source<'a> {
    /// A list's items or a table's rows, all in the view.
    Nodes(&'a [ViewNode]),
    /// A virtual list's rows, fetched as they're drawn.
    Fetched { count: usize },
}

impl<'a> Source<'a> {
    fn count(&self) -> usize {
        match self {
            Self::Nodes(nodes) => nodes.len(),
            Self::Fetched { count } => *count,
        }
    }

    /// The rows at `range`, each `None` while the plugin hasn't returned it.
    fn rows(
        &self,
        kit: &mut Kit,
        list: &str,
        range: Range<usize>,
    ) -> Result<Vec<Option<Row<'a>>>, String> {
        match self {
            Self::Nodes(nodes) => Ok(nodes[range]
                .iter()
                .map(|node| {
                    let mut row = Row::of(node);
                    row.item_icon = kit.view.and_then(|view| view.item_icon(&row.id));
                    if let super::Place::Sidebar(page) = kit.place
                        && let Some(mark) = crate::waiting::sidebar_mark(kit.app, page, &row.id)
                    {
                        let orange_overrides = mark.color == app_core::PluginColor::Orange
                            && !matches!(
                                row.status.as_ref(),
                                Some(status) if status.color == app_core::PluginColor::Orange
                            );
                        if row.status.is_none() || orange_overrides {
                            row.status = Some(mark);
                        }
                    }
                    Some(row)
                })
                .collect()),
            Self::Fetched { .. } => {
                let range = to_u32(range.start)..to_u32(range.end);
                let rows = kit.rows(list, range)?;
                Ok(rows
                    .into_iter()
                    .map(|row| {
                        row.map(|row| Row {
                            id: row.id,
                            label: row.item.label,
                            detail: row.item.detail.filter(|detail| !detail.trim().is_empty()),
                            checked: row.item.checked,
                            color: row.item.color,
                            avatar: row.item.avatar,
                            status: row.item.status,
                            warning: row
                                .item
                                .warning
                                .filter(|warning| !warning.trim().is_empty()),
                            item_icon: None,
                            cells: Vec::new(),
                            menu: None,
                            name_field: None,
                        })
                    })
                    .collect())
            }
        }
    }

    fn row(&self, kit: &mut Kit, list: &str, index: usize) -> Option<Row<'a>> {
        self.rows(kit, list, index..index + 1)
            .ok()?
            .into_iter()
            .next()
            .flatten()
    }
}

/// The name screen readers give a table row: its first cell with text,
/// which `plugin-host` makes sure it has.
fn row_label(cells: &[String]) -> String {
    cells
        .iter()
        .find(|cell| !cell.trim().is_empty())
        .cloned()
        .unwrap_or_default()
}

/// The rows of a list of `count` rows laid out in `area` that meet `clip`.
/// Empty when `clip` holds none of them, even upside down.
fn visible_rows(clip: Rect, area: Rect, count: usize) -> Range<usize> {
    let first = ((clip.top() - area.top()) / ROW_HEIGHT).floor().max(0.0) as usize;
    let last = ((clip.bottom() - area.top()) / ROW_HEIGHT).ceil().max(0.0) as usize;
    let first = first.min(count);
    first..last.clamp(first, count)
}

fn to_u32(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// What a list remembers between frames, in egui's memory under its ID.
#[derive(Clone, Default)]
struct State {
    /// The selected row's ID, and its index when it was selected.
    selected: Option<(String, usize)>,
    /// The row of a virtual list the keyboard moved to that the plugin
    /// hasn't returned yet. The keyboard and the selection move there once
    /// it arrives.
    waiting: Option<usize>,
    /// The rows drawn last frame, to find the one with keyboard focus.
    drawn: Vec<(Id, usize)>,
    menu: Option<OpenMenu>,
    /// The item the plugin showed selected when it drew the list last,
    /// once it drew the list.
    shown: Option<Option<String>>,
    /// The frame you selected the row, while the plugin hasn't answered.
    asked: Option<u64>,
    /// The checkboxes you clicked that the plugin hasn't answered, by item.
    ticks: HashMap<String, Tick>,
}

/// A checkbox you clicked. It shows what you chose until the plugin
/// answers, and then what the plugin draws.
#[derive(Clone, Copy)]
struct Tick {
    checked: bool,
    /// The frame you did, whose end sends the click to the plugin.
    frame: u64,
}

/// The list of a sidebar section you selected a row in last, in egui's
/// memory while the plugin hasn't answered.
#[derive(Clone)]
struct Chosen {
    list: String,
    /// The frame you did, whose end sends the click to the plugin.
    frame: u64,
}

fn chosen_id(kit: &Kit) -> Id {
    Id::unique(("chosen-list", kit.window, kit.place))
}

/// Whether you just selected a row in another list of the sidebar section,
/// so the row `list` shows selected goes quiet until the plugin says which
/// row is.
fn chosen_elsewhere(ui: &Ui, kit: &Kit, list: &str) -> bool {
    if !kit.in_sidebar() {
        return false;
    }
    let id = chosen_id(kit);
    let Some(chosen) = ui.data(|data| data.get_temp::<Chosen>(id)) else {
        return false;
    };
    if ui.ctx().cumulative_frame_nr() > chosen.frame && !kit.app.plugin_frame().is_working() {
        ui.data_mut(|data| data.remove::<Chosen>(id));
        return false;
    }
    chosen.list != list
}

#[derive(Clone)]
struct OpenMenu {
    row: String,
    /// Where a right-click opened it. A menu opened from the keyboard opens
    /// below its row.
    at: Option<Pos2>,
    focus_first: bool,
}

/// Live drag state stored in egui memory while reordering a list, matching
/// the rail's in-place drag interaction.
#[derive(Clone, Debug, Default)]
struct ListDrag {
    item_id: String,
    label: String,
    from: usize,
    target: usize,
    pointer_offset_y: f32,
    current_y: f32,
}

fn list_drag_id(list_id: Id) -> Id {
    list_id.with("list-drag")
}

fn reorder_offset_id(row_id: Id) -> Id {
    row_id.with("reorder-offset")
}

fn reorder_offset(index: usize, from: usize, target: usize, pitch: f32) -> f32 {
    if from < target && index > from && index <= target {
        -pitch
    } else if target < from && index >= target && index < from {
        pitch
    } else {
        0.0
    }
}

fn target_index(current_center_y: f32, first_center_y: f32, pitch: f32, count: usize) -> usize {
    let max_index = count.saturating_sub(1) as f32;
    ((current_center_y - first_center_y) / pitch)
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

/// A list's label, whether you can drag its items, the item the plugin
/// shows selected, and whether one click opens an item.
pub(super) struct ListOptions<'a> {
    pub(super) label: &'a str,
    pub(super) reorder: bool,
    pub(super) selected: Option<&'a str>,
    pub(super) opens_on_click: bool,
}

pub(super) fn list(ui: &mut Ui, node: &ViewNode, options: &ListOptions, kit: &mut Kit) {
    let builder = UiBuilder::new()
        .accessibility_role(Role::ListBox)
        .accessibility_label(options.label);
    ui.bounded_scope(builder, |ui| {
        let kind = if options.reorder {
            Kind::Reorder
        } else {
            Kind::List {
                opens_on_click: options.opens_on_click,
            }
        };
        follow_selection(ui, kit, node, options.selected);
        rows(ui, kit, node, &Source::Nodes(&node.children), kind);
    });
}

/// Move the list's selection to the item the plugin shows selected, when
/// it shows another one than it showed before: none clears it. A row you
/// selected shows at once, and gives way when the plugin answers and still
/// shows another.
fn follow_selection(ui: &Ui, kit: &Kit, list: &ViewNode, selected: Option<&str>) {
    let list_id = kit.id(&list.id);
    let mut state: State = ui.data(|data| data.get_temp(list_id)).unwrap_or_default();
    let place = |id: &str| list.children.iter().position(|item| item.id == id);
    // The end of the frame sends the click, so no answer came before.
    let waits =
        state.asked == Some(ui.ctx().cumulative_frame_nr()) || kit.app.plugin_frame().is_working();
    if state.follow(selected, waits, place) {
        ui.data_mut(|data| data.insert_temp(list_id, state));
    }
}

impl State {
    /// Take the item the plugin shows `selected`, whose index `place`
    /// finds. `waits` says the plugin hasn't answered everything yet.
    /// Returns whether anything changed.
    fn follow(
        &mut self,
        selected: Option<&str>,
        waits: bool,
        place: impl Fn(&str) -> Option<usize>,
    ) -> bool {
        let answered = self.asked.is_some() && !waits;
        let same = self.shown.as_ref().map(Option::as_deref) == Some(selected);
        if same && !answered {
            return false;
        }
        self.asked = None;
        // A plugin that shows no selection leaves it to the list.
        if !same || selected.is_some() {
            self.selected = selected.and_then(|id| Some((id.to_owned(), place(id)?)));
        }
        self.shown = Some(selected.map(str::to_owned));
        true
    }
}

pub(super) fn virtual_list(ui: &mut Ui, node: &ViewNode, label: &str, count: u32, kit: &mut Kit) {
    let builder = UiBuilder::new()
        .accessibility_role(Role::ListBox)
        .accessibility_label(label);
    ui.bounded_scope(builder, |ui| {
        let source = Source::Fetched {
            count: count as usize,
        };
        let kind = Kind::List {
            opens_on_click: false,
        };
        rows(ui, kit, node, &source, kind);
    });
}

pub(super) fn table(ui: &mut Ui, node: &ViewNode, label: &str, columns: &[Column], kit: &mut Kit) {
    let builder = UiBuilder::new()
        .accessibility_role(Role::Table)
        .accessibility_label(label);
    ui.bounded_scope(builder, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        header(ui, node, columns, kit);
        rows(
            ui,
            kit,
            node,
            &Source::Nodes(&node.children),
            Kind::Table(columns),
        );
    });
}

/// A table's header row: a column header per column, which sends a press
/// so the plugin can sort.
fn header(ui: &mut Ui, table: &ViewNode, columns: &[Column], kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new().accessibility_role(Role::Row);
    ui.bounded_scope(builder, |ui| {
        let (_, area) = ui.allocate_space(vec2(ui.available_width(), ROW_HEIGHT));
        ui.painter().line_segment(
            [area.left_bottom(), area.right_bottom()],
            Stroke::new(HAIRLINE, palette.border),
        );
        let width = area.width() / columns.len().max(1) as f32;
        for (index, column) in columns.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(area.left() + index as f32 * width, area.top()),
                vec2(width, ROW_HEIGHT),
            );
            let id = kit.id(&format!("{}\u{0}column\u{0}{}", table.id, column.id));
            let response = ui.interact(rect, id, Sense::click());
            response.widget_info(|| {
                WidgetInfo::labeled(Role::ColumnHeader, true, column.title.as_str())
            });
            let direction = column.sorted.map(|order| match order {
                SortOrder::Ascending => SortDirection::Ascending,
                SortOrder::Descending => SortDirection::Descending,
            });
            ui.ctx().accesskit_node_builder(id, |node| {
                if let Some(direction) = direction {
                    node.set_sort_direction(direction);
                }
            });
            if ui.is_rect_visible(rect) {
                let inner = rect.shrink2(vec2(2.0, 2.0));
                if response.is_pointer_button_down_on() {
                    ui.painter().rect_filled(
                        inner,
                        control_sm_radius(),
                        mix(palette.accent, palette.foreground, 0.04),
                    );
                } else if response.hovered() {
                    ui.painter()
                        .rect_filled(inner, control_sm_radius(), palette.accent);
                }
                if response.has_focus() {
                    crate::common::focus_ring(ui.painter(), inner, control_sm_radius(), &palette);
                }
                let galley = WidgetText::from(egui::RichText::new(&column.title).font(
                    crate::theme::font(ui.ctx(), SUPPORTING_SIZE, crate::theme::Weight::Medium),
                ))
                .into_galley(
                    ui,
                    Some(TextWrapMode::Truncate),
                    (width - 28.0).max(0.0),
                    egui::TextStyle::Small,
                );
                let at = Align2::LEFT_CENTER
                    .anchor_size(pos2(rect.left() + 8.0, rect.center().y), galley.size());
                let arrow_at = pos2(at.right() + 8.0, rect.center().y);
                ui.painter()
                    .galley(at.min, galley, palette.muted_foreground);
                if let Some(order) = column.sorted {
                    ui.painter().add(arrow(arrow_at, order, &palette));
                }
            }
            if response.clicked() {
                kit.events.push(PluginEvent::Sorted(ColumnPress {
                    node: table.id.clone(),
                    column: column.id.clone(),
                }));
            }
        }
    });
}

/// A small triangle: up for ascending, down for descending.
fn arrow(center: Pos2, order: SortOrder, palette: &Palette) -> Shape {
    let size = 3.5;
    let points = match order {
        SortOrder::Ascending => vec![
            center + vec2(-size, size * 0.5),
            center + vec2(size, size * 0.5),
            center + vec2(0.0, -size * 0.75),
        ],
        SortOrder::Descending => vec![
            center + vec2(-size, -size * 0.5),
            center + vec2(size, -size * 0.5),
            center + vec2(0.0, size * 0.75),
        ],
    };
    Shape::convex_polygon(points, palette.muted_foreground, Stroke::NONE)
}

pub(super) fn text(ui: &Ui, text: &str, width: f32, size: f32) -> std::sync::Arc<egui::Galley> {
    WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        width.max(0.0),
        FontId::proportional(size),
    )
}

/// What a list of rows is.
#[derive(Clone, Copy)]
enum Kind<'a> {
    /// A list, whose items open on one click when `opens_on_click` is set.
    List { opens_on_click: bool },
    /// A list whose items you can drag to new positions.
    Reorder,
    /// A table, whose rows draw a cell per column.
    Table(&'a [Column]),
}

/// The rows of the list or table `list`, drawn at the cursor.
fn rows(ui: &mut Ui, kit: &mut Kit, list: &ViewNode, source: &Source, kind: Kind) {
    let lang = crate::common::lang(ui.ctx());
    let columns = match kind {
        Kind::Table(columns) => Some(columns),
        Kind::List { .. } | Kind::Reorder => None,
    };
    let opens_on_click = matches!(
        kind,
        Kind::List {
            opens_on_click: true
        }
    );
    let reorder = matches!(kind, Kind::Reorder);
    let list_id = kit.id(&list.id);
    let mut state: State = ui.data(|data| data.get_temp(list_id)).unwrap_or_default();
    let count = source.count();
    let role = if columns.is_some() {
        Role::Row
    } else {
        Role::ListBoxOption
    };
    // A list of nodes finds its selected row by ID, wherever a redraw put
    // it. A virtual list looks for it among the rows it fetches below, and
    // meanwhile keeps the index it had.
    if let Source::Nodes(nodes) = source {
        state.selected = state.selected.take().and_then(|(id, _)| {
            let index = nodes.iter().position(|node| node.id == id)?;
            Some((id, index))
        });
    }
    state.selected = state.selected.filter(|(_, index)| *index < count);
    let row_id = |id: &str| list_id.with(("row", id));

    // The list has the keyboard when one of last frame's rows has focus, or
    // when a screen reader asks to focus one. An open menu keeps it.
    let asked = ui.input(|input| {
        state
            .drawn
            .iter()
            .find(|(id, _)| input.has_accesskit_action_request(*id, Action::Focus))
            .map(|(_, index)| *index)
    });
    // A redraw with fewer rows leaves the keyboard on the last one.
    let focused = asked
        .or_else(|| {
            let focused = ui.memory(|memory| memory.focused())?;
            state
                .drawn
                .iter()
                .find(|(id, _)| *id == focused)
                .map(|(_, index)| *index)
        })
        .and_then(|index| count.checked_sub(1).map(|last| index.min(last)));
    // Keys move on from a row the keyboard waits for, while the list has
    // the keyboard.
    let waiting = state
        .waiting
        .take()
        .filter(|index| focused.is_some() && *index < count);
    let from = waiting.or(focused);
    let mut keyboard = from;
    let mut moved = asked.is_some() || waiting.is_some();
    let mut activate = None;
    let mut open_menu = None;
    let mut toggle = None;
    if let Some(mut current) = from.filter(|_| state.menu.is_none() && count > 0) {
        for key in take_keys(ui, false) {
            match key {
                ListKey::Left | ListKey::Right => {}
                ListKey::Up => current = current.saturating_sub(1),
                ListKey::Down => current = (current + 1).min(count - 1),
                ListKey::Home => current = 0,
                ListKey::End => current = count - 1,
                ListKey::Select => toggle = Some(current),
                ListKey::Activate => activate = Some(current),
                ListKey::Menu => open_menu = Some(current),
            }
        }
        moved |= Some(current) != from;
        keyboard = Some(current);
    }
    let mut select = keyboard.filter(|_| moved);

    let (_, area) = ui.allocate_space(vec2(ui.available_width(), count as f32 * ROW_HEIGHT));
    let visible = visible_rows(ui.clip_rect(), area, count);
    // The selected row stays the list's stop in the Tab order, and the row
    // with the keyboard keeps its focus, even scrolled out of view.
    let tab_stop_of = |state: &State| {
        state
            .selected
            .as_ref()
            .map(|(_, index)| *index)
            .or((count > 0).then_some(0))
    };
    let tab_stop = tab_stop_of(&state);
    let mut indices: Vec<usize> = visible.clone().collect();
    for extra in [keyboard, tab_stop].into_iter().flatten() {
        if !indices.contains(&extra) {
            indices.push(extra);
        }
    }
    let mut fetched = match source.rows(kit, &list.id, visible.clone()) {
        Ok(rows) => rows,
        Err(reason) => {
            unavailable(ui, area, &reason);
            return;
        }
    };
    fetched.resize_with(visible.len(), || None);
    let mut rows_by_index: Vec<(usize, Row)> = Vec::with_capacity(indices.len());
    for &index in &indices {
        let row = if visible.contains(&index) {
            fetched[index - visible.start].take()
        } else {
            source.row(kit, &list.id, index)
        };
        if let Some(row) = row {
            rows_by_index.push((index, row));
        }
    }
    let frame = ui.ctx().cumulative_frame_nr();
    if !state.ticks.is_empty() {
        let working = kit.app.plugin_frame().is_working();
        state.ticks.retain(|_, tick| working || tick.frame == frame);
        for (_, row) in &mut rows_by_index {
            if let (Some(checked), Some(tick)) = (&mut row.checked, state.ticks.get(&row.id)) {
                *checked = tick.checked;
            }
        }
    }
    // The plugin hasn't returned the row the keyboard moved to: show where
    // it will be, and move there once it arrives.
    if let Some(index) = keyboard.filter(|_| moved)
        && !rows_by_index.iter().any(|(at, _)| *at == index)
    {
        state.waiting = Some(index);
        let rect = Rect::from_min_size(
            pos2(area.left(), area.top() + index as f32 * ROW_HEIGHT),
            vec2(area.width(), ROW_HEIGHT),
        );
        ui.scroll_to_rect(rect, None);
    }
    // A redraw may have moved a virtual list's selected row, such as when
    // rows came in above it. Where it is among the rows fetched, the
    // selection follows it. Elsewhere the selection stays at its index,
    // and the row there shows it, so the highlight and the Tab stop are
    // always the same row.
    if let Some((id, index)) = &mut state.selected
        && let Some((at, _)) = rows_by_index.iter().find(|(_, row)| row.id == *id)
    {
        *index = *at;
    }
    let tab_stop = tab_stop_of(&state);
    let selected_index = state.selected.as_ref().map(|(_, index)| *index);
    if ui.data(|data| data.get_temp(super::reveal_id()).unwrap_or(false))
        && let Some(index) = selected_index
    {
        let top = area.top() + index as f32 * ROW_HEIGHT;
        ui.scroll_to_rect(
            Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), ROW_HEIGHT))
                .expand2(vec2(0.0, crate::theme::SPACE_8)),
            None,
        );
    }

    let palette = Palette::of(ui.ctx());
    let sidebar = kit.in_sidebar();
    let quiet = chosen_elsewhere(ui, kit, &list.id);
    let selected_id = state
        .selected
        .as_ref()
        .filter(|_| !quiet)
        .map(|(id, _)| id.clone());
    let drag_id = list_drag_id(list_id);
    let mut active_drag = if reorder {
        if let Source::Nodes(nodes) = source {
            ui.ctx()
                .data(|data| data.get_temp::<ListDrag>(drag_id))
                .and_then(|mut active| {
                    active.from = nodes.iter().position(|node| node.id == active.item_id)?;
                    Some(active)
                })
        } else {
            None
        }
    } else {
        None
    };

    // Pass 1: allocate interactions and collect responses for all drawn rows.
    let mut interacted: Vec<(usize, &Row, Id, Rect, Response, bool)> =
        Vec::with_capacity(rows_by_index.len());
    for (index, row) in &rows_by_index {
        let index = *index;
        let id = row_id(&row.id);
        let rect = Rect::from_min_size(
            pos2(area.left(), area.top() + index as f32 * ROW_HEIGHT),
            vec2(area.width(), ROW_HEIGHT),
        );
        let is_selected = Some(index) == selected_index && !quiet;
        // A row the keyboard moved to keeps it, also when the plugin goes on
        // showing another one selected.
        let mut sense = if Some(index) == tab_stop || Some(index) == keyboard {
            Sense::click()
        } else {
            Sense::CLICK
        };
        if reorder {
            sense |= Sense::DRAG;
        }
        let response = ui.interact(rect, id, sense);
        kit.anchor(&row.id, rect, false);
        let spoken = row.spoken(crate::common::lang(ui.ctx()));
        response.widget_info(|| WidgetInfo::labeled(role, true, spoken.as_str()));
        let detail = row.detail.clone();
        let has_menu = row.menu.is_some();
        ui.ctx().accesskit_node_builder(id, |node| {
            node.add_action(Action::Focus);
            node.set_selected(is_selected);
            node.set_position_in_set(index + 1);
            node.set_size_of_set(count);
            if let Some(detail) = detail {
                node.set_description(detail);
            }
            if has_menu {
                node.set_has_popup(HasPopup::Menu);
            }
        });
        interacted.push((index, row, id, rect, response, is_selected));
    }

    // Start, update, cancel, or commit an in-place reorder drag.
    if active_drag.is_none() && reorder && count > 1 {
        for (index, row, _, rect, response, _) in &interacted {
            if response.drag_started_by(PointerButton::Primary) {
                let origin = ui.input(|input| {
                    input
                        .pointer
                        .press_origin()
                        .or_else(|| input.pointer.interact_pos())
                        .or_else(|| input.pointer.latest_pos())
                });
                let pointer_offset_y = origin.map_or(ROW_HEIGHT * 0.5, |pos| pos.y - rect.min.y);
                active_drag = Some(ListDrag {
                    item_id: row.id.clone(),
                    label: row.label.clone(),
                    from: *index,
                    target: *index,
                    pointer_offset_y,
                    current_y: rect.min.y,
                });
                break;
            }
        }
    }

    let mut committed_drag: Option<ListDrag> = None;
    if let Some(mut active) = active_drag.take() {
        let escaped = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if !escaped {
            let pointer = ui.input(|input| {
                input
                    .pointer
                    .interact_pos()
                    .or_else(|| input.pointer.latest_pos())
            });
            let min_y = area.top();
            let max_y = area.top() + count.saturating_sub(1) as f32 * ROW_HEIGHT;
            let first_center_y = area.top() + ROW_HEIGHT * 0.5;
            if let Some(pointer) = pointer {
                active.current_y = (pointer.y - active.pointer_offset_y).clamp(min_y, max_y);
                active.target = target_index(
                    active.current_y + ROW_HEIGHT * 0.5,
                    first_center_y,
                    ROW_HEIGHT,
                    count,
                );
            }
            let released =
                ui.input(|input| input.pointer.primary_released() || !input.pointer.primary_down());
            if released {
                if active.target != active.from {
                    kit.events.push(PluginEvent::Moved(PluginMove {
                        node: list.id.clone(),
                        item: active.item_id.clone(),
                        to: list.id.clone(),
                        position: to_u32(active.target),
                    }));
                    committed_drag = Some(active);
                }
            } else {
                active_drag = Some(active);
            }
        }
    }

    if let Some(active) = &active_drag {
        ui.ctx()
            .data_mut(|data| data.insert_temp(drag_id, active.clone()));
        crate::escape::keep(ui.ctx(), ui.layer_id());
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if reorder {
        ui.ctx()
            .data_mut(|data| data.remove_temp::<ListDrag>(drag_id));
    }

    let time = anim_time(ui.ctx(), 0.14);

    // Pass 2: paint rows with animated sibling shifts, handle inline controls
    // and events, and save the dragged row to paint elevated on top.
    let mut drawn = Vec::with_capacity(indices.len());
    let mut clicked = None;
    let mut double_clicked = None;
    let mut right_clicked = None;
    let mut more_clicked = None;
    let mut gained = None;
    let mut chosen = None;
    let mut menu_closed = false;
    let mut dragged_paint: Option<(&Row, Id, Response, bool, Rect)> = None;

    for (index, row, id, rect, response, is_selected) in interacted {
        let (paint_rect, skip_in_slot, interactive) = if let Some(active) = &active_drag {
            if index == active.from {
                ui.ctx()
                    .animate_value_with_time(reorder_offset_id(id), 0.0, 0.0);
                let dragged_rect = Rect::from_min_size(
                    pos2(area.left(), active.current_y),
                    vec2(area.width(), ROW_HEIGHT),
                );
                set_visual_bounds(ui.ctx(), id, dragged_rect);
                dragged_paint = Some((row, id, response.clone(), is_selected, dragged_rect));
                (dragged_rect, true, false)
            } else {
                let desired = reorder_offset(index, active.from, active.target, ROW_HEIGHT);
                let offset = ui
                    .ctx()
                    .animate_value_with_time(reorder_offset_id(id), desired, time);
                let shifted = rect.translate(vec2(0.0, offset));
                if offset != 0.0 {
                    set_visual_bounds(ui.ctx(), id, shifted);
                }
                (shifted, false, false)
            }
        } else if let Some(committed) = &committed_drag {
            let shifted = if index == committed.from {
                Rect::from_min_size(
                    pos2(
                        area.left(),
                        area.top() + committed.target as f32 * ROW_HEIGHT,
                    ),
                    vec2(area.width(), ROW_HEIGHT),
                )
            } else {
                let offset = reorder_offset(index, committed.from, committed.target, ROW_HEIGHT);
                rect.translate(vec2(0.0, offset))
            };
            if shifted != rect {
                set_visual_bounds(ui.ctx(), id, shifted);
            }
            ui.ctx()
                .animate_value_with_time(reorder_offset_id(id), 0.0, 0.0);
            (shifted, false, false)
        } else if reorder {
            let offset = ui
                .ctx()
                .animate_value_with_time(reorder_offset_id(id), 0.0, time);
            let shifted = rect.translate(vec2(0.0, offset));
            if offset != 0.0 {
                set_visual_bounds(ui.ctx(), id, shifted);
            }
            (shifted, false, true)
        } else {
            (rect, false, true)
        };

        if !skip_in_slot {
            if let Some(columns) = columns {
                cells(ui, paint_rect, id, row, columns, &palette);
            }
            paint_row_with(
                ui,
                ui.painter(),
                paint_rect,
                &response,
                row,
                (is_selected, sidebar, false, interactive),
                columns.is_some(),
                &palette,
            );
            if let Some(checked) = row.checked {
                let flip = Some(index) == toggle;
                if checkbox(ui, paint_rect, id, row, checked, &palette) || (interactive && flip) {
                    let tick = Tick {
                        checked: !checked,
                        frame,
                    };
                    state.ticks.insert(row.id.clone(), tick);
                    kit.events.push(PluginEvent::Checked(PluginCheck {
                        node: list.id.clone(),
                        item: row.id.clone(),
                        checked: !checked,
                    }));
                }
            }
            match (&row.avatar, row.color, row.checked) {
                (Some(avatar), _, None) => {
                    if ui.is_rect_visible(paint_rect) {
                        super::avatar::paint(
                            ui,
                            pos2(paint_rect.left() + 17.0, paint_rect.center().y),
                            super::avatar::SMALL,
                            avatar,
                            Some(&row.label),
                        );
                    }
                }
                (None, Some(color), None) => dot(ui, paint_rect, color),
                _ => {}
            }
            if let Some(field) = row.name_field {
                name_field_in(ui, paint_rect, row, field, kit);
            }
            if interactive
                && !sidebar
                && let Some(menu_node) = row
                    .menu
                    .filter(|_| columns.is_none() && row.name_field.is_none())
            {
                let open = state.menu.as_ref().is_some_and(|open| open.row == row.id);
                if (open || response.has_focus() || ui.rect_contains_pointer(paint_rect))
                    && let Some(at) = more_button(ui, paint_rect, id, menu_node, sidebar, &palette)
                {
                    more_clicked = Some((index, Some(at)));
                }
            }
        }

        if interactive {
            if reorder && response.has_focus() {
                let step = ui.input_mut(|input| {
                    if input.consume_key(Modifiers::ALT, Key::ArrowUp) {
                        Some(-1isize)
                    } else if input.consume_key(Modifiers::ALT, Key::ArrowDown) {
                        Some(1isize)
                    } else {
                        None
                    }
                });
                if let Some(step) = step {
                    let next = index
                        .saturating_add_signed(step)
                        .min(count.saturating_sub(1));
                    if next != index {
                        kit.events.push(PluginEvent::Moved(PluginMove {
                            node: list.id.clone(),
                            item: row.id.clone(),
                            to: list.id.clone(),
                            position: to_u32(next),
                        }));
                    }
                }
            }
            if response.clicked() {
                clicked = Some(index);
            }
            if response.double_clicked() {
                double_clicked = Some(index);
            }
            if response.secondary_clicked() {
                right_clicked = Some((index, ui.input(|input| input.pointer.interact_pos())));
            }
        }
        if response.gained_focus() {
            gained = Some(index);
            response.scroll_to_me(None);
        }
        if Some(index) == keyboard && moved && !response.has_focus() {
            response.request_focus();
            response.scroll_to_me(None);
        }
        if response.has_focus() {
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, key_filter(false)));
        }
        if let (Some(open), Some(menu_node)) = (state.menu.as_mut(), row.menu)
            && open.row == row.id
        {
            match menu::show(ui, &response, menu_node, open.at, &mut open.focus_first) {
                menu::Outcome::Open => {}
                menu::Outcome::Closed => menu_closed = true,
                menu::Outcome::Chose(item) => chosen = Some(item),
            }
            if menu_closed || chosen.is_some() {
                response.request_focus();
            }
        }
        drawn.push((id, index));
    }

    // Paint the dragged row elevated above its siblings, and announce where it
    // will land when its target position changes.
    if let Some(active) = &active_drag {
        if let Some((row, _, response, is_selected, dragged_rect)) = dragged_paint {
            paint_dragged_row(
                ui,
                dragged_rect,
                &response,
                row,
                is_selected,
                sidebar,
                &palette,
            );
        }
        if active.target != active.from {
            let label = app_core::format_in!(
                lang,
                "{} goes to position {}",
                "{0} va à la position {1}",
                "{0} va a la posición {1}",
                active.label,
                active.target + 1
            );
            let status_rect = Rect::from_min_size(
                pos2(area.left(), area.top() + active.target as f32 * ROW_HEIGHT),
                vec2(area.width(), 2.0),
            );
            let builder = UiBuilder::new()
                .id_salt("drop-indicator")
                .max_rect(status_rect)
                .accessibility_role(Role::Status)
                .accessibility_label(label);
            ui.new_child(builder).set_node_bounds(status_rect);
        }
    }

    state.drawn = drawn;
    if menu_closed || chosen.is_some() {
        state.menu = None;
    }
    // A redraw took away the row with the open menu, or the row's menu.
    // The menu closes and the keyboard goes back to the list's stop in the
    // Tab order, which it selects, as a row does when it takes the
    // keyboard.
    if let Some(open) = &state.menu
        && !rows_by_index
            .iter()
            .any(|(_, row)| row.id == open.row && row.menu.is_some())
    {
        state.menu = None;
        if let Some((index, row)) = rows_by_index.iter().find(|(at, _)| Some(*at) == tab_stop) {
            ui.memory_mut(|memory| memory.request_focus(row_id(&row.id)));
            select = select.or(Some(*index));
        }
    }
    if let Some(item) = chosen {
        kit.events.push(PluginEvent::Chosen(item));
    }

    // Pointer and focus changes, then what the keys asked for.
    if let Some(index) = clicked.or(gained).or(right_clicked.map(|(index, _)| index)) {
        select = Some(index);
    }
    for index in [clicked, right_clicked.map(|(index, _)| index)]
        .into_iter()
        .flatten()
    {
        if let Some((_, row)) = rows_by_index.iter().find(|(at, _)| *at == index) {
            ui.memory_mut(|memory| memory.request_focus(row_id(&row.id)));
        }
    }
    if let Some(index) = select {
        let id = rows_by_index
            .iter()
            .find(|(at, _)| *at == index)
            .map(|(_, row)| row.id.clone())
            .or_else(|| source.row(kit, &list.id, index).map(|row| row.id));
        if let Some(id) = id
            && selected_id.as_deref() != Some(id.as_str())
        {
            kit.events.push(PluginEvent::Selected(Target {
                node: list.id.clone(),
                item: id.clone(),
            }));
            state.selected = Some((id, index));
            let frame = ui.ctx().cumulative_frame_nr();
            state.asked = Some(frame);
            if sidebar {
                let chosen = Chosen {
                    list: list.id.clone(),
                    frame,
                };
                ui.data_mut(|data| data.insert_temp(chosen_id(kit), chosen));
            }
        }
    }
    // A click opens an item of a list that opens on one click, once a
    // frame however many clicks it took.
    for index in [
        activate,
        double_clicked.or(clicked.filter(|_| opens_on_click)),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(id) = state
            .selected
            .as_ref()
            .filter(|(_, at)| *at == index)
            .map(|(id, _)| id.clone())
        {
            kit.events.push(PluginEvent::Activated(Target {
                node: list.id.clone(),
                item: id,
            }));
        }
    }
    let menu_at = open_menu
        .map(|index| (index, None))
        .or(right_clicked)
        .or(more_clicked);
    if let Some((index, at)) = menu_at
        && let Some((_, row)) = rows_by_index.iter().find(|(i, _)| *i == index)
        && row.menu.is_some()
    {
        state.menu = Some(OpenMenu {
            row: row.id.clone(),
            at,
            focus_first: at.is_none(),
        });
    }
    ui.data_mut(|data| data.insert_temp(list_id, state));
}

/// Paint the dragged row on a foreground layer with elevation shadow and border,
/// matching the rail's drag preview.
fn paint_dragged_row(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    row: &Row,
    selected: bool,
    sidebar: bool,
    palette: &Palette,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.ctx().layer_painter(LayerId::new(
        Order::Foreground,
        Id::unique("plugin-list-drag"),
    ));
    let inner = rect.shrink2(vec2(if sidebar { 0.0 } else { 2.0 }, 1.0));
    let corner = control_sm_radius();
    let dark = ui.ctx().theme() == Theme::Dark;
    let fill = if dark {
        palette.sidebar_accent
    } else {
        palette.surface
    };
    painter.add(surface_shadow(dark).as_shape(inner, corner));
    painter.rect(
        inner,
        corner,
        fill,
        Stroke::new(HAIRLINE, palette.border),
        StrokeKind::Inside,
    );
    paint_row_with(
        ui,
        &painter,
        rect,
        response,
        row,
        (selected, sidebar, true, false),
        false,
        palette,
    );
    if let Some(checked) = row.checked {
        let size = 16.0;
        let center = pos2(rect.left() + 10.0 + size / 2.0, rect.center().y);
        let box_rect = Rect::from_center_size(center, vec2(size, size));
        let color = row
            .color
            .map(|color| crate::theme::plugin_color(ui.ctx(), color));
        let corner = control_sm_radius();
        if checked {
            let base = color.unwrap_or(palette.brand);
            painter.rect_filled(box_rect, corner, base);
            let points = vec![
                box_rect.left_center() + vec2(3.5, 0.0),
                box_rect.center_bottom() + vec2(-1.0, -4.0),
                box_rect.right_top() + vec2(-3.5, 4.0),
            ];
            let mark = if color.is_some() {
                crate::theme::contrast_ink(base)
            } else {
                palette.primary_foreground
            };
            painter.add(Shape::line(points, Stroke::new(1.6, mark)));
        } else {
            painter.rect(
                box_rect,
                corner,
                palette.control,
                Stroke::new(HAIRLINE, color.unwrap_or(palette.box_edge)),
                StrokeKind::Inside,
            );
        }
    } else if let Some(avatar) = &row.avatar {
        super::avatar::paint(
            ui,
            pos2(rect.left() + 17.0, rect.center().y),
            super::avatar::SMALL,
            avatar,
            Some(&row.label),
        );
    } else if let Some(color) = row.color {
        painter.circle_filled(
            pos2(rect.left() + 17.0, rect.center().y),
            4.5,
            crate::theme::plugin_color(ui.ctx(), color),
        );
    }
}

/// Why a virtual list's rows can't be shown, where they would be.
fn unavailable(ui: &mut Ui, area: Rect, reason: &str) {
    let palette = Palette::of(ui.ctx());
    let rect = Rect::from_min_size(area.min, vec2(area.width(), ROW_HEIGHT * 2.0));
    let builder = UiBuilder::new()
        .max_rect(rect)
        .accessibility_role(Role::Alert);
    ui.bounded_scope(builder, |ui| {
        ui.label(
            egui::RichText::new(crate::common::message(ui.ctx(), reason))
                .color(palette.destructive),
        );
    });
}

/// A table row's cells, each a cell in the accessibility tree under the
/// row `row_id`.
fn cells(ui: &mut Ui, rect: Rect, row_id: Id, row: &Row, columns: &[Column], palette: &Palette) {
    let width = rect.width() / columns.len().max(1) as f32;
    for (index, cell) in row.cells.iter().enumerate() {
        let cell_rect = Rect::from_min_size(
            pos2(rect.left() + index as f32 * width, rect.top()),
            vec2(width, rect.height()),
        );
        let builder = UiBuilder::new()
            .id_salt(("cell", index))
            .max_rect(cell_rect)
            .accessibility_parent(row_id)
            .accessibility_role(Role::Cell)
            .accessibility_label(cell.as_str());
        let cell_ui = ui.new_child(builder);
        cell_ui.set_node_bounds(cell_rect);
        if cell_ui.is_rect_visible(cell_rect) {
            let galley = text(&cell_ui, cell, width - 16.0, BODY_SIZE);
            let at = Align2::LEFT_CENTER.anchor_size(
                pos2(cell_rect.left() + 8.0, cell_rect.center().y),
                galley.size(),
            );
            cell_ui.painter().galley(at.min, galley, palette.foreground);
        }
    }
}

/// The checkbox before an item's label, a child of its row `row_id` in
/// the accessibility tree, named by the item's label. Returns whether a
/// click checked or unchecked it. The second click of two that lands on
/// another row's box than the first, since checking that one moved the rows
/// or gave the task its next date, does nothing.
fn checkbox(
    ui: &mut Ui,
    rect: Rect,
    row_id: Id,
    row: &Row,
    checked: bool,
    palette: &Palette,
) -> bool {
    let size = 16.0;
    let center = pos2(rect.left() + 10.0 + size / 2.0, rect.center().y);
    let box_rect = Rect::from_center_size(center, vec2(size, size));
    let builder = UiBuilder::new()
        .id_salt("checkbox")
        .max_rect(box_rect.expand(4.0))
        .accessibility_parent(row_id);
    let box_ui = ui.new_child(builder);
    let response = box_ui.interact(box_rect.expand(4.0), row_id.with("checkbox"), Sense::CLICK);
    response
        .widget_info(|| WidgetInfo::selected(Role::CheckBox, true, checked, row.label.as_str()));
    if box_ui.is_rect_visible(box_rect) {
        // A colored box shows its color whether checked or not, as a
        // calendar's does.
        let color = row
            .color
            .map(|color| crate::theme::plugin_color(ui.ctx(), color));
        paint_checkbox_box(&box_ui, box_rect, &response, checked, color, palette);
    }
    if !response.clicked() {
        return false;
    }
    let first = Id::unique("plugin-checkbox-clicked");
    let before = ui.ctx().data_mut(|data| {
        let before = data.get_temp::<Id>(first);
        data.insert_temp(first, response.id);
        before
    });
    let again = response.double_clicked() || response.triple_clicked();
    !again || before == Some(response.id)
}

/// Paint a 16 px checkbox square with 4 px corners, so that it doesn't pass
/// for a round radio button while empty, filled with `color`
/// or `palette.brand` when checked and crisp hover / pointer-down states.
pub(super) fn paint_checkbox_box(
    ui: &Ui,
    box_rect: Rect,
    response: &Response,
    checked: bool,
    color: Option<Color32>,
    palette: &Palette,
) {
    let painter = ui.painter();
    let corner = egui::CornerRadius::same(4);
    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered();
    if response.has_focus() {
        crate::common::focus_ring(painter, box_rect, corner, palette);
    }
    if checked {
        let base = color.unwrap_or(palette.brand);
        let fill = if pressed {
            mix(base, Color32::BLACK, 0.16)
        } else if hovered {
            mix(base, Color32::WHITE, 0.12)
        } else {
            base
        };
        painter.rect_filled(box_rect, corner, fill);
        let points = vec![
            box_rect.left_center() + vec2(3.5, 0.0),
            box_rect.center_bottom() + vec2(-1.0, -4.0),
            box_rect.right_top() + vec2(-3.5, 4.0),
        ];
        let mark = if color.is_some() {
            crate::theme::contrast_ink(fill)
        } else {
            palette.primary_foreground
        };
        painter.add(Shape::line(points, Stroke::new(1.6, mark)));
    } else {
        let fill = if pressed {
            palette.control_hover
        } else if hovered {
            palette.accent
        } else {
            palette.control
        };
        let stroke = match color {
            Some(color) => color,
            None if pressed || hovered => palette.brand,
            None => palette.box_edge,
        };
        let stroke_width = if pressed || hovered { 1.5 } else { HAIRLINE };
        painter.rect(
            box_rect,
            corner,
            fill,
            Stroke::new(stroke_width, stroke),
            StrokeKind::Inside,
        );
    }
}

/// The dot in `color` before the label of an item without a checkbox,
/// where a checkbox would sit.
fn dot(ui: &Ui, rect: Rect, color: PluginColor) {
    let center = pos2(rect.left() + 17.0, rect.center().y);
    if ui.is_rect_visible(rect) {
        ui.painter()
            .circle_filled(center, 4.5, crate::theme::plugin_color(ui.ctx(), color));
    }
}

/// The name field an item shows in its place, after its checkbox.
fn name_field_in(ui: &mut Ui, rect: Rect, row: &Row, field: &ViewNode, kit: &mut Kit) {
    let ViewKind::NameField { label, value } = &field.kind else {
        return;
    };
    let start = if row.leads() { 32.0 } else { 4.0 };
    let area = Rect::from_min_max(
        pos2(rect.left() + start, rect.top()),
        pos2(rect.right() - 4.0, rect.bottom()),
    );
    let builder = UiBuilder::new()
        .id_salt(("name-field", &row.id))
        .max_rect(area);
    let mut field_ui = ui.new_child(builder);
    super::form::name_field_in_row(&mut field_ui, field, label, value, kit);
}

/// The button at the end of the row at `rect` that opens its menu `menu`,
/// over the row's fill. Returns where the menu opens once it's pressed.
fn more_button(
    ui: &mut Ui,
    rect: Rect,
    row_id: Id,
    menu: &ViewNode,
    sidebar: bool,
    palette: &Palette,
) -> Option<Pos2> {
    let lang = crate::common::lang(ui.ctx());
    let ViewKind::Menu { label } = &menu.kind else {
        return None;
    };
    let button =
        Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(24.0, 22.0));
    // The pointer's way to the menu, which the keyboard reaches from the
    // row, so it takes no stop in the Tab order. Its name says what it
    // is; the menu it opens is its description.
    let response = ui.interact(button, row_id.with("more"), Sense::CLICK);
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            lang.pick("More actions", "Autres actions", "Más acciones"),
        )
    });
    let menu_label = label.clone();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(HasPopup::Menu);
        node.set_description(menu_label);
    });
    if ui.is_rect_visible(button) {
        let painter = ui.painter();
        let row_fill = if sidebar {
            palette.sidebar_accent
        } else {
            palette.accent
        };
        let fill = if response.is_pointer_button_down_on() {
            mix(row_fill, palette.foreground, 0.14)
        } else if response.hovered() {
            mix(row_fill, palette.foreground, 0.08)
        } else {
            row_fill
        };
        painter.rect_filled(button, control_sm_radius(), fill);
        let square = Rect::from_center_size(button.center(), vec2(ICON_SMALL, ICON_SMALL));
        crate::icons::paint(
            painter,
            crate::icons::MORE,
            square,
            palette.muted_foreground,
            false,
        );
    }
    response.clicked().then(|| button.left_bottom())
}

/// The space between a row's label and its detail.
const DETAIL_GAP: f32 = SPACE_16;

/// The least room a row's detail shows in, cut short; with less, the row
/// shows none.
const MIN_DETAIL: f32 = 48.0;

/// The room a row's detail keeps however long the label is, so a due date
/// stays in sight beside a long title, while the label has [`MIN_LABEL`].
const KEPT_DETAIL: f32 = 72.0;

/// The least room a label keeps beside a detail.
const MIN_LABEL: f32 = 96.0;

/// How wide a row's label and its detail draw in `room`, from the widths
/// they want. The label keeps its width while it leaves the detail
/// [`KEPT_DETAIL`], or all it wants when that's less, and is cut short
/// otherwise. In a row too narrow for both, the detail takes what the label
/// leaves, or none when that's under [`MIN_DETAIL`].
fn label_and_detail(room: f32, label: f32, detail: Option<f32>) -> (f32, Option<f32>) {
    let Some(detail) = detail else {
        return (room, None);
    };
    let left = room - label.min(room) - DETAIL_GAP;
    let kept = detail.min(KEPT_DETAIL);
    if left >= detail {
        (room - detail - DETAIL_GAP, Some(detail))
    } else if left < kept && room - kept - DETAIL_GAP >= MIN_LABEL {
        (room - kept - DETAIL_GAP, Some(kept))
    } else if left >= MIN_DETAIL {
        (label, Some(left))
    } else {
        (room, None)
    }
}

/// A row's background, focus ring and, for a list, its label and detail,
/// unless a name field shows in the item's place.
/// Paint a row's fill and its text. `(selected, sidebar)` says whether
/// it is the selected row, and whether it sits in the sidebar, where rows
/// are the legacy sidebar's small pills: 12 px text, and medium while
/// selected, with a count at the end.
#[allow(clippy::too_many_arguments)]
fn paint_row_with(
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    response: &Response,
    row: &Row,
    (selected, sidebar, elevated, interactive): (bool, bool, bool, bool),
    table: bool,
    palette: &Palette,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let inner = rect.shrink2(vec2(if sidebar { 0.0 } else { 2.0 }, 1.0));
    let menu_room = if row.menu.is_some() && !table && !sidebar {
        crate::theme::SPACE_24 + crate::theme::spacing(ui.ctx()).gap_inline
    } else {
        crate::theme::SPACE_0
    };
    let corner = control_sm_radius();
    let pressed = interactive && response.is_pointer_button_down_on();
    let hovered = interactive && response.hovered();
    let base = if sidebar {
        palette.sidebar_accent
    } else {
        palette.accent
    };
    if !elevated {
        if selected {
            let fill = if pressed {
                mix(base, palette.foreground, 0.06)
            } else if hovered {
                mix(base, palette.foreground, 0.03)
            } else {
                base
            };
            painter.rect_filled(inner, corner, fill);
        } else if pressed {
            painter.rect_filled(inner, corner, mix(base, palette.foreground, 0.05));
        } else if hovered {
            painter.rect_filled(inner, corner, base.gamma_multiply(0.55));
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, inner, corner, palette);
        }
    }
    if sidebar && !table && row.name_field.is_none() {
        let weight = if selected {
            crate::theme::Weight::Medium
        } else {
            crate::theme::Weight::Regular
        };
        // A count is secondary, so it takes the muted color rather than
        // the weight.
        let font = crate::theme::font(ui.ctx(), crate::theme::SIDEBAR_SIZE, weight);
        let count = row.detail.as_deref().map(|detail| {
            painter.layout_no_wrap(
                detail.to_owned(),
                crate::theme::font(
                    ui.ctx(),
                    crate::theme::SIDEBAR_SIZE,
                    crate::theme::Weight::Regular,
                ),
                palette.muted_foreground,
            )
        });
        let count_width = count.as_ref().map_or(0.0, |galley| galley.size().x + 12.0)
            + if row.status.is_some() { 16.0 } else { 0.0 };
        let inset = crate::theme::spacing(ui.ctx()).inset_row;
        let start = if row.leads() { 32.0 } else { inset };
        let label = egui::WidgetText::from(egui::RichText::new(&row.label).font(font)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            inner.width() - start - inset - count_width - menu_room,
            egui::TextStyle::Small,
        );
        let at = Align2::LEFT_CENTER
            .anchor_size(pos2(inner.left() + start, rect.center().y), label.size());
        painter.galley(at.min, label, palette.foreground);
        let mut end = inner.right() - inset - menu_room;
        if let Some(status) = &row.status {
            painter.circle_filled(
                pos2(end - 4.0, rect.center().y),
                4.0,
                crate::theme::plugin_color(ui.ctx(), status.color),
            );
            end -= 16.0;
        }
        if let Some(count) = count {
            let at = Align2::RIGHT_CENTER.anchor_size(pos2(end, rect.center().y), count.size());
            painter.galley(at.min, count, palette.muted_foreground);
        }
        return;
    }
    if table {
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(HAIRLINE, palette.border),
        );
        return;
    }
    if row.name_field.is_some() {
        return;
    }
    let warning = row
        .warning
        .as_deref()
        .map(|warning| text(ui, warning, inner.width() * 0.3, SUPPORTING_SIZE));
    let icon_width = if row.item_icon.is_some() { 16.0 } else { 0.0 };
    let warning_width = warning.as_ref().map_or(0.0, |galley| galley.size().x + 8.0)
        + if row.status.is_some() { 16.0 } else { 0.0 }
        + icon_width;
    let start = if row.leads() { 32.0 } else { 8.0 };
    // The label comes first: the detail takes the room it leaves.
    let room = inner.width() - start - 8.0 - warning_width - menu_room;
    let wants = |words: &str, size: f32| text(ui, words, f32::INFINITY, size).size().x;
    let (label_width, detail_width) = label_and_detail(
        room,
        wants(&row.label, BODY_SIZE),
        row.detail
            .as_deref()
            .map(|detail| wants(detail, SUPPORTING_SIZE)),
    );
    let detail = row
        .detail
        .as_deref()
        .zip(detail_width)
        .map(|(detail, width)| text(ui, detail, width, SUPPORTING_SIZE));
    let label = text(ui, &row.label, label_width, BODY_SIZE);
    let at =
        Align2::LEFT_CENTER.anchor_size(pos2(inner.left() + start, rect.center().y), label.size());
    // A colored checkbox shows or hides something, as a calendar's does,
    // so only an uncolored one marks its item done.
    let done = row.checked == Some(true) && row.color.is_none();
    let color = if done {
        palette.muted_foreground
    } else {
        palette.foreground
    };
    painter.galley(at.min, label, color);
    if done {
        // A checked item's label is struck through, as a done task reads.
        painter.line_segment(
            [
                pos2(at.left(), at.center().y),
                pos2(at.right(), at.center().y),
            ],
            Stroke::new(HAIRLINE, palette.muted_foreground),
        );
    }
    // The status dot ends the row, the warning comes before it, as an
    // overdue date does, and the detail before that.
    let mut end = inner.right() - 8.0 - menu_room;
    if let Some(status) = &row.status {
        painter.circle_filled(
            pos2(end - 4.0, rect.center().y),
            4.0,
            crate::theme::plugin_color(ui.ctx(), status.color),
        );
        end -= 16.0;
    }
    if let Some(warning) = warning {
        let at = Align2::RIGHT_CENTER.anchor_size(pos2(end, rect.center().y), warning.size());
        end = at.left() - 8.0;
        painter.galley(at.min, warning, palette.destructive);
    }
    if let Some(ItemIcon::Repeat) = row.item_icon {
        let tint = if row.warning.is_some() {
            palette.destructive
        } else {
            palette.muted_foreground
        };
        let square = Rect::from_center_size(pos2(end - 6.0, rect.center().y), vec2(12.0, 12.0));
        crate::icons::paint(painter, crate::icons::ARROWS_CLOCKWISE, square, tint, false);
        end -= 16.0;
    }
    if let Some(detail) = detail {
        let at = Align2::RIGHT_CENTER.anchor_size(pos2(end, rect.center().y), detail.size());
        painter.galley(at.min, detail, palette.muted_foreground);
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};

    use super::{
        DETAIL_GAP, KEPT_DETAIL, ROW_HEIGHT, State, label_and_detail, row_label, visible_rows,
    };

    fn band(top: f32, bottom: f32) -> Rect {
        Rect::from_min_max(pos2(0.0, top), pos2(400.0, bottom))
    }

    fn click(state: &mut State, id: &str, index: usize) {
        state.selected = Some((id.to_owned(), index));
        state.asked = Some(1);
    }

    fn selected(state: &State) -> Option<&str> {
        state.selected.as_ref().map(|(id, _)| id.as_str())
    }

    /// The row you clicked shows until the plugin answers. A plugin that
    /// keeps its own row selected then gets it back.
    #[test]
    fn a_clicked_row_shows_until_the_plugin_answers_with_another() {
        let place = |id: &str| ["today", "all"].iter().position(|item| *item == id);
        let mut state = State::default();
        state.follow(Some("today"), false, place);
        assert_eq!(selected(&state), Some("today"));

        click(&mut state, "all", 1);
        assert!(!state.follow(Some("today"), true, place));
        assert_eq!(selected(&state), Some("all"));
        // It says no.
        assert!(state.follow(Some("today"), false, place));
        assert_eq!(selected(&state), Some("today"));

        // It says yes.
        click(&mut state, "all", 1);
        state.follow(Some("all"), true, place);
        assert_eq!(selected(&state), Some("all"));
        assert!(!state.follow(Some("all"), false, place));

        // A plugin that shows no selection leaves it to the list.
        let mut state = State::default();
        state.follow(None, false, place);
        click(&mut state, "all", 1);
        state.follow(None, false, place);
        assert_eq!(selected(&state), Some("all"));
    }

    #[test]
    fn a_rows_label_keeps_its_width_and_its_detail_keeps_some_room() {
        // Both fit, the label taking the room the detail leaves.
        assert_eq!(
            label_and_detail(300.0, 100.0, Some(80.0)),
            (300.0 - 80.0 - DETAIL_GAP, Some(80.0))
        );
        // The detail is cut short to what the label leaves.
        assert_eq!(
            label_and_detail(300.0, 180.0, Some(150.0)),
            (180.0, Some(300.0 - 180.0 - DETAIL_GAP))
        );
        // A long label is cut short to leave the detail its room.
        assert_eq!(
            label_and_detail(300.0, 260.0, Some(150.0)),
            (300.0 - KEPT_DETAIL - DETAIL_GAP, Some(KEPT_DETAIL))
        );
        // A short detail shows whole beside a label longer than the row.
        assert_eq!(
            label_and_detail(300.0, 500.0, Some(20.0)),
            (300.0 - 20.0 - DETAIL_GAP, Some(20.0))
        );
        // A row too narrow for both shows the label alone.
        assert_eq!(label_and_detail(150.0, 140.0, Some(150.0)), (150.0, None));
        assert_eq!(label_and_detail(300.0, 120.0, None), (300.0, None));
    }

    #[test]
    fn the_visible_rows_are_those_that_meet_the_clip_rect() {
        let area = band(100.0, 100.0 + 50.0 * ROW_HEIGHT);
        assert_eq!(visible_rows(band(0.0, 200.0), area, 50), 0..4);
        assert_eq!(
            visible_rows(band(100.0 + 10.0 * ROW_HEIGHT, 2000.0), area, 50),
            10..50
        );
        // A clip below the list holds none of its rows.
        assert_eq!(visible_rows(band(5000.0, 6000.0), area, 50), 50..50);
    }

    #[test]
    fn an_upside_down_clip_rect_holds_no_rows() {
        let area = band(0.0, 50.0 * ROW_HEIGHT);
        let upside_down = Rect::from_min_max(pos2(0.0, 600.0), pos2(400.0, 100.0));
        assert!(visible_rows(upside_down, area, 50).is_empty());
        assert!(visible_rows(Rect::NOTHING, area, 50).is_empty());
    }

    #[test]
    fn a_table_row_is_named_by_its_first_cell_with_text() {
        let cells = |cells: &[&str]| {
            cells
                .iter()
                .map(|cell| (*cell).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(row_label(&cells(&["Basil", "Herb spiral"])), "Basil");
        assert_eq!(row_label(&cells(&["", " ", "Pots"])), "Pots");
    }
}
