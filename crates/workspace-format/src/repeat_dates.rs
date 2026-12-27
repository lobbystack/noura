//! What a write did to the dates of an event that repeats. A series is one
//! file, so changing or deleting one of its dates is a change to that file,
//! and the window offers to undo it.

use serde_json::Value;

use crate::WorkspaceObject;

/// The properties that say when a series happens.
const DATES: [&str; 6] = [
    "start",
    "end",
    "time_zone",
    "repeat",
    "repeat_except",
    "repeat_changes",
];

/// What one write did with the dates of a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatesWritten {
    /// It deleted one of them.
    Deleted,
    /// It moved, renamed or ended some, or changed how they repeat.
    Changed,
}

/// What the write that turned `before` into `after` did with the dates of a
/// repeating event, or `None` when it left them as they were.
pub fn dates_between(before: &WorkspaceObject, after: &WorkspaceObject) -> Option<DatesWritten> {
    let repeats = before.object_type == "event"
        && before
            .properties
            .get("repeat")
            .and_then(Value::as_str)
            .is_some_and(|rule| !rule.trim().is_empty());
    let differs = |key: &str| before.properties.get(key) != after.properties.get(key);
    if !repeats || !DATES.iter().any(|key| differs(key)) {
        return None;
    }
    let deleted = |object: &WorkspaceObject| {
        let dates = object.properties.get("repeat_except");
        dates.and_then(Value::as_array).map_or(0, Vec::len)
    };
    Some(if deleted(after) > deleted(before) {
        DatesWritten::Deleted
    } else {
        DatesWritten::Changed
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn event(properties: Value) -> WorkspaceObject {
        WorkspaceObject {
            id: "event_a".into(),
            object_type: "event".into(),
            title: "Rowing".into(),
            body: String::new(),
            relative_path: "Events/Rowing.md".into(),
            revision: "r1".into(),
            created: None,
            updated: None,
            properties: serde_json::from_value(properties).unwrap(),
        }
    }

    #[test]
    fn a_write_to_the_dates_of_a_series_counts_and_no_other() {
        let start = "2026-10-21T18:00:00-04:00";
        let series = event(json!({ "start": start, "repeat": "FREQ=WEEKLY", "calendar": "a" }));
        let deleted = event(json!({
            "start": start, "repeat": "FREQ=WEEKLY", "calendar": "a",
            "repeat_except": ["2026-10-28"],
        }));
        let ended = event(json!({
            "start": start, "repeat": "FREQ=WEEKLY;COUNT=2", "calendar": "a",
        }));
        let other = event(json!({ "start": start, "repeat": "FREQ=WEEKLY", "calendar": "b" }));
        let once = event(json!({ "start": start }));
        assert_eq!(
            dates_between(&series, &deleted),
            Some(DatesWritten::Deleted)
        );
        assert_eq!(dates_between(&series, &ended), Some(DatesWritten::Changed));
        assert_eq!(dates_between(&series, &once), Some(DatesWritten::Changed));
        assert_eq!(dates_between(&series, &other), None);
        // It happened once, so nothing but its own time changed.
        assert_eq!(dates_between(&once, &series), None);
    }
}
