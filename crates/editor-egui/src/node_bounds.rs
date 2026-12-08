//! Bounds for the AccessKit nodes of containers.
//!
//! egui 0.37 sets a node's bounds only for a focusable widget or one that
//! reports widget info, so a `Ui` built with a role and a label gets both
//! but no bounds, and a screen reader can't locate it. These functions give
//! such a node its place on screen. app-ui builds its own helpers on them.
//! When AccessKit is off, `Context::accesskit_node_builder` does nothing, so
//! neither do they.

use egui::{Context, Id, InnerResponse, Rect, Ui, UiBuilder};

/// [`Ui::scope_builder`], with the scope's node bounded by the rect its
/// contents take.
pub fn bounded_scope<R>(
    ui: &mut Ui,
    builder: UiBuilder,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let inner = scope(ui, builder, add_contents);
    set_bounds(ui.ctx(), inner.response.id, inner.response.rect);
    inner
}

/// [`Ui::scope_builder`], with the scope's node bounded by the rect its
/// contents return beside their value, for a scope whose node shows less
/// than the rect it takes, such as the part of a scroll area in view.
pub fn bounded_scope_by<R>(
    ui: &mut Ui,
    builder: UiBuilder,
    add_contents: impl FnOnce(&mut Ui) -> (R, Rect),
) -> InnerResponse<R> {
    let InnerResponse {
        inner: (inner, rect),
        response,
    } = scope(ui, builder, add_contents);
    set_bounds(ui.ctx(), response.id, rect);
    InnerResponse::new(inner, response)
}

/// [`Ui::scope_builder`], which only the functions above call.
fn scope<R>(
    ui: &mut Ui,
    builder: UiBuilder,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the one call that the bounded scopes wrap"
    )]
    ui.scope_builder(builder, add_contents)
}

/// Whether this pass builds the AccessKit tree. egui 0.37 has no call that
/// says so, but it adds the tree's root node at the start of each pass
/// only while AccessKit is on.
pub fn is_on(ctx: &Context) -> bool {
    ctx.has_accesskit_node(egui::accesskit_root_id())
}

/// Sets the bounds of the node `id` to `rect`, in points as egui's widgets
/// set theirs, for a node whose place differs from the rect its `Ui` took.
pub fn set_bounds(ctx: &Context, id: Id, rect: Rect) {
    ctx.accesskit_node_builder(id, |node| {
        node.set_bounds(egui::accesskit::Rect {
            x0: rect.min.x.into(),
            y0: rect.min.y.into(),
            x1: rect.max.x.into(),
            y1: rect.max.y.into(),
        });
    });
}
