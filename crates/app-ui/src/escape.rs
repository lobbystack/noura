//! Escape, which each window takes in one place, before any view draws.
//!
//! A press of Escape goes to the first of these that takes it:
//!
//! 1. What app-ui draws over the window on its own and closes itself, when
//!    nothing modal showed above it last frame: an egui popup, such as a
//!    menu or a picker, or a dialog that a page of Settings keeps the
//!    state of, such as the members confirmation, which calls [`keep`]
//!    while it shows. The key stays for egui, which closes it as it draws.
//! 2. [`app_core::App::escape`], which closes or cancels the top of what
//!    app-core knows covers the window: a drag in the file tree, a dialog
//!    that asks something, search, Settings, a conflict review or a
//!    rename.
//! 3. The widget that has the keyboard, which sees the key as it draws:
//!    a text field puts back its text, and a plugin's popover closes. A
//!    text field inside a popover takes the key, so the popover stays.
//!
//! A popup that a modal covers, as when search opens over an open menu,
//! closes at the start of the next frame, so Escape closes what you see on
//! top.
//!
//! While Settings records a shortcut's keys, the window passes no key on,
//! and the recorder reads Escape as a key of its own.

use egui::{Context, Event, Id, Key, LayerId, Modifiers};

use crate::kit::Popover;

/// Keep the next frame's Escape for the dialog on `layer`, which app-ui
/// shows this frame and closes on Escape itself, as a dialog that a page
/// of Settings keeps the state of does. A modal that shows above it takes
/// the key instead.
pub(crate) fn keep(ctx: &Context, layer: LayerId) {
    let id = kept_id(ctx);
    ctx.data_mut(|data| data.insert_temp(id, Some(layer)));
}

/// At the start of a frame: close the egui popups a modal covered last
/// frame, and return whether Escape stays for what showed on top of the
/// window last frame and closes on Escape itself, a popup or a dialog that
/// called [`keep`]. Each frame calls this once, before it reads any key.
pub(crate) fn begin_frame(ctx: &Context) -> bool {
    let id = kept_id(ctx);
    let kept = ctx
        .data_mut(|data| data.remove_temp::<Option<LayerId>>(id))
        .flatten();
    let on_top = |layer: LayerId| ctx.memory(|memory| memory.is_above_modal_layer(layer));
    let layers: Vec<LayerId> = ctx.memory(|memory| memory.layer_ids().collect());
    let mut popup_on_top = false;
    // A popup's area has the popup's ID.
    for layer in layers {
        if !Popover::is_open(ctx, layer.id) {
            continue;
        }
        if on_top(layer) {
            popup_on_top = true;
        } else {
            Popover::close_id(ctx, layer.id);
        }
    }
    let kept = popup_on_top || kept.is_some_and(on_top);
    ctx.data_mut(|data| data.insert_temp(id.with("now"), kept));
    kept
}

/// At the end of a frame: note whether a popup shows, one whose own view
/// keeps it open included, which [`begin_frame`] can't see.
pub(crate) fn end_frame(ctx: &Context) {
    let open = ctx.any_popup_open();
    let id = kept_id(ctx).with("popup");
    ctx.data_mut(|data| data.insert_temp(id, open));
}

/// Whether something that closes on Escape showed on top of the window as
/// this frame began. A view that does more on Escape than let go of the
/// keyboard, as a message box that stops an answer, leaves it the key.
pub(crate) fn kept(ctx: &Context) -> bool {
    let id = kept_id(ctx);
    ctx.data(|data| {
        let noted = |name: &str| data.get_temp(id.with(name)).unwrap_or(false);
        noted("now") || noted("popup")
    })
}

/// Each window, a viewport of one egui context, keeps its own.
fn kept_id(ctx: &Context) -> Id {
    Id::unique(("escape-kept", ctx.viewport_id()))
}

/// Whether `event` presses Escape. Shift and Alt don't count against it,
/// as egui's dialogs read it.
pub(crate) fn pressed(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Escape,
            pressed: true,
            modifiers,
            ..
        } if modifiers.matches_logically(Modifiers::NONE)
    )
}
