//! Dragging a card or a list item: what the drag carries, the line that
//! shows where a drop would land, and the label that follows the pointer.
//! The drag stays inside the board or list it started in, and a drop only
//! tells the plugin; nothing moves until the plugin draws it.

use std::{any::Any, sync::Arc};

use egui::{
    CornerRadius, DragAndDrop, FontId, Id, LayerId, Order, PointerButton, Pos2, Rect, Response,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, accesskit::Role, pos2, vec2,
};

use crate::common::NodeBounds;
use crate::theme::{BODY_SIZE, HAIRLINE, Palette, control_radius, popup_shadow};

/// What a drag carries: the board or list it started in, the card or
/// item by node ID, the label it shows, and where the pointer grabbed it.
#[derive(Clone)]
pub(super) struct Dragged {
    pub owner: Id,
    pub item: String,
    pub label: String,
    pub grab_offset: Vec2,
}

/// Start dragging `item` when `response` starts a drag.
pub(super) fn start(response: &Response, owner: Id, item: &str, label: &str) {
    if response.drag_started_by(PointerButton::Primary) {
        let origin = response.ctx.input(|input| {
            input
                .pointer
                .press_origin()
                .or_else(|| input.pointer.interact_pos())
        });
        let grab_offset = origin.map_or(vec2(12.0, 12.0), |at| {
            vec2(
                (at.x - response.rect.left()).max(0.0),
                (at.y - response.rect.top()).max(0.0),
            )
        });
        DragAndDrop::set_payload(
            &response.ctx,
            Dragged {
                owner,
                item: item.to_owned(),
                label: label.to_owned(),
                grab_offset,
            },
        );
    }
}

/// The drag under way that started in the board or list `owner`.
pub(super) fn dragging(ui: &Ui, owner: Id) -> Option<Arc<Dragged>> {
    carried::<Dragged>(ui).filter(|dragged| dragged.owner == owner)
}

/// What the drag under way carries. egui forgets it when any button lets go,
/// so this gives it back while the one that carries it is still down.
pub(super) fn carried<T: Any + Clone + Send + Sync>(ui: &Ui) -> Option<Arc<T>> {
    let ctx = ui.ctx();
    let kept = Id::unique("plugin-drag-kept");
    if let Some(carried) = DragAndDrop::payload::<T>(ctx) {
        if ctx.input(|input| input.pointer.any_released()) && !released(ui) {
            ctx.data_mut(|data| data.insert_temp(kept, carried.clone()));
        }
        return Some(carried);
    }
    let carried = ctx.data(|data| data.get_temp::<Arc<T>>(kept))?;
    ctx.data_mut(|data| data.remove::<Arc<T>>(kept));
    if !released(ui) && !ctx.input(|input| input.pointer.primary_down()) {
        return None;
    }
    DragAndDrop::set_payload(ctx, T::clone(&carried));
    Some(carried)
}

/// Where the pointer is during the drag, or where it let go.
pub(super) fn pointer(ui: &Ui) -> Option<Pos2> {
    ui.input(|input| input.pointer.interact_pos())
}

/// Whether the button that carries let go this frame, which drops what it
/// carries.
pub(super) fn released(ui: &Ui) -> bool {
    ui.input(|input| input.pointer.primary_released())
}

/// End the drag once its drop has gone to the plugin.
pub(super) fn finish(ui: &Ui) {
    DragAndDrop::clear_payload(ui.ctx());
}

/// The line where a drop would land, `width` wide from `left`, with a 6 px
/// end-cap dot, named for screen readers by `label`.
pub(super) fn indicator(ui: &mut Ui, left: Pos2, width: f32, label: &str) {
    let palette = Palette::of(ui.ctx());
    let rect = Rect::from_min_size(left - vec2(0.0, 1.0), vec2(width, 2.0));
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(1), palette.brand);
    painter.circle_filled(pos2(left.x, left.y), 3.0, palette.brand);
    let builder = UiBuilder::new()
        .id_salt("drop-indicator")
        .max_rect(rect)
        .accessibility_role(Role::Status)
        .accessibility_label(label);
    ui.new_child(builder).set_node_bounds(rect);
}

/// The dragged card's or item's ghost, preserving its grab offset and
/// floating above everything else with the popup shadow.
pub(super) fn follow_pointer(ui: &Ui, dragged: &Dragged) {
    let Some(at) = pointer(ui) else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Order::Tooltip, Id::unique("plugin-drag")));
    let galley = painter.layout_no_wrap(
        dragged.label.clone(),
        FontId::proportional(BODY_SIZE),
        palette.foreground,
    );
    let size = galley.size() + vec2(24.0, 16.0);
    let offset = vec2(
        dragged.grab_offset.x.clamp(0.0, (size.x - 16.0).max(0.0)),
        dragged.grab_offset.y.clamp(0.0, (size.y - 8.0).max(0.0)),
    );
    let rect = Rect::from_min_size(at - offset, size);
    let dark = ui.visuals().dark_mode;
    let corner = control_radius();
    painter.add(popup_shadow(dark).as_shape(rect, corner));
    painter.rect(
        rect,
        corner,
        palette.surface,
        Stroke::new(HAIRLINE, palette.border),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(12.0, 8.0), galley, palette.foreground);
}
