//! Escape, which each window takes in one place, before any view draws.
//!
//! A press of Escape goes to the first of these that takes it:
//!
//! 1. What app-ui draws over the window on its own and closes itself: an
//!    egui popup, such as a menu or a picker, or a dialog that a page of
//!    Settings keeps the state of, such as the members confirmation, which
//!    calls [`keep`] while it shows. If one showed last frame, the key
//!    stays for egui, which closes it as it draws.
//! 2. [`app_core::App::escape`], which closes or cancels the top of what
//!    app-core knows covers the window: a drag in the file tree, a dialog
//!    that asks something, search, Settings, a conflict review or a
//!    rename.
//! 3. The widget that has the keyboard, which sees the key as it draws:
//!    a text field puts back its text, and a plugin's popover closes. A
//!    text field inside a popover takes the key, so the popover stays.
//!
//! While Settings records a shortcut's keys, the window passes no key on,
//! and the recorder reads Escape as a key of its own.

use egui::{Context, Event, Id, Key, Modifiers};

/// Keep the next frame's Escape for something app-ui shows this frame
/// and closes on Escape itself, as a dialog that a page of Settings
/// keeps the state of does.
pub(crate) fn keep(ctx: &Context) {
    let id = kept_id(ctx);
    ctx.data_mut(|data| data.insert_temp(id, true));
}

/// At the end of a frame: keep the next frame's Escape for the popups
/// this frame showed, which egui closes on Escape.
pub(crate) fn end_frame(ctx: &Context) {
    if ctx.any_popup_open() {
        keep(ctx);
    }
}

/// Whether the last frame showed something that closes on Escape itself.
/// Each frame reads this once, at its start.
pub(crate) fn take_kept(ctx: &Context) -> bool {
    let id = kept_id(ctx);
    ctx.data_mut(|data| data.remove_temp::<bool>(id))
        .unwrap_or(false)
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
