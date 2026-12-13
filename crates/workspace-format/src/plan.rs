//! A chat's plan: `Plan.md` in the chat's folder, a Markdown checklist
//! that `noura__plan` rewrites and that each request of the chat's runs
//! recites at its end. You can edit it like any note; Noura reads it
//! fresh for each request.
//!
//! Noura writes one item per line, `- [ ] ` for an item still to do and
//! `- [x] ` for one done, with LF line endings and nothing else. Reading
//! takes any line in either form, with `*` or `+` for `-` and `X` for
//! `x`, and ignores every other line.

/// The plan's file name in its chat's folder.
pub const PLAN_FILE: &str = "Plan.md";

/// The most items a plan holds.
pub const MAX_ITEMS: usize = 50;

/// The most characters one item holds.
pub const MAX_ITEM_CHARS: usize = 500;

/// One item of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanItem {
    pub text: String,
    pub done: bool,
}

/// Why a plan can't be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanProblem {
    /// More than [`MAX_ITEMS`] items.
    TooManyItems,
    /// An item with no text, more than [`MAX_ITEM_CHARS`] characters, or
    /// a line break or another control character.
    InvalidItem(usize),
}

impl PlanProblem {
    /// The problem's code.
    pub fn code(self) -> &'static str {
        match self {
            Self::TooManyItems => "too_many_items",
            Self::InvalidItem(_) => "invalid_item",
        }
    }
}

/// The plan's file, holding `items` in order.
pub fn serialize(items: &[PlanItem]) -> Result<String, PlanProblem> {
    if items.len() > MAX_ITEMS {
        return Err(PlanProblem::TooManyItems);
    }
    let mut text = String::new();
    for (index, item) in items.iter().enumerate() {
        let line = item.text.trim();
        if line.is_empty()
            || line.chars().count() > MAX_ITEM_CHARS
            || line.chars().any(char::is_control)
        {
            return Err(PlanProblem::InvalidItem(index));
        }
        text.push_str(if item.done { "- [x] " } else { "- [ ] " });
        text.push_str(line);
        text.push('\n');
    }
    Ok(text)
}

/// The items of a plan's file, in order.
pub fn parse(text: &str) -> Vec<PlanItem> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let rest = ["- [", "* [", "+ ["]
                .iter()
                .find_map(|start| line.strip_prefix(start))?;
            let (mark, text) = rest.split_at_checked(1)?;
            let text = text.strip_prefix("] ")?.trim();
            let done = match mark {
                " " => false,
                "x" | "X" => true,
                _ => return None,
            };
            (!text.is_empty()).then(|| PlanItem {
                text: text.to_owned(),
                done,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::text_edit::{TextEdit, apply_edits};

    #[test]
    fn the_shared_fixture_holds() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/agent-files-v1.json"
        ))
        .unwrap();
        let items = |value: &Value| -> Vec<PlanItem> {
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|item| PlanItem {
                    text: item["text"].as_str().unwrap().to_owned(),
                    done: item["done"].as_bool().unwrap(),
                })
                .collect()
        };
        for case in fixture["plans"].as_array().unwrap() {
            let name = &case["name"];
            match serialize(&items(&case["items"])) {
                Ok(file) => assert_eq!(file, case["file"], "{name}"),
                Err(problem) => assert_eq!(problem.code(), case["error"], "{name}"),
            }
        }
        for case in fixture["plan_reads"].as_array().unwrap() {
            assert_eq!(
                parse(case["file"].as_str().unwrap()),
                items(&case["items"]),
                "{}",
                case["name"]
            );
        }
        for case in fixture["edits"].as_array().unwrap() {
            let name = &case["name"];
            let edits: Vec<TextEdit> = case["edits"]
                .as_array()
                .unwrap()
                .iter()
                .map(|edit| TextEdit {
                    old_text: edit["oldText"].as_str().unwrap().to_owned(),
                    new_text: edit["newText"].as_str().unwrap().to_owned(),
                })
                .collect();
            let before = case["before"].as_str().unwrap().as_bytes();
            match (apply_edits(before, &edits), &case["after"]) {
                (Ok(after), Value::String(expected)) => {
                    assert_eq!(after, expected.as_bytes(), "{name}");
                }
                (Err(error), Value::Null) => {
                    let expected = &case["error"];
                    assert_eq!(error.code(), expected["code"], "{name}");
                    assert_eq!(
                        error.edit(),
                        expected["edit"].as_u64().map(|edit| edit as usize)
                    );
                    if let crate::text_edit::EditError::NotUnique { count, .. } = error {
                        assert_eq!(Some(count as u64), expected["count"].as_u64(), "{name}");
                    }
                }
                (read, expected) => panic!("{name}: {read:?}, expected {expected}"),
            }
        }
        for case in fixture["declared_types"].as_array().unwrap() {
            assert_eq!(
                crate::declared_type(case["file"].as_str().unwrap().as_bytes()).as_deref(),
                case["type"].as_str(),
                "{}",
                case["name"]
            );
        }
    }
}
