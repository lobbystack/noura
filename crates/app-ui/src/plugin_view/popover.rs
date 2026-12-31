//! Popovers: a box that floats over the page beside the node it points
//! at, such as a calendar entry, with an arrow toward it. It sits on the
//! anchor's right when there is room, then on its left, under it or over
//! it, and stays inside the page. While the anchor doesn't show, it floats
//! at the top of the page with no arrow.
//!
//! Escape or a press outside it sends `cancelled` naming it, ahead of what
//! the press does, so a click on another entry closes this popover before
//! it selects that entry. A press on the anchor keeps it open. Escape
//! reaches it only when nothing over the window took it, as
//! [`crate::escape`] orders, and Escape that a text field in it takes,
//! putting back its text, closes nothing. Neither Escape nor a press does
//! while a picker or a menu inside the popover is open.
//! A press outside first sends the text you typed in an editable text, as
//! leaving the text would. So does leaving the page, as with a shortcut:
//! the popover closes instead of waiting there for you to come back.
//!
//! A heading in a popover is its title, at the size of an editable
//! title. AccessKit sees a dialog named by the popover's label.

use app_core::{App, EditableStyle, PluginEvent, PluginPlace, ViewKind, ViewNode};
use egui::{
    Area, Context, Frame, Id, Key, LayerId, Order, Pos2, Rect, Shape, Stroke, Ui, UiBuilder, Vec2,
    accesskit::Role, pos2, vec2,
};

use super::{Kit, Place, children, edit, inline, wrapped};
use crate::common::NodeBounds;
use crate::theme::{
    HAIRLINE, Palette, SPACE_4, SPACE_6, SPACE_16, Spacing, margin_xy, popover_frame,
};

/// The popover's width.
const WIDTH: f32 = 336.0;
/// How far the arrow reaches from the popover's edge, and half its base.
const ARROW: f32 = 8.0;
const ARROW_HALF: f32 = 9.0;
/// The space between the arrow's tip and the anchor.
const GAP: f32 = Spacing::DESKTOP.gap_tight;
/// The least space between the popover and the page's edges.
const EDGE: f32 = 8.0;

/// Every popover in `node`'s tree, in view order.
pub(super) fn find<'a>(node: &'a ViewNode, found: &mut Vec<&'a ViewNode>) {
    if matches!(node.kind, ViewKind::Popover { .. }) {
        found.push(node);
    }
    for child in &node.children {
        find(child, found);
    }
}

/// A popover a window drew: where its view is, its node ID, and the text
/// you typed in it that its plugin doesn't have yet.
#[derive(Clone)]
pub(crate) struct Drawn {
    place: PluginPlace,
    id: String,
    typed: Vec<Typed>,
}

/// Text you typed, and the one its field showed when it replaces existing text.
#[derive(Clone)]
struct Typed {
    event: PluginEvent,
    over: Option<String>,
}

/// Where egui's memory holds the popovers the window with the salt
/// `window` drew in this pass.
fn drawn_id(window: Id) -> Id {
    window.with("popovers-drawn")
}

/// Close the popovers in `held`, those the window drew last time, whose
/// views aren't among `views`, those it drew this time, while their plugin
/// still shows them: you left their page. Then hold those it drew.
///
/// A popover missing from a view the window did draw is one its plugin took
/// away. By now the plugin may show another under the same ID, as for the
/// entry you clicked next, which stays.
pub(crate) fn close_left(
    ctx: &Context,
    window: Id,
    held: &mut Vec<Drawn>,
    views: &[PluginPlace],
    app: &mut App,
) {
    let drawn: Vec<Drawn> = ctx
        .data_mut(|data| data.remove_temp(drawn_id(window)))
        .unwrap_or_default();
    let before = std::mem::replace(held, drawn);
    for left in before {
        if views.contains(&left.place) {
            continue;
        }
        let frame = app.plugin_frame();
        let view = match &left.place {
            PluginPlace::Page(page) => frame.page(page),
            PluginPlace::Sidebar(page) => frame.sidebar(page),
            _ => None,
        };
        let mut shown = Vec::new();
        if let Some(Ok(view)) = view {
            find(view.root(), &mut shown);
        }
        if shown.iter().all(|popover| popover.id != left.id) {
            continue;
        }
        for typed in &left.typed {
            app.send_plugin_text(&left.place, &typed.event, typed.over.as_deref());
        }
        app.send_plugin_event(&left.place, &PluginEvent::Cancelled(left.id));
    }
}

/// The side of the anchor a popover sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Right,
    Left,
    Below,
    Above,
}

/// Where a popover of `size` goes beside `anchor` within `bounds`: its
/// top left corner, and the side it sits on with where its arrow points,
/// or none when the anchor doesn't show.
fn place(anchor: Option<Rect>, size: Vec2, bounds: Rect) -> (Pos2, Option<(Side, Pos2)>) {
    let inner = bounds.shrink(EDGE);
    let clamp = |value: f32, low: f32, high: f32| value.min(high).max(low);
    let Some(anchor) = anchor.filter(|anchor| anchor.intersects(bounds)) else {
        return (
            pos2(inner.center().x - size.x / 2.0, inner.top()).max(inner.min),
            None,
        );
    };
    let reach = ARROW + GAP;
    let fits = [
        (
            Side::Right,
            anchor.right() + reach + size.x <= inner.right(),
        ),
        (Side::Left, anchor.left() - reach - size.x >= inner.left()),
        (
            Side::Below,
            anchor.bottom() + reach + size.y <= inner.bottom(),
        ),
        (Side::Above, anchor.top() - reach - size.y >= inner.top()),
    ];
    let side = fits
        .iter()
        .find(|(_, fits)| *fits)
        .map_or(Side::Right, |(side, _)| *side);
    let top = clamp(
        anchor.center().y - size.y / 2.0,
        inner.top(),
        (inner.bottom() - size.y).max(inner.top()),
    );
    let left = clamp(
        anchor.center().x - size.x / 2.0,
        inner.left(),
        (inner.right() - size.x).max(inner.left()),
    );
    let corner = match side {
        Side::Right => pos2(anchor.right() + reach, top),
        Side::Left => pos2(anchor.left() - reach - size.x, top),
        Side::Below => pos2(left, anchor.bottom() + reach),
        Side::Above => pos2(left, anchor.top() - reach - size.y),
    };
    // The arrow meets the popover's edge across from the anchor's middle,
    // clear of the rounded corners.
    let margin = ARROW_HALF + 12.0;
    let tip = match side {
        Side::Right | Side::Left => {
            let y = clamp(
                anchor.center().y,
                corner.y + margin,
                corner.y + size.y - margin,
            );
            let x = if side == Side::Right {
                corner.x - ARROW
            } else {
                corner.x + size.x + ARROW
            };
            pos2(x, y)
        }
        Side::Below | Side::Above => {
            let x = clamp(
                anchor.center().x,
                corner.x + margin,
                corner.x + size.x - margin,
            );
            let y = if side == Side::Below {
                corner.y - ARROW
            } else {
                corner.y + size.y + ARROW
            };
            pos2(x, y)
        }
    };
    (corner, Some((side, tip)))
}

/// The arrow's three corners: its tip, then the two ends of its base on
/// the popover's edge, a point inside it so the base hides the border.
fn arrow(side: Side, tip: Pos2) -> [Pos2; 3] {
    let (along, out) = match side {
        Side::Right => (vec2(0.0, 1.0), vec2(1.0, 0.0)),
        Side::Left => (vec2(0.0, 1.0), vec2(-1.0, 0.0)),
        Side::Below => (vec2(1.0, 0.0), vec2(0.0, 1.0)),
        Side::Above => (vec2(1.0, 0.0), vec2(0.0, -1.0)),
    };
    let base = tip + out * (ARROW + 1.0);
    [
        tip,
        base - along * (ARROW_HALF + 1.0),
        base + along * (ARROW_HALF + 1.0),
    ]
}

pub(super) fn popover(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Popover { label, anchor } = &node.kind else {
        return;
    };
    let ctx = ui.ctx().clone();
    let palette = Palette::of(&ctx);
    let id = kit.id(&node.id);
    let anchor_rect = kit
        .anchors
        .iter()
        .find(|(id, _)| id == anchor)
        .and_then(|(_, rect)| *rect);
    let held_size = ctx
        .memory(|memory| memory.area_rect(id))
        .map(|rect| rect.size());
    let size = held_size.unwrap_or(vec2(WIDTH, 240.0));
    // The sidebar is narrower than a popover, which floats over the page.
    let bounds = match kit.place {
        Place::Sidebar(_) => ctx.content_rect(),
        _ => ui.clip_rect(),
    };
    let (corner, pointer) = place(anchor_rect, size, bounds);

    kit.popup_open = false;
    let depth = std::mem::replace(&mut kit.depth, 1);
    kit.in_popover = true;
    let shown = Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(corner)
        .constrain(false)
        .show(&ctx, |ui| {
            let builder = UiBuilder::new()
                .accessibility_role(Role::Dialog)
                .accessibility_label(label.as_str());
            ui.bounded_scope(builder, |ui| {
                popover_frame(&ctx)
                    .inner_margin(margin_xy(SPACE_16 - edit::CHIP_INSET, SPACE_16))
                    .show(ui, |ui| {
                        ui.set_width(WIDTH - 2.0 * (SPACE_16 - edit::CHIP_INSET));
                        ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_stack;
                        ui.vertical(|ui| rows(ui, &node.children, kit));
                    });
            });
        });
    kit.depth = depth;
    kit.in_popover = false;
    let rect = shown.response.rect;
    if held_size.is_none() {
        ctx.request_discard("popover measured for the first time");
    }

    if let Some((side, tip)) = pointer {
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, id));
        let [tip, start, end] = arrow(side, tip);
        painter.add(Shape::convex_polygon(
            vec![tip, start, end],
            palette.popover,
            Stroke::NONE,
        ));
        let stroke = Stroke::new(HAIRLINE, palette.border);
        painter.line_segment([start, tip], stroke);
        painter.line_segment([tip, end], stroke);
    }

    // Leave the popover open while something inside it, such as a
    // picker's menu, takes the press or the key first. A text field in it
    // consumes the Escape it takes.
    let inner_popup = kit.popup_open;
    let escaped = !inner_popup && ctx.input(|input| input.key_pressed(Key::Escape));
    let pressed = ctx.input(|input| {
        input
            .pointer
            .any_pressed()
            .then(|| input.pointer.press_origin())
            .flatten()
    });
    let outside = !inner_popup
        && pressed.is_some_and(|at| {
            !rect.contains(at) && !anchor_rect.is_some_and(|anchor| anchor.contains(at))
        });
    let mut typed = Vec::new();
    pending(ui, &node.children, kit, false, &mut typed);
    let drawn = Drawn {
        place: kit.place.plugin_place(),
        id: node.id.clone(),
        typed: typed
            .into_iter()
            .map(|(event, over)| Typed { event, over })
            .collect(),
    };
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<Drawn>>(drawn_id(kit.window))
            .push(drawn);
    });
    if escaped || outside {
        let mut sent = Vec::new();
        if outside {
            pending(ui, &node.children, kit, true, &mut sent);
        }
        let mut closing: Vec<PluginEvent> = Vec::new();
        for (event, over) in sent {
            if let (PluginEvent::Changed(field), Some(over)) = (&event, over) {
                kit.overs.push((field.node.clone(), over));
            }
            closing.push(event);
        }
        closing.push(PluginEvent::Cancelled(node.id.clone()));
        kit.events.splice(0..0, closing);
    }
}

/// How far inside its own edge `node` starts what it shows. The fill you see
/// under the pointer reaches that much farther out.
fn inset(node: &ViewNode) -> f32 {
    match &node.kind {
        ViewKind::DatePicker { .. } | ViewKind::Picker { .. } | ViewKind::GroupedPicker { .. } => {
            edit::CHIP_INSET
        }
        ViewKind::Editable { style, .. } if *style != EditableStyle::Add => SPACE_6, // half-step: an editable text's own padding
        _ => 0.0,
    }
}

/// Lay out a popover's `nodes` in rows whose text, icons and boxes start on
/// one line, whatever holds them.
fn rows(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    let ends = kit.ends;
    let mut from = 0;
    while from < nodes.len() {
        if kit
            .view
            .is_some_and(|view| view.is_attached_panel(&nodes[from].id))
        {
            from += 1;
            continue;
        }
        let run = nodes[from..].iter().take_while(|node| inline(node)).count();
        let row = &nodes[from..from + run.max(1)];
        from += row.len();
        kit.ends = ends
            && nodes[from..].iter().all(|node| {
                kit.view
                    .is_some_and(|view| view.is_attached_panel(&node.id))
            });
        let grouped = match row {
            [node]
                if matches!(node.kind, ViewKind::Panel { label: None })
                    && !node.children.is_empty()
                    && node.children.iter().all(inline) =>
            {
                Some(node.children.as_slice())
            }
            _ => None,
        };
        let items = grouped.unwrap_or(row);
        let start = edit::CHIP_INSET - inset(&items[0]);
        // kit-ok: popover row horizontal alignment inset
        Frame::new()
            .inner_margin(margin_xy(start, 0.0))
            .show(ui, |ui| {
                if items.len() > 1 && inset(&items[0]) > 0.0 {
                    fields(ui, items, kit);
                } else {
                    children(ui, items, kit);
                }
            });
    }
    kit.ends = ends;
}

/// Date pickers and pickers in one row. The pickers after the last date,
/// such as an event's start and end, go to the next line together when they
/// don't fit.
fn fields(ui: &mut Ui, row: &[ViewNode], kit: &mut Kit) {
    let last_date = row
        .iter()
        .rposition(|node| matches!(node.kind, ViewKind::DatePicker { .. }));
    let (dates, times) = row.split_at(last_date.map_or(0, |last| last + 1));
    // The line is as tall as its chips, so it's as far from its neighbors as
    // they are from each other.
    ui.spacing_mut().interact_size.y = edit::CHIP_HEIGHT;
    let draw = |ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit| {
        ui.spacing_mut().item_spacing.x = SPACE_4;
        for node in nodes {
            wrapped(ui, node, kit);
        }
    };
    let line = ui.horizontal_wrapped(|ui| {
        draw(ui, dates, kit);
        let width: f32 = times
            .iter()
            .map(|node| match &node.kind {
                ViewKind::Picker {
                    label,
                    options,
                    chosen,
                    ..
                } => edit::picker_width(ui, label, (options, chosen.as_deref()), false) + SPACE_4,
                _ => 0.0,
            })
            .sum();
        let fits = dates.is_empty() || width - SPACE_4 <= ui.available_size_before_wrap().x;
        if fits {
            draw(ui, times, kit);
        }
        fits
    });
    if !line.inner {
        ui.horizontal_wrapped(|ui| draw(ui, times, kit));
    }
}

/// The text you typed in an editable text among `nodes` that still has
/// the keyboard, as leaving it would send it. Once `leaving`, the field
/// keeps the text the way it's sent.
fn pending(
    ui: &Ui,
    nodes: &[ViewNode],
    kit: &Kit,
    leaving: bool,
    found: &mut Vec<(PluginEvent, Option<String>)>,
) {
    for node in nodes {
        if let Some(event) = edit::pending(ui, node, kit, leaving) {
            found.push(event);
        }
        pending(ui, &node.children, kit, leaving, found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 800.0));
    const SIZE: Vec2 = vec2(304.0, 200.0);

    #[test]
    fn a_popover_sits_on_the_anchors_right_when_there_is_room() {
        let anchor = Rect::from_min_size(pos2(100.0, 300.0), vec2(140.0, 22.0));
        let (corner, pointer) = place(Some(anchor), SIZE, BOUNDS);
        assert_eq!(corner, pos2(250.0, 211.0));
        assert_eq!(pointer, Some((Side::Right, pos2(242.0, 311.0))));
    }

    #[test]
    fn near_the_right_edge_it_moves_to_the_left_and_stays_in_the_page() {
        let anchor = Rect::from_min_size(pos2(1000.0, 10.0), vec2(140.0, 22.0));
        let (corner, pointer) = place(Some(anchor), SIZE, BOUNDS);
        assert_eq!(corner, pos2(1000.0 - 10.0 - 304.0, 8.0));
        let (side, tip) = pointer.unwrap();
        assert_eq!(side, Side::Left);
        // The arrow stays clear of the top corner.
        assert_eq!(tip, pos2(1000.0 - 2.0, 8.0 + 21.0));
    }

    #[test]
    fn in_a_narrow_page_it_goes_under_the_anchor() {
        let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 800.0));
        let anchor = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 22.0));
        let (corner, pointer) = place(Some(anchor), SIZE, bounds);
        assert_eq!(corner, pos2(48.0, 132.0));
        assert_eq!(pointer, Some((Side::Below, pos2(200.0, 124.0))));
    }

    #[test]
    fn without_its_anchor_it_floats_at_the_top_of_the_page() {
        let (corner, pointer) = place(None, SIZE, BOUNDS);
        assert_eq!(corner, pos2(448.0, 8.0));
        assert_eq!(pointer, None);
        let gone = Rect::from_min_size(pos2(100.0, 2000.0), vec2(140.0, 22.0));
        assert_eq!(place(Some(gone), SIZE, BOUNDS).1, None);
    }
}
