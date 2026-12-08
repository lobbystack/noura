//! The window's AccessKit tree as text, one node a line, to read what a
//! screen shows without a picture.

use std::fmt::Write as _;

use egui::accesskit::{Role, Toggled};
use egui_kittest::{Harness, kittest::NodeT};

/// The longest value a line shows before it ends in an ellipsis.
const LONGEST_VALUE: usize = 120;

/// The tree under the window's root, one node a line, indented two spaces
/// a level: its role, its label in quotes, `= ` and its value, and its
/// state in brackets, such as `[focused, on]`.
///
/// ```text
/// Window
///   Navigation "Pages"
///     Link "Files" [selected]
///   Switch "Enable Tasks" [on]
///   TextInput "Search" = "jour" [focused]
/// ```
///
/// Containers with no label or value leave no line, and their children
/// show at their level. A text field's text runs and a label that repeats
/// its parent's label, as a heading's does, leave none either.
pub fn tree<S>(harness: &Harness<'static, S>) -> String {
    let mut text = String::new();
    write_node(&mut text, &harness.root(), 0, None);
    text
}

fn write_node(
    text: &mut String,
    node: &egui_kittest::Node<'_>,
    depth: usize,
    parent_label: Option<&str>,
) {
    let data = node.accesskit_node();
    let role = data.role();
    let repeats = role == Role::Label
        && data
            .value()
            .is_some_and(|value| Some(value.as_str()) == parent_label);
    if role == Role::TextRun || repeats {
        return;
    }
    let label = data.label().filter(|label| !label.is_empty());
    let value = data
        .value()
        .filter(|value| !value.is_empty() && Some(value) != label.as_ref());
    let mut states = Vec::new();
    if data.is_focused() {
        states.push("focused");
    }
    match data.toggled() {
        Some(Toggled::True) => states.push("on"),
        Some(Toggled::False) => states.push("off"),
        Some(Toggled::Mixed) => states.push("mixed"),
        None => {}
    }
    if data.is_selected() == Some(true) {
        states.push("selected");
    }
    if data.is_disabled() {
        states.push("disabled");
    }
    let plain = matches!(role, Role::GenericContainer | Role::Unknown);
    let shows = !plain || label.is_some() || value.is_some() || !states.is_empty();
    let children = if shows { depth + 1 } else { depth };
    if shows {
        let _ = write!(text, "{:indent$}{role:?}", "", indent = depth * 2);
        if let Some(label) = &label {
            let _ = write!(text, " {label:?}");
        }
        if let Some(value) = value {
            let _ = write!(text, " = {:?}", shorten(&value));
        } else if let Some(number) = data.numeric_value() {
            let _ = write!(text, " = {}", round(number));
        }
        if !states.is_empty() {
            let _ = write!(text, " [{}]", states.join(", "));
        }
        text.push('\n');
    }
    for child in node.children() {
        let label = if shows {
            label.as_deref()
        } else {
            parent_label
        };
        write_node(text, &child, children, label);
    }
}

/// The nodes under the window's root that have no bounds, so a screen
/// reader can't locate them, each as its role and its label in quotes.
///
/// Two kinds of node may go without bounds, and this leaves them out:
///
/// - A `GenericContainer`, the plain container egui makes for each row,
///   column, frame and scroll area. Screen readers skip it and read its
///   children in its place.
/// - A note's text run without character positions, which holds lines the
///   editor didn't lay out because they're out of view. The editor still
///   reports their text, so that a selection anywhere in the note resolves,
///   but has no place to give it.
pub fn unplaced<S>(harness: &Harness<'static, S>) -> Vec<String> {
    harness
        .root()
        .children_recursive()
        .map(|node| node.accesskit_node())
        .filter(|node| node.data().bounds().is_none())
        .filter(|node| match node.role() {
            Role::GenericContainer => false,
            Role::TextRun => node.data().character_positions().is_some(),
            _ => true,
        })
        .map(|node| {
            let role = node.role();
            match node.label().filter(|label| !label.is_empty()) {
                Some(label) => format!("{role:?} {label:?}"),
                None => format!("{role:?}"),
            }
        })
        .collect()
}

/// `number` to three decimals, without trailing zeros.
fn round(number: f64) -> String {
    let text = format!("{number:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn shorten(value: &str) -> String {
    match value.char_indices().nth(LONGEST_VALUE) {
        Some((end, _)) => format!("{}…", &value[..end]),
        None => value.to_owned(),
    }
}
