//! A plugin's view as a tree, checked before anything draws it.
//!
//! A plugin returns a flat list of nodes whose `children` hold indices into
//! the list, with the root first. [`View::from_nodes`] turns that list into
//! a tree, or says which rule it breaks: an index out of range, a node
//! reached twice or from itself, a node where its kind can't go, a repeated
//! node ID, an unlabeled control, a table row whose cells don't match the
//! columns or hold no text, an empty menu, an input value of the wrong
//! form, a picker's options that break a rule, a virtual list too long to
//! draw, a board without columns, a
//! calendar date or an entry's start or end of the wrong form, a list that
//! selects an item it doesn't hold, a card with a checkbox, a warning or a
//! color, a form that requires anything but a text input inside it, a
//! composer that isn't a conversation's last node or holds anything but
//! choices and buttons, a popover in another popover or pointing at
//! anything but an item, a card, an entry or a button of the view, a
//! column too narrow or too wide, an untitled section or link row, a
//! host part for no Orb, or a view too large or deep to draw.
//! [`check_rows`] does the same for the rows of a virtual list.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use crate::{
    ActivityState, Avatar, ButtonIcon, CalendarEntry, CalendarMode, ChipIcon, Choice, Color,
    Column, EditableStyle, HeadingLevel, HostKind, Icon, Item, ItemIcon, ItemStatus, MessageAuthor,
    Node, NodeKind, PickerOption, PickerSection, Picture, Value, VirtualRow,
};

/// The most nodes a view may hold.
pub const MAX_NODES: usize = 10_000;

/// The deepest a view's panels may nest.
pub const MAX_DEPTH: usize = 64;

/// The most rows a virtual list may hold. Noura places rows in `f32`
/// points, 28 apart, which stay within a point of where they belong up to
/// here.
pub const MAX_ROWS: u32 = 1_000_000;

/// Presentation hints for a date-picker or picker chip.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChipStyle {
    pub icon: Option<ChipIcon>,
    pub detail: Option<String>,
    pub marks: Vec<ChipIcon>,
}

/// Extra sideband presentation hints a plugin attaches during `render`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewControls {
    /// Subtle icons beside list items' due dates or details, by item node ID.
    pub item_icons: HashMap<String, ItemIcon>,
    /// Chip icons, extra detail text, and trailing marks, by node ID.
    pub chips: HashMap<String, ChipStyle>,
    /// Panels embedded inside a date-picker or picker's popover (`trigger -> panel`).
    pub attached_popovers: HashMap<String, String>,
    /// Panels whose checkbox children draw as a horizontal pill strip.
    pub pill_strips: HashSet<String>,
}

/// A checked view: its root and everything under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    root: ViewNode,
    graph: Option<Arc<Picture>>,
    redraw_after: Option<Duration>,
    controls: ViewControls,
}

/// What a plugin drew: a view's nodes, the icons it gave the buttons
/// among them, by node ID, and how long until it asked to draw again.
#[derive(Debug, Clone, Default)]
pub struct Drawn {
    pub nodes: Vec<Node>,
    pub icons: HashMap<String, ButtonIcon>,
    /// Extra control presentation hints collected during `render`.
    pub controls: ViewControls,
    /// The graph it drew, and the ID of the panel it's in.
    pub graph: Option<(String, Arc<Picture>)>,
    pub redraw_after: Option<Duration>,
    /// The calendar entries you can move, by node ID.
    pub changeable: HashSet<String>,
}

/// One node of a checked view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewNode {
    /// Unique within the view. Events name the node by it.
    pub id: String,
    pub kind: ViewKind,
    /// The icon the plugin gave a button, or none when it said nothing
    /// about it.
    pub icon: Option<ButtonIcon>,
    /// The nodes a panel or a form lays out, a list's items, a table's
    /// rows, a board's columns, a column's cards, a calendar's entries or
    /// a menu's items. An
    /// item, a row, a card or a button holds its menu here, if it has one.
    pub children: Vec<ViewNode>,
}

/// What a node draws. Every label holds more than spaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewKind {
    /// Its children, top to bottom, named for screen readers by `label`.
    Panel {
        label: Option<String>,
    },
    /// A line of plain text.
    Text(String),
    /// Markdown. Images show as their description and never load.
    Markdown(String),
    /// A button, or a menu button when it holds a menu.
    Button {
        label: String,
    },
    /// A list whose children are its items. With `reorder`, you can drag
    /// them to new positions. `selected` names the item the plugin shows
    /// selected, one of its children. With `opens_on_click`, one click
    /// opens an item, as a link does.
    List {
        label: String,
        reorder: bool,
        selected: Option<String>,
        opens_on_click: bool,
    },
    /// An item of a list, which may hold a menu, or a name field that
    /// shows in its place, with a checkbox when `checked` is set, a
    /// warning after its label when `warning` is, its checkbox, or a dot
    /// before its label, in `color` when that is, an avatar before its
    /// label when `avatar` is, and a status dot at its end when `status`
    /// is.
    Item {
        label: String,
        detail: Option<String>,
        checked: Option<bool>,
        warning: Option<String>,
        color: Option<Color>,
        avatar: Option<Avatar>,
        status: Option<ItemStatus>,
    },
    /// A list of `rows` rows that come from the plugin as they scroll into
    /// view.
    VirtualList {
        label: String,
        rows: u32,
    },
    /// A table with at least one column, whose children are its rows.
    Table {
        label: String,
        columns: Vec<Column>,
    },
    /// A table row with one cell per column, which may hold a menu.
    Row {
        cells: Vec<String>,
    },
    /// Its children, top to bottom, then a submit button labeled `submit`,
    /// which waits until each text input `required` names, all inside
    /// the form, holds more than spaces.
    Form {
        label: String,
        submit: String,
        required: Vec<String>,
    },
    /// An input. A date holds `YYYY-MM-DD` and a date and time RFC 3339
    /// with an offset; a choice input's value names one of its `choices`.
    Input {
        label: String,
        value: Value,
        choices: Vec<Choice>,
    },
    /// A field that names something, starting from `value`.
    NameField {
        label: String,
        value: String,
    },
    /// A menu of an item, a row or a button, holding at least one item.
    Menu {
        label: String,
    },
    MenuItem {
        label: String,
        enabled: bool,
    },
    /// A line between menu items.
    Separator,
    /// A board whose children are its columns, at least one.
    Board {
        label: String,
    },
    /// A board's column, headed by `label`, whose children are its cards.
    BoardColumn {
        label: String,
    },
    /// A card in a board column, which may hold a menu.
    Card {
        label: String,
        detail: Option<String>,
    },
    /// A calendar grid of the period around `date`, a `YYYY-MM-DD` date,
    /// whose children are its entries.
    Calendar {
        label: String,
        mode: CalendarMode,
        date: String,
    },
    /// An entry of a calendar grid. Its start is a `YYYY-MM-DD` date or an
    /// RFC 3339 date and time with an offset, and its end has the same
    /// form. It draws in `color`, or the theme's own color without one.
    Entry {
        title: String,
        start: String,
        end: Option<String>,
        color: Option<Color>,
        /// You can move it, and move its end.
        changeable: bool,
    },
    /// A page's or a section's title, whose children are its buttons and
    /// choice inputs.
    Heading {
        text: String,
        level: HeadingLevel,
        detail: Option<String>,
        icon: Option<Icon>,
    },
    /// What an empty page or section shows, whose children are its
    /// buttons.
    Empty {
        title: String,
        detail: Option<String>,
        icon: Option<Icon>,
    },
    /// Two panes side by side, the first `first_width` points wide,
    /// whose children are the two panels.
    Split {
        first_width: u32,
    },
    /// A pane at the right edge of the page, `width` points wide, whose
    /// children it lays out like a panel's. Only the root holds one, as
    /// its last child.
    SidePanel {
        label: String,
        width: u32,
    },
    /// A large avatar, centered.
    Avatar(Avatar),
    /// A pill button with an avatar, shown pressed while `open`.
    Pill {
        label: String,
        avatar: Option<Avatar>,
        open: bool,
    },
    /// Text edited in place, drawn the way `style` says, which takes the
    /// keyboard when drawn with `focus` after being drawn without.
    Editable {
        label: String,
        value: String,
        style: EditableStyle,
        focus: bool,
        /// An icon before a line's text, such as a person before a name.
        icon: Option<Icon>,
    },
    /// A button that shows `value`, a `YYYY-MM-DD` date, or `label`, and
    /// opens a date picker.
    DatePicker {
        label: String,
        value: Option<String>,
    },
    /// A button that shows the chosen option, one of `options`, and opens
    /// a menu of them.
    Picker {
        label: String,
        options: Vec<PickerOption>,
        chosen: Option<String>,
    },
    /// A button that shows the chosen option and opens a popup with a
    /// search field over `sections` of options, each under its heading.
    /// `search` shows in the field while it's empty. The same option may
    /// show in more than one section.
    GroupedPicker {
        label: String,
        search: String,
        sections: Vec<PickerSection>,
        chosen: Option<String>,
    },
    /// A conversation, named for screen readers by `label`, whose children
    /// it lays out like a panel's, the last of them maybe a composer.
    Conversation {
        label: String,
    },
    /// A message from `author`, named for screen readers by `label`, with
    /// a quiet `detail` and a `warning` under it.
    Message {
        author: MessageAuthor,
        label: String,
        text: String,
        detail: Option<String>,
        warning: Option<String>,
    },
    /// A step along the way, in `state`, whose children show while it's
    /// open.
    Activity {
        title: String,
        state: ActivityState,
    },
    /// A box to write a message in, starting from `value`, with a send
    /// button labeled `send`, or a stop button labeled `stop` while that's
    /// set. Its children are its choice inputs and buttons.
    Composer {
        label: String,
        value: String,
        send: String,
        stop: Option<String>,
    },
    /// A box floating beside the node with the ID `anchor`, named for
    /// screen readers by `label`, whose children it lays out like a
    /// panel's.
    Popover {
        label: String,
        anchor: String,
    },
    /// Its children, laid out like a panel's, in a column at most `width`
    /// points wide in the middle of the page.
    Column {
        width: u32,
    },
    /// A part of a page under `title`, with `count` after it, whose
    /// children it lays out like a panel's. With `open` set, its title
    /// opens and closes it, and its children show only while open.
    Section {
        title: String,
        count: Option<u32>,
        open: Option<bool>,
    },
    /// A row that opens something, as a link does: `title` with
    /// `subtitle` under it, a mark for `state` before it, and `chip` and
    /// `detail` at its end.
    LinkRow {
        title: String,
        subtitle: Option<String>,
        state: Option<ActivityState>,
        chip: Option<String>,
        detail: Option<String>,
    },
    /// A part Noura draws and answers itself, such as Waiting for you. The
    /// plugin hears nothing of what you do in it.
    Host(HostKind),
}

/// The narrowest and widest a split's first pane may be, in points.
pub const SPLIT_WIDTHS: std::ops::RangeInclusive<u32> = 160..=640;

/// The narrowest and widest a column may be, in points.
pub const COLUMN_WIDTHS: std::ops::RangeInclusive<u32> = 320..=960;

/// The narrowest and widest a side panel may be, in points.
pub const SIDE_PANEL_WIDTHS: std::ops::RangeInclusive<u32> = 240..=480;

/// The most options a grouped picker holds, across its sections.
pub const MAX_PICKER_OPTIONS: usize = 10_000;

/// The most characters an avatar's text holds: an emoji or a few letters.
pub const MAX_AVATAR_CHARS: usize = 16;

/// Why a node list or a virtual list's rows can't be drawn. The message
/// names the rule and the node, for the error shown in place of the view.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ViewError {
    #[error("The plugin returned no nodes.")]
    Empty,
    #[error("The graph in {node} can't show: it goes in an empty panel, the last in its page.")]
    GraphPlace { node: String },
    #[error("The plugin returned {count} nodes; a view holds at most {MAX_NODES}.")]
    TooManyNodes { count: usize },
    #[error("Node {node} lists child {child}, but the view has {count} nodes.")]
    OutOfRange {
        node: String,
        child: u32,
        count: usize,
    },
    #[error("The view reaches node {node} twice, through a cycle or a shared node.")]
    Cycle { node: String },
    #[error("The {kind} {node} holds no other nodes.")]
    ChildrenOfLeaf { kind: &'static str, node: String },
    #[error("Two nodes have the ID {id}. Each node needs its own ID.")]
    DuplicateId { id: String },
    #[error("The {kind} {node} has no label.")]
    Unlabeled { kind: &'static str, node: String },
    #[error("The view nests deeper than {MAX_DEPTH} panels.")]
    TooDeep,
    /// A node sits where its kind can't go, or holds a node that can't go
    /// in it. The message says which.
    #[error("{0}")]
    Misplaced(String),
    #[error("The row {node} has {cells} cells, but its table has {columns} columns.")]
    RowCells {
        node: String,
        cells: usize,
        columns: usize,
    },
    #[error("The table {node} has no columns.")]
    NoColumns { node: String },
    #[error("The menu {node} has no items.")]
    EmptyMenu { node: String },
    #[error("The board {node} has no columns.")]
    NoBoardColumns { node: String },
    /// An input's value, options or a table's columns break a rule. The
    /// message says which.
    #[error("{0}")]
    Invalid(String),
    #[error("The plugin returned {returned} rows when Noura asked for {asked}.")]
    TooManyRows { returned: usize, asked: u32 },
    #[error("A row has no ID.")]
    RowWithoutId,
    #[error("The virtual list {node} holds {rows} rows; a virtual list holds at most {MAX_ROWS}.")]
    TooLong { node: String, rows: u32 },
    #[error("Two rows have the ID {id}. Each row needs its own ID.")]
    DuplicateRowId { id: String },
}

impl View {
    /// Check a plugin's node list and build the tree it describes. Nodes
    /// that the root doesn't reach are left out.
    pub fn from_nodes(nodes: Vec<Node>) -> Result<Self, ViewError> {
        if nodes.is_empty() {
            return Err(ViewError::Empty);
        }
        if nodes.len() > MAX_NODES {
            return Err(ViewError::TooManyNodes { count: nodes.len() });
        }
        let mut ids = HashSet::with_capacity(nodes.len());
        for node in &nodes {
            if !ids.insert(node.id.as_str()) {
                return Err(ViewError::DuplicateId {
                    id: node.id.clone(),
                });
            }
            for &child in &node.children {
                if child as usize >= nodes.len() {
                    return Err(ViewError::OutOfRange {
                        node: node.id.clone(),
                        child,
                        count: nodes.len(),
                    });
                }
            }
        }
        for node in &nodes {
            check_node(node)?;
            check_children(node, &nodes)?;
            check_anchor(node, &nodes)?;
        }
        check_place(&nodes[0], None)?;
        check_side_panels(&nodes)?;
        check_grouped_pickers(&nodes)?;
        let mut seen = vec![false; nodes.len()];
        let root = build(&nodes, 0, &mut seen, 0, false)?;
        Ok(Self {
            root,
            graph: None,
            redraw_after: None,
            controls: ViewControls::default(),
        })
    }

    /// Check what a plugin drew, as [`Self::from_nodes`] does, give its
    /// buttons their icons and put its graph in its panel.
    pub fn from_drawn(drawn: Drawn) -> Result<Self, ViewError> {
        fn give(
            node: &mut ViewNode,
            icons: &HashMap<String, ButtonIcon>,
            entries: &HashSet<String>,
        ) {
            match &mut node.kind {
                ViewKind::Button { .. } => node.icon = icons.get(&node.id).copied(),
                ViewKind::Entry { changeable, .. } => *changeable = entries.contains(&node.id),
                _ => {}
            }
            for child in &mut node.children {
                give(child, icons, entries);
            }
        }
        let mut view = Self::from_nodes(drawn.nodes)?;
        if !drawn.icons.is_empty() || !drawn.changeable.is_empty() {
            give(&mut view.root, &drawn.icons, &drawn.changeable);
        }
        if let Some((node, graph)) = drawn.graph {
            let fits = view.root.children.last().is_some_and(|last| {
                last.id == node
                    && last.children.is_empty()
                    && matches!(last.kind, ViewKind::Panel { .. })
            });
            if !fits {
                return Err(ViewError::GraphPlace { node });
            }
            view.graph = Some(graph);
        }
        view.redraw_after = drawn.redraw_after;
        view.controls = drawn.controls;
        Ok(view)
    }

    /// A view of `root` with only `children`, which are some of its own.
    pub fn from_parts(root: &ViewNode, children: &[ViewNode]) -> Self {
        Self {
            root: ViewNode {
                id: root.id.clone(),
                kind: root.kind.clone(),
                icon: root.icon,
                children: children.to_vec(),
            },
            graph: None,
            redraw_after: None,
            controls: ViewControls::default(),
        }
    }

    /// Subtle icon beside a list item's detail or due date.
    pub fn item_icon(&self, node: &str) -> Option<ItemIcon> {
        self.controls.item_icons.get(node).copied()
    }

    /// Presentation hints for a date-picker or picker chip.
    pub fn chip(&self, node: &str) -> Option<&ChipStyle> {
        self.controls.chips.get(node)
    }

    /// The panel embedded inside `trigger`'s popover, if any.
    pub fn attached_popover(&self, trigger: &str) -> Option<&str> {
        self.controls
            .attached_popovers
            .get(trigger)
            .map(String::as_str)
    }

    /// Whether `panel` is embedded in a trigger's popover and therefore
    /// skipped during inline pane layout.
    pub fn is_attached_panel(&self, panel: &str) -> bool {
        self.controls
            .attached_popovers
            .values()
            .any(|attached| attached == panel)
    }

    /// Whether `panel`'s checkboxes draw as a horizontal circular pill strip.
    pub fn is_pill_strip(&self, panel: &str) -> bool {
        self.controls.pill_strips.contains(panel)
    }

    /// Find a node anywhere in the view by ID.
    pub fn find(&self, id: &str) -> Option<&ViewNode> {
        fn walk<'a>(node: &'a ViewNode, id: &str) -> Option<&'a ViewNode> {
            if node.id == id {
                return Some(node);
            }
            for child in &node.children {
                if let Some(found) = walk(child, id) {
                    return Some(found);
                }
            }
            None
        }
        walk(&self.root, id)
    }

    /// The graph the view ends with, which its last panel makes room for.
    pub fn graph(&self) -> Option<&Arc<Picture>> {
        self.graph.as_ref()
    }

    /// How long after it was drawn the plugin asked to draw it again, which
    /// counts for a page.
    pub fn redraw_after(&self) -> Option<Duration> {
        self.redraw_after
    }

    pub fn root(&self) -> &ViewNode {
        &self.root
    }
}

/// Check the rows a plugin returned when Noura asked for `asked` rows of a
/// virtual list.
pub fn check_rows(rows: Vec<VirtualRow>, asked: u32) -> Result<Vec<VirtualRow>, ViewError> {
    if rows.len() > asked as usize {
        return Err(ViewError::TooManyRows {
            returned: rows.len(),
            asked,
        });
    }
    let mut ids = HashSet::with_capacity(rows.len());
    for row in &rows {
        if blank(&row.id) {
            return Err(ViewError::RowWithoutId);
        }
        if blank(&row.item.label) {
            return Err(ViewError::Unlabeled {
                kind: "row",
                node: row.id.clone(),
            });
        }
        if !ids.insert(row.id.as_str()) {
            return Err(ViewError::DuplicateRowId { id: row.id.clone() });
        }
    }
    Ok(rows)
}

fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// The kind's name, as messages say it.
fn kind_name(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Panel(_) => "panel",
        NodeKind::Text(_) => "text",
        NodeKind::Markdown(_) => "Markdown",
        NodeKind::Button(_) => "button",
        NodeKind::List(_) => "list",
        NodeKind::Item(_) => "item",
        NodeKind::VirtualList(_) => "virtual list",
        NodeKind::Table(_) => "table",
        NodeKind::Row(_) => "row",
        NodeKind::Form(_) => "form",
        NodeKind::Input(_) => "input",
        NodeKind::NameField(_) => "name field",
        NodeKind::Menu(_) => "menu",
        NodeKind::MenuItem(_) => "menu item",
        NodeKind::Separator => "separator",
        NodeKind::Board(_) => "board",
        NodeKind::BoardColumn(_) => "board column",
        NodeKind::Card(_) => "card",
        NodeKind::Calendar(_) => "calendar",
        NodeKind::Entry(_) => "entry",
        NodeKind::Heading(_) => "heading",
        NodeKind::Empty(_) => "empty state",
        NodeKind::Split(_) => "split",
        NodeKind::SidePanel(_) => "side panel",
        NodeKind::Avatar(_) => "avatar",
        NodeKind::Pill(_) => "pill",
        NodeKind::Editable(_) => "editable text",
        NodeKind::DatePicker(_) => "date picker",
        NodeKind::Picker(_) => "picker",
        NodeKind::GroupedPicker(_) => "grouped picker",
        NodeKind::Conversation(_) => "conversation",
        NodeKind::Message(_) => "message",
        NodeKind::Activity(_) => "activity",
        NodeKind::Composer(_) => "composer",
        NodeKind::Popover(_) => "popover",
        NodeKind::Column(_) => "column",
        NodeKind::Section(_) => "section",
        NodeKind::LinkRow(_) => "link row",
        NodeKind::Host(_) => "host part",
    }
}

/// The rules a node keeps on its own: labels, a row's text, a virtual
/// list's length, a table's columns, an input's value and options, a
/// calendar's date, and an entry's title, start and end.
fn check_node(node: &Node) -> Result<(), ViewError> {
    let unlabeled = || ViewError::Unlabeled {
        kind: kind_name(&node.kind),
        node: node.id.clone(),
    };
    let invalid = |message: String| Err(ViewError::Invalid(message));
    let id = &node.id;
    match &node.kind {
        NodeKind::Panel(_) | NodeKind::Text(_) | NodeKind::Markdown(_) | NodeKind::Separator => {
            Ok(())
        }
        // Screen readers name a row by its first cell with text.
        NodeKind::Row(cells) if cells.iter().all(|cell| blank(cell)) => {
            invalid(format!("The row {id} has no cell with text."))
        }
        NodeKind::Row(_) => Ok(()),
        NodeKind::Heading(heading) if blank(&heading.text) => Err(unlabeled()),
        NodeKind::Empty(empty) if blank(&empty.title) => Err(unlabeled()),
        NodeKind::Heading(_) | NodeKind::Empty(_) => Ok(()),
        NodeKind::Split(width) if !SPLIT_WIDTHS.contains(width) => invalid(format!(
            "The split {id}'s first pane is {width} points wide; it must be {} to {}.",
            SPLIT_WIDTHS.start(),
            SPLIT_WIDTHS.end()
        )),
        NodeKind::Split(_) => Ok(()),
        NodeKind::SidePanel(panel) if blank(&panel.label) => Err(unlabeled()),
        NodeKind::SidePanel(panel) if !SIDE_PANEL_WIDTHS.contains(&panel.width) => {
            invalid(format!(
                "The side panel {id} is {} points wide; it must be {} to {}.",
                panel.width,
                SIDE_PANEL_WIDTHS.start(),
                SIDE_PANEL_WIDTHS.end()
            ))
        }
        NodeKind::SidePanel(_) => Ok(()),
        NodeKind::Column(width) if !COLUMN_WIDTHS.contains(width) => invalid(format!(
            "The column {id} is {width} points wide; it must be {} to {}.",
            COLUMN_WIDTHS.start(),
            COLUMN_WIDTHS.end()
        )),
        NodeKind::Column(_) => Ok(()),
        NodeKind::Section(section) if blank(&section.title) => Err(unlabeled()),
        NodeKind::Section(_) => Ok(()),
        NodeKind::LinkRow(row) if blank(&row.title) => Err(unlabeled()),
        NodeKind::LinkRow(_) => Ok(()),
        NodeKind::Host(HostKind::OrbCapabilities(orb)) if blank(orb) => {
            invalid(format!("The host part {id} names no Orb."))
        }
        NodeKind::Host(HostKind::BrowserPane(run) | HostKind::RunLocation(run))
            if !workspace_format::valid_object_id(run, workspace_format::orb::ORB_RUN_TYPE) =>
        {
            invalid(format!("The host part {id} names no run."))
        }
        NodeKind::Host(_) => Ok(()),
        NodeKind::Avatar(avatar) => check_avatar(id, avatar),
        NodeKind::Pill(pill) if blank(&pill.label) => Err(unlabeled()),
        NodeKind::Pill(pill) => pill
            .avatar
            .as_ref()
            .map_or(Ok(()), |avatar| check_avatar(id, avatar)),
        NodeKind::Editable(editable) if blank(&editable.label) => Err(unlabeled()),
        NodeKind::Editable(_) => Ok(()),
        NodeKind::DatePicker(picker) if blank(&picker.label) => Err(unlabeled()),
        NodeKind::DatePicker(picker) => match &picker.value {
            Some(date) if !workspace_format::is_civil_date(date) => invalid(format!(
                "The date picker {id} holds {date}, which isn't a date in the form YYYY-MM-DD."
            )),
            _ => Ok(()),
        },
        NodeKind::Picker(picker) if blank(&picker.label) => Err(unlabeled()),
        NodeKind::Picker(picker) => check_picker(id, &picker.options, picker.chosen.as_deref()),
        NodeKind::GroupedPicker(picker) if blank(&picker.label) => Err(unlabeled()),
        NodeKind::GroupedPicker(picker) if blank(&picker.search) => invalid(format!(
            "The grouped picker {id} has no search placeholder."
        )),
        NodeKind::GroupedPicker(picker) => {
            check_sections(id, &picker.sections, picker.chosen.as_deref())
        }
        NodeKind::Conversation(label) if blank(label) => Err(unlabeled()),
        NodeKind::Popover(popover) if blank(&popover.label) => Err(unlabeled()),
        NodeKind::Message(message) if blank(&message.label) => Err(unlabeled()),
        NodeKind::Activity(activity) if blank(&activity.title) => Err(unlabeled()),
        NodeKind::Composer(composer) if blank(&composer.label) => Err(unlabeled()),
        NodeKind::Composer(composer) if blank(&composer.send) => {
            invalid(format!("The composer {id} has no send label."))
        }
        NodeKind::Composer(composer) if composer.stop.as_deref().is_some_and(blank) => invalid(
            format!("The composer {id} has a stop button without a label."),
        ),
        NodeKind::Conversation(_)
        | NodeKind::Message(_)
        | NodeKind::Activity(_)
        | NodeKind::Composer(_)
        | NodeKind::Popover(_) => Ok(()),
        NodeKind::Button(label)
        | NodeKind::Menu(label)
        | NodeKind::Board(label)
        | NodeKind::BoardColumn(label) => {
            if blank(label) {
                Err(unlabeled())
            } else {
                Ok(())
            }
        }
        NodeKind::List(list) if blank(&list.label) => Err(unlabeled()),
        NodeKind::Item(item) | NodeKind::Card(item) if blank(&item.label) => Err(unlabeled()),
        NodeKind::Card(card)
            if card.checked.is_some()
                || card.warning.is_some()
                || card.color.is_some()
                || card.avatar.is_some()
                || card.status.is_some() =>
        {
            invalid(format!(
                "The card {id} holds a checkbox, a warning, a color, an avatar or a status, \
                 which only list items show."
            ))
        }
        NodeKind::Item(item)
            if item
                .status
                .as_ref()
                .is_some_and(|status| blank(&status.label)) =>
        {
            invalid(format!("The item {id} has a status without a label."))
        }
        NodeKind::Item(Item {
            avatar: Some(avatar),
            ..
        }) => check_avatar(id, avatar),
        NodeKind::NameField(field) if blank(&field.label) => Err(unlabeled()),
        NodeKind::NameField(_) => Ok(()),
        NodeKind::VirtualList(list) if blank(&list.label) => Err(unlabeled()),
        NodeKind::VirtualList(list) if list.rows > MAX_ROWS => Err(ViewError::TooLong {
            node: id.clone(),
            rows: list.rows,
        }),
        NodeKind::MenuItem(item) if blank(&item.label) => Err(unlabeled()),
        NodeKind::List(_)
        | NodeKind::Item(_)
        | NodeKind::Card(_)
        | NodeKind::VirtualList(_)
        | NodeKind::MenuItem(_) => Ok(()),
        NodeKind::Form(form) if blank(&form.label) => Err(unlabeled()),
        NodeKind::Form(form) if blank(&form.submit) => {
            invalid(format!("The form {id} has no submit label."))
        }
        NodeKind::Form(_) => Ok(()),
        NodeKind::Table(table) => {
            if blank(&table.label) {
                return Err(unlabeled());
            }
            if table.columns.is_empty() {
                return Err(ViewError::NoColumns { node: id.clone() });
            }
            let mut columns = HashSet::new();
            for column in &table.columns {
                if blank(&column.id) {
                    return invalid(format!("The table {id} has a column without an ID."));
                }
                if blank(&column.title) {
                    return invalid(format!(
                        "The column {} of the table {id} has no title.",
                        column.id
                    ));
                }
                if !columns.insert(column.id.as_str()) {
                    return invalid(format!(
                        "The table {id} has two columns with the ID {}.",
                        column.id
                    ));
                }
            }
            Ok(())
        }
        NodeKind::Input(input) => {
            if blank(&input.label) {
                return Err(unlabeled());
            }
            check_value(id, &input.value, &input.choices)
        }
        NodeKind::Calendar(calendar) if blank(&calendar.label) => Err(unlabeled()),
        NodeKind::Calendar(calendar) if !workspace_format::is_civil_date(&calendar.date) => {
            invalid(format!(
                "The calendar {id} shows {}, which isn't a date in the form YYYY-MM-DD.",
                calendar.date
            ))
        }
        NodeKind::Calendar(_) => Ok(()),
        NodeKind::Entry(entry) => check_entry(id, entry),
    }
}

/// An avatar's text, when it has one, is an emoji or a few letters.
fn check_avatar(id: &str, avatar: &Avatar) -> Result<(), ViewError> {
    match &avatar.text {
        Some(text)
            if blank(text)
                || text.chars().count() > MAX_AVATAR_CHARS
                || text.chars().any(char::is_control) =>
        {
            Err(ViewError::Invalid(format!(
                "The avatar of {id} holds more than an emoji or a few letters."
            )))
        }
        _ => Ok(()),
    }
}

/// A picker has options, each with an ID of its own and a label, and
/// chooses one of them or none.
fn check_picker(id: &str, options: &[PickerOption], chosen: Option<&str>) -> Result<(), ViewError> {
    let invalid = |message: String| Err(ViewError::Invalid(message));
    if options.is_empty() {
        return invalid(format!("The picker {id} has no options."));
    }
    let mut ids = HashSet::new();
    for option in options {
        if blank(&option.id) {
            return invalid(format!("The picker {id} has an option without an ID."));
        }
        if blank(&option.label) {
            return invalid(format!(
                "The option {} of the picker {id} has no label.",
                option.id
            ));
        }
        if !ids.insert(option.id.as_str()) {
            return invalid(format!(
                "The picker {id} has two options with the ID {}.",
                option.id
            ));
        }
    }
    match chosen {
        Some(chosen) if !ids.contains(chosen) => invalid(format!(
            "The picker {id} chooses {chosen}, which isn't one of its options."
        )),
        _ => Ok(()),
    }
}

/// A grouped picker has sections, each with a heading and options, and at
/// most [`MAX_PICKER_OPTIONS`] options in all. Each option has an ID of
/// its own within its section and a label, and the picker chooses one of
/// them or none.
fn check_sections(
    id: &str,
    sections: &[PickerSection],
    chosen: Option<&str>,
) -> Result<(), ViewError> {
    let invalid = |message: String| Err(ViewError::Invalid(message));
    if sections.is_empty() {
        return invalid(format!("The grouped picker {id} has no sections."));
    }
    let count: usize = sections.iter().map(|section| section.options.len()).sum();
    if count > MAX_PICKER_OPTIONS {
        return invalid(format!(
            "The grouped picker {id} holds {count} options; a grouped picker holds at most \
             {MAX_PICKER_OPTIONS}."
        ));
    }
    let mut all = HashSet::new();
    for section in sections {
        if blank(&section.heading) {
            return invalid(format!(
                "The grouped picker {id} has a section without a heading."
            ));
        }
        if section.options.is_empty() {
            return invalid(format!(
                "The section {} of the grouped picker {id} has no options.",
                section.heading
            ));
        }
        let mut ids = HashSet::new();
        for option in &section.options {
            if blank(&option.id) {
                return invalid(format!(
                    "The grouped picker {id} has an option without an ID."
                ));
            }
            if blank(&option.label) {
                return invalid(format!(
                    "The option {} of the grouped picker {id} has no label.",
                    option.id
                ));
            }
            if !ids.insert(option.id.as_str()) {
                return invalid(format!(
                    "The section {} of the grouped picker {id} has two options with the ID {}.",
                    section.heading, option.id
                ));
            }
            all.insert(option.id.as_str());
        }
    }
    match chosen {
        Some(chosen) if !all.contains(chosen) => invalid(format!(
            "The grouped picker {id} chooses {chosen}, which isn't one of its options."
        )),
        _ => Ok(()),
    }
}

/// An entry has a title, a start that is a date or a date and time, and an
/// end of the same form.
fn check_entry(id: &str, entry: &CalendarEntry) -> Result<(), ViewError> {
    let invalid = |message: String| Err(ViewError::Invalid(message));
    if blank(&entry.title) {
        return invalid(format!("The entry {id} has no title."));
    }
    let all_day = workspace_format::is_civil_date(&entry.start);
    if !all_day && !workspace_format::is_instant(&entry.start) {
        return invalid(format!(
            "The entry {id} starts at {}, which is neither a date in the form YYYY-MM-DD nor \
             an RFC 3339 date and time with an offset.",
            entry.start
        ));
    }
    match &entry.end {
        Some(end)
            if !(all_day && workspace_format::is_civil_date(end)
                || !all_day && workspace_format::is_instant(end)) =>
        {
            invalid(format!(
                "The entry {id} ends at {end}, which doesn't have the form of its start."
            ))
        }
        _ => Ok(()),
    }
}

/// An input's value has the form its kind needs, and only a choice input
/// has options, one of which its value names.
fn check_value(id: &str, value: &Value, choices: &[Choice]) -> Result<(), ViewError> {
    let invalid = |message: String| Err(ViewError::Invalid(message));
    if !matches!(value, Value::Choice(_)) && !choices.is_empty() {
        return invalid(format!(
            "Only a choice input has options, and the input {id} isn't one."
        ));
    }
    match value {
        Value::Date(Some(date)) if !workspace_format::is_civil_date(date) => invalid(format!(
            "The input {id} holds {date}, which isn't a date in the form YYYY-MM-DD."
        )),
        Value::DateTime(Some(at)) if !workspace_format::is_instant(at) => invalid(format!(
            "The input {id} holds {at}, which isn't an RFC 3339 date and time with an offset."
        )),
        Value::Choice(chosen) => {
            if choices.is_empty() {
                return invalid(format!("The choice input {id} has no options."));
            }
            let mut ids = HashSet::new();
            for choice in choices {
                if blank(&choice.id) {
                    return invalid(format!("The input {id} has an option without an ID."));
                }
                if blank(&choice.label) {
                    return invalid(format!(
                        "The option {} of the input {id} has no label.",
                        choice.id
                    ));
                }
                if !ids.insert(choice.id.as_str()) {
                    return invalid(format!(
                        "The input {id} has two options with the ID {}.",
                        choice.id
                    ));
                }
            }
            match chosen {
                Some(chosen) if !ids.contains(chosen.as_str()) => invalid(format!(
                    "The input {id} chooses {chosen}, which isn't one of its options."
                )),
                _ => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

/// A popover points at an item, a card, an entry or a button of the view.
fn check_anchor(node: &Node, nodes: &[Node]) -> Result<(), ViewError> {
    let NodeKind::Popover(popover) = &node.kind else {
        return Ok(());
    };
    let anchor = nodes.iter().find(|other| other.id == popover.anchor);
    match anchor.map(|anchor| &anchor.kind) {
        Some(NodeKind::Item(_) | NodeKind::Card(_) | NodeKind::Entry(_) | NodeKind::Button(_)) => {
            Ok(())
        }
        _ => Err(ViewError::Invalid(format!(
            "The popover {} points at {}, which isn't an item, a card, an entry or a button of the view.",
            node.id, popover.anchor
        ))),
    }
}

/// Where a node of each kind may sit. `parent` is `None` for the root.
fn check_place(node: &Node, parent: Option<&Node>) -> Result<(), ViewError> {
    let misplaced = |message: String| Err(ViewError::Misplaced(message));
    let id = &node.id;
    let parent_kind = parent.map(|parent| &parent.kind);
    match (&node.kind, parent_kind) {
        (NodeKind::Item(_), Some(NodeKind::List(_))) => Ok(()),
        (NodeKind::Item(_), _) => misplaced(format!("The item {id} isn't in a list.")),
        (NodeKind::Row(_), Some(NodeKind::Table(_))) => Ok(()),
        (NodeKind::Row(_), _) => misplaced(format!("The row {id} isn't in a table.")),
        (NodeKind::BoardColumn(_), Some(NodeKind::Board(_))) => Ok(()),
        (NodeKind::BoardColumn(_), _) => {
            misplaced(format!("The board column {id} isn't in a board."))
        }
        (NodeKind::Card(_), Some(NodeKind::BoardColumn(_))) => Ok(()),
        (NodeKind::Card(_), _) => misplaced(format!("The card {id} isn't in a board column.")),
        (NodeKind::Entry(_), Some(NodeKind::Calendar(_))) => Ok(()),
        (NodeKind::Entry(_), _) => misplaced(format!("The entry {id} isn't in a calendar.")),
        (
            NodeKind::Menu(_),
            Some(NodeKind::Item(_) | NodeKind::Row(_) | NodeKind::Card(_) | NodeKind::Button(_)),
        ) => Ok(()),
        (NodeKind::Menu(_), _) => misplaced(format!(
            "The menu {id} isn't on an item, a row, a card or a button."
        )),
        (NodeKind::MenuItem(_) | NodeKind::Separator, Some(NodeKind::Menu(_))) => Ok(()),
        (NodeKind::MenuItem(_) | NodeKind::Separator, _) => misplaced(format!(
            "The {} {id} isn't in a menu.",
            kind_name(&node.kind)
        )),
        (NodeKind::Popover(_), Some(NodeKind::Popover(_))) => {
            misplaced(format!("The popover {id} sits in another popover."))
        }
        _ => Ok(()),
    }
}

/// Whether `node` is a single-choice input.
fn is_choice(node: &Node) -> bool {
    matches!(&node.kind, NodeKind::Input(input) if matches!(input.value, Value::Choice(_)))
}

/// Only a grouped picker in a composer holds a choice.
fn check_grouped_pickers(nodes: &[Node]) -> Result<(), ViewError> {
    let mut composed = vec![false; nodes.len()];
    for node in nodes {
        if matches!(node.kind, NodeKind::Composer(_)) {
            for &child in &node.children {
                composed[child as usize] = true;
            }
        }
    }
    for (index, node) in nodes.iter().enumerate() {
        if let (NodeKind::GroupedPicker(_), Some(&child)) = (&node.kind, node.children.first())
            && !composed[index]
        {
            return Err(ViewError::Misplaced(format!(
                "The grouped picker {} holds {} outside a composer.",
                node.id, nodes[child as usize].id
            )));
        }
    }
    Ok(())
}

/// A side panel is the root panel's last child, and only one.
fn check_side_panels(nodes: &[Node]) -> Result<(), ViewError> {
    let root = &nodes[0];
    let last = root.children.last().map(|&child| child as usize);
    for (index, node) in nodes.iter().enumerate() {
        if !matches!(node.kind, NodeKind::SidePanel(_)) {
            continue;
        }
        if !matches!(root.kind, NodeKind::Panel(_)) || last != Some(index) {
            return Err(ViewError::Misplaced(format!(
                "The side panel {} isn't the last node of the view's own panel.",
                node.id
            )));
        }
    }
    Ok(())
}

/// The nodes `parent` may hold: blocks in a panel or a form, items in a
/// list, rows in a table with one cell per column, columns in a board and
/// cards in a column, items and separators in a menu, at most one menu on
/// a row, a card or a button, at most one menu or name field on an item,
/// and at most one choice in a grouped picker.
fn check_children(parent: &Node, nodes: &[Node]) -> Result<(), ViewError> {
    let id = &parent.id;
    let kind = kind_name(&parent.kind);
    let children = parent.children.iter().map(|&child| &nodes[child as usize]);
    let misplaced = |message: String| Err(ViewError::Misplaced(message));
    match &parent.kind {
        NodeKind::Panel(_)
        | NodeKind::Form(_)
        | NodeKind::Activity(_)
        | NodeKind::SidePanel(_)
        | NodeKind::Popover(_)
        | NodeKind::Column(_)
        | NodeKind::Section(_) => {
            for child in children {
                check_place(child, Some(parent))?;
            }
            Ok(())
        }
        // A conversation's composer stays at the bottom, under the rest.
        NodeKind::Conversation(_) => {
            let last = parent.children.len().saturating_sub(1);
            for (index, child) in children.enumerate() {
                if matches!(child.kind, NodeKind::Composer(_)) && index != last {
                    return misplaced(format!(
                        "The conversation {id} holds the composer {} before its last node.",
                        child.id
                    ));
                }
                check_place(child, Some(parent))?;
            }
            Ok(())
        }
        // A composer holds the choices, grouped pickers and buttons under
        // its text, and a button may open a menu. Of the parts Noura draws
        // it holds the location chip and the access menu.
        NodeKind::Composer(_) => {
            for child in children {
                let host = matches!(
                    child.kind,
                    NodeKind::Host(HostKind::ComposerLocation | HostKind::OrbCapabilities(_))
                );
                let picker = matches!(child.kind, NodeKind::GroupedPicker(_));
                if !matches!(child.kind, NodeKind::Button(_))
                    && !is_choice(child)
                    && !picker
                    && !host
                {
                    return misplaced(format!(
                        "The {kind} {id} holds {}, which isn't a button, a choice or a grouped picker.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        // A grouped picker in a composer may hold one choice, which shows
        // in its popup; `check_grouped_pickers` keeps it to composers.
        NodeKind::GroupedPicker(_) => {
            if parent.children.len() > 1 {
                return misplaced(format!("The {kind} {id} holds more than one choice."));
            }
            for child in children {
                if !is_choice(child) {
                    return misplaced(format!(
                        "The {kind} {id} holds {}, which isn't a choice.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        NodeKind::List(list) => {
            let mut selected = list.selected.is_none();
            for child in children {
                if !matches!(child.kind, NodeKind::Item(_)) {
                    return misplaced(format!(
                        "The list {id} holds {}, which isn't an item.",
                        child.id
                    ));
                }
                selected |= list.selected.as_deref() == Some(child.id.as_str());
            }
            if !selected {
                return Err(ViewError::Invalid(format!(
                    "The list {id} selects {}, which isn't one of its items.",
                    list.selected.as_deref().unwrap_or_default()
                )));
            }
            Ok(())
        }
        NodeKind::Table(table) => {
            for child in children {
                let NodeKind::Row(cells) = &child.kind else {
                    return misplaced(format!(
                        "The table {id} holds {}, which isn't a row.",
                        child.id
                    ));
                };
                if cells.len() != table.columns.len() {
                    return Err(ViewError::RowCells {
                        node: child.id.clone(),
                        cells: cells.len(),
                        columns: table.columns.len(),
                    });
                }
            }
            Ok(())
        }
        NodeKind::Board(_) => {
            if parent.children.is_empty() {
                return Err(ViewError::NoBoardColumns { node: id.clone() });
            }
            for child in children {
                if !matches!(child.kind, NodeKind::BoardColumn(_)) {
                    return misplaced(format!(
                        "The board {id} holds {}, which isn't a board column.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        NodeKind::BoardColumn(_) => {
            for child in children {
                if !matches!(child.kind, NodeKind::Card(_)) {
                    return misplaced(format!(
                        "The board column {id} holds {}, which isn't a card.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        // A heading holds its buttons, choices, and pickers, such as a
        // calendar's mode or a project's status; an empty state only buttons.
        NodeKind::Heading(_) => {
            for child in children {
                let choice = matches!(
                    &child.kind,
                    NodeKind::Input(input) if matches!(input.value, Value::Choice(_))
                );
                let picker = matches!(child.kind, NodeKind::Picker(_));
                if !matches!(child.kind, NodeKind::Button(_)) && !choice && !picker {
                    return misplaced(format!(
                        "The {kind} {id} holds {}, which isn't a button, a choice or a picker.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        NodeKind::Split(_) => {
            let count = parent.children.len();
            let panels = children
                .filter(|child| matches!(child.kind, NodeKind::Panel(_)))
                .count();
            if count != 2 || panels != 2 {
                return misplaced(format!(
                    "The split {id} holds {count} nodes and {panels} panels; it holds two panels."
                ));
            }
            Ok(())
        }
        NodeKind::Empty(_) => {
            for child in children {
                if !matches!(child.kind, NodeKind::Button(_)) {
                    return misplaced(format!(
                        "The {kind} {id} holds {}, which isn't a button.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        NodeKind::Calendar(_) => {
            for child in children {
                if !matches!(child.kind, NodeKind::Entry(_)) {
                    return misplaced(format!(
                        "The calendar {id} holds {}, which isn't an entry.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        // An item may hold a name field in its place instead, as for a
        // rename.
        NodeKind::Item(_) => {
            if parent.children.len() > 1 {
                return misplaced(format!(
                    "The item {id} holds more than one menu or name field."
                ));
            }
            for child in children {
                if !matches!(child.kind, NodeKind::Menu(_) | NodeKind::NameField(_)) {
                    return misplaced(format!(
                        "The item {id} holds {}, which isn't a menu or a name field.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        NodeKind::Row(_) | NodeKind::Card(_) | NodeKind::Button(_) => {
            if parent.children.len() > 1 {
                return misplaced(format!("The {kind} {id} holds more than one menu."));
            }
            for child in children {
                if !matches!(child.kind, NodeKind::Menu(_)) {
                    return misplaced(format!(
                        "The {kind} {id} holds {}, which isn't a menu.",
                        child.id
                    ));
                }
            }
            Ok(())
        }
        NodeKind::Menu(_) => {
            let mut items = 0;
            for child in children {
                match child.kind {
                    NodeKind::MenuItem(_) => items += 1,
                    NodeKind::Separator => {}
                    _ => {
                        return misplaced(format!(
                            "The menu {id} holds {}, which isn't a menu item or a separator.",
                            child.id
                        ));
                    }
                }
            }
            if items == 0 {
                return Err(ViewError::EmptyMenu { node: id.clone() });
            }
            Ok(())
        }
        // Another author's message holds Markdown under its text, then its
        // details last.
        NodeKind::Message(message) => {
            let last = parent.children.len().saturating_sub(1);
            for (index, child) in children.enumerate() {
                let child_id = &child.id;
                if matches!(message.author, MessageAuthor::You) {
                    return misplaced(format!(
                        "The message {id} is yours and holds {child_id}; only another author's message holds nodes."
                    ));
                }
                match child.kind {
                    NodeKind::Markdown(_) if index < last => {}
                    NodeKind::Markdown(_) | NodeKind::Text(_) if index == last => {}
                    NodeKind::Text(_) => {
                        return misplaced(format!(
                            "The message {id} holds its details {child_id} before its last node."
                        ));
                    }
                    _ => {
                        return misplaced(format!(
                            "The message {id} holds {child_id}, which isn't Markdown or a text."
                        ));
                    }
                }
            }
            Ok(())
        }
        NodeKind::Text(_)
        | NodeKind::Markdown(_)
        | NodeKind::VirtualList(_)
        | NodeKind::Input(_)
        | NodeKind::NameField(_)
        | NodeKind::MenuItem(_)
        | NodeKind::Separator
        | NodeKind::Entry(_)
        | NodeKind::Editable(_)
        | NodeKind::DatePicker(_)
        | NodeKind::Picker(_)
        | NodeKind::Avatar(_)
        | NodeKind::Pill(_)
        | NodeKind::LinkRow(_)
        | NodeKind::Host(_) => {
            if parent.children.is_empty() {
                Ok(())
            } else {
                Err(ViewError::ChildrenOfLeaf {
                    kind,
                    node: id.clone(),
                })
            }
        }
    }
}

/// The tree under `nodes[index]`, marking each node it reaches. `in_form`
/// says a form holds the node.
fn build(
    nodes: &[Node],
    index: usize,
    seen: &mut [bool],
    depth: usize,
    in_form: bool,
) -> Result<ViewNode, ViewError> {
    let node = &nodes[index];
    if seen[index] {
        return Err(ViewError::Cycle {
            node: node.id.clone(),
        });
    }
    seen[index] = true;
    if depth > MAX_DEPTH {
        return Err(ViewError::TooDeep);
    }
    let is_form = matches!(node.kind, NodeKind::Form(_) | NodeKind::Composer(_));
    if is_form && in_form {
        let (kind, outer) = match node.kind {
            NodeKind::Form(_) => ("form", "another form"),
            _ => ("composer", "a form"),
        };
        return Err(ViewError::Misplaced(format!(
            "The {kind} {} sits inside {outer}.",
            node.id
        )));
    }
    let kind = match &node.kind {
        NodeKind::Panel(label) => ViewKind::Panel {
            label: label.clone().filter(|label| !blank(label)),
        },
        NodeKind::Text(text) => ViewKind::Text(text.clone()),
        NodeKind::Markdown(markdown) => ViewKind::Markdown(markdown.clone()),
        NodeKind::Button(label) => ViewKind::Button {
            label: label.clone(),
        },
        NodeKind::List(list) => ViewKind::List {
            label: list.label.clone(),
            reorder: list.reorder,
            selected: list.selected.clone(),
            opens_on_click: list.opens_on_click,
        },
        NodeKind::Item(item) => ViewKind::Item {
            label: item.label.clone(),
            detail: item.detail.clone().filter(|detail| !blank(detail)),
            checked: item.checked,
            warning: item.warning.clone().filter(|warning| !blank(warning)),
            color: item.color,
            avatar: item.avatar.clone(),
            status: item.status.clone(),
        },
        NodeKind::VirtualList(list) => ViewKind::VirtualList {
            label: list.label.clone(),
            rows: list.rows,
        },
        NodeKind::Table(table) => ViewKind::Table {
            label: table.label.clone(),
            columns: table.columns.clone(),
        },
        NodeKind::Row(cells) => ViewKind::Row {
            cells: cells.clone(),
        },
        NodeKind::Form(form) => ViewKind::Form {
            label: form.label.clone(),
            submit: form.submit.clone(),
            required: form.required.clone(),
        },
        NodeKind::Input(input) => ViewKind::Input {
            label: input.label.clone(),
            value: input.value.clone(),
            choices: input.choices.clone(),
        },
        NodeKind::NameField(field) => ViewKind::NameField {
            label: field.label.clone(),
            value: field.value.clone(),
        },
        NodeKind::Menu(label) => ViewKind::Menu {
            label: label.clone(),
        },
        NodeKind::MenuItem(item) => ViewKind::MenuItem {
            label: item.label.clone(),
            enabled: item.enabled,
        },
        NodeKind::Separator => ViewKind::Separator,
        NodeKind::Board(label) => ViewKind::Board {
            label: label.clone(),
        },
        NodeKind::BoardColumn(label) => ViewKind::BoardColumn {
            label: label.clone(),
        },
        NodeKind::Card(card) => ViewKind::Card {
            label: card.label.clone(),
            detail: card.detail.clone().filter(|detail| !blank(detail)),
        },
        NodeKind::Calendar(calendar) => ViewKind::Calendar {
            label: calendar.label.clone(),
            mode: calendar.mode,
            date: calendar.date.clone(),
        },
        NodeKind::Entry(entry) => ViewKind::Entry {
            title: entry.title.clone(),
            start: entry.start.clone(),
            end: entry.end.clone(),
            color: entry.color,
            changeable: false,
        },
        NodeKind::Heading(heading) => ViewKind::Heading {
            text: heading.text.clone(),
            level: heading.level,
            detail: heading.detail.clone().filter(|detail| !blank(detail)),
            icon: heading.icon,
        },
        NodeKind::Empty(empty) => ViewKind::Empty {
            title: empty.title.clone(),
            detail: empty.detail.clone().filter(|detail| !blank(detail)),
            icon: empty.icon,
        },
        NodeKind::Split(width) => ViewKind::Split {
            first_width: *width,
        },
        NodeKind::SidePanel(panel) => ViewKind::SidePanel {
            label: panel.label.clone(),
            width: panel.width,
        },
        NodeKind::Avatar(avatar) => ViewKind::Avatar(avatar.clone()),
        NodeKind::Pill(pill) => ViewKind::Pill {
            label: pill.label.clone(),
            avatar: pill.avatar.clone(),
            open: pill.open,
        },
        NodeKind::Editable(editable) => ViewKind::Editable {
            label: editable.label.clone(),
            value: editable.value.clone(),
            style: editable.style,
            focus: editable.focus,
            icon: editable.icon,
        },
        NodeKind::DatePicker(picker) => ViewKind::DatePicker {
            label: picker.label.clone(),
            value: picker.value.clone(),
        },
        NodeKind::Picker(picker) => ViewKind::Picker {
            label: picker.label.clone(),
            options: picker.options.clone(),
            chosen: picker.chosen.clone(),
        },
        NodeKind::GroupedPicker(picker) => ViewKind::GroupedPicker {
            label: picker.label.clone(),
            search: picker.search.clone(),
            sections: picker
                .sections
                .iter()
                .map(|section| PickerSection {
                    heading: section.heading.clone(),
                    options: section
                        .options
                        .iter()
                        .map(|option| crate::GroupedPickerOption {
                            detail: option.detail.clone().filter(|detail| !blank(detail)),
                            ..option.clone()
                        })
                        .collect(),
                })
                .collect(),
            chosen: picker.chosen.clone(),
        },
        NodeKind::Conversation(label) => ViewKind::Conversation {
            label: label.clone(),
        },
        NodeKind::Message(message) => ViewKind::Message {
            author: message.author,
            label: message.label.clone(),
            text: message.text.clone(),
            detail: message.detail.clone().filter(|detail| !blank(detail)),
            warning: message.warning.clone().filter(|warning| !blank(warning)),
        },
        NodeKind::Activity(activity) => ViewKind::Activity {
            title: activity.title.clone(),
            state: activity.state,
        },
        NodeKind::Composer(composer) => ViewKind::Composer {
            label: composer.label.clone(),
            value: composer.value.clone(),
            send: composer.send.clone(),
            stop: composer.stop.clone(),
        },
        NodeKind::Popover(popover) => ViewKind::Popover {
            label: popover.label.clone(),
            anchor: popover.anchor.clone(),
        },
        NodeKind::Column(width) => ViewKind::Column { width: *width },
        NodeKind::Section(section) => ViewKind::Section {
            title: section.title.clone(),
            count: section.count,
            open: section.open,
        },
        NodeKind::LinkRow(row) => ViewKind::LinkRow {
            title: row.title.clone(),
            subtitle: row.subtitle.clone().filter(|subtitle| !blank(subtitle)),
            state: row.state,
            chip: row.chip.clone().filter(|chip| !blank(chip)),
            detail: row.detail.clone().filter(|detail| !blank(detail)),
        },
        NodeKind::Host(kind) => ViewKind::Host(kind.clone()),
    };
    let children: Vec<ViewNode> = node
        .children
        .iter()
        .map(|&child| build(nodes, child as usize, seen, depth + 1, in_form || is_form))
        .collect::<Result<_, _>>()?;
    if let ViewKind::Form { required, .. } = &kind {
        check_required(&node.id, required, &children)?;
    }
    Ok(ViewNode {
        id: node.id.clone(),
        kind,
        icon: None,
        children,
    })
}

/// Each input a form requires is a text input inside it.
fn check_required(form: &str, required: &[String], children: &[ViewNode]) -> Result<(), ViewError> {
    fn holds_text_input(nodes: &[ViewNode], id: &str) -> bool {
        nodes.iter().any(|node| {
            (node.id == id
                && matches!(
                    node.kind,
                    ViewKind::Input {
                        value: Value::Text(_) | Value::Multiline(_),
                        ..
                    }
                ))
                || holds_text_input(&node.children, id)
        })
    }
    match required.iter().find(|id| !holds_text_input(children, id)) {
        Some(id) => Err(ViewError::Invalid(format!(
            "The form {form} requires {id}, which isn't a text input inside it."
        ))),
        None => Ok(()),
    }
}
