//! The keys of a message box while the `@` menu's files are on their way.
//!
//! An Enter pressed before they're in waits for them a moment, and what
//! you press after it waits behind it. Everything then happens in the
//! order you pressed it, as if the search took no time.

use egui::{Context, Event, Id, ImeEvent, Key};

use super::{Draft, Waited};

/// Whether `event` presses Enter alone, which picks or sends.
pub(super) fn enters(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none()
    )
}

/// Whether `event` is for the text field, in the order it came.
fn is_key(event: &Event) -> bool {
    matches!(
        event,
        Event::Text(_)
            | Event::Paste(_)
            | Event::Copy
            | Event::Cut
            | Event::Ime(_)
            | Event::Key { pressed: true, .. }
    )
}

/// The text `event` writes.
fn writes(event: &Event) -> Option<&str> {
    match event {
        Event::Text(text) | Event::Paste(text) | Event::Ime(ImeEvent::Commit(text)) => Some(text),
        _ => None,
    }
}

/// Take the keys from the one at `from` on out of this frame.
fn take_keys(ctx: &Context, from: usize) -> Vec<Event> {
    ctx.input_mut(|input| {
        let mut at = 0;
        let mut taken = Vec::new();
        input.events.retain(|event| {
            let take = at >= from && is_key(event);
            at += 1;
            if take {
                taken.push(event.clone());
            }
            !take
        });
        taken
    })
}

impl Draft {
    /// Let the Enter that waits act once it can, and let through the keys
    /// whose turn it is.
    pub(super) fn take_turns(&mut self, ctx: &Context, text: Id, focused: bool) {
        let pass = ctx.cumulative_pass_nr();
        let last = std::mem::replace(&mut self.pass, pass);
        self.appeared = pass > last + 1;
        if self.appeared {
            // You left the page: nothing sends once you're back.
            if self.menu.waits() {
                self.menu.close();
            }
            self.write_down(false);
        }
        if focused && (self.menu.holds_keys() || !self.later.is_empty()) {
            self.hold(take_keys(ctx, 0));
        }
        match self.menu.waited() {
            Some(Waited::Picks(picked)) => self.name(ctx, text, picked),
            Some(Waited::Sends) => {
                self.enter = true;
                ctx.request_repaint();
                return;
            }
            None => {}
        }
        if self.menu.holds_keys() {
            self.menu.wake(ctx);
            return;
        }
        if !focused {
            self.write_down(true);
            return;
        }
        if !self.later.is_empty() {
            // An Enter takes its turn once the text before it is in.
            let turn = match self.later.iter().position(enters) {
                Some(0) => 1,
                Some(enter) => enter,
                None => self.later.len(),
            };
            let turn: Vec<Event> = self.later.drain(..turn).collect();
            ctx.input_mut(|input| input.events.extend(turn));
        } else {
            self.split_frame(ctx);
        }
        if self.menu.pending()
            && !self.composing
            && let Some(enter) = ctx.input(|input| input.events.iter().position(enters))
        {
            let mut keys = take_keys(ctx, enter);
            keys.remove(0);
            self.menu.wait();
            // What waited already comes after this frame's keys.
            keys.append(&mut self.later);
            self.hold(keys);
            self.menu.wake(ctx);
        } else if !self.later.is_empty() {
            ctx.request_repaint();
        }
    }

    /// Keep `keys` for later. Escape acts now: the Enter that waits does
    /// nothing. Tab has nothing left to pick, and holding Enter down
    /// presses it once.
    fn hold(&mut self, keys: Vec<Event>) {
        for key in keys {
            let waits = self.menu.waits();
            if waits && crate::escape::pressed(&key) {
                self.menu.cancel();
            } else if !matches!(
                key,
                Event::Key { key: Key::Tab, .. }
                    | Event::Key {
                        key: Key::Enter,
                        repeat: true,
                        ..
                    }
            ) {
                self.later.push(key);
            }
        }
    }

    /// After Noura was busy a moment, one frame can hold an `@` word and
    /// the Enter after it. The Enter then waits for the next frame, once
    /// the word is in the text.
    fn split_frame(&mut self, ctx: &Context) {
        if self.composing {
            return;
        }
        let enter = ctx.input(|input| {
            let enter = input.events.iter().position(enters)?;
            let mut before = input.events[..enter].iter();
            let composes = |event: &Event| {
                matches!(event, Event::Ime(ImeEvent::Preedit { text, .. }) if !text.is_empty())
            };
            if input.events.iter().any(composes) {
                return None;
            }
            let names = self.written.text.contains('@')
                || before
                    .clone()
                    .filter_map(writes)
                    .any(|text| text.contains('@'));
            (names && before.any(is_key)).then_some(enter)
        });
        if let Some(enter) = enter {
            self.later = take_keys(ctx, enter);
        }
    }

    /// The text field no longer has the keyboard, so put what you wrote
    /// before that at the end of the text. An Enter among it `sends`.
    fn write_down(&mut self, sends: bool) {
        while !self.later.is_empty() {
            let key = self.later.remove(0);
            if let Some(text) = writes(&key) {
                self.written.text.push_str(text);
            } else if sends && enters(&key) {
                self.enter = true;
                return;
            }
        }
    }
}
