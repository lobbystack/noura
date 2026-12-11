//! Spell check. The app hands the editor a [`SpellChecker`], such as the
//! platform's; the editor asks it about the prose it lays out and draws a
//! wavy line under each word it flags.
//!
//! The checker runs on a thread of its own, since the system's can take a
//! while and typing changes the paragraph under the caret on each key. A
//! text whose answer hasn't come back shows the answer for the text that
//! was there before, moved past the edit.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use comrak::nodes::{AstNode, NodeValue};
use editor_core::offset_types::Grapheme;

use crate::MdRender;

/// Finds misspelled words.
pub trait SpellChecker: Send + Sync {
    /// The byte ranges of the misspelled words in `text`, in order.
    fn misspelled(&self, text: &str) -> Vec<Range<usize>>;
}

type Answer = Arc<[Range<usize>]>;

/// A text the worker checked, by its key, with what it found.
struct Checked {
    key: TextKey,
    text: Arc<str>,
    answer: Answer,
}

/// A text's hash and length, which stand for the text in the caches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TextKey {
    hash: u64,
    len: usize,
}

impl TextKey {
    fn of(text: &str) -> Self {
        let mut state = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut state);
        Self {
            hash: state.finish(),
            len: text.len(),
        }
    }
}

/// The thread that runs the checker.
struct Worker {
    requests: Sender<(TextKey, Arc<str>)>,
    checked: Receiver<Checked>,
}

impl Worker {
    fn start(checker: Arc<dyn SpellChecker>, wake: Arc<dyn Fn() + Send + Sync>) -> Option<Self> {
        let (requests, asked) = channel::<(TextKey, Arc<str>)>();
        let (answered, checked) = channel();
        std::thread::Builder::new()
            .name("noura-spell-check".into())
            .spawn(move || {
                // Ends once the editor drops its side.
                for (key, text) in asked {
                    let mut found = checker.misspelled(&text);
                    found.retain(|range| fits(&text, range));
                    let checked = Checked {
                        key,
                        text,
                        answer: found.into(),
                    };
                    if answered.send(checked).is_err() {
                        return;
                    }
                    wake();
                }
            })
            .ok()?;
        Some(Self { requests, checked })
    }
}

/// Whether `range` is a non-empty range of whole characters in `text`.
fn fits(text: &str, range: &Range<usize>) -> bool {
    range.start < range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end)
}

/// How many texts' answers an editor keeps, in two generations: the
/// newer one starts over when it fills, and the older one goes.
const MAX_ANSWERS: usize = 4096;

/// How many texts an editor remembers the last answer for, by where they
/// start, to show while a changed text is checked.
const MAX_SHOWN: usize = 1024;

/// The spell checker an editor uses, and what it said about each text it
/// was asked about.
#[derive(Default)]
pub(crate) struct Spelling {
    worker: Option<Worker>,
    answers: RefCell<HashMap<TextKey, Answer>>,
    older: RefCell<HashMap<TextKey, Answer>>,
    /// The texts asked about and not answered yet, with where each
    /// starts.
    pending: RefCell<HashMap<TextKey, Grapheme>>,
    /// The last text answered at each start, with its answer.
    shown: RefCell<HashMap<Grapheme, (Arc<str>, Answer)>>,
}

impl Spelling {
    /// Checks with `checker` from now on, on a thread that calls `wake`
    /// after each answer, or stops checking with `None`.
    pub(crate) fn set_checker(
        &mut self,
        checker: Option<Arc<dyn SpellChecker>>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) {
        self.worker = checker.and_then(|checker| Worker::start(checker, wake));
        self.answers.get_mut().clear();
        self.older.get_mut().clear();
        self.pending.get_mut().clear();
        self.shown.get_mut().clear();
    }

    /// Takes in the answers that came back.
    fn take_answers(&self) {
        let Some(worker) = &self.worker else {
            return;
        };
        while let Ok(checked) = worker.checked.try_recv() {
            self.take_in(checked);
        }
    }

    fn take_in(&self, checked: Checked) {
        if let Some(start) = self.pending.borrow_mut().remove(&checked.key) {
            let mut shown = self.shown.borrow_mut();
            if shown.len() >= MAX_SHOWN {
                shown.clear();
            }
            shown.insert(start, (checked.text, Arc::clone(&checked.answer)));
        }
        let mut answers = self.answers.borrow_mut();
        if answers.len() >= MAX_ANSWERS / 2 {
            *self.older.borrow_mut() = std::mem::take(&mut *answers);
        }
        answers.insert(checked.key, checked.answer);
    }

    /// Waits up to `timeout` for every pending answer, for tests and
    /// benchmarks. Returns whether none is left.
    pub(crate) fn wait(&self, timeout: Duration) -> bool {
        let Some(worker) = &self.worker else {
            return true;
        };
        let deadline = Instant::now() + timeout;
        while !self.pending.borrow().is_empty() {
            let left = deadline.saturating_duration_since(Instant::now());
            match worker.checked.recv_timeout(left) {
                Ok(checked) => self.take_in(checked),
                Err(_) => return false,
            }
        }
        true
    }

    fn answer(&self, key: &TextKey) -> Option<Answer> {
        if let Some(answer) = self.answers.borrow().get(key) {
            return Some(Arc::clone(answer));
        }
        let answer = self.older.borrow_mut().remove(key)?;
        self.answers.borrow_mut().insert(*key, Arc::clone(&answer));
        Some(answer)
    }

    /// The misspelled words in `text`, which starts at `start`, as byte
    /// ranges, or `None` without a checker. A text the checker hasn't
    /// answered for yet goes to it, and meanwhile gets the answer for the
    /// text last checked at `start`, moved past what changed.
    fn misspelled(&self, text: &str, start: Grapheme) -> Option<Answer> {
        let worker = self.worker.as_ref()?;
        self.take_answers();
        let key = TextKey::of(text);
        if let Some(answer) = self.answer(&key) {
            return Some(answer);
        }
        if !self.pending.borrow().contains_key(&key) {
            self.pending.borrow_mut().insert(key, start);
            // A worker that stopped answers nothing more.
            let _ = worker.requests.send((key, text.into()));
        }
        let shown = self.shown.borrow();
        let (before, answer) = shown.get(&start)?;
        Some(carry_over(before, answer, text).into())
    }
}

/// `answer`, which is for `before`, moved to `after`: the ranges before
/// the first byte that changed stay, those after the last move by the
/// change in length, and those that touch the change go.
fn carry_over(before: &str, answer: &[Range<usize>], after: &str) -> Vec<Range<usize>> {
    let prefix = before
        .bytes()
        .zip(after.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let most = before.len().min(after.len()) - prefix;
    let suffix = before
        .bytes()
        .rev()
        .zip(after.bytes().rev())
        .take(most)
        .take_while(|(a, b)| a == b)
        .count();
    let changed_before = prefix..before.len() - suffix;
    let shift = after.len() as isize - before.len() as isize;
    answer
        .iter()
        .filter_map(|range| {
            if range.end <= changed_before.start {
                Some(range.clone())
            } else if range.start >= changed_before.end {
                let start = (range.start as isize + shift) as usize;
                let end = (range.end as isize + shift) as usize;
                Some(start..end)
            } else {
                None
            }
        })
        .filter(|range| fits(after, range))
        .collect()
}

impl MdRender {
    /// The misspelled words in the source text `range` of the text node
    /// `node`, as grapheme ranges, leaving out the word the caret is typing
    /// and the address an autolink shows.
    pub(crate) fn misspelled_in<'ast>(
        &self,
        node: &'ast AstNode<'ast>,
        range: (Grapheme, Grapheme),
    ) -> Vec<(Grapheme, Grapheme)> {
        if node.parent().is_some_and(|parent| self.is_autolink(parent)) {
            return Vec::new();
        }
        let text = &self.buffer[range];
        let Some(found) = self.spelling.misspelled(text, range.0) else {
            return Vec::new();
        };
        let segs = &self.buffer.current.segs;
        let base = segs.offset_to_byte(range.0);
        let caret = self.reveal_selection.map(|selection| selection.1);
        found
            .iter()
            .filter(|bytes| fits(text, bytes))
            .map(|bytes| {
                (
                    segs.byte_to_char_floor(base + bytes.start),
                    segs.byte_to_char_ceil(base + bytes.end),
                )
            })
            .filter(|(start, end)| start < end)
            .filter(|(start, end)| !caret.is_some_and(|caret| *start <= caret && caret <= *end))
            .collect()
    }

    /// Whether `node` is an autolink: a URL or email address, bare or in
    /// angle brackets, whose text is its address. A labeled link starts
    /// with `[`.
    fn is_autolink<'ast>(&self, node: &'ast AstNode<'ast>) -> bool {
        if !matches!(node.data.borrow().value, NodeValue::Link(_)) {
            return false;
        }
        let (start, end) = self.node_range(node);
        start < end && !self.buffer[(start, start + 1)].starts_with('[')
    }
}

#[cfg(test)]
mod tests {
    use super::carry_over;

    #[test]
    fn an_answer_moves_past_the_typed_text() {
        let before = "teh cat and teh dog";
        let answer = [0..3, 12..15];
        // A letter typed between the two words.
        let after = "teh cats and teh dog";
        assert_eq!(carry_over(before, &answer, after), [0..3, 13..16]);
        // The first word changed: its mark goes, the second's moves.
        let after = "the cat and teh dog";
        let second: Vec<_> = std::iter::once(12..15).collect();
        assert_eq!(carry_over(before, &answer, after), second);
        // Text deleted at the end.
        let first: Vec<_> = std::iter::once(0..3).collect();
        assert_eq!(carry_over(before, &answer, "teh cat"), first);
    }
}
