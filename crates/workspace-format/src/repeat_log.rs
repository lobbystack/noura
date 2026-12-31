//! What someone did with a repeating task's dates, one line each in the
//! file's `repeat_log`: `2026-12-21 done 2026-12-21T14:03:00Z`.

use jiff::{Timestamp, civil::Date};
use serde_json::Value;

use crate::WorkspaceObject;

/// The date a log line is about and when it was handled.
pub(crate) fn handled(line: &Value) -> Option<(Date, Timestamp)> {
    let mut words = line.as_str()?.split_whitespace();
    let day = words.next()?.parse().ok()?;
    Some((day, words.nth(1)?.parse().ok()?))
}

/// What one write did with the date a repeating task stood at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handled {
    /// The date was passed over, not done.
    pub skipped: bool,
    /// The due date the task stands at now, or `None` once it has no more.
    pub next: Option<String>,
}

/// What the write that turned `before` into `after` did with a date of a
/// repeating task, or `None` when it handled none.
pub fn handled_between(before: &WorkspaceObject, after: &WorkspaceObject) -> Option<Handled> {
    let last = after.properties.get("repeat_log")?.as_array()?.last()?;
    handled(last)?;
    let held = before
        .properties
        .get("repeat_log")
        .and_then(Value::as_array)
        .is_some_and(|lines| lines.contains(last));
    let text = |key: &str| after.properties.get(key).and_then(Value::as_str);
    (!held).then(|| Handled {
        skipped: last
            .as_str()
            .and_then(|line| line.split_whitespace().nth(1))
            == Some("skipped"),
        next: text("due")
            .filter(|_| !matches!(text("status"), Some("done" | "cancelled")))
            .map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn task(properties: Value) -> WorkspaceObject {
        WorkspaceObject {
            id: "task_a".into(),
            object_type: "task".into(),
            title: "Water".into(),
            body: String::new(),
            relative_path: "tasks/Water.md".into(),
            revision: "r1".into(),
            created: None,
            updated: None,
            properties: serde_json::from_value(properties).unwrap(),
        }
    }

    #[test]
    fn a_new_line_at_the_end_says_what_happened() {
        let first = "2026-12-20 done 2026-12-20T09:00:00Z";
        let done = "2026-12-21 done 2026-12-21T09:00:00Z";
        let skipped = "2026-12-22 skipped 2026-12-22T09:00:00Z";
        let at = |due: &str, status: &str, log: &[&str]| {
            task(json!({"due": due, "status": status, "repeat_log": log}))
        };
        let open = at("2026-12-21", "todo", &[first]);
        let moved = at("2026-12-22", "todo", &[first, done]);
        assert_eq!(
            handled_between(&open, &moved),
            Some(Handled {
                skipped: false,
                next: Some("2026-12-22".into())
            })
        );
        let over = at("2026-12-22", "done", &[first, done, skipped]);
        assert_eq!(
            handled_between(&moved, &over),
            Some(Handled {
                skipped: true,
                next: None
            })
        );
        // Opening it again takes a line away, and other changes add none.
        assert_eq!(handled_between(&over, &moved), None);
        assert_eq!(handled_between(&moved, &moved), None);
        assert_eq!(
            handled_between(&task(json!({})), &task(json!({"repeat_log": ["notes"]}))),
            None
        );
        assert_eq!(
            handled_between(&task(json!({})), &task(json!({"repeat_log": done}))),
            None
        );
    }
}
