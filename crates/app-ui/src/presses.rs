//! Which presses count as an answer to a question that lets an Orb act.
//!
//! When you answer one question, the next can take its place at once, so
//! the second click of a double-click, or a held key, would answer a
//! question you haven't read. A press counts only when the question had
//! already kept its place for [`SETTLES`] as the press began, and still
//! shows as it ends.

use egui::{Context, Event, Id, Key, Rect, accesskit};

/// How long a question keeps its place before a press on it counts, in
/// seconds. A double-click is faster.
const SETTLES: f64 = 0.5;

/// How far a question may shift and still keep its place, in points.
const SHIFT: f32 = 1.0;

/// The presses on one place where questions show.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Presses {
    question: Id,
    /// Where it is among the other questions.
    rect: Rect,
    /// Where it was on screen last.
    screen: Rect,
    /// When the question came here.
    since: f64,
    /// The last pass that showed it.
    pass: u64,
    /// Whether the last press began on it once it had settled.
    counts: bool,
}

impl Presses {
    /// Show `question` alone, in the place that kept `last`.
    pub(crate) fn show(last: Option<Self>, ctx: &Context, question: Id) -> Self {
        Self::show_at(last, ctx, question, Rect::ZERO, Rect::ZERO, true)
    }

    /// Show `question` as one of a list, at `screen` and at `rect` from the
    /// list's start. You can scroll the list without moving a question.
    /// Until the list kept its questions for a while (`kept_list`), one that
    /// shifts on screen moved too: a page that gets shorter can pull it
    /// under the pointer.
    pub(crate) fn show_at(
        last: Option<Self>,
        ctx: &Context,
        question: Id,
        rect: Rect,
        screen: Rect,
        kept_list: bool,
    ) -> Self {
        let pass = ctx.cumulative_pass_nr();
        let same = |one: Rect, other: Rect| {
            one.min.distance(other.min) <= SHIFT && one.max.distance(other.max) <= SHIFT
        };
        let kept = last.filter(|last| {
            last.question == question
                && last.pass + 1 >= pass
                && same(last.rect, rect)
                && (kept_list || same(last.screen, screen))
        });
        ctx.input(|input| {
            let mut presses = kept.unwrap_or(Self {
                question,
                rect,
                screen,
                since: input.time,
                pass,
                counts: false,
            });
            presses.pass = pass;
            presses.screen = screen;
            if input.events.iter().any(begins) {
                presses.counts = presses.settled(input.time);
            }
            presses
        })
    }

    /// Whether a press that ends now answers the question.
    pub(crate) fn count(&self) -> bool {
        self.counts
    }

    /// Whether a key that goes down now, before anything draws, answers
    /// `question`.
    pub(crate) fn count_key(&self, ctx: &Context, question: Id) -> bool {
        self.question == question && self.has_settled(ctx)
    }

    /// Whether the question has kept its place for a while.
    pub(crate) fn has_settled(&self, ctx: &Context) -> bool {
        ctx.input(|input| self.settled(input.time))
    }

    fn settled(&self, now: f64) -> bool {
        now - self.since >= SETTLES
    }
}

/// Whether `event` begins a press on a button. A held key repeats the
/// press it began.
fn begins(event: &Event) -> bool {
    match event {
        Event::PointerButton { pressed: true, .. }
        | Event::Key {
            key: Key::Enter | Key::Space,
            pressed: true,
            repeat: false,
            ..
        } => true,
        Event::AccessKitActionRequest(request) => request.action == accesskit::Action::Click,
        _ => false,
    }
}
