//! Finds text people see that has no French and Spanish. It reads the
//! sources as Rust tokens, so it covers screens no test opens.
//!
//! A string counts as translated when it sits in `pick(…)`,
//! `format_in!(…)`, a `match` on the language or a group of three, or when
//! `app_core::i18n::messages` has a row for it. Everything else that reads
//! as prose fails, so new text needs its translations in the same change.

use std::{
    collections::HashSet,
    fmt::Write as _,
    path::{Path, PathBuf},
};

use app_core::i18n::messages::is_translated;
use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};

/// Calls whose text is for developers, or already in each language.
const SKIPPED_CALLS: &[&str] = &[
    "expect",
    "expect_err",
    "pick",
    "debug_struct",
    "field",
    "strip_prefix",
];
const SKIPPED_MACROS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "debug",
    "debug_assert",
    "debug_assert_eq",
    "eprintln",
    "error",
    "format_in",
    "info",
    "panic",
    "println",
    "trace",
    "unreachable",
    "warn",
    "json",
    "concat",
    "include_str",
    "include_bytes",
    "matches",
];

/// A string in a source file.
struct Text {
    line: usize,
    text: String,
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The Rust files under `folder`, without test modules in files of their
/// own.
fn sources(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "tests" {
                    folders.push(path);
                }
            } else if name.ends_with(".rs") && name != "tests.rs" && name != "test.rs" {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The strings in `source` that aren't in every language where they
/// stand. One the same file translates elsewhere isn't there either, such
/// as a table's label that a function under it words in each language.
fn texts(source: &str) -> Vec<Text> {
    let mut found = Vec::new();
    let mut translated = HashSet::new();
    walk(source.parse().unwrap(), &mut found, &mut translated);
    found.retain(|found| !translated.contains(&found.text));
    found
}

/// Every string in `stream`.
fn strings(stream: TokenStream, all: &mut HashSet<String>) {
    for token in stream {
        match token {
            TokenTree::Group(group) => strings(group.stream(), all),
            TokenTree::Literal(literal) => all.extend(string(&literal.to_string())),
            _ => {}
        }
    }
}

fn walk(stream: TokenStream, found: &mut Vec<Text>, translated: &mut HashSet<String>) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    let mut at = 0;
    while at < tokens.len() {
        match &tokens[at] {
            TokenTree::Punct(punct) if punct.as_char() == '#' => {
                let attribute = tokens[at + 1..]
                    .iter()
                    .position(|token| matches!(token, TokenTree::Group(_)))
                    .map(|offset| at + 1 + offset);
                if let Some(attribute) = attribute {
                    let test = tokens[attribute].to_string().replace(' ', "") == "[cfg(test)]";
                    at = if test {
                        end_of_item(&tokens, attribute + 1)
                    } else {
                        attribute + 1
                    };
                    continue;
                }
            }
            TokenTree::Ident(ident) => {
                let name = ident.to_string();
                let next = |offset: usize| tokens.get(at + offset);
                if is_punct(next(1), '!')
                    && matches!(next(2), Some(TokenTree::Group(_)))
                    && SKIPPED_MACROS.contains(&name.as_str())
                {
                    if let (Some(TokenTree::Group(group)), "format_in") = (next(2), name.as_str()) {
                        strings(group.stream(), translated);
                    }
                    at += 3;
                    continue;
                }
                if matches!(next(1), Some(TokenTree::Group(_)))
                    && SKIPPED_CALLS.contains(&name.as_str())
                {
                    if let (Some(TokenTree::Group(group)), "pick") = (next(1), name.as_str()) {
                        strings(group.stream(), translated);
                    }
                    at += 2;
                    continue;
                }
            }
            TokenTree::Group(group) if holds_each_language(group) => {
                strings(group.stream(), translated);
            }
            TokenTree::Group(group) => walk(group.stream(), found, translated),
            TokenTree::Literal(literal) => {
                if let Some(text) = string(&literal.to_string()) {
                    found.push(Text {
                        line: literal.span().start().line,
                        text,
                    });
                }
            }
            _ => {}
        }
        at += 1;
    }
}

fn is_punct(token: Option<&TokenTree>, wanted: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == wanted)
}

/// Where the item that starts at `at` ends: after its braces, or after its
/// semicolon.
fn end_of_item(tokens: &[TokenTree], at: usize) -> usize {
    tokens[at..]
        .iter()
        .position(|token| match token {
            TokenTree::Group(group) => group.delimiter() == Delimiter::Brace,
            token => is_punct(Some(token), ';'),
        })
        .map_or(tokens.len(), |offset| at + offset + 1)
}

/// Whether `group` is one text in three languages, or the arms of a
/// `match` on the language.
fn holds_each_language(group: &Group) -> bool {
    let tokens: Vec<TokenTree> = group.stream().into_iter().collect();
    let texts = tokens
        .iter()
        .filter(|token| matches!(token, TokenTree::Literal(text) if string(&text.to_string()).is_some()))
        .count();
    let commas = tokens
        .iter()
        .filter(|token| is_punct(Some(token), ','))
        .count();
    if texts == 3 && texts + commas == tokens.len() {
        return true;
    }
    if group.delimiter() != Delimiter::Brace {
        return false;
    }
    // The patterns only: what an arm does may be another match.
    let mut patterns = String::new();
    let mut pattern = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if is_punct(Some(token), '=') && is_punct(tokens.get(index + 1), '>') {
            patterns.push_str(&std::mem::take(&mut pattern));
        } else if is_punct(Some(token), ',')
            || matches!(token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace)
        {
            pattern.clear();
        } else {
            pattern.push_str(&token.to_string().replace(' ', ""));
        }
    }
    patterns.contains("Lang::Fr") && patterns.contains("Lang::Es")
}

/// The text of a string literal.
fn string(literal: &str) -> Option<String> {
    if let Some(raw) = literal.strip_prefix('r') {
        let raw = raw.trim_matches('#');
        return Some(raw.strip_prefix('"')?.strip_suffix('"')?.to_owned());
    }
    let text = literal.strip_prefix('"')?.strip_suffix('"')?;
    let mut read = String::new();
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        if char != '\\' {
            read.push(char);
            continue;
        }
        match chars.next()? {
            'n' => read.push('\n'),
            't' => read.push('\t'),
            '\n' => while chars.next_if(|next| next.is_whitespace()).is_some() {},
            'u' => {
                let code: String = chars
                    .by_ref()
                    .skip(1)
                    .take_while(|char| *char != '}')
                    .collect();
                read.extend(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32));
            }
            other => read.push(other),
        }
    }
    Some(read)
}

/// `text` without what it fills in.
fn own_words(text: &str) -> String {
    let mut words = String::new();
    let mut depth = 0;
    for char in text.chars() {
        match char {
            '{' => depth += 1,
            '}' => depth -= 1,
            char if depth == 0 => words.push(char),
            _ => {}
        }
    }
    words
}

/// Whether `text` starts with a capital and says more than one word.
fn is_phrase(text: &str) -> bool {
    let words = own_words(text);
    let words = words.trim();
    words.contains(' ')
        && words.contains(char::is_lowercase)
        && words
            .chars()
            .find(|char| char.is_alphabetic())
            .is_some_and(char::is_uppercase)
}

/// Whether `text` starts with a capitalized word, such as `Save`.
fn is_word(text: &str) -> bool {
    let mut letters = text.chars().skip_while(|char| !char.is_alphabetic());
    letters.next().is_some_and(char::is_uppercase) && letters.next().is_some_and(char::is_lowercase)
}

/// Whether `text` puts a word beside what it fills in, as `+{} more` does.
fn is_filled_in(text: &str) -> bool {
    text.contains('{')
        && text.contains(' ')
        && !text.contains('<')
        && own_words(text)
            .split(|char: char| !char.is_alphabetic())
            .any(|word| word.len() > 1)
}

/// The file that words a chat's lines, from one word to the parts of a
/// count, so all its text shows.
const CHAT_LINES: &str = "crates/app-core/src/ai/flow.rs";

/// Files whose text goes to AI models or developers, or is a key's name or
/// a word to recognize.
const NOT_FOR_PEOPLE: &[&str] = &[
    "crates/app-core/src/ai/agents_md.rs",
    "crates/app-core/src/ai/browser.rs",
    "crates/app-core/src/ai/commands.rs",
    "crates/app-core/src/ai/complete.rs",
    "crates/app-core/src/ai/files.rs",
    "crates/app-core/src/ai/notes.rs",
    "crates/app-core/src/ai/orbs/suggest.rs",
    "crates/app-core/src/ai/orbs/triggers.rs",
    "crates/app-core/src/ai/plugin_builds.rs",
    "crates/app-core/src/ai/prompt.rs",
    "crates/app-core/src/ai/proposals.rs",
    "crates/app-core/src/ai/sent.rs",
    "crates/app-core/src/diagnostics.rs",
    // The model reads why a name can't be used.
    "crates/app-core/src/plugins/names.rs",
    "crates/app-core/src/plugins/trial.rs",
    "crates/app-ui/src/browser_pane.rs",
    "crates/app-ui/src/image_decoders.rs",
    "crates/app-ui/src/keys.rs",
    "crates/app-ui/src/onboarding/backdrop.rs",
    "crates/app-ui/src/plugin_view/menu.rs",
    "crates/plugins/projects/src/commands.rs",
    "crates/plugins/projects/src/tools.rs",
    "crates/plugins/tasks/src/commands.rs",
    "crates/plugins/tasks/src/tools.rs",
    "crates/plugins/transcription/src/length.rs",
    "crates/plugins/transcription/src/prompt.rs",
    "crates/plugins/transcription/src/summarize.rs",
    "crates/editor-egui/src/fonts.rs",
    "apps/desktop/src/licenses.rs",
    "apps/desktop/src/main.rs",
    "apps/desktop/src/plugin_files.rs",
    // Its refusals answer the AI's `install_plugin` call.
    "crates/app-core/src/plugins/built.rs",
];

/// How the other text that needs no translation starts: names, file names,
/// prompts, and what the smoke test prints.
const SAME_EVERYWHERE: &[&str] = &[
    // What the microphone that only tests use says.
    "Test microphone",
    "The microphone went away.",
    // Only a build from source reads plugins from a folder, and Settings
    // words the failure itself.
    "The folder has no such file.",
    "[Files the person mentioned in this message",
    "[Images the person attached to this message",
    "[Noura left out an older image here",
    "\nFiles in the workspace:\n",
    "## Summary",
    "Run now",
    "- Check tasks due today",
    "Another language model started to solve",
    "Bad Gateway",
    "Bad Request",
    "Calendars/Calendar settings.md",
    "Call one tool of a plugin or an allowed MCP server",
    "Claude {family}",
    "C-unwind",
    "Frontmatter has no closing",
    "Gateway Timeout",
    "Hidden titles:\n",
    "Invalid YAML frontmatter",
    "Managed frontmatter requires",
    "Meetings/Transcription settings.md",
    "GitHub",
    "New chat",
    "Not Found",
    "Payload Too Large",
    "Pre-compaction memory flush",
    "Prepare a short weekday morning briefing",
    "Read a web page at an https address",
    "Search the tools of plugins and allowed MCP servers",
    "Search the web. Returns",
    "Suggest up to five things",
    "The manifest declares no event",
    "The stable ID does not match",
    "Noura couldn't name its program",
    "Noura recovery kit",
    "Ollama",
    "LM Studio",
    "Window Class",
    "%Y-%m-%d",
    "HEAD returned no Upload-Offset",
    "HTTP/1.1 {status}",
    // A line in apt's own file, which says whether the system updates Noura.
    "URIs: https://noura.app/linux/",
    "{kept}\n\n[Noura cut the rest.]",
    // LaTeX commands blocked before math rendering.
    "DeclareMathOperator",
    "DeclareRobustCommand",
];

/// Whole texts that need no translation: Noura's name and the keys a
/// shortcut can hold.
const NAMES: &[&str] = &[
    "Noura", "Up", "Down", "Left", "Right", "Ctrl", "Alt", "Shift", "Cmd",
];

/// Words in plugins that are the same in every language: a plugin's own
/// name, and names of files, folders and speakers, each in the file that
/// holds it.
const PLUGIN_NAMES: &[(&str, &[&str])] = &[
    ("chat/src/lib.rs", &["Chat"]),
    ("chat/src/look.rs", &["Chat"]),
    ("chat/src/page.rs", &["Chat"]),
    ("chat/src/run.rs", &["Chat"]),
    ("chat/src/sidebar.rs", &["Chats"]),
    ("orbs/src/lib.rs", &["Orbs"]),
    ("orbs/src/page.rs", &["Orbs"]),
    (
        "orbs/src/panel.rs",
        &["{ROUTINE_PRESET}event transcription.finished"],
    ),
    ("orbs/src/run.rs", &["Orbs"]),
    ("orbs/src/sidebar.rs", &["Orbs"]),
    (
        "projects/src/names.rs",
        &["Untitled", "Projects/{name}/{name}.md"],
    ),
    ("tasks/src/settings.rs", &["Tasks", "Untitled"]),
    (
        "transcription/src/meeting.rs",
        &["Meetings", "Transcript.md", "Transcription {}"],
    ),
    ("transcription/src/turns.rs", &["Me", "Others", "Unknown"]),
];

/// Whether `text` in the file `name` is one of [`PLUGIN_NAMES`].
fn names_in_plugin(name: &str, text: &str) -> bool {
    name.strip_prefix("crates/plugins/").is_some_and(|name| {
        PLUGIN_NAMES
            .iter()
            .any(|(file, names)| *file == name && names.contains(&text))
    })
}

/// The text in `folder` without French and Spanish, as `file:line: text`.
/// `known` finds translations the file doesn't hold itself.
fn missing(folder: &str, known: impl Fn(&str) -> bool) -> String {
    let mut report = String::new();
    for path in sources(&repository().join(folder)) {
        let name = path
            .strip_prefix(repository())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if NOT_FOR_PEOPLE.contains(&name.as_str()) {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for Text { line, text } in texts(&source) {
            // One word says too little to tell a label from a name, except
            // where screens draw it.
            let draws = name.starts_with("crates/app-ui/")
                || name.starts_with("crates/plugins/")
                || name == CHAT_LINES;
            let shows = is_phrase(&text)
                || draws && (is_word(&text) || is_filled_in(&text))
                || name == CHAT_LINES
                    && text.trim().contains(' ')
                    && own_words(&text).contains(char::is_alphabetic);
            if shows
                && !known(text.trim())
                && !NAMES.contains(&text.as_str())
                && !names_in_plugin(&name, &text)
                && !SAME_EVERYWHERE.iter().any(|start| text.starts_with(start))
            {
                writeln!(report, "{name}:{line}: {text:?}").unwrap();
            }
        }
    }
    report
}

#[test]
fn text_people_see_has_french_and_spanish() {
    let editor_words =
        std::fs::read_to_string(repository().join("crates/app-ui/src/editor_words.rs")).unwrap();
    let mut editor = HashSet::new();
    strings(editor_words.parse().unwrap(), &mut editor);

    let mut report = String::new();
    for folder in [
        "crates/app-core/src",
        "crates/app-ui/src",
        "apps/desktop/src",
        // Its errors reach Settings and plugins as they are.
        "crates/speech/src",
    ] {
        report += &missing(folder, is_translated);
    }
    report += &missing("crates/editor-egui/src", |text| editor.contains(text));
    for plugin in [
        "calendar",
        "chat",
        "dictation",
        "graph",
        "orbs",
        "projects",
        "tasks",
        "transcription",
    ] {
        report += &missing(&format!("crates/plugins/{plugin}/src"), |_| false);
    }
    // One word says nothing on its own, but a message looked up by name has
    // to be in the table.
    for folder in ["crates/app-core/src", "crates/app-ui/src"] {
        for path in sources(&repository().join(folder)) {
            let source = std::fs::read_to_string(&path).unwrap();
            let source = source.split("#[cfg(test)]").next().unwrap_or_default();
            for call in source.split(".message(\"").skip(1) {
                let text = call.split('"').next().unwrap_or_default();
                if !is_translated(text) {
                    writeln!(report, "{}: {text:?}", path.display()).unwrap();
                }
            }
        }
    }
    // Settings shows what each speech model is good for.
    let catalog =
        std::fs::read_to_string(repository().join("crates/speech/catalog/catalog.json")).unwrap();
    for line in catalog.lines() {
        if let Some((_, text)) = line.split_once("\"description\": \"") {
            let text = text.trim_end_matches(',').trim_end_matches('"');
            if !text.is_empty() && !is_translated(text) {
                writeln!(report, "crates/speech/catalog/catalog.json: {text:?}").unwrap();
            }
        }
    }
    assert!(
        report.is_empty(),
        "This text has no French and Spanish. A screen writes its own with `lang.pick(…)` or \
         `format_in!(…)`; a message from `app-core` gets a row in `i18n/messages.rs`.\n\n{report}"
    );
}

#[test]
fn a_model_that_doesnt_fit_says_so_in_french_and_spanish() {
    use app_core::i18n::Lang;
    let megabytes = "Free up 442 MB to download this model.";
    let gigabytes = "Free up 1.4 GB to download this model.";
    for (lang, message, shown) in [
        (
            Lang::Fr,
            megabytes,
            "Libérez 442 Mo pour télécharger ce modèle.",
        ),
        (
            Lang::Fr,
            gigabytes,
            "Libérez 1.4 Go pour télécharger ce modèle.",
        ),
        (
            Lang::Es,
            megabytes,
            "Libera 442 MB para descargar este modelo.",
        ),
        (
            Lang::Es,
            gigabytes,
            "Libera 1.4 GB para descargar este modelo.",
        ),
    ] {
        assert_eq!(lang.message(message), shown);
    }
}

#[test]
fn text_without_translations_is_found() {
    let found = |source: &str| -> Vec<String> {
        texts(source)
            .into_iter()
            .filter(|found| is_phrase(&found.text))
            .map(|found| found.text)
            .collect()
    };
    assert_eq!(
        found(r#"fn draw(ui: &mut Ui) { ui.label("Save this note"); }"#),
        ["Save this note"]
    );
    assert_eq!(
        found(r#"fn draw(ui: &mut Ui) { row(ui, |ui| ui.label(format!("Saved {n} notes"))); }"#),
        ["Saved {n} notes"]
    );
    for translated in [
        r#"fn draw() { lang.pick("Save this note", "Enregistrer la note", "Guardar la nota"); }"#,
        r#"fn draw() { format_in!(lang, "Saved {n} notes", "{n} notes", "{n} notas"); }"#,
        r#"fn draw() { match lang { Lang::En => "Save it", Lang::Fr => "Oui", Lang::Es => "Sí" }; }"#,
        r#"const ROWS: [[&str; 3]; 1] = [["Save it", "Enregistrer", "Guardar"]];"#,
        r#"/// Save this note.
        fn draw() { tracing::warn!("Couldn't save"); saved.expect("A saved note"); }"#,
        r#"#[cfg(test)] mod tests { const NAME: &str = "Garden plan"; }"#,
    ] {
        assert_eq!(found(translated), [""; 0], "{translated}");
    }
}

/// Words the translations dropped for the ones after them, so each thing
/// keeps one name and Noura no gender.
const RETIRED: &[(&str, &str)] = &[
    ("Annuler l'exécution", "Défaire les modifications"),
    ("annuler cette exécution", "défaire les modifications"),
    ("Ignorer les modifications", "Abandonner les modifications"),
    ("Tarea pendiente", "Vencimiento de tarea"),
    ("Aprueba Siempre", "Permitir siempre"),
    ("e-mail", "courriel"),
    ("les offres", "les forfaits"),
    ("Conversations", "Chats"),
    ("Conversaciones", "Chats"),
    ("eintenta", "Inténtalo de nuevo"),
    ("uelve a intentar", "Inténtalo de nuevo"),
    ("Noura s'est", "Noura a…"),
    ("Noura est déconnecté", "Noura n'a plus accès"),
    ("Noura exécute elle", "C'est Noura qui"),
    ("Noura reprend elle", "C'est Noura qui"),
];

#[test]
fn each_thing_has_one_name_in_each_language() {
    let mut report = String::new();
    for folder in ["crates/app-core/src", "crates/app-ui/src", "crates/plugins"] {
        for path in sources(&repository().join(folder)) {
            if path.components().any(|part| part.as_os_str() == "target") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            let mut all = HashSet::new();
            strings(source.parse().unwrap(), &mut all);
            // A comment starts with a space.
            for text in all.into_iter().filter(|text| !text.starts_with(' ')) {
                // The button that tries again is `Reintentar`.
                let text = text.replace("eintentar", "");
                for (retired, instead) in RETIRED {
                    if text.contains(retired) {
                        writeln!(report, "{}: {text:?}: {instead}", path.display()).unwrap();
                    }
                }
            }
        }
    }
    assert!(report.is_empty(), "{report}");
}
