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
/// Containers with no label or value, and the text runs inside a text
/// field, which repeat its value, leave no line; their children show at
/// their level.
pub fn tree<S>(harness: &Harness<'static, S>) -> String {
    let mut text = String::new();
    write_node(&mut text, &harness.root(), 0);
    text
}

fn write_node(text: &mut String, node: &egui_kittest::Node<'_>, depth: usize) {
    let data = node.accesskit_node();
    let role = data.role();
    if role == Role::TextRun {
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
        if let Some(label) = label {
            let _ = write!(text, " {label:?}");
        }
        if let Some(value) = value {
            let _ = write!(text, " = {:?}", shorten(&value));
        } else if let Some(number) = data.numeric_value() {
            let _ = write!(text, " = {number}");
        }
        if !states.is_empty() {
            let _ = write!(text, " [{}]", states.join(", "));
        }
        text.push('\n');
    }
    for child in node.children() {
        write_node(text, &child, children);
    }
}

fn shorten(value: &str) -> String {
    match value.char_indices().nth(LONGEST_VALUE) {
        Some((end, _)) => format!("{}…", &value[..end]),
        None => value.to_owned(),
    }
}
