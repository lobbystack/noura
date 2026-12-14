//! Spacing in `crates/app-ui/src` comes from the scale and its roles in
//! `theme.rs`, never from a number written in place. These tests read the
//! sources and name the file and line of each number that slipped in, and
//! of each raw half-step (`SPACE_2`, `SPACE_6`) that skips the roles
//! without saying why. Two seeded fixtures hold one of each mistake, and
//! must fail. `docs/design/spacing.md` explains the rules.

use std::path::{Path, PathBuf};

/// Calls whose arguments are spacing.
const SPACING_CALLS: &[&str] = &[
    "add_space(",
    "Margin::same(",
    "Margin::symmetric(",
    ".gap(",
    "menu_margin(",
    "window_margin(",
];

/// Fields an assignment gives spacing to.
const SPACING_FIELDS: &[&str] = &[
    "item_spacing",
    "item_spacing.x",
    "item_spacing.y",
    "button_padding",
    "icon_spacing",
    "menu_spacing",
    "indent",
    "menu_margin",
    "window_margin",
];

/// Words that mark a constant as spacing.
const SPACING_NAMES: &[&str] = &["GAP", "SPACING", "PAD", "MARGIN", "INSET"];

/// Files that hold the scale and the platforms' own metrics.
const EXEMPT: &[&str] = &["theme.rs", "platform_metrics.rs"];

fn sources() -> Vec<PathBuf> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    found.sort();
    found
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/spacing")
        .join(name)
}

/// Whether `text`, an argument or a value, is a number other than zero.
fn nonzero_number(text: &str) -> bool {
    let text = text.trim().trim_start_matches('-').trim();
    let digits = text
        .strip_suffix("_f32")
        .or_else(|| text.strip_suffix("f32"))
        .or_else(|| text.strip_suffix("_i8"))
        .or_else(|| text.strip_suffix("i8"))
        .unwrap_or(text);
    !digits.is_empty()
        && digits
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '_')
        && digits.chars().any(|c| c.is_ascii_digit())
        && digits.chars().any(|c| c.is_ascii_digit() && c != '0')
}

/// The text between the parenthesis at `open` and its match.
fn arguments(text: &str, open: usize) -> &str {
    let mut depth = 0;
    for (offset, c) in text[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &text[open + 1..open + offset];
                }
            }
            _ => {}
        }
    }
    &text[open + 1..]
}

/// `arguments` split at its top-level commas.
fn split(arguments: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (index, c) in arguments.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&arguments[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&arguments[start..]);
    parts
}

/// Whether a value holds a number written in place: the number itself,
/// or a `vec2`, `Vec2::splat` or `Margin` of numbers.
fn holds_number(value: &str) -> bool {
    let value = value.trim().trim_end_matches(';').trim();
    if nonzero_number(value) {
        return true;
    }
    value.find('(').is_some_and(|open| {
        split(arguments(value, open))
            .iter()
            .any(|part| nonzero_number(part))
    })
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// Each line of `text` that writes spacing as a number, as
/// `name:line: code`.
fn unnamed_spacing(name: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut report = |at: usize| {
        let line = line_of(text, at);
        let code = text.lines().nth(line - 1).unwrap_or_default().trim();
        let entry = format!("{name}:{line}: {code}");
        if !found.contains(&entry) {
            found.push(entry);
        }
    };
    for call in SPACING_CALLS {
        for (at, _) in text.match_indices(call) {
            let open = at + call.len() - 1;
            if split(arguments(text, open))
                .iter()
                .any(|part| holds_number(part))
            {
                report(at);
            }
        }
    }
    for field in SPACING_FIELDS {
        for (at, _) in text.match_indices(field) {
            // A field, not a local variable of the same name.
            let before = text[..at].chars().last();
            if !before.is_some_and(|c| c == '.' || c == ' ' || c == '(')
                || text[..at].ends_with("let ")
                || text[..at].ends_with("let mut ")
            {
                continue;
            }
            let rest = &text[at + field.len()..];
            let Some(value) = rest
                .strip_prefix(" = ")
                .or_else(|| rest.strip_prefix(" += "))
                .or_else(|| rest.strip_prefix(" -= "))
            else {
                continue;
            };
            let value = value.split(';').next().unwrap_or_default();
            if holds_number(value) {
                report(at);
            }
        }
    }
    for (at, _) in text.match_indices("const ") {
        let rest = &text[at + "const ".len()..];
        let Some((constant, value)) = rest.split_once('=') else {
            continue;
        };
        let Some((constant, _)) = constant.split_once(':') else {
            continue;
        };
        let constant = constant.trim();
        if !SPACING_NAMES.iter().any(|word| constant.contains(word)) {
            continue;
        }
        let value = value.split(';').next().unwrap_or_default();
        if holds_number(value) {
            report(at);
        }
    }
    found
}

/// Each line of `text` that names `SPACE_2` or `SPACE_6` without a
/// `// half-step: <reason>` comment at its end.
fn raw_half_steps(name: &str, text: &str) -> Vec<String> {
    // Imports name the constants without using them.
    let mut text = text.to_owned();
    while let Some(start) = text.find("\nuse ").map(|at| at + 1) {
        let end = text[start..]
            .find(';')
            .map_or(text.len(), |at| start + at + 1);
        let blank: String = text[start..end]
            .chars()
            .map(|c| if c == '\n' { c } else { ' ' })
            .collect();
        text.replace_range(start..end, &blank);
    }
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.split("//").next().unwrap_or_default();
            let named = ["SPACE_2", "SPACE_6"].iter().any(|step| {
                code.match_indices(step).any(|(at, _)| {
                    !code[at + step.len()..]
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                })
            });
            let explained = line
                .split_once("// half-step:")
                .is_some_and(|(_, reason)| !reason.trim().is_empty());
            named && !explained
        })
        .map(|(index, line)| format!("{name}:{}: {}", index + 1, line.trim()))
        .collect()
}

fn relative(path: &Path) -> String {
    path.strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
        .unwrap_or(path)
        .display()
        .to_string()
}

#[test]
fn no_unnamed_spacing_literals() {
    let mut found = Vec::new();
    for path in sources() {
        let name = relative(&path);
        if EXEMPT.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        found.extend(unnamed_spacing(&name, &text));
    }
    assert!(
        found.is_empty(),
        "spacing written as a number; use a role or a SPACE_* constant from theme.rs:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_unnamed_spacing_fixture_fails_on_each_mistake() {
    let text = std::fs::read_to_string(fixture("unnamed.rs")).unwrap();
    let found = unnamed_spacing("unnamed.rs", &text);
    let expected: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("// flagged"))
        .map(|(index, _)| index + 1)
        .collect();
    let mut lines: Vec<usize> = found
        .iter()
        .map(|entry| entry.split(':').nth(1).unwrap().parse().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, expected, "{found:#?}");
}

#[test]
fn half_steps_use_roles() {
    let mut found = Vec::new();
    for path in sources() {
        let name = relative(&path);
        if name == "theme.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        found.extend(raw_half_steps(&name, &text));
    }
    assert!(
        found.is_empty(),
        "a half-step outside a role; use gap_tight or gap_icon, or end the line \
         with `// half-step: <reason>`:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_half_step_fixture_fails_on_each_raw_one() {
    let text = std::fs::read_to_string(fixture("half_steps.rs")).unwrap();
    let found = raw_half_steps("half_steps.rs", &text);
    let expected: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("/* flagged */"))
        .map(|(index, _)| index + 1)
        .collect();
    let lines: Vec<usize> = found
        .iter()
        .map(|entry| entry.split(':').nth(1).unwrap().parse().unwrap())
        .collect();
    assert_eq!(lines, expected, "{found:#?}");
}

/// The plugin interface leaves every distance to the kernel: no field
/// in the WIT chooses spacing.
#[test]
fn the_plugin_interface_has_no_spacing() {
    let wit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin-sdk/wit");
    let words = [
        "spacing", "gap", "gaps", "padding", "margin", "margins", "density", "inset",
    ];
    let mut found = Vec::new();
    for entry in std::fs::read_dir(wit).unwrap().flatten() {
        let text = std::fs::read_to_string(entry.path()).unwrap();
        for (index, line) in text.lines().enumerate() {
            let named = line
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| words.contains(&word.to_ascii_lowercase().as_str()));
            if named {
                found.push(format!(
                    "{}:{}: {}",
                    entry.path().display(),
                    index + 1,
                    line.trim()
                ));
            }
        }
    }
    assert_eq!(found, Vec::<String>::new());
}
