//! The tab bar: one tab per open file or page, each with a close button.
//! `app-core` owns the tabs; this draws them and sends it clicks and keys.
//!
//! The active tab is the top of the page under it: the page's own fill,
//! rounded at the top, open at the bottom, where the row's hairline stops
//! for it, so tab and page read as one sheet. The other tabs sit on the
//! row with no box, a faint fill under the pointer and a thin line between
//! neighbours.
//!
//! Tabs share the row evenly between their narrowest and widest. Past
//! their narrowest the row scrolls, with a trackpad or a mouse wheel and
//! no scroll bar, and a button at its end lists every tab. The active tab
//! scrolls into sight when it changes, when the row's width changes and
//! when a tab closes.
//!
//! You reorder tabs by dragging them. The row is also the window's title
//! bar, whose empty part moves the window, so a tab takes its own drags:
//! a tab that only took clicks would leave the drag to the title bar under
//! it, and the window would move. A tab dragged near either end of a row
//! that scrolls scrolls it that way.

use app_core::{App, TabId};
use egui::{
    Align2, CornerRadius, DragAndDrop, Event, EventFilter, FontId, Id, Key, Rect, Response,
    ScrollArea, Sense, Stroke, StrokeKind, TextWrapMode, Ui, UiBuilder, ViewportId, WidgetInfo,
    WidgetText,
    accesskit::{Action, Role},
    containers::scroll_area::ScrollBarVisibility,
    pos2, vec2,
};

use crate::common::NodeBounds;
use crate::kit::{MenuItem, Popover, menu_label};
use crate::theme::{
    BODY_SIZE, HAIRLINE, ICON_SMALL, ICON_XS, Palette, ROW_HEIGHT, SPACE_0, SPACE_2, SPACE_4,
    SPACE_6, SPACE_12, Spacing, control_radius, control_sm_radius,
};

/// The height of the tab bar.
pub(crate) const BAR_HEIGHT: f32 = 36.0;
/// The space above a tab: tabs stand on the row's bottom edge.
const TAB_TOP: f32 = 6.0;
/// A tab's narrowest and widest. Tabs share the row evenly between them.
/// At its narrowest a tab still shows the start of its name.
pub(crate) const TAB_MIN_WIDTH: f32 = 100.0;
pub(crate) const TAB_MAX_WIDTH: f32 = 168.0;
/// The space before a tab's name and after its close button.
const TAB_PADDING: f32 = SPACE_12;
const CLOSE_SIZE: f32 = 20.0;
/// The room the button that lists every tab takes at the row's end.
const LIST_WIDTH: f32 = 32.0;
/// The room the New tab (`+`) button takes after the tabs.
const NEW_TAB_WIDTH: f32 = 32.0;
/// Width of each Back/Forward history button and the gap between them.
/// Sized to `ROW_HEIGHT` (28 px) so a 3 px focus halo fits inside the 36 px bar.
const NAV_BTN_SIZE: f32 = ROW_HEIGHT;
const NAV_GAP: f32 = Spacing::DESKTOP.gap_tight;
const NAV_BLOCK_WIDTH: f32 = NAV_BTN_SIZE * 2.0 + NAV_GAP;
/// How near either end of the row a dragged tab scrolls it, and how fast
/// at the very end, in points a second.
const EDGE: f32 = 48.0;
const EDGE_SPEED: f32 = 900.0;

/// What the tab bar remembers between frames.
#[derive(Default)]
pub(crate) struct TabBarView {
    /// The tab that takes Tab focus, after arrow keys move it.
    focus: Option<TabId>,
    /// Give `focus` keyboard focus on the next frame.
    grab: bool,
    /// The tab that was active last frame: a newly active tab scrolls
    /// into sight.
    shown_active: Option<TabId>,
    /// How wide the scrolling part of the row was last frame, and how
    /// many tabs it held: when either changes, the active tab scrolls back
    /// into sight.
    shown_width: f32,
    shown_count: usize,
    /// Scroll the active tab into sight on the next frame, as after you
    /// pick it from the list of every tab.
    reveal: bool,
}

fn tab_id(tab: TabId) -> Id {
    Id::unique(("tab", tab))
}

/// The tab you're dragging to a new place, as egui's drag-and-drop
/// payload. egui drops the payload when you press Escape.
struct Dragged {
    /// The window the drag started in. Windows share the payload, and each
    /// numbers its own tabs.
    viewport: ViewportId,
    id: TabId,
    from: usize,
}

/// Whether one of the tabs has keyboard focus.
pub(crate) fn has_focus(ctx: &egui::Context, app: &App) -> bool {
    ctx.memory(|memory| memory.focused())
        .is_some_and(|focused| app.tabs().iter().any(|tab| tab_id(tab.id()) == focused))
}

/// Keys the bar takes while one of its tabs has focus.
const KEY_FILTER: EventFilter = EventFilter {
    tab: false,
    horizontal_arrows: true,
    vertical_arrows: false,
    escape: false,
};

enum Move {
    To(usize),
    Close,
}

/// Take the bar's keys out of this frame's input: arrows, Home and End
/// move between tabs, and Delete or Backspace close the focused one.
fn take_key(ui: &Ui, index: usize, count: usize) -> Option<Move> {
    let last = count - 1;
    ui.input_mut(|input| {
        let mut found = None;
        input.events.retain(|event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            if modifiers.any() {
                return true;
            }
            let action = match key {
                Key::ArrowRight => Move::To(if index == last { 0 } else { index + 1 }),
                Key::ArrowLeft => Move::To(if index == 0 { last } else { index - 1 }),
                Key::Home => Move::To(0),
                Key::End => Move::To(last),
                Key::Delete | Key::Backspace => Move::Close,
                _ => return true,
            };
            found = Some(action);
            false
        });
        found
    })
}

/// A tab as its strip draws it.
pub(crate) struct Shown {
    pub(crate) id: TabId,
    pub(crate) title: String,
    pub(crate) preview: bool,
}

/// Draw the tab bar's tabs in `ui`'s row, up to `end`. Returns where the
/// active tab drew, which the row's hairline leaves open.
pub(crate) fn show(ui: &mut Ui, app: &mut App, view: &mut TabBarView, end: f32) -> Option<Rect> {
    let lang = app.lang();
    let tabs: Vec<Shown> = app
        .tabs()
        .iter()
        .map(|tab| Shown {
            id: tab.id(),
            title: crate::common::tab_title(tab, lang),
            preview: tab.is_preview(),
        })
        .collect();
    let palette = Palette::of(ui.ctx());
    let row = ui.max_rect();
    let can_go_back = app.can_go_back();
    let can_go_forward = app.can_go_forward();
    let (nav_rect, _) = ui.allocate_exact_size(vec2(NAV_BLOCK_WIDTH, row.height()), Sense::hover());
    let back_rect = Rect::from_min_size(
        pos2(nav_rect.left(), row.top()),
        vec2(NAV_BTN_SIZE, row.height()),
    );
    let forward_rect = Rect::from_min_size(
        pos2(back_rect.right() + NAV_GAP, row.top()),
        vec2(NAV_BTN_SIZE, row.height()),
    );
    let go_back = nav_button(
        ui,
        back_rect,
        crate::icons::CARET_LEFT,
        lang.pick("Back", "Précédent", "Atrás"),
        can_go_back,
        &palette,
    );
    let go_forward = nav_button(
        ui,
        forward_rect,
        crate::icons::CARET_RIGHT,
        lang.pick("Forward", "Suivant", "Adelante"),
        can_go_forward,
        &palette,
    );
    let pages: Vec<(String, String)> = app
        .all_pages()
        .into_iter()
        .map(|page| {
            (
                page.id.clone(),
                crate::common::page_title(&page.id, &page.title, lang),
            )
        })
        .collect();
    if tabs.is_empty() {
        *view = TabBarView::default();
        let rect = Rect::from_min_size(
            pos2(ui.cursor().left(), row.top()),
            vec2(NEW_TAB_WIDTH, row.height()),
        );
        if let Some(page_id) = new_tab_button(ui, app, rect, &pages, &palette) {
            app.open_page_in_new_tab(&page_id);
        }
        if go_back {
            app.go_back();
        } else if go_forward {
            app.go_forward();
        }
        return None;
    }
    let active = app.active_tab().map(app_core::Tab::id);
    if view
        .focus
        .is_some_and(|focus| !tabs.iter().any(|tab| tab.id == focus))
    {
        view.focus = None;
    }

    // A tab has keyboard focus when its own widget does, or when a screen
    // reader asks to focus it.
    let focused = ui.input(|input| {
        tabs.iter()
            .position(|tab| input.has_accesskit_action_request(tab_id(tab.id), Action::Focus))
    });
    let focused = focused.or_else(|| {
        let focused = ui.memory(|memory| memory.focused())?;
        tabs.iter().position(|tab| tab_id(tab.id) == focused)
    });
    if focused.is_none() && !view.grab {
        // The keyboard left the bar; Tab comes back to the active tab.
        view.focus = None;
    }
    let closable = tabs.len() > 1;
    let mut close = None;
    if let Some(index) = focused {
        view.focus = Some(tabs[index].id);
        match take_key(ui, index, tabs.len()) {
            Some(Move::To(target)) => {
                view.focus = Some(tabs[target].id);
                view.grab = true;
            }
            Some(Move::Close) if closable => close = Some((index, true)),
            Some(Move::Close) | None => {}
        }
    }
    // Like the legacy tab bar, only one tab takes Tab focus: the focused
    // one, else the active one, else the first.
    let tab_stop = view.focus.or(active).unwrap_or(tabs[0].id);

    let mut activate = None;
    let mut keep = None;
    let mut moved = None;
    let mut open_side = None;
    let mut active_rect = None;
    let mut last_tab_right = ui.cursor().left();
    // Tabs share the row evenly, as wide as they may be, and no narrower
    // than their narrowest: past that, the row scrolls, and its end holds
    // the New tab button and the button that lists every tab.
    let row_width = (end - ui.cursor().left()).max(0.0);
    let room_for_tabs = (row_width - NEW_TAB_WIDTH).max(0.0);
    let overflows = tabs.len() as f32 * TAB_MIN_WIDTH > room_for_tabs;
    let strip_width = if overflows {
        (room_for_tabs - LIST_WIDTH).max(0.0)
    } else {
        room_for_tabs
    };
    let width = (strip_width / tabs.len() as f32).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
    let reveal = view.reveal
        || view.shown_active != active
        || view.shown_width != strip_width
        || view.shown_count != tabs.len();
    // A dragged tab drops anywhere along the row, the empty part after
    // the last tab and the list button included.
    let drop_zone = Rect::from_x_y_ranges(ui.cursor().left()..=end, ui.max_rect().y_range());
    let viewport = ui.ctx().viewport_id();
    let dragged = DragAndDrop::payload::<Dragged>(ui.ctx()).filter(|dragged| {
        dragged.viewport == viewport
            && tabs
                .get(dragged.from)
                .is_some_and(|tab| tab.id == dragged.id)
    });
    let builder = UiBuilder::new()
        .accessibility_role(Role::TabList)
        .accessibility_label(lang.pick("Tabs", "Onglets", "Pestañas"));
    // The list's bounds are the part of the row that shows.
    ui.bounded_scope_by(builder, |ui| {
        // A mouse wheel moves the tabs sideways, as the bar scrolls no
        // other way.
        ui.style_mut().always_scroll_the_only_direction = true;
        let scrolled = ScrollArea::horizontal()
            .id_salt("tab-bar")
            .max_width(strip_width)
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_0;
                    let mut drawn_tabs: Vec<(Rect, bool)> = Vec::with_capacity(tabs.len());
                    for (index, tab) in tabs.iter().enumerate() {
                        let is_tab_stop = tab.id == tab_stop;
                        let is_active = Some(tab.id) == active;
                        let look = Look {
                            active: is_active,
                            tab_stop: is_tab_stop,
                            dragging: dragged.as_ref().is_some_and(|d| d.id == tab.id),
                            closable,
                        };
                        let drawn = draw_tab(ui, tab, width, look, &palette);
                        drawn.tab.dnd_set_drag_payload(Dragged {
                            viewport,
                            id: tab.id,
                            from: index,
                        });
                        if is_active {
                            if reveal {
                                drawn.tab.scroll_to_me(None);
                            }
                            active_rect = Some(drawn.rect.intersect(ui.clip_rect()));
                        }
                        drawn_tabs.push((drawn.rect, is_active || drawn.hovered));
                        last_tab_right = drawn.rect.right();
                        if view.grab && Some(tab.id) == view.focus {
                            drawn.tab.request_focus();
                            drawn.tab.scroll_to_me(None);
                        }
                        if drawn.tab.has_focus() {
                            let id = drawn.tab.id;
                            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, KEY_FILTER));
                        }
                        let close_clicked = drawn.close.is_some_and(|close| close.clicked());
                        if closable && (drawn.tab.middle_clicked() || close_clicked) {
                            close = Some((index, false));
                        } else if drawn.tab.clicked() {
                            activate = Some(tab.id);
                            if drawn.tab.double_clicked() {
                                keep = Some(tab.id);
                            }
                        }
                        let open_side_label = lang.pick(
                            "Open in side panel",
                            "Ouvrir dans le panneau latéral",
                            "Abrir en el panel lateral",
                        );
                        let close_label = lang.pick("Close", "Fermer", "Cerrar");
                        let menu_width = MenuItem::new(open_side_label)
                            .measure(ui)
                            .max(MenuItem::new(close_label).measure(ui))
                            .max(160.0)
                            .ceil()
                            + crate::theme::SPACE_8;
                        Popover::context_menu(&drawn.tab)
                            .width(menu_width)
                            .show(|ui| {
                                if MenuItem::new(open_side_label)
                                    .role(Role::Button)
                                    .show(ui)
                                    .clicked()
                                {
                                    open_side = Some(tab.id);
                                    ui.close();
                                }
                                if closable
                                    && MenuItem::new(close_label)
                                        .role(Role::Button)
                                        .show(ui)
                                        .clicked()
                                {
                                    close = Some((index, false));
                                    ui.close();
                                }
                            });
                    }
                    // A thin line between two quiet tabs; none beside the
                    // active tab or the one under the pointer.
                    for pair in drawn_tabs.windows(2) {
                        let [(left, left_lit), (_, right_lit)] = pair else {
                            continue;
                        };
                        if *left_lit || *right_lit {
                            continue;
                        }
                        let x = left.right();
                        let middle = (left.top() + left.bottom()) / 2.0;
                        ui.painter().vline(
                            x,
                            (middle - 8.0)..=(middle + 8.0),
                            Stroke::new(HAIRLINE, palette.sidebar_border),
                        );
                    }
                    if let Some(dragged) = &dragged {
                        scroll_near_ends(ui, drop_zone);
                        let rects: Vec<Rect> = drawn_tabs.iter().map(|(rect, _)| *rect).collect();
                        moved = drop_dragged(ui, dragged, &rects, drop_zone, &palette);
                    }
                });
            });
        ((), scrolled.inner_rect)
    });
    let new_tab_left = if overflows {
        end - LIST_WIDTH - NEW_TAB_WIDTH
    } else {
        (last_tab_right + 2.0).min(end - NEW_TAB_WIDTH)
    };
    let new_tab_rect = Rect::from_min_max(
        pos2(new_tab_left, row.top()),
        pos2(new_tab_left + NEW_TAB_WIDTH, row.bottom()),
    );
    let open_new_page = new_tab_button(ui, app, new_tab_rect, &pages, &palette);
    let picked = if overflows {
        let button = Rect::from_min_max(pos2(end - LIST_WIDTH, row.top()), pos2(end, row.bottom()));
        list_button(ui, button, &tabs, active, &palette)
    } else {
        None
    };
    view.grab = false;
    view.shown_active = active;
    view.shown_width = strip_width;
    view.shown_count = tabs.len();
    view.reveal = picked.is_some();

    if go_back {
        app.go_back();
    } else if go_forward {
        app.go_forward();
    } else if let Some(page_id) = open_new_page {
        app.open_page_in_new_tab(&page_id);
    }
    if let Some(id) = activate.or(picked) {
        app.activate_tab(id);
    }
    if let Some((id, index)) = moved {
        app.move_tab(id, index);
    }
    if let Some(id) = keep {
        app.keep_tab(id);
    }
    if let Some(id) = open_side {
        app.open_tab_in_side_panel(id);
    }
    if let Some((index, from_keyboard)) = close {
        app.close_tab(tabs[index].id);
        // The keyboard stays in the bar, on the tab that takes the closed
        // one's place.
        let remaining = app.tabs();
        view.focus = remaining
            .get(index.min(remaining.len().saturating_sub(1)))
            .map(app_core::Tab::id);
        view.grab = from_keyboard && view.focus.is_some();
    }
    active_rect
}

/// Draw the tab row's hairline along `row`'s bottom, open under the active
/// tab at `active`, so the tab and the page under it read as one sheet.
pub(crate) fn hairline(ui: &Ui, row: Rect, active: Option<Rect>) {
    let palette = Palette::of(ui.ctx());
    let y = row.bottom() - 0.5;
    let stroke = Stroke::new(HAIRLINE, palette.sidebar_border);
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(row);
    match active.filter(|tab| tab.width() > 0.0) {
        Some(tab) => {
            painter.hline(row.left()..=tab.left(), y, stroke);
            painter.hline(tab.right()..=row.right(), y, stroke);
        }
        None => {
            painter.hline(row.x_range(), y, stroke);
        }
    }
}

/// While a tab is dragged over the row, mark the gap it would drop into
/// with a line, and on release return the tab and its new index. `tabs`
/// is where each tab drew. A gap beside the dragged tab moves nothing and
/// shows no line.
fn drop_dragged(
    ui: &Ui,
    dragged: &Dragged,
    tabs: &[Rect],
    drop_zone: Rect,
    palette: &Palette,
) -> Option<(TabId, usize)> {
    let pointer = ui.input(|input| input.pointer.latest_pos())?;
    if !drop_zone.contains(pointer) {
        return None;
    }
    // The gap after every tab whose middle is left of the pointer. Past
    // either end of the part that shows, as over the list button, the
    // pointer counts as at that end: tabs scrolled out of sight there
    // stay where they are.
    let clip = ui.clip_rect();
    let at = pointer.x.clamp(clip.left(), clip.right());
    let gap = tabs.iter().filter(|tab| tab.center().x < at).count();
    if gap == dragged.from || gap == dragged.from + 1 {
        return None;
    }
    let first = tabs.first()?;
    let x = match gap {
        0 => first.left(),
        _ => tabs.get(gap - 1)?.right(),
    };
    ui.painter().vline(
        x.clamp(clip.left() + 1.0, clip.right() - 1.0),
        (first.top() + 4.0)..=(first.bottom() - 4.0),
        Stroke::new(2.0, palette.primary),
    );
    // The gap counts the dragged tab; its new index doesn't.
    let to = if gap > dragged.from { gap - 1 } else { gap };
    ui.input(|input| input.pointer.any_released())
        .then_some((dragged.id, to))
}

/// While a dragged tab is within `EDGE` of either end of the part of the
/// row that shows, or past it, scroll the row that way, faster the nearer
/// the end. `ui` is the scrolling row's.
fn scroll_near_ends(ui: &Ui, drop_zone: Rect) {
    let Some(pointer) = ui.input(|input| input.pointer.latest_pos()) else {
        return;
    };
    if !drop_zone.contains(pointer) {
        return;
    }
    let shown = ui.clip_rect();
    // How far into either end's band the pointer is: from the left end
    // positive, from the right negative, as egui's scroll delta moves the
    // tabs right for a positive one.
    let depth = if pointer.x < shown.left() + EDGE {
        shown.left() + EDGE - pointer.x
    } else if pointer.x > shown.right() - EDGE {
        shown.right() - EDGE - pointer.x
    } else {
        return;
    };
    let speed = EDGE_SPEED * (depth.abs() / EDGE).min(1.0);
    let dt = ui.input(|input| input.stable_dt).min(0.1);
    ui.scroll_with_delta_animation(
        vec2(depth.signum() * speed * dt, 0.0),
        egui::style::ScrollAnimation::none(),
    );
    ui.ctx().request_repaint();
}

/// Back/Forward history navigation icon button at the start of the tab bar.
fn nav_button(
    ui: &mut Ui,
    rect: Rect,
    icon: crate::icons::Icon,
    label: &str,
    enabled: bool,
    palette: &Palette,
) -> bool {
    let target = Rect::from_center_size(
        pos2(rect.center().x, rect.center().y),
        vec2(NAV_BTN_SIZE, NAV_BTN_SIZE),
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(target, Id::unique(("tab-nav", label)), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let visual = target.shrink(SPACE_2); // half-step: 24 px visual box inside 28 px target
    let painter = ui.painter();
    let corner = control_sm_radius();
    let pressed = enabled && response.is_pointer_button_down_on();
    if pressed {
        painter.rect_filled(
            visual,
            corner,
            crate::common::mix(palette.accent, palette.foreground, 0.06),
        );
    } else if enabled && response.hovered() {
        painter.rect_filled(visual, corner, palette.accent);
    }
    if enabled && response.has_focus() {
        crate::common::focus_ring(painter, visual, corner, palette);
    }
    let color = if !enabled {
        palette.muted_foreground.gamma_multiply(0.35)
    } else if response.hovered() || pressed {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let glyph = Rect::from_center_size(target.center(), vec2(ICON_SMALL, ICON_SMALL));
    crate::icons::paint(painter, icon, glyph, color, false);
    if enabled {
        response.on_hover_text(label).clicked()
    } else {
        false
    }
}

/// The `+` button after the tabs that opens a popup menu of pages to open in
/// a new tab, matching the side panel's `+` picker.
fn new_tab_button(
    ui: &mut Ui,
    app: &App,
    rect: Rect,
    pages: &[(String, String)],
    palette: &Palette,
) -> Option<String> {
    let lang = crate::common::lang(ui.ctx());
    let target = Rect::from_center_size(
        pos2(rect.center().x, rect.center().y),
        vec2(NAV_BTN_SIZE, NAV_BTN_SIZE),
    );
    let response = ui.interact(target, Id::unique("new-tab"), Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            lang.pick("New tab", "Nouvel onglet", "Nueva pestaña"),
        )
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    let open = Popover::is_trigger_open(&response);
    let visual = target.shrink(SPACE_2); // half-step: 24 px visual box inside 28 px target
    let painter = ui.painter();
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        painter.rect_filled(
            visual,
            corner,
            crate::common::mix(palette.accent, palette.foreground, 0.06),
        );
    } else if open || response.hovered() {
        painter.rect_filled(visual, corner, palette.accent);
    }
    if response.has_focus() {
        crate::common::focus_ring(painter, visual, corner, palette);
    }
    let color = if open || response.hovered() || pressed {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let icon = Rect::from_center_size(target.center(), vec2(ICON_SMALL, ICON_SMALL));
    crate::icons::paint(painter, crate::icons::PLUS, icon, color, false);
    let response = response.on_hover_text(lang.pick("New tab", "Nouvel onglet", "Nueva pestaña"));

    let mut picked = None;
    Popover::menu(&response)
        .width(220.0)
        .align(egui::RectAlign::BOTTOM_START)
        .gap(SPACE_4)
        .show(|ui| {
            menu_label(ui, lang.pick("Pages", "Pages", "Páginas"));
            for (id, title) in pages {
                let icon = crate::side_panel::page_icon(app, id);
                if MenuItem::new(title).icon(Some(icon)).show(ui).clicked() {
                    picked = Some(id.clone());
                    ui.close();
                }
            }
        });
    picked
}

/// The button at `rect`, the row's end, that lists every tab in a menu
/// while they don't all fit. Returns the tab you picked.
fn list_button(
    ui: &mut Ui,
    rect: Rect,
    tabs: &[Shown],
    active: Option<TabId>,
    palette: &Palette,
) -> Option<TabId> {
    let lang = crate::common::lang(ui.ctx());
    let target = Rect::from_center_size(
        pos2(rect.center().x, rect.center().y),
        vec2(NAV_BTN_SIZE, NAV_BTN_SIZE),
    );
    let response = ui.interact(target, Id::unique("tab-list"), Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            lang.pick("All tabs", "Tous les onglets", "Todas las pestañas"),
        )
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    let open = Popover::is_trigger_open(&response);
    let visual = target.shrink(SPACE_2); // half-step: 24 px visual box inside 28 px target
    let painter = ui.painter();
    let corner = control_sm_radius();
    let pressed = response.is_pointer_button_down_on();
    if pressed {
        painter.rect_filled(
            visual,
            corner,
            crate::common::mix(palette.accent, palette.foreground, 0.06),
        );
    } else if open || response.hovered() {
        painter.rect_filled(visual, corner, palette.accent);
    }
    if response.has_focus() {
        crate::common::focus_ring(painter, visual, corner, palette);
    }
    let color = if open || response.hovered() || pressed {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let icon = Rect::from_center_size(target.center(), vec2(ICON_SMALL, ICON_SMALL));
    crate::icons::paint(painter, crate::icons::CARET_DOWN, icon, color, false);
    let response =
        response.on_hover_text(lang.pick("All tabs", "Tous les onglets", "Todas las pestañas"));

    let mut picked = None;
    Popover::menu(&response)
        .width(280.0)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(SPACE_4)
        .show(|ui| {
            // A long list scrolls inside the window.
            let max_height = (ui.ctx().viewport_rect().height() - 120.0).max(160.0);
            ScrollArea::vertical()
                .max_height(max_height)
                .show(ui, |ui| {
                    for tab in tabs {
                        let is_active = Some(tab.id) == active;
                        let item = MenuItem::new(&tab.title).checked(is_active).show(ui);
                        if item.clicked() {
                            picked = Some(tab.id);
                            ui.close();
                        }
                    }
                });
        });
    picked
}

pub(crate) struct DrawnTab {
    pub(crate) tab: Response,
    pub(crate) close: Option<Response>,
    /// Where the tab drew, from its top to the row's bottom.
    pub(crate) rect: Rect,
    pub(crate) hovered: bool,
}

/// How a tab draws, besides its name.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub(crate) active: bool,
    /// The one tab Tab focus reaches.
    pub(crate) tab_stop: bool,
    /// You're dragging the tab to a new place.
    pub(crate) dragging: bool,
    /// Whether this tab can be closed (false when it is the only open tab).
    pub(crate) closable: bool,
}

/// One tab, `width` wide: its name, in Public Sans Italic while it's the
/// preview, and a close button that shows on the active tab and under the
/// pointer when more than one tab is open. The active tab is the page's
/// sheet; another tab has no box. Its name fades while you drag it. The
/// tab bar and the side panel's strip both draw their tabs with it.
pub(crate) fn draw_tab(
    ui: &mut Ui,
    tab: &Shown,
    width: f32,
    look: Look,
    palette: &Palette,
) -> DrawnTab {
    let lang = crate::common::lang(ui.ctx());
    let Look {
        active,
        tab_stop,
        dragging,
        closable,
    } = look;
    let mut name = egui::RichText::new(&tab.title);
    let mut font = FontId::proportional(BODY_SIZE);
    if tab.preview {
        let (italic, drawn) = crate::theme::italic_font(ui.ctx(), BODY_SIZE);
        font = italic;
        if !drawn {
            name = name.italics();
        }
    }
    let name_width = if closable {
        (width - TAB_PADDING - SPACE_6 - CLOSE_SIZE - TAB_PADDING / 2.0).max(0.0) // half-step: tab title to close button
    } else {
        (width - 2.0 * TAB_PADDING).max(0.0)
    };
    let galley = WidgetText::from(name.font(font.clone())).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        name_width,
        font,
    );
    let truncated = galley.elided;
    let (slot, _) = ui.allocate_exact_size(vec2(width, BAR_HEIGHT), Sense::hover());
    // The tab stands on the row's bottom edge.
    let rect = Rect::from_min_max(pos2(slot.left(), slot.top() + TAB_TOP), slot.max);
    // The tab takes its drags, which reorder the tabs, so the title bar
    // under it doesn't move the window.
    let sense = if tab_stop {
        Sense::click_and_drag()
    } else {
        Sense::CLICK | Sense::DRAG
    };
    let id = tab_id(tab.id);
    let label = if tab.preview {
        app_core::format_in!(
            crate::common::lang(ui.ctx()),
            "{} (preview)",
            "{} (aperçu)",
            "{} (vista previa)",
            tab.title
        )
    } else {
        tab.title.clone()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Tab, true, &label));
    ui.ctx().accesskit_node_builder(id, |node| {
        node.add_action(Action::Focus);
        node.set_selected(active);
    });
    let response = if truncated {
        response.on_hover_text(&label)
    } else {
        response
    };

    let middle = rect.center().y;
    let close = closable.then(|| {
        let close_rect = Rect::from_center_size(
            pos2(rect.right() - TAB_PADDING / 2.0 - CLOSE_SIZE / 2.0, middle),
            vec2(CLOSE_SIZE, CLOSE_SIZE),
        );
        let close = ui.interact(close_rect, id.with("close"), Sense::CLICK);
        let close_label =
            app_core::format_in!(lang, "Close {}", "Fermer {0}", "Cerrar {0}", tab.title);
        close.widget_info(|| WidgetInfo::labeled(Role::Button, true, &close_label));
        (close_rect, close)
    });
    let hovered = response.hovered() || close.as_ref().is_some_and(|(_, close)| close.hovered());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let tab_radius = control_radius().nw;
        let top = CornerRadius {
            nw: tab_radius,
            ne: tab_radius,
            sw: 0,
            se: 0,
        };
        if active {
            // The page's own fill, outlined on three sides by the row's
            // hairline, which stops under the tab.
            painter.rect_filled(rect, top, palette.background);
            let outline = Rect::from_min_max(rect.min, rect.max + vec2(0.0, 2.0));
            painter
                .with_clip_rect(rect.intersect(ui.clip_rect()))
                .rect_stroke(
                    outline,
                    top,
                    Stroke::new(HAIRLINE, palette.sidebar_border),
                    StrokeKind::Inside,
                );
        } else if response.is_pointer_button_down_on() {
            let fill = Rect::from_min_max(rect.min + vec2(2.0, 0.0), rect.max - vec2(2.0, 4.0));
            painter.rect_filled(fill, control_sm_radius(), palette.sidebar_accent);
        } else if hovered {
            let fill = Rect::from_min_max(rect.min + vec2(2.0, 0.0), rect.max - vec2(2.0, 4.0));
            painter.rect_filled(fill, control_sm_radius(), palette.accent);
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect.shrink(2.0), control_sm_radius(), palette);
        }
        let mut color = if active || hovered {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        if dragging {
            color = color.gamma_multiply(0.4);
        }
        let text =
            Align2::LEFT_CENTER.anchor_size(pos2(rect.left() + TAB_PADDING, middle), galley.size());
        painter.galley(text.min, galley, color);
        if let Some((close_rect, close)) = &close
            && (active || hovered)
        {
            let close_pressed = close.is_pointer_button_down_on();
            let color = if close.hovered() || close_pressed {
                palette.foreground
            } else {
                palette.muted_foreground
            };
            if close_pressed {
                painter.rect_filled(
                    *close_rect,
                    control_sm_radius(),
                    crate::common::mix(palette.accent, palette.foreground, 0.08),
                );
            } else if close.hovered() {
                painter.rect_filled(*close_rect, control_sm_radius(), palette.accent);
            }
            let cross = Rect::from_center_size(close_rect.center(), vec2(ICON_XS, ICON_XS));
            crate::icons::paint(painter, crate::icons::CLOSE, cross, color, false);
        }
    }
    DrawnTab {
        tab: response,
        close: close.map(|(_, close)| close),
        rect,
        hovered,
    }
}
