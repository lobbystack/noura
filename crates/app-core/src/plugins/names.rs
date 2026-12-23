//! Whether a name a plugin the AI built gives itself, a page or a command
//! can pass for another. Names compare by their Unicode skeletons (UTS 39),
//! which hold one letter for all that look like it, so `Task\u{455}` and
//! `CaIendar` are the names they look like.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use unicode_security::{MixedScript, skeleton};

/// The most characters of a plugin's name, which stands in a question.
const MAX_NAME: usize = 40;

/// The most characters of the title of a page, a section or a command.
const MAX_TITLE: usize = 80;

/// The word only Noura's own names hold.
const OURS: &str = "Noura";

/// Where a name shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// The plugin's own name, which stands in a question you answer.
    Name,
    /// The title of something it adds.
    Title,
}

/// How a name looks: two names that share a key pass for each other. The
/// first key takes the letters as written and the second in lower case,
/// since `I` looks like `l` and `i` doesn't.
pub(super) fn keys(name: &str) -> [String; 2] {
    let key = |text: &str| -> String {
        skeleton(text)
            .filter(|ch| ch.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let shown: String = name.nfkc().collect();
    [key(&shown), key(&shown.to_lowercase())]
}

pub(super) fn alike(one: &[String; 2], other: &[String; 2]) -> bool {
    one.iter().any(|key| !key.is_empty() && other.contains(key))
}

/// Why the AI's plugin can't use `name` in `place`, whoever else is
/// installed, for the model to read.
pub(super) fn problem(name: &str, place: Place) -> Option<String> {
    let shown: String = name.nfkc().collect();
    let quoted = format!("\u{201c}{}\u{201d}", name.escape_debug());
    // A character without a skeleton has no shape.
    let unseen = |ch: char| {
        ch.is_control()
            || (ch.is_whitespace() && ch != ' ')
            || ch == '\u{2800}'
            || skeleton(ch.encode_utf8(&mut [0; 4])).next().is_none()
    };
    if name.chars().chain(shown.chars()).any(unseen) {
        return Some(format!(
            "{quoted} holds a character nobody can see. Use plain letters."
        ));
    }
    if !shown.as_str().is_single_script() {
        return Some(format!(
            "{quoted} mixes letters of several scripts. Write it in one."
        ));
    }
    let count = shown.chars().count();
    match place {
        Place::Name
            if count > MAX_NAME
                || !shown.chars().all(|ch| {
                    ch.is_alphanumeric() || is_combining_mark(ch) || " -'\u{2019}&+".contains(ch)
                }) =>
        {
            return Some(format!(
                "The plugin's name {quoted} must be at most {MAX_NAME} letters, digits, spaces, \
                 hyphens, apostrophes, & and +."
            ));
        }
        Place::Title if count > MAX_TITLE => {
            return Some(format!(
                "The title {quoted} must be at most {MAX_TITLE} characters."
            ));
        }
        _ => {}
    }
    says_ours(&shown).then(|| {
        format!("{quoted} says {OURS}, which only Noura's own names do. Use another name.")
    })
}

/// Whether `shown` holds the word Noura: alone, with its letters spread
/// over words, or as one part of a word in camel case.
fn says_ours(shown: &str) -> bool {
    let mut words: Vec<String> = vec![String::new()];
    let mut before: Option<char> = None;
    for ch in shown.chars() {
        let starts = before.is_some_and(|before| {
            !before.is_alphanumeric() || (before.is_lowercase() && ch.is_uppercase())
        });
        if starts {
            words.push(String::new());
        }
        if ch.is_alphanumeric() || is_combining_mark(ch) {
            words.last_mut().unwrap_or(&mut String::new()).push(ch);
        }
        before = Some(ch);
    }
    words.retain(|word| !word.is_empty());
    let ours = keys(OURS);
    (0..words.len()).any(|start| {
        let mut run = String::new();
        words[start..].iter().any(|word| {
            run.push_str(word);
            alike(&keys(&run), &ours)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_looks_like_another_shares_a_key() {
        for (one, other) in [
            ("Tasks", "tasks"),
            ("TIMER", "Timer"),
            ("CaIendar", "Calendar"),
            ("Ca1endar", "Calendar"),
            ("Pro-jects", "Projects"),
            ("T\u{e0}sks", "Tasks"),
            ("\u{ff34}asks", "Tasks"),
            ("\u{405}\u{441}\u{43e}\u{440}\u{435}", "Scope"),
        ] {
            assert!(alike(&keys(one), &keys(other)), "{one} and {other}");
        }
        for (one, other) in [
            ("Tasks", "Task"),
            ("Chat", "Chats"),
            ("Orbs", "Ops"),
            ("\u{5929}\u{6c17}", "\u{5929}"),
        ] {
            assert!(!alike(&keys(one), &keys(other)), "{one} and {other}");
        }
    }

    #[test]
    fn noura_is_a_word_of_its_own() {
        for name in [
            "Noura",
            "NOURA help",
            "My Noura",
            "NouraSync",
            "No-ura",
            "N O U R A",
            "Nour\u{e0}",
        ] {
            assert!(says_ours(name), "{name}");
        }
        for name in ["Nourrir", "Nourane", "Genou rapide", "Aura", "Now"] {
            assert!(!says_ours(name), "{name}");
        }
    }
}
