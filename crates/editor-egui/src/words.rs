//! The words the editor shows, in the app's display language. The editor
//! writes them in English; the embedding app gives it a lookup.

use egui::{Context, Id};

/// One of the editor's English words or phrases in the display language,
/// or `None` to keep it as it is.
pub type Words = fn(&str) -> Option<&'static str>;

fn words_id() -> Id {
    Id::unique("editor-words")
}

/// Shows the editors in `ctx` with `words`.
pub fn set_words(ctx: &Context, words: Words) {
    ctx.data_mut(|data| data.insert_temp(words_id(), words));
}

/// `english` in the display language.
pub(crate) fn word<'a>(ctx: &Context, english: &'a str) -> &'a str {
    ctx.data(|data| data.get_temp::<Words>(words_id()))
        .and_then(|words| words(english))
        .unwrap_or(english)
}
