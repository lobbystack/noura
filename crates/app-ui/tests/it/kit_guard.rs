//! Static guard enforcing `crates/app-ui/src/kit/` adoption. Modeled on
//! `tests/it/spacing.rs`: seeded fixtures verify every rule fires and that
//! `// kit-ok: <reason>` skips only the annotated line (or the immediately
//! following line). All 15 Settings screens (plus `plugins/permissions.rs`)
//! must stay at zero violations; non-Settings files still awaiting Phase 2
//! live in [`PHASE_2_ALLOWLIST`], which can only shrink.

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

/// Files that hold the component kit itself, temporary Phase 2 shims, or
/// theme frame factories.
const EXEMPT_PREFIX: &str = "kit/";
const EXEMPT_FILES: &[&str] = &["common.rs", "theme.rs"];

/// Non-Settings files still awaiting Phase 2 migration. Every entry must exist
/// and have at least one violation so this list can only shrink.
const PHASE_2_ALLOWLIST: &[&str] = &[
    // Phase 2A: chrome & overlays
    "finder.rs",
    "location.rs",
    "palette.rs",
    "rail.rs",
    "share.rs",
    "side_panel.rs",
    "tab_bar.rs",
    "tree.rs",
    "waiting.rs",
    "workspace.rs",
    // Phase 2B: content views, onboarding, and plugin_view
    "browser_pane.rs",
    "graph.rs",
    "image_view.rs",
    "inbox.rs",
    "markdown.rs",
    "note.rs",
    "onboarding/mod.rs",
    "pdf_view.rs",
    "plugin_view.rs",
    "plugin_view/avatar.rs",
    "plugin_view/composer.rs",
    "plugin_view/conversation.rs",
    "plugin_view/conversation/steps.rs",
    "plugin_view/edit.rs",
    "plugin_view/form.rs",
    "plugin_view/grouped_picker.rs",
    "plugin_view/popover.rs",
];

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

fn relative(path: &Path) -> String {
    path.strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
        .unwrap_or(path)
        .display()
        .to_string()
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
            || (pattern.starts_with("Frame::") && code[..at].ends_with("egui::"))
            || (pattern.starts_with("TextEdit::") && code[..at].ends_with("egui::"))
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
fn settings_and_unlisted_files_use_kit() {
    let mut violations = Vec::new();
    for path in sources() {
        let name = relative(&path);
        if name.starts_with(EXEMPT_PREFIX) || EXEMPT_FILES.contains(&name.as_str()) {
            continue;
        }
        if PHASE_2_ALLOWLIST.contains(&name.as_str()) {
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
fn phase_2_allowlist_has_no_settings_files_or_stale_entries() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut problems = Vec::new();
    for name in PHASE_2_ALLOWLIST {
        if SETTINGS_FILES.contains(name) {
            problems.push(format!(
                "{name}: Settings files cannot appear in PHASE_2_ALLOWLIST"
            ));
            continue;
        }
        let path = src.join(name);
        let Ok(text) = std::fs::read_to_string(&path) else {
            problems.push(format!("{name}: file does not exist"));
            continue;
        };
        if scan(name, &text, false).is_empty() {
            problems.push(format!(
                "{name}: has 0 violations; remove from PHASE_2_ALLOWLIST"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "PHASE_2_ALLOWLIST is out of date:\n{}",
        problems.join("\n")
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
