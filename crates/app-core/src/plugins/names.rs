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

/// The names of Noura's plugins and screens beside the sections of its
/// settings, in English, French and Spanish.
const TAKEN: [[&str; 3]; 16] = [
    ["Calendar", "Calendrier", "Calendario"],
    ["Chat", "Chat", "Chat"],
    ["Dictation", "Dict\u{e9}e", "Dictado"],
    ["Graph", "Graphe", "Grafo"],
    ["Orbs", "Orbs", "Orbs"],
    ["Projects", "Projets", "Proyectos"],
    ["Tasks", "T\u{e2}ches", "Tareas"],
    ["Transcription", "Transcription", "Transcripci\u{f3}n"],
    ["AI", "IA", "IA"],
    ["Files", "Fichiers", "Archivos"],
    [
        "Inbox",
        "Bo\u{ee}te de r\u{e9}ception",
        "Bandeja de entrada",
    ],
    [
        "Needs attention",
        "\u{c0} v\u{e9}rifier",
        "Requiere atenci\u{f3}n",
    ],
    ["Notes", "Notes", "Notas"],
    ["Search", "Rechercher", "Buscar"],
    ["Settings", "R\u{e9}glages", "Ajustes"],
    ["Waiting for you", "En attente", "Esperando tu respuesta"],
];

/// Whether `name` looks like the name of one of Noura's plugins or screens
/// in any language.
pub(super) fn is_taken(name: &str) -> bool {
    let name = keys(name);
    let sections = crate::settings::SECTIONS.iter().flat_map(|section| {
        crate::i18n::Lang::ALL
            .iter()
            .filter_map(|lang| crate::settings::section_title_in(section, *lang))
    });
    TAKEN
        .iter()
        .flatten()
        .copied()
        .chain(sections)
        .any(|taken| alike(&name, &keys(taken)))
}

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
    fn each_shipped_plugin_name_is_taken() {
        for (id, name) in crate::noura_plugins() {
            assert!(is_taken(name), "{name}");
            let path = format!("{}/../plugins/{id}/plugin.toml", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read_to_string(path).unwrap();
            let manifest = plugin_host::PluginManifest::parse(&text).unwrap();
            for lang in crate::i18n::Lang::ALL {
                let name = manifest.localized_name(lang.code());
                assert!(is_taken(name), "{name}");
            }
        }
        for name in [
            "Mod\u{e8}les vocaux",
            "Espace de travail",
            "Complementos",
            "AI",
        ] {
            assert!(is_taken(name), "{name}");
        }
        for name in ["Weather", "M\u{e9}t\u{e9}o", "Plantas", "Task timer"] {
            assert!(!is_taken(name), "{name}");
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
