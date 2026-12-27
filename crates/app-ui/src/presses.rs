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
    rect: Rect,
    /// When the question came here.
    since: f64,
    /// The last pass that showed it.
    pass: u64,
    /// Whether the last press began on it once it had settled.
    counts: bool,
}

impl Presses {
    /// Show `question` at `rect`, in the place that kept `last`.
    pub(crate) fn show(last: Option<Self>, ctx: &Context, question: Id, rect: Rect) -> Self {
        let pass = ctx.cumulative_pass_nr();
        let kept = last.filter(|last| {
            last.question == question
                && last.pass + 1 >= pass
                && last.rect.min.distance(rect.min) <= SHIFT
                && last.rect.max.distance(rect.max) <= SHIFT
        });
        ctx.input(|input| {
            let mut presses = kept.unwrap_or(Self {
                question,
                rect,
                since: input.time,
                pass,
                counts: false,
            });
            presses.pass = pass;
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
        self.question == question && ctx.input(|input| self.settled(input.time))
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
