//! Plugin views: a plugin page, an Inbox section, a plugin's page in
//! Settings or a properties panel, drawn from the nodes the plugin
//! returned with the kit's widgets and the theme's tokens, or the reason
//! it can't be drawn in its place. Presses, selections, header presses,
//! menu choices, input changes, submits and drops go back to the plugin by
//! node ID.
//!
//! What the widgets remember between frames, such as a list's selection,
//! an open menu or the text you typed, lives in egui's memory under IDs
//! made from the window, the place the view shows, and the node ID. A redraw with
//! the same node IDs keeps it, and each window that shows the view keeps
//! its own: every window draws with one egui context and shares its
//! memory.

pub(crate) mod access;
mod avatar;
mod board;
mod calendar;
mod calendar_moves;
mod column;
mod composer;
mod conversation;
mod drag;
mod edit;
mod form;
mod grouped_picker;
mod heading;
mod menu;
mod panel;
mod popover;
mod rows;
mod text_links;

pub(crate) use grouped_picker::line;
pub(crate) use panel::area as panel_area;
pub(crate) use popover::{Drawn as DrawnPopover, close_left as close_left_popovers};

/// An Orb's or a profile's avatar, which the approval sheet draws too.
pub(crate) use avatar::paint as paint_avatar;
pub(crate) use column::header_with_icon as section_header_with_icon;

/// The file dialog a message box's attach button asks for.
pub(crate) use composer::{Attach, ask_attach, attach_picked};

use std::{ops::Range, sync::Arc};

use app_core::i18n::Lang;
use app_core::{
    App, ButtonIcon, InputValue, PluginEvent, PluginFrame, PluginPlace, TabId, View, ViewKind,
    ViewNode, VirtualRow,
};
use egui::{Frame, Id, RichText, Stroke, Ui, UiBuilder, accesskit::Role};

use crate::theme::{
    HAIRLINE, SPACE_0, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, card_frame, margin,
    margin_xy,
};
use crate::{
    common::NodeBounds,
    kit::{self, Button, Size, Variant, muted},
    markdown,
    theme::{ICON_XS, Palette},
};

/// The width a graph keeps for its search field, beside what its page
/// draws over it.
const GRAPH_CONTROLS: f32 = 300.0;

/// The narrowest a split draws its panes side by side: 320 points for a
/// list and 300 for its details.
const SIDE_BY_SIDE: f32 = 620.0;

/// The least of a stacked split's height its first pane keeps.
const STACKED_LEAST: f32 = 96.0;

/// How a split of `size` lays its panes out: the first pane's size along
/// the split, and whether the panes stack. The first pane takes the whole
/// split when it's narrow and the second is `empty`. Stacked, the first
/// pane is as tall as its `content`, up to half the split.
fn first_pane(size: egui::Vec2, wanted: f32, content: Option<f32>, empty: bool) -> (f32, bool) {
    if size.x >= SIDE_BY_SIDE {
        return (wanted.min(size.x / 2.0), false);
    }
    if empty {
        return (size.y, true);
    }
    let most = size.y / 2.0;
    let content = content.unwrap_or(most).max(STACKED_LEAST);
    (content.min(most), true)
}

/// Whether the pane being drawn just got shorter, so its list scrolls to
/// the selected row.
fn reveal_id() -> Id {
    Id::unique("split-reveal")
}

/// Two panes side by side, as the legacy Tasks page's list and detail:
/// they fill the rest of the page from edge to edge, the first
/// `first_width` points wide with a line on its right, and each scrolls on
/// its own. A pane's panel draws no box. In a narrow split the second pane
/// goes under the first, or away while it holds nothing. Side by side it
/// stays, so nothing moves once something shows there.
fn split(ui: &mut Ui, node: &ViewNode, first_width: u32, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    // The page keeps 24 points around its contents; the panes run past
    // them to the page's edges, as the legacy panes did.
    // The gap above it is empty, so the panes start where the content
    // above them ends.
    let mut available = ui.available_rect_before_wrap();
    available.min.y -= ui.spacing().item_spacing.y;
    let height = (ui.clip_rect().bottom().min(available.bottom()) - available.top()).max(0.0);
    let rect = egui::Rect::from_min_size(
        available.min - egui::vec2(24.0, 0.0),
        egui::vec2(available.width() + 48.0, height),
    );
    // Only the page's own width counts toward its size, so the panes
    // running into its margins never widen it.
    ui.allocate_rect(
        egui::Rect::from_min_size(available.min, egui::vec2(available.width(), height)),
        egui::Sense::hover(),
    );
    let empty = node
        .children
        .get(1)
        .is_none_or(|second| second.children.is_empty());
    let content_id = kit.id(&node.id).with("first-content");
    let content: Option<f32> = ui.data(|data| data.get_temp(content_id));
    let (first, stacked) = first_pane(rect.size(), first_width as f32, content, empty);
    let stroke = Stroke::new(HAIRLINE, palette.border);
    let panes = if stacked {
        let line = rect.top() + first;
        if !empty {
            ui.painter().hline(rect.x_range(), line, stroke);
        }
        [
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), line)),
            egui::Rect::from_min_max(egui::pos2(rect.left(), line + 1.0), rect.max),
        ]
    } else {
        let line = rect.left() + first;
        ui.painter().vline(line, rect.y_range(), stroke);
        [
            egui::Rect::from_min_max(rect.min, egui::pos2(line, rect.bottom())),
            egui::Rect::from_min_max(egui::pos2(line + 1.0, rect.top()), rect.max),
        ]
    };
    // The details that just opened under the list may cover the row you
    // chose, so the list scrolls to it.
    let shares = stacked && !empty;
    let shares_id = kit.id(&node.id).with("shares");
    let shared = ui.data_mut(|data| {
        let shared = data.get_temp(shares_id).unwrap_or(false);
        data.insert_temp(shares_id, shares);
        shared
    });
    let shown = if stacked && empty { 1 } else { 2 };
    for (index, (pane, child)) in panes
        .into_iter()
        .zip(&node.children)
        .enumerate()
        .take(shown)
    {
        let reveal = index == 0 && shares && !shared;
        ui.data_mut(|data| data.insert_temp(reveal_id(), reveal));
        let mut pane_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(pane)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let scrolled = egui::ScrollArea::vertical()
            .id_salt((&node.id, index))
            .auto_shrink(false)
            .show(&mut pane_ui, |ui| {
                // kit-ok: split pane scroll content padding
                Frame::new().inner_margin(margin(SPACE_8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let builder = UiBuilder::new().accessibility_role(Role::Group);
                    let builder = match &child.kind {
                        ViewKind::Panel { label: Some(label) } => {
                            builder.accessibility_label(label)
                        }
                        _ => builder,
                    };
                    // A pane is narrow, so its nodes stack, one per row,
                    // apart from a run of buttons and pickers.
                    ui.push_id(&child.id, |ui| {
                        ui.bounded_scope(builder, |ui| {
                            ui.spacing_mut().item_spacing.y = SPACE_12;
                            children(ui, &child.children, kit);
                        });
                    });
                });
            });
        ui.data_mut(|data| data.insert_temp(reveal_id(), false));
        let height = scrolled.content_size.y;
        if index == 0 && content.is_none_or(|known| (known - height).abs() > 0.5) {
            ui.data_mut(|data| data.insert_temp(content_id, height));
            if shares {
                ui.ctx().request_discard("a stacked list changed height");
            }
        }
    }
}

/// The stable memory ID storing whether the sidebar section for `list_id`
/// is expanded.
fn sidebar_section_id(kit: &Kit<'_>, list_id: &str) -> Id {
    Id::unique(("sidebar-section", kit.window, kit.place, list_id))
}

/// Height of a collapsible section header in the sidebar.
const SIDEBAR_HEADER_HEIGHT: f32 = 24.0;

/// A collapsible title over a group in the sidebar, matching the Files
/// section header: 12 px medium in the muted foreground after a caret.
/// Returns whether the section is expanded.
fn sidebar_label(ui: &mut Ui, id: Id, text: &str) -> bool {
    let mut open = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(id))
        .unwrap_or(true);
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, SIDEBAR_HEADER_HEIGHT),
        egui::Sense::click(),
    );
    if response.clicked() {
        open = !open;
        ui.ctx().data_mut(|data| data.insert_temp(id, open));
    }
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, text));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = crate::theme::control_sm_radius();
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
        let caret = if open {
            crate::icons::CARET_DOWN
        } else {
            crate::icons::CARET_RIGHT
        };
        let color = palette.muted_foreground;
        let inset = crate::theme::spacing(ui.ctx()).inset_row;
        let caret_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + inset, rect.center().y - ICON_XS / 2.0),
            egui::vec2(ICON_XS, ICON_XS),
        );
        crate::icons::paint(painter, caret, caret_rect, color, false);
        painter.text(
            egui::pos2(caret_rect.right() + SPACE_4, rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            crate::theme::font(
                ui.ctx(),
                crate::theme::SUPPORTING_SIZE,
                crate::theme::Weight::Medium,
            ),
            color,
        );
    }
    open
}

/// Where a plugin's view shows.
#[derive(Debug, Clone, Copy, Hash)]
enum Place<'a> {
    /// The rail page with this ID.
    Page(&'a str),
    /// The sidebar section of the rail page with this ID.
    Sidebar(&'a str),
    /// The properties panel of the object open in this tab.
    Panel(TabId),
    /// A plugin's page in Settings, by its section ID.
    Settings(&'a str),
}

/// The view being drawn and what its widgets ask for.
struct Kit<'a> {
    /// The window's salt for IDs.
    window: Id,
    place: Place<'a>,
    /// The view being drawn, for sideband control hints (`controls` interface).
    view: Option<&'a View>,
    /// The type and ID of the object whose properties panel this is.
    object: Option<(String, String)>,
    app: &'a mut App,
    /// What happened in the view this frame, oldest first.
    events: Vec<PluginEvent>,
    /// What each field that sent text showed when you began to type, by its
    /// node ID.
    overs: Vec<(String, String)>,
    /// The calendar entries you moved this frame, oldest first.
    moves: Vec<app_core::EntryMove>,
    /// How many times you did something besides typing in the window's
    /// plugin views before this pass, and how often the plugin drew this one.
    acts: u64,
    redraws: u64,
    /// The web address of a link clicked this frame, when you should see it
    /// before it opens.
    link_to_confirm: Option<String>,
    /// Enter left a single-line text input this frame, which submits the
    /// form around it.
    entered: bool,
    /// How many panels the node being drawn sits in.
    depth: usize,
    /// The input being drawn is a one-line form's field, whose label is
    /// its placeholder.
    inline: bool,
    /// The page has a heading of its own, which names what the page
    /// shows, such as the month a calendar shows, so a calendar grid of a
    /// month or a week adds no title of its own.
    page_heading: bool,
    /// The page's heading names the period it shows, a day's included, so
    /// a calendar grid adds no title of its own.
    page_period: bool,
    /// The node being drawn sits in a conversation, where text is a quiet
    /// line and buttons are small.
    quiet: bool,
    /// The node being drawn sits in a side panel, where a choice input is
    /// a setting with a menu.
    side: bool,
    /// The node IDs the view's popovers point at, and where each drew
    /// this frame.
    anchors: Vec<(String, Option<egui::Rect>)>,
    /// A popup of a control drawn since this was last cleared was open
    /// when the control started drawing, such as a date picker's month.
    popup_open: bool,
    /// The node being drawn sits in a popover, where a heading is its
    /// title.
    in_popover: bool,
    /// The node being drawn sits in a column, whose page heading draws no
    /// line across the page.
    in_column: bool,
    /// How the conversation being drawn moves.
    motion: conversation::Motion,
    /// Nothing shows under the node being drawn.
    ends: bool,
    /// Where a properties panel's room ends.
    bottom: f32,
    /// What a properties panel calls itself.
    panel_name: String,
    /// The node being drawn sits in a row of a properties panel.
    in_row: bool,
    /// The properties panel's first node.
    leading: Option<String>,
    /// Whether the current panel's children lay out as flush Settings rows.
    settings_list: bool,
    /// Whether the current node is a top-level Settings row control.
    in_settings_row: bool,
}

impl Kit<'_> {
    /// Whether the node being drawn sits in the sidebar itself. A popover
    /// there floats over the page, and draws as it does on one.
    fn in_sidebar(&self) -> bool {
        matches!(self.place, Place::Sidebar(_)) && !self.in_popover
    }

    /// Follow the link to `target` you clicked in the text of the node
    /// `node`: a web address, once you saw it when it should ask, or a file
    /// of the workspace.
    fn follow_link(&mut self, node: &str, target: &str) {
        let place = self.place.plugin_place();
        let how = app_core::OpenAs::Preview;
        if let Some(url) = self.app.follow_plugin_link(&place, node, target, how) {
            self.link_to_confirm = Some(url);
        }
    }

    /// The ID of the widget that draws the node `node` of this view in
    /// this window. A tab's panel names its object too: the next note in the
    /// tab must not show what you typed in the panel of the one before.
    fn id(&self, node: &str) -> Id {
        Id::unique(("plugin-node", self.window, self.place, &self.object, node))
    }

    /// Whether the field `node` is one object's only, by its ID or its panel.
    fn is_one_object(&self, node: &str) -> bool {
        self.object.is_some() || app_core::names_object(node)
    }

    /// Note that the node `node` drew at `rect`, for a popover that
    /// points at it. A node that draws more than once, such as an entry
    /// on each of its days, keeps its first place unless `preferred`.
    fn anchor(&mut self, node: &str, rect: egui::Rect, preferred: bool) {
        if let Some((_, place)) = self.anchors.iter_mut().find(|(id, _)| id == node)
            && (place.is_none() || preferred)
        {
            *place = Some(rect);
        }
    }

    /// The rows in `range` of the virtual list `list`, each `None` until
    /// the plugin returns it.
    fn rows(&mut self, list: &str, range: Range<u32>) -> Result<Vec<Option<VirtualRow>>, String> {
        let elsewhere = match self.place {
            Place::Page(page) => return self.app.plugin_rows(page, list, range),
            // App-core refuses these views when they hold a virtual list.
            Place::Sidebar(_) => "in the sidebar",
            Place::Panel(_) => "in a properties panel",
            Place::Settings(_) => "on a page in Settings",
        };
        Err(format!("The virtual list {list} can't show {elsewhere}."))
    }
}

impl Place<'_> {
    /// Where `app-core` knows this view to be.
    fn plugin_place(self) -> PluginPlace {
        match self {
            Self::Page(page) => PluginPlace::Page(page.to_owned()),
            Self::Sidebar(page) => PluginPlace::Sidebar(page.to_owned()),
            Self::Panel(tab) => PluginPlace::Panel(tab),
            Self::Settings(section) => PluginPlace::Settings(section.to_owned()),
        }
    }
}

/// What a window draws plugin views with in one draw pass: its ID salt
/// and the plugins' frame it took for the pass, so every plugin view in
/// the pass shows the same state.
#[derive(Clone, Copy)]
pub(crate) struct Pass<'a> {
    /// The window's salt for IDs.
    pub(crate) window: Id,
    pub(crate) frame: &'a PluginFrame,
}

/// The section the plugin page `page_id` adds to the sidebar, when it
/// adds one. Returns whether it drew one.
pub(crate) fn show_sidebar(ui: &mut Ui, app: &mut App, pass: Pass, page_id: &str) -> bool {
    let Some(view) = pass.frame.sidebar(page_id) else {
        return false;
    };
    show_view(ui, app, pass.window, Place::Sidebar(page_id), view.as_ref());
    true
}

/// Whether the plugin page `page_id` starts with a page heading of its
/// own, or a pill, a large avatar, a conversation's name or the way back
/// from a run that stands in for one, at its top or at the top of a column there.
pub(crate) fn has_page_heading(frame: &PluginFrame, page_id: &str) -> bool {
    fn titles(node: &ViewNode) -> bool {
        match &node.kind {
            ViewKind::Heading {
                level: app_core::HeadingLevel::Page | app_core::HeadingLevel::Period,
                ..
            }
            | ViewKind::Pill { .. }
            | ViewKind::Avatar(_) => true,
            ViewKind::Column { .. } => node.children.first().is_some_and(titles),
            _ => false,
        }
    }
    frame
        .page(page_id)
        .and_then(|view| view.as_ref().ok())
        .is_some_and(|view| {
            let children = &view.root().children;
            let place = Place::Page(page_id);
            conversation_name(place, children).is_some()
                || children
                    .first()
                    .is_some_and(|first| titles(first) || back_to(place, first).is_some())
        })
}

/// The name of the conversation that fills Noura's Chat or Orbs page: a
/// plain section heading that comes first there, with a conversation after
/// it. On any other page such a heading stays a section's, so a plugin's
/// page keeps the look its author gave it.
fn conversation_name<'a>(place: Place, nodes: &'a [ViewNode]) -> Option<&'a str> {
    let Place::Page(app_core::CHAT_PAGE | app_core::ORBS_PAGE) = place else {
        return None;
    };
    let (first, rest) = nodes.split_first()?;
    let ViewKind::Heading {
        text,
        level: app_core::HeadingLevel::Section,
        detail: None,
        icon: None,
    } = &first.kind
    else {
        return None;
    };
    let talks = rest
        .iter()
        .any(|node| matches!(node.kind, ViewKind::Conversation { .. }));
    (first.children.is_empty() && talks).then_some(text)
}

/// Whether the plugin page `page_id` lays out a full-height split view that
/// fills the tab and manages scrolling inside its own panes.
pub(crate) fn fills_viewport(frame: &PluginFrame, page_id: &str) -> bool {
    frame
        .page(page_id)
        .and_then(|view| view.as_ref().ok())
        .is_some_and(|view| {
            view.root()
                .children
                .iter()
                .any(|node| matches!(node.kind, ViewKind::Split { .. }))
        })
}

/// The plugin page `page_id`.
pub(crate) fn show(ui: &mut Ui, app: &mut App, pass: Pass, page_id: &str) {
    let lang = app.lang();
    let Some(view) = pass.frame.page(page_id) else {
        muted(
            ui,
            lang.pick(
                "This plugin is off. Enable it in Settings > Plugins.",
                "Cette extension est désactivée. Activez-la dans Réglages > Extensions.",
                "Este complemento está desactivado. Actívalo en Ajustes > Complementos.",
            ),
        );
        return;
    };
    show_view(ui, app, pass.window, Place::Page(page_id), view.as_ref());
    // eframe draws no frame for a hidden window, so the page waits there.
    if let Ok(view) = view
        && view.redraw_after().is_some()
        && let Some(wait) = app.plugin_page_redraw(page_id)
    {
        ui.ctx().request_repaint_after(wait);
    }
}

/// Whether the plugin page `page_id` ends with a graph.
pub(crate) fn holds_graph(frame: &PluginFrame, page_id: &str) -> bool {
    matches!(frame.page(page_id), Some(Ok(view)) if view.graph().is_some())
}

/// The plugin page `page_id`, which ends with a graph: what it draws
/// before the graph, over the graph itself, which fills the tab.
pub(crate) fn show_graph(
    ui: &mut Ui,
    app: &mut App,
    graph: &mut crate::graph::GraphView,
    pass: Pass,
    page_id: &str,
) {
    let Some(Ok(view)) = pass.frame.page(page_id) else {
        return;
    };
    let (Some(picture), Some((panel, before))) = (view.graph(), view.root().children.split_last())
    else {
        return;
    };
    let ViewKind::Panel { label } = &panel.kind else {
        return;
    };
    graph.follow(picture, || {
        let ctx = ui.ctx().clone();
        app.start_graph(page_id, Box::new(move || ctx.request_repaint()))
    });
    let place = Place::Page(page_id);
    let page = ui.available_rect_before_wrap();
    let acts = ui
        .push_id(("plugin-graph", pass.window, page_id), |ui| {
            graph.show(ui, label.as_deref().unwrap_or_default())
        })
        .inner;
    if !before.is_empty() {
        let rest = View::from_parts(view.root(), before);
        let over = UiBuilder::new().max_rect(page.shrink(SPACE_24));
        ui.bounded_scope(over, |ui| {
            ui.set_max_width((page.width() - GRAPH_CONTROLS).max(SPACE_24));
            show_view(ui, app, pass.window, place, Ok(&rest));
        });
    }
    if let Some((item, checked)) = acts.switched {
        let check = app_core::PluginCheck {
            node: panel.id.clone(),
            item,
            checked,
        };
        app.send_plugin_event(&place.plugin_place(), &PluginEvent::Checked(check));
    }
    if let Some((dot, how)) = acts.open
        && let Some(path) = &dot.path
    {
        app.open_graph_dot(path, acts.from.as_deref(), how);
    }
}

/// The properties panel a plugin draws at the top of the note of an object
/// of its own type, in the window whose ID salt is `window`. It has the
/// height of `ui`'s clip before it scrolls. Events go back to the plugin by
/// node ID.
pub(crate) fn show_panel(ui: &mut Ui, app: &mut App, window: Id, tab: TabId, view: &View) {
    show_view(ui, app, window, Place::Panel(tab), Ok(view));
}

/// A plugin's page in Settings, by its section ID. Events go back to the
/// plugin by node ID.
pub(crate) fn show_settings(ui: &mut Ui, app: &mut App, pass: Pass, section_id: &str) {
    let lang = app.lang();
    let Some(view) = pass.frame.settings(section_id) else {
        muted(
            ui,
            lang.pick(
                "This plugin is off. Enable it in Settings > Plugins.",
                "Cette extension est désactivée. Activez-la dans Réglages > Extensions.",
                "Este complemento está desactivado. Actívalo en Ajustes > Complementos.",
            ),
        );
        return;
    };
    show_view(
        ui,
        app,
        pass.window,
        Place::Settings(section_id),
        view.as_ref(),
    );
}

/// Draw a slice of a plugin's Settings view, keeping the original `View`
/// identity for redraw tracking and event routing. When `as_rows` is true,
/// top-level inputs render as flush 52 px Settings rows with hairline dividers.
pub(crate) fn show_settings_slice(
    ui: &mut Ui,
    app: &mut App,
    pass: Pass,
    section_id: &str,
    nodes: &[ViewNode],
    as_rows: bool,
) {
    let Some(Ok(view)) = pass.frame.settings(section_id) else {
        return;
    };
    let place = Place::Settings(section_id);
    let happened = draw_slice(ui, app, pass.window, place, view, nodes, as_rows);
    finish_view(ui, app, pass.window, place, Ok(view), happened);
}

/// Draw `view` at `place`, then hand what happened in it to its plugin,
/// what you typed first, and show the address of a link clicked that needs
/// your word.
fn show_view(ui: &mut Ui, app: &mut App, window: Id, place: Place, view: Result<&View, &String>) {
    let happened = draw(ui, app, window, place, view);
    finish_view(ui, app, window, place, view, happened);
}

fn finish_view(
    ui: &mut Ui,
    app: &mut App,
    window: Id,
    place: Place,
    view: Result<&View, &String>,
    happened: Happened,
) {
    let Happened {
        events,
        overs,
        moves,
        link,
    } = happened;
    let shown = place.plugin_place();
    // A click leaves the field you typed in before it does anything else, so
    // text goes now and the rest in `end_pass`: the click may show another
    // object in the field.
    ui.data_mut(|data| {
        data.get_temp_mut_or_default::<Acts>(Acts::id(window))
            .drawn
            .push(shown.clone());
    });
    for event in events {
        if sends_text(&event) {
            // A field you typed in knows what it showed when you began, which
            // the plugin may have drawn over since.
            let over = overs
                .iter()
                .find(|(node, _)| node == event_node(&event))
                .map(|(_, over)| over.as_str())
                .or_else(|| app_core::typed_over(view.ok()?.root(), &event));
            app.send_plugin_text(&shown, &event, over);
        } else {
            ui.data_mut(|data| {
                data.get_temp_mut_or_default::<Acts>(Acts::id(window))
                    .waiting
                    .push((shown.clone(), event));
            });
        }
    }
    for moved in moves {
        app.move_plugin_entry(&shown, moved);
    }
    let asked = Id::unique(("plugin-link", window, format!("{shown:?}")));
    if let Some(url) = link {
        ui.data_mut(|data| data.insert_temp(asked, url));
    }
    let url = ui.data(|data| data.get_temp::<String>(asked));
    if let Some(url) = url
        && let Some(opens) = link_dialog(ui, asked, &url, app.lang())
    {
        ui.data_mut(|data| data.remove::<String>(asked));
        if opens {
            app.open_link(&url);
        }
    }
}

/// The field the text in `event` comes from.
fn event_node(event: &PluginEvent) -> &str {
    match event {
        PluginEvent::Named(naming) => &naming.node,
        PluginEvent::Changed(field) => &field.node,
        _ => "",
    }
}

/// Whether `event` holds text you typed in a field.
fn sends_text(event: &PluginEvent) -> bool {
    match event {
        PluginEvent::Named(_) => true,
        PluginEvent::Changed(field) => {
            matches!(field.value, InputValue::Text(_) | InputValue::Multiline(_))
        }
        _ => false,
    }
}

/// What you did in the plugin views of a window besides typing, in egui's
/// memory: how many passes it happened in, and what waits for the end of
/// this one.
#[derive(Clone, Default)]
struct Acts {
    count: u64,
    waiting: Vec<(PluginPlace, PluginEvent)>,
    /// The views this pass drew.
    drawn: Vec<PluginPlace>,
}

impl Acts {
    fn id(window: Id) -> Id {
        window.with("plugin-acts")
    }

    fn count(ui: &Ui, window: Id) -> u64 {
        ui.data(|data| data.get_temp::<Self>(Self::id(window)))
            .map_or(0, |acts| acts.count)
    }
}

/// End the pass of the window with the salt `window`: hand the plugins what
/// you were typing in a field that isn't in this pass, since you left its page
/// or another window selected another object there, and then what you did
/// besides typing in the views it drew, oldest first. That comes after the
/// text you typed in any of them: a click in the sidebar also leaves the field
/// you typed in on the page, and may show another object there. Returns the
/// views it drew.
pub(crate) fn end_pass(ctx: &egui::Context, window: Id, app: &mut App) -> Vec<PluginPlace> {
    let (waiting, drawn, count) = ctx.data_mut(|data| {
        let acts = data.get_temp_mut_or_default::<Acts>(Acts::id(window));
        let count = acts.count;
        if !acts.waiting.is_empty() {
            acts.count += 1;
        }
        let waiting = std::mem::take(&mut acts.waiting);
        (waiting, std::mem::take(&mut acts.drawn), count)
    });
    if edit::typing_left(ctx, window, count) {
        app.send_held_text();
    }
    app.send_names_left(|place| drawn.contains(place));
    for (place, event) in waiting {
        app.send_plugin_event(&place, &event);
    }
    drawn
}

/// How often a plugin drew the view at a place, as far as the window saw, in
/// egui's memory.
#[derive(Clone)]
struct Redraws {
    count: u64,
    /// The view drawn last, by its address, which no other view takes while
    /// `_frame` holds it.
    view: usize,
    _frame: Arc<PluginFrame>,
}

impl Redraws {
    /// Count `view`, which shows at `place` now.
    fn count(ui: &Ui, app: &App, window: Id, place: Place, view: &View) -> u64 {
        let id = Id::unique(("plugin-redraws", window, place));
        let view = std::ptr::from_ref(view).addr();
        let held = ui.data(|data| data.get_temp::<Self>(id));
        if let Some(held) = &held
            && held.view == view
        {
            return held.count;
        }
        let count = held.map_or(0, |held| held.count + 1);
        let redraws = Self {
            count,
            view,
            _frame: app.plugin_frame(),
        };
        ui.data_mut(|data| data.insert_temp(id, redraws));
        count
    }
}

/// Show the whole address `url` of a link before it opens, since a link's
/// words can say anything. Returns whether to open it, once you chose.
fn link_dialog(ui: &mut Ui, id: Id, url: &str, lang: Lang) -> Option<bool> {
    let mut chosen = None;
    let modal = kit::dialog(ui.ctx(), id.with("dialog")).show(ui.ctx(), |ui| {
        let title = lang.pick("Open this link?", "Ouvrir ce lien ?", "¿Abrir este enlace?");
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label(title);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(420.0);
            kit::dialog_title(ui, title);
            ui.add_space(SPACE_8);
            egui::ScrollArea::vertical()
                .max_height(160.0)
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(url).monospace()).wrap());
                });
            let pressed = kit::dialog_footer(
                ui,
                vec![
                    Button::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                    Button::new(lang.pick("Open", "Ouvrir", "Abrir")).variant(Variant::Default),
                ],
            );
            if pressed[0].clicked() {
                chosen = Some(false);
            } else if pressed[1].clicked() {
                chosen = Some(true);
            }
        });
    });
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    if chosen.is_none() && kit::clicked_outside(&modal) {
        chosen = Some(false);
    }
    chosen
}

/// What happened in a view this frame.
#[derive(Default)]
struct Happened {
    /// What you did, oldest first.
    events: Vec<PluginEvent>,
    /// What each field that sent text showed when you began to type, by its
    /// node ID.
    overs: Vec<(String, String)>,
    /// The calendar entries you moved, oldest first.
    moves: Vec<app_core::EntryMove>,
    /// The address of a link clicked that you should see before it opens.
    link: Option<String>,
}

/// Draw `view` at `place`, or the reason it can't be drawn, and return what
/// happened in it this frame.
fn draw(
    ui: &mut Ui,
    app: &mut App,
    window: Id,
    place: Place,
    view: Result<&View, &String>,
) -> Happened {
    let view = match view {
        Err(reason) => {
            problem(ui, app, place, reason);
            return Happened::default();
        }
        Ok(view) => view,
    };
    let as_rows = matches!(place, Place::Settings(_));
    draw_slice(
        ui,
        app,
        window,
        place,
        view,
        &[view.root().clone()],
        as_rows,
    )
}

fn draw_slice(
    ui: &mut Ui,
    app: &mut App,
    window: Id,
    place: Place,
    view: &View,
    nodes: &[ViewNode],
    as_rows: bool,
) -> Happened {
    let is_root = nodes.len() == 1 && nodes[0].id == view.root().id;
    let mut kit = Kit {
        window,
        place,
        view: Some(view),
        object: app.plugin_object(&place.plugin_place()),
        acts: Acts::count(ui, window),
        redraws: Redraws::count(ui, app, window, place, view),
        app,
        events: Vec::new(),
        overs: Vec::new(),
        moves: Vec::new(),
        link_to_confirm: None,
        entered: false,
        depth: usize::from(!is_root),
        inline: false,
        page_heading: false,
        page_period: false,
        quiet: false,
        side: false,
        anchors: Vec::new(),
        popup_open: false,
        in_popover: false,
        in_column: false,
        motion: conversation::Motion::default(),
        ends: true,
        bottom: ui.cursor().top() + ui.clip_rect().height(),
        panel_name: match &view.root().kind {
            ViewKind::Panel { label: Some(label) } => label.clone(),
            _ => String::new(),
        },
        in_row: false,
        leading: view.root().children.first().map(|node| node.id.clone()),
        settings_list: as_rows && !is_root,
        in_settings_row: false,
    };
    let mut popovers = Vec::new();
    for entry in nodes {
        popover::find(entry, &mut popovers);
    }
    kit.anchors = popovers
        .iter()
        .filter_map(|popover| match &popover.kind {
            ViewKind::Popover { anchor, .. } => Some((anchor.clone(), None)),
            _ => None,
        })
        .collect();
    ui.push_id(("plugin-view", window, place), |ui| {
        if is_root {
            node(ui, &nodes[0], &mut kit);
        } else {
            ui.push_id(&view.root().id, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    children(ui, nodes, &mut kit);
                });
            });
        }
        // Popovers float over the rest, so they draw after it.
        for popover in popovers {
            popover::popover(ui, popover, &mut kit);
        }
    });
    Happened {
        events: kit.events,
        overs: kit.overs,
        moves: kit.moves,
        link: kit.link_to_confirm,
    }
}

/// The reason a view can't be drawn, where the view would be. When the AI
/// built the plugin, a button opens its chat with the error in a message.
fn problem(ui: &mut Ui, app: &mut App, place: Place, reason: &str) {
    let plugin = match place {
        Place::Page(page) | Place::Sidebar(page) => App::plugin_of_page(page),
        Place::Panel(_) | Place::Settings(_) => None,
    };
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let error = reason;
    let reason = lang.message(error);
    let builder = UiBuilder::new()
        .accessibility_role(Role::Alert)
        .accessibility_label(reason.as_ref());
    ui.bounded_scope(builder, |ui| {
        card_frame(ui.ctx())
            .inner_margin(margin(SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(lang.pick(
                        "Noura can\u{2019}t show this",
                        "Noura ne peut pas afficher ceci",
                        "Noura no puede mostrar esto",
                    ))
                    .strong()
                    .color(palette.destructive),
                );
                ui.label(reason.as_ref());
                if let Some(plugin) = plugin.filter(|plugin| app.can_fix_plugin(plugin)) {
                    ui.add_space(SPACE_8);
                    let label = lang.pick("Fix it", "Corriger", "Corregir");
                    if Button::new(label).show(ui).clicked() {
                        app.fix_plugin(plugin, error);
                    }
                }
            });
    });
}

/// A titled box, as panels and forms draw.
fn boxed(ui: &mut Ui, role: Role, label: Option<&str>, add: impl FnOnce(&mut Ui)) {
    let mut builder = UiBuilder::new().accessibility_role(role);
    if let Some(label) = label {
        builder = builder.accessibility_label(label);
    }
    ui.bounded_scope(builder, |ui| {
        card_frame(ui.ctx())
            .inner_margin(margin(SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(add);
            });
    });
}

/// Whether `node` lines up beside its neighbours, as a toolbar's buttons
/// and a segmented choice do.
fn inline(node: &ViewNode) -> bool {
    match &node.kind {
        ViewKind::Button { .. } => true,
        ViewKind::Input { value, choices, .. } => form::segmented(value, choices),
        ViewKind::DatePicker { .. } | ViewKind::Picker { .. } => true,
        _ => false,
    }
}

/// Draw `node` in a run that wraps, on the next line when it drew too wide
/// last frame for what's left of this one. Each node draws in a scope of
/// its own, which egui's wrapping never moves, so the run wraps here.
fn wrapped(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let key = kit.id(&node.id).with("inline-width");
    let known: Option<f32> = ui.data(|data| data.get_temp(key));
    let starts = ui.cursor().left() <= ui.max_rect().left() + 0.5;
    let room = ui.available_size_before_wrap().x;
    if !starts && known.is_some_and(|width| width > room) {
        ui.end_row();
    }
    let width = ui
        .scope(|ui| self::node(ui, node, kit))
        .response
        .rect
        .width();
    if known.is_none_or(|known| (known - width).abs() > 0.5) {
        ui.data_mut(|data| data.insert_temp(key, width));
        if !starts && width > room {
            // It belongs on the next line: lay the run out again.
            ui.ctx().request_discard("a wrapped run measured a node");
        } else {
            ui.ctx().request_repaint();
        }
    }
}

/// Whether `node` ends a row of a value's fields, such as a due date, a
/// status and the button for the rest, or is a line you type in.
fn field(node: &ViewNode) -> bool {
    match &node.kind {
        ViewKind::DatePicker { .. } | ViewKind::Picker { .. } => true,
        ViewKind::Button { .. } => node
            .children
            .iter()
            .any(|child| matches!(child.kind, ViewKind::Menu { .. })),
        ViewKind::Editable { style, .. } => *style == app_core::EditableStyle::Line,
        _ => false,
    }
}

/// Draw a panel's children from top to bottom, with each run of inline
/// nodes on one row (except on Settings pages, where each setting stacks
/// cleanly on its own line with its label).
fn children(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    let settings = matches!(kit.place, Place::Settings(_));
    let sidebar = kit.in_sidebar();
    let panel = matches!(kit.place, Place::Panel(_));
    let ends = kit.ends;
    if kit.settings_list {
        ui.spacing_mut().item_spacing.y = SPACE_0;
        let mut drew_visible = false;
        for (index, child) in nodes.iter().enumerate() {
            kit.ends = ends
                && nodes[index + 1..]
                    .iter()
                    .all(|node| matches!(node.kind, ViewKind::Popover { .. }));
            if kit
                .view
                .is_some_and(|view| view.is_attached_panel(&child.id))
            {
                continue;
            }
            if matches!(child.kind, ViewKind::Popover { .. }) {
                self::node(ui, child, kit);
                continue;
            }
            if drew_visible {
                kit::separator::hline(ui);
            }
            drew_visible = true;
            let is_row = matches!(
                &child.kind,
                ViewKind::Input {
                    value: InputValue::Checkbox(_) | InputValue::Choice(_),
                    ..
                } | ViewKind::Text(_)
            );
            let prev_list = kit.settings_list;
            let prev_row = kit.in_settings_row;
            kit.settings_list = false;
            kit.in_settings_row = is_row;
            if is_row {
                kit::ListRow::show(ui, |ui| {
                    self::node(ui, child, kit);
                });
            } else {
                // kit-ok: settings list custom row padding
                Frame::new()
                    .inner_margin(margin_xy(SPACE_16, SPACE_12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = SPACE_12;
                        self::node(ui, child, kit);
                    });
            }
            kit.settings_list = prev_list;
            kit.in_settings_row = prev_row;
        }
        return;
    }
    if settings {
        ui.spacing_mut().item_spacing.y = SPACE_12;
    } else if sidebar {
        ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
    }
    let mut index = 0;
    while index < nodes.len() {
        // A popover floats, so it takes no room under what it follows.
        kit.ends = ends
            && nodes[index + 1..]
                .iter()
                .all(|node| matches!(node.kind, ViewKind::Popover { .. }));
        if kit
            .view
            .is_some_and(|view| view.is_attached_panel(&nodes[index].id))
        {
            index += 1;
            continue;
        }
        let run = if settings {
            0
        } else if panel {
            let row = panel::row(&nodes[index..]);
            if row > 0 {
                panel::draw_row(ui, &nodes[index..index + row], kit);
                index += row;
                continue;
            }
            0
        } else {
            nodes[index..]
                .iter()
                .take_while(|node| inline(node))
                .count()
        };
        if run > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_inline;
                for child in &nodes[index..index + run] {
                    wrapped(ui, child, kit);
                }
            });
            index += run;
        } else {
            // In the sidebar, text over a list titles it, and a list that
            // no text titles shows its own label as its title, as the
            // legacy sidebar's Views and Folders did.
            let list_next = matches!(
                nodes.get(index + 1).map(|node| &node.kind),
                Some(ViewKind::List { .. })
            );
            match &nodes[index].kind {
                ViewKind::Text(text) if sidebar && list_next => {
                    if index > 0 {
                        ui.add_space(SPACE_12);
                    }
                    let list = &nodes[index + 1];
                    let id = sidebar_section_id(kit, &list.id);
                    let open = ui
                        .push_id(("sidebar-section", &list.id), |ui| {
                            sidebar_label(ui, id, text)
                        })
                        .inner;
                    if open {
                        self::node(ui, list, kit);
                    }
                    index += 2;
                    continue;
                }
                ViewKind::List { label, .. } => {
                    // A list of one item that bears the list's name, such
                    // as Home, names itself.
                    let named_by_item = matches!(
                        nodes[index].children.as_slice(),
                        [only] if matches!(&only.kind, ViewKind::Item { label: item, .. } if item == label)
                    );
                    let open = if sidebar && !named_by_item {
                        if index > 0 {
                            ui.add_space(SPACE_12);
                        }
                        let list = &nodes[index];
                        let id = sidebar_section_id(kit, &list.id);
                        ui.push_id(("sidebar-section", &list.id), |ui| {
                            sidebar_label(ui, id, label)
                        })
                        .inner
                    } else {
                        true
                    };
                    if open {
                        self::node(ui, &nodes[index], kit);
                    }
                }
                // Text under a row of fields is about them, so it lines up
                // with what they show.
                ViewKind::Text(_)
                    if !settings && !sidebar && index > 0 && field(&nodes[index - 1]) =>
                {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(edit::CHIP_INSET);
                        ui.vertical(|ui| self::node(ui, &nodes[index], kit));
                    });
                }
                // A section stands apart from what comes before it.
                ViewKind::Section { .. } if index > 0 => {
                    ui.add_space(heading::SECTION_GAP * 2.0);
                    // Under text you edit in place, it starts where that
                    // text does.
                    let edited = !settings
                        && !sidebar
                        && !kit.side
                        && nodes[..index]
                            .iter()
                            .any(|node| matches!(node.kind, ViewKind::Editable { .. }));
                    if edited {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(edit::TEXT_INSET);
                            ui.vertical(|ui| self::node(ui, &nodes[index], kit));
                        });
                    } else {
                        self::node(ui, &nodes[index], kit);
                    }
                }
                // A popover floats, so it takes no room among the others.
                ViewKind::Popover { .. } => {
                    self::node(ui, &nodes[index], kit);
                    ui.add_space(-ui.spacing().item_spacing.y);
                }
                _ if heading::is_section(&nodes[index], kit) => {
                    ui.add_space(heading::SECTION_GAP);
                    self::node(ui, &nodes[index], kit);
                    ui.add_space(-heading::SECTION_GAP.min(ui.spacing().item_spacing.y));
                }
                _ => self::node(ui, &nodes[index], kit),
            }
            index += 1;
        }
    }
}

/// The children of the view's own panel, but a side panel: a pill or a
/// conversation's name first stands centered at the top in place of the
/// page's title.
fn page_children(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    if let Some(name) = conversation_name(kit.place, nodes) {
        ui.vertical_centered(|ui| avatar::name(ui, name));
        ui.add_space(crate::theme::spacing(ui.ctx()).gap_stack);
        over_conversation(ui, &nodes[1..], kit);
        return;
    }
    match nodes.split_first() {
        Some((first, _)) if back_to(kit.place, first).is_some() => {
            over_conversation(ui, nodes, kit);
        }
        Some((first, rest)) if matches!(first.kind, ViewKind::Pill { .. }) => {
            ui.vertical_centered(|ui| node(ui, first, kit));
            ui.add_space(crate::theme::spacing(ui.ctx()).gap_stack);
            over_conversation(ui, rest, kit);
        }
        _ => over_conversation(ui, nodes, kit),
    }
}

/// Where `node` goes back to: a button for what's before, which comes first
/// on a run's page in Chat or Orbs.
fn back_to<'a>(place: Place, node: &'a ViewNode) -> Option<&'a str> {
    match (&node.kind, place) {
        (ViewKind::Button { label }, Place::Page(app_core::CHAT_PAGE | app_core::ORBS_PAGE))
            if node.icon == Some(ButtonIcon::Previous) =>
        {
            Some(label)
        }
        _ => None,
    }
}

/// The button back to `to`, as Settings has one back to its plugins, with
/// its arrow in line with what's under it.
fn back(ui: &mut Ui, node: &ViewNode, to: &str, kit: &mut Kit) {
    let lang = crate::common::lang(ui.ctx());
    let row = ui.available_rect_before_wrap();
    let inset = egui::vec2(Size::Sm.padding().1, 0.0);
    let builder = UiBuilder::new()
        .id_salt("back")
        .max_rect(egui::Rect::from_min_max(row.min - inset, row.max));
    let mut line = ui.new_child(builder);
    let button = Button::new(to)
        .icon(crate::icons::BACK)
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .show(&mut line);
    ui.advance_cursor_after_rect(line.min_rect().intersect(row));
    let name = app_core::format_in!(lang, "Back to {to}", "Retour à {to}", "Volver a {to}");
    ui.ctx()
        .accesskit_node_builder(button.id, |node| node.set_label(name));
    if button.clicked() {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
}

/// `nodes` as [`children`] draws them, with what's over a conversation in
/// line with its column.
fn over_conversation(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    let talk = nodes
        .iter()
        .position(|node| matches!(node.kind, ViewKind::Conversation { .. }))
        .unwrap_or(0);
    let (over, rest) = nodes.split_at(talk);
    if !over.is_empty() {
        let available = ui.available_rect_before_wrap();
        let builder = egui::UiBuilder::new()
            .max_rect(conversation::column(available))
            .layout(egui::Layout::top_down(egui::Align::Min));
        let mut column = ui.new_child(builder);
        children(&mut column, over, kit);
        let height = column.min_rect().height();
        // A part with nothing to show takes no room.
        if height > 0.0 {
            ui.allocate_exact_size(egui::vec2(available.width(), height), egui::Sense::hover());
        }
    }
    children(ui, rest, kit);
}

fn node(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    ui.push_id(&node.id, |ui| match &node.kind {
        ViewKind::Panel { label } => {
            if kit
                .view
                .is_some_and(|view| view.is_attached_panel(&node.id))
            {
                return;
            }
            if kit.view.is_some_and(|view| view.is_pill_strip(&node.id)) {
                edit::pill_strip(ui, node, kit);
                return;
            }
            kit.depth += 1;
            if kit.depth == 1 {
                // The view's own panel is the page, so it draws no box.
                let mut builder = UiBuilder::new().accessibility_role(Role::Group);
                if let Some(label) = label.as_deref() {
                    builder = builder.accessibility_label(label);
                }
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(ui.available_width());
                    let side =
                        node.children
                            .split_last()
                            .and_then(|(side, rest)| match &side.kind {
                                ViewKind::SidePanel { label, width } => {
                                    Some((side, rest, label.as_str(), *width))
                                }
                                _ => None,
                            });
                    match side {
                        Some((side, rest, label, width)) => {
                            avatar::page_with_side_panel(ui, rest, side, (label, width), kit);
                        }
                        None => {
                            let prev_list = kit.settings_list;
                            if matches!(kit.place, Place::Settings(_)) {
                                kit.settings_list = true;
                            }
                            ui.vertical(|ui| page_children(ui, &node.children, kit));
                            kit.settings_list = prev_list;
                        }
                    }
                });
            } else if label.is_none() && kit.in_popover {
                // A borderless grouping panel inside a popover draws no card box.
                ui.vertical(|ui| children(ui, &node.children, kit));
            } else {
                boxed(ui, Role::Group, label.as_deref(), |ui| {
                    children(ui, &node.children, kit);
                });
            }
            kit.depth -= 1;
        }
        ViewKind::Text(text) if kit.in_sidebar() => {
            // Other text in the sidebar is a muted line, as the legacy
            // sidebar's "No chats yet."
            let palette = Palette::of(ui.ctx());
            ui.horizontal(|ui| {
                ui.add_space(SPACE_12);
                ui.label(
                    RichText::new(text)
                        .size(crate::theme::BODY_SIZE)
                        .color(palette.muted_foreground),
                );
            });
        }
        ViewKind::Text(text) if kit.quiet => conversation::quiet_line(ui, text),
        ViewKind::Text(text) => {
            ui.label(text);
        }
        ViewKind::Markdown(text) if matches!(kit.place, Place::Panel(_)) => {
            panel::long_text(ui, node, text, kit);
        }
        ViewKind::Markdown(text) => {
            if let Some(url) = markdown::show(ui, text) {
                kit.follow_link(&node.id, &url);
            }
        }
        ViewKind::Button { label } => match back_to(kit.place, node) {
            Some(to) => back(ui, node, to, kit),
            None => {
                let place = kit.place;
                if let (true, Place::Sidebar(page)) = (kit.in_popover, place) {
                    kit.place = Place::Page(page);
                }
                menu::button(ui, node, label, kit);
                kit.place = place;
            }
        },
        ViewKind::Heading { .. } => heading::heading(ui, node, kit),
        ViewKind::Empty { .. } => heading::empty(ui, node, kit),
        ViewKind::List {
            label,
            reorder,
            selected,
            opens_on_click,
        } => {
            let options = rows::ListOptions {
                label,
                reorder: *reorder,
                selected: selected.as_deref(),
                opens_on_click: *opens_on_click,
            };
            rows::list(ui, node, &options, kit);
        }
        ViewKind::Board { label } => board::board(ui, node, label, kit),
        ViewKind::Split { first_width } => split(ui, node, *first_width, kit),
        // Only the view's own panel holds one, which lays it out.
        ViewKind::SidePanel { .. } => {}
        ViewKind::Avatar(look) => avatar::large(ui, look),
        ViewKind::Pill { .. } => avatar::pill(ui, node, kit),
        ViewKind::Conversation { label } => conversation::conversation(ui, node, label, kit),
        ViewKind::Message { .. } => conversation::message(ui, node, kit),
        ViewKind::Activity { .. } => conversation::activity(ui, node, kit),
        ViewKind::Composer {
            label,
            value,
            send,
            stop,
        } => {
            let parts = conversation::ComposerParts {
                label,
                value,
                send,
                stop: stop.as_deref(),
            };
            conversation::composer(ui, node, &parts, kit);
        }
        ViewKind::Calendar { label, mode, date } => {
            calendar::calendar(ui, node, label, *mode, date, kit);
        }
        ViewKind::VirtualList { label, rows } => {
            rows::virtual_list(ui, node, label, *rows, kit);
        }
        ViewKind::Table { label, columns } => rows::table(ui, node, label, columns, kit),
        ViewKind::Form {
            label,
            submit,
            required,
        } => form::form(ui, node, (label, submit, required), kit),
        ViewKind::Input {
            value: app_core::InputValue::Choice(_),
            ..
        } if kit.side => form::setting(ui, node, kit),
        ViewKind::Input { .. } => form::input(ui, node, kit),
        ViewKind::NameField { label, value } => form::name_field(ui, node, label, value, kit),
        ViewKind::Editable {
            label,
            value,
            style,
            focus,
            icon,
        } => edit::editable(ui, node, (label, value, *style, *focus, *icon), kit),
        ViewKind::DatePicker { label, value } => {
            edit::date_picker(ui, node, label, value.as_deref(), kit);
        }
        ViewKind::Picker {
            label,
            options,
            chosen,
        } => edit::picker(ui, node, label, (options, chosen.as_deref()), kit),
        ViewKind::GroupedPicker { .. } => grouped_picker::grouped_picker(ui, node, kit),
        // Their list, table, board or menu draws them, and the view draws
        // its popovers over the rest.
        ViewKind::Column { width } => column::column(ui, node, *width, kit),
        ViewKind::Section { title, count, open } => {
            column::section(ui, node, (title, *count, *open), kit);
        }
        ViewKind::LinkRow {
            title,
            subtitle,
            state,
            chip,
            detail,
        } => {
            let parts = column::RowParts {
                title,
                subtitle: subtitle.as_deref(),
                state: *state,
                chip: chip.as_deref(),
                detail: detail.as_deref(),
            };
            column::link_row(ui, node, &parts, kit);
        }
        // Noura draws these and answers them itself, so the plugin hears
        // nothing of what you do in them.
        ViewKind::Host(app_core::HostKind::Waiting) => {
            let scope = match kit.place {
                Place::Page(page) => kit.app.waiting_scope(page),
                _ => app_core::WaitingScope::All,
            };
            crate::waiting::list(ui, kit.app, &scope);
        }
        ViewKind::Host(app_core::HostKind::OrbCapabilities(orb)) => {
            if node.id == "orb-routines" {
                crate::orb_capabilities::routines(ui, kit.app, orb);
            } else {
                crate::orb_capabilities::controls(ui, kit.app, orb);
            }
        }
        ViewKind::Host(app_core::HostKind::BrowserPane(run)) => {
            crate::browser_pane::part(ui, kit.app, run);
        }
        ViewKind::Host(app_core::HostKind::RunLocation(run)) => {
            kit.popup_open |= crate::location::run_chip(ui, kit.app, run);
        }
        ViewKind::Host(app_core::HostKind::ComposerLocation) => {
            kit.popup_open |= crate::location::composer_chip(ui, kit.app, &node.id);
        }
        ViewKind::Popover { .. }
        | ViewKind::Item { .. }
        | ViewKind::Row { .. }
        | ViewKind::BoardColumn { .. }
        | ViewKind::Card { .. }
        | ViewKind::Entry { .. }
        | ViewKind::Menu { .. }
        | ViewKind::MenuItem { .. }
        | ViewKind::Separator => {}
    });
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;

    #[test]
    fn a_wide_split_keeps_room_for_its_second_pane_and_a_narrow_one_stacks_it() {
        // Wide enough for both, the list keeps its width, up to half.
        assert_eq!(
            first_pane(vec2(1000.0, 600.0), 440.0, None, false),
            (440.0, false)
        );
        assert_eq!(
            first_pane(vec2(700.0, 600.0), 440.0, None, false),
            (350.0, false)
        );
        // It keeps that width with nothing beside it.
        assert_eq!(
            first_pane(vec2(1000.0, 600.0), 440.0, None, true),
            (440.0, false)
        );
        // Narrower, the details go under the list, which takes half the
        // height at most and no more than it holds.
        assert_eq!(
            first_pane(vec2(420.0, 600.0), 440.0, Some(900.0), false),
            (300.0, true)
        );
        assert_eq!(
            first_pane(vec2(420.0, 600.0), 440.0, Some(180.0), false),
            (180.0, true)
        );
        // With nothing under it, the list takes the page.
        assert_eq!(
            first_pane(vec2(420.0, 600.0), 440.0, Some(180.0), true),
            (600.0, true)
        );
    }

    #[test]
    fn a_section_heading_names_only_noura_s_own_conversations() {
        let node = |id: &str, kind| ViewNode {
            id: id.to_owned(),
            kind,
            icon: None,
            children: Vec::new(),
        };
        let nodes = [
            node(
                "name",
                ViewKind::Heading {
                    text: "Support".to_owned(),
                    level: app_core::HeadingLevel::Section,
                    detail: None,
                    icon: None,
                },
            ),
            node(
                "talk",
                ViewKind::Conversation {
                    label: "Support".to_owned(),
                },
            ),
        ];
        for page in [app_core::CHAT_PAGE, app_core::ORBS_PAGE] {
            assert_eq!(
                conversation_name(Place::Page(page), &nodes),
                Some("Support")
            );
        }
        for place in [
            Place::Page("plugin:helpdesk:chat"),
            Place::Sidebar(app_core::CHAT_PAGE),
            Place::Settings("helpdesk"),
        ] {
            assert_eq!(conversation_name(place, &nodes), None, "{place:?}");
        }
    }
}
