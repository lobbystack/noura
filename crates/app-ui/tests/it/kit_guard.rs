//! Static guard enforcing `crates/app-ui/src/kit/` adoption. Modeled on
//! `tests/it/spacing.rs`: seeded fixtures verify every rule fires and that
//! `// kit-ok: <reason>` skips only the annotated line (or the immediately
//! following line). Every non-test `.rs` file outside `kit/` (except
//! `theme.rs` frame factories) must stay at zero violations.

use std::path::{Path, PathBuf};

/// Settings screens migrated in Phase 1 (zero allowlist entries allowed).
const SETTINGS_FILES: &[&str] = &[
    "account.rs",
    "ai.rs",
    "calendar_settings.rs",
    "connected_tools.rs",
    "folder_sync.rs",
    "ignored_files.rs",
    "members.rs",
    "orbs_settings.rs",
    "plugins.rs",
    "plugins/permissions.rs",
    "settings.rs",
    "shortcut_mode_modal.rs",
    "shortcuts.rs",
    "speech.rs",
    "updates.rs",
    "web_search.rs",
];

/// Files that hold the component kit itself or theme frame factories.
const EXEMPT_PREFIX: &str = "kit/";
const EXEMPT_FILES: &[&str] = &["theme.rs"];

const GLOBAL_RULES: &[(&str, &[&str])] = &[
    ("raw checkbox", &["ui.checkbox(", "egui::Checkbox::"]),
    ("raw radio", &["ui.radio(", "ui.radio_value("]),
    ("raw combobox", &["egui::ComboBox::"]),
    (
        "raw button",
        &["egui::Button::new", "ui.button(", "ui.small_button("],
    ),
    ("raw text edit", &["egui::TextEdit::", "TextEdit::"]),
    (
        "raw frame",
        &[
            "egui::Frame::new(",
            "Frame::new(",
            "egui::Frame::group(",
            "Frame::group(",
        ],
    ),
    ("raw separator", &["ui.separator("]),
    ("raw modal", &["egui::Modal::", "Modal::"]),
    ("raw popup", &["egui::Popup::", "Popup::"]),
];

const LOCAL_HELPER_NAMES: &[&str] = &["alert", "status_badge", "key_cap"];

const SETTINGS_HORIZONTAL_CALLS: &[&str] = &[
    "ui.horizontal(",
    "ui.horizontal_centered(",
    "ui.horizontal_wrapped(",
];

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
        .join("tests/fixtures/kit_guard")
        .join(name)
}

fn normalize_rel(raw: &str) -> String {
    raw.replace('\\', "/")
}

fn relative(path: &Path) -> String {
    let raw = path
        .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
        .unwrap_or(path)
        .display()
        .to_string();
    normalize_rel(&raw)
}

fn has_kit_ok_reason(line: &str) -> bool {
    line.split_once("// kit-ok:")
        .is_some_and(|(_, reason)| !reason.trim().is_empty())
}

fn ident_boundary_before(code: &str, at: usize) -> bool {
    code[..at]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_' && c != ':')
}

/// Match `pattern` only at a clean identifier/path start so e.g.
/// `TextEdit::` matches both `TextEdit::singleline` and `egui::TextEdit::`,
/// while `my_ui.button(` or `MyFrame::new(` does not false-match.
fn contains_call(code: &str, pattern: &str) -> bool {
    if let Some(after) = pattern.strip_prefix("egui::") {
        let full = code.match_indices(pattern).any(|(at, _)| {
            code[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
        });
        let _ = after;
        return full;
    }
    code.match_indices(pattern).any(|(at, _)| {
        ident_boundary_before(code, at)
            || ((pattern.starts_with("Frame::")
                || pattern.starts_with("TextEdit::")
                || pattern.starts_with("Modal::")
                || pattern.starts_with("Popup::"))
                && code[..at].ends_with("egui::"))
    })
}

fn defines_local_helper(code: &str) -> Option<&'static str> {
    let (_, rest) = code.split_once("fn ")?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let after = &rest[name.len()..];
    let is_fn_def = after.trim_start().starts_with('(') || after.trim_start().starts_with('<');
    if is_fn_def {
        LOCAL_HELPER_NAMES
            .iter()
            .copied()
            .find(|helper| *helper == name)
    } else {
        None
    }
}

fn scan(name: &str, text: &str, check_settings_horizontal: bool) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        if code.trim().is_empty() {
            continue;
        }
        let prev = if index > 0 { lines[index - 1] } else { "" };
        if has_kit_ok_reason(line)
            || (prev.trim_start().starts_with("//") && has_kit_ok_reason(prev))
        {
            continue;
        }
        let mut hit = None;
        for (rule, patterns) in GLOBAL_RULES {
            if patterns.iter().any(|pattern| contains_call(code, pattern)) {
                hit = Some((*rule).to_owned());
                break;
            }
        }
        if hit.is_none()
            && let Some(helper) = defines_local_helper(code)
        {
            hit = Some(format!("local helper `fn {helper}`"));
        }
        if hit.is_none()
            && check_settings_horizontal
            && SETTINGS_HORIZONTAL_CALLS
                .iter()
                .any(|pattern| contains_call(code, pattern))
        {
            hit = Some("raw horizontal layout in Settings".to_owned());
        }
        if let Some(rule) = hit {
            found.push((
                index + 1,
                format!("{name}:{}: [{rule}] {}", index + 1, line.trim()),
            ));
        }
    }
    found
}

#[test]
fn all_files_outside_kit_use_kit() {
    let mut violations = Vec::new();
    for path in sources() {
        let name = relative(&path);
        if name.starts_with(EXEMPT_PREFIX) || EXEMPT_FILES.contains(&name.as_str()) {
            continue;
        }
        let is_settings = SETTINGS_FILES.contains(&name.as_str());
        let text = std::fs::read_to_string(&path).unwrap();
        for (_, entry) in scan(&name, &text, is_settings) {
            violations.push(entry);
        }
    }
    assert!(
        violations.is_empty(),
        "use crate::kit::* primitives instead of raw egui widgets (or annotate genuine custom layouts with `// kit-ok: <reason>`):\n{}",
        violations.join("\n")
    );
}

#[test]
fn the_kit_guard_fixture_catches_every_rule_and_respects_kit_ok() {
    let text = std::fs::read_to_string(fixture("violations.rs")).unwrap();
    let found = scan("violations.rs", &text, true);
    let expected: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("// flagged"))
        .map(|(index, _)| index + 1)
        .collect();
    let mut lines: Vec<usize> = found.into_iter().map(|(line, _)| line).collect();
    lines.sort_unstable();
    assert_eq!(lines, expected);
}

#[test]
fn relative_paths_normalize_windows_separators() {
    let kit_file = normalize_rel(r"kit\alert.rs");
    assert_eq!(kit_file, "kit/alert.rs");
    assert!(kit_file.starts_with(EXEMPT_PREFIX));

    let settings_file = normalize_rel(r"plugins\permissions.rs");
    assert_eq!(settings_file, "plugins/permissions.rs");
    assert!(SETTINGS_FILES.contains(&settings_file.as_str()));
}
