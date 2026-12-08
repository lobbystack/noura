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
    #[expect(
        clippy::disallowed_methods,
        reason = "the one call that bounds the scope's node"
    )]
    let inner = ui.scope_builder(builder, add_contents);
    set_bounds(ui.ctx(), inner.response.id, inner.response.rect);
    inner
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
