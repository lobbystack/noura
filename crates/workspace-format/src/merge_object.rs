//! A three-way merge of one managed object that two devices changed.
//!
//! Each property merges on its own. The case this exists for is a repeating
//! task completed on two devices: both moved it to the next date, and their
//! `updated` times and log lines differ, so the files do too. The merge
//! moves it once and keeps one line for that date.
//!
//! The answer depends only on the three versions and never on which side is
//! which, so every device writes the same bytes.

use std::collections::BTreeSet;

use jiff::{Timestamp, civil::Date};
use serde_json::{Map, Value};

use crate::{WorkspaceObject, merge::merge_text};

/// What moving a series to its next date sets, apart from its log.
const MOVED: [&str; 3] = ["due", "repeat", "status"];

/// The lists whose entries merge one by one.
const LISTS: [&str; 2] = ["repeat_except", "repeat_changes"];

/// `one` and `other`, which both changed `base`, as one object. `None` when
/// they changed the same thing in ways only a person can settle.
pub fn merge_objects(
    base: &WorkspaceObject,
    one: &WorkspaceObject,
    other: &WorkspaceObject,
) -> Option<WorkspaceObject> {
    let same = |left: &WorkspaceObject, right: &WorkspaceObject| {
        left.id == right.id && left.object_type == right.object_type
    };
    if !same(base, one) || !same(base, other) {
        return None;
    }
    let path = one_change(
        &base.relative_path,
        &one.relative_path,
        &other.relative_path,
    )?;
    let title = if *path == one.relative_path {
        &one.title
    } else {
        &other.title
    };
    let body = match one_change(&base.body, &one.body, &other.body) {
        Some(body) => body.clone(),
        None => {
            // In one order, whichever side is `one`.
            let (first, second) = if one.body <= other.body {
                (one, other)
            } else {
                (other, one)
            };
            merge_text(&base.body, &first.body, &second.body)?
        }
    };
    Some(WorkspaceObject {
        id: base.id.clone(),
        object_type: base.object_type.clone(),
        title: title.clone(),
        body,
        relative_path: path.clone(),
        revision: String::new(),
        created: one_change(&base.created, &one.created, &other.created)?.clone(),
        updated: later(&one.updated, &other.updated),
        properties: properties(
            &json(&base.properties)?,
            &json(&one.properties)?,
            &json(&other.properties)?,
        )
        .and_then(|merged| serde_json::from_value(Value::Object(merged)).ok())?,
    })
}

fn json(properties: &impl serde::Serialize) -> Option<Map<String, Value>> {
    match serde_json::to_value(properties).ok()? {
        Value::Object(properties) => Some(properties),
        _ => None,
    }
}

/// The value one side changed, or that both agree on.
fn one_change<'a, T: PartialEq>(base: &T, one: &'a T, other: &'a T) -> Option<&'a T> {
    if one == other || other == base {
        Some(one)
    } else if one == base {
        Some(other)
    } else {
        None
    }
}

/// The later of two RFC 3339 times. One that doesn't parse loses.
fn later(one: &Option<String>, other: &Option<String>) -> Option<String> {
    let key = |time: &Option<String>| {
        let at: Option<Timestamp> = time.as_deref().and_then(|time| time.parse().ok());
        (at, time.clone())
    };
    if key(one) >= key(other) {
        one.clone()
    } else {
        other.clone()
    }
}

fn properties(
    base: &Map<String, Value>,
    one: &Map<String, Value>,
    other: &Map<String, Value>,
) -> Option<Map<String, Value>> {
    let moved = Moved::of(base, one, other)?;
    let keys: BTreeSet<&String> = base.keys().chain(one.keys()).chain(other.keys()).collect();
    let mut merged = Map::new();
    for key in keys {
        let sides = (base.get(key), one.get(key), other.get(key));
        let value = if key == "repeat_log" {
            (sides.1.is_some() || sides.2.is_some()).then(|| Value::Array(moved.log.clone()))
        } else if let (Some(ahead), true) = (moved.ahead, MOVED.contains(&key.as_str())) {
            ahead.get(key).cloned()
        } else if let Some(value) = one_change(&sides.0, &sides.1, &sides.2) {
            value.cloned()
        } else if LISTS.contains(&key.as_str()) {
            Some(list(sides.0, sides.1?, sides.2?)?)
        } else {
            return None;
        };
        if let Some(value) = value {
            merged.insert(key.clone(), value);
        }
    }
    Some(merged)
}

/// What two devices did with the dates of a repeating task.
struct Moved<'a> {
    /// The side whose series stands later, when both handled the same date.
    ahead: Option<&'a Map<String, Value>>,
    log: Vec<Value>,
}

impl<'a> Moved<'a> {
    fn of(
        base: &Map<String, Value>,
        one: &'a Map<String, Value>,
        other: &'a Map<String, Value>,
    ) -> Option<Self> {
        let was = entries(base)?;
        let (left, right) = (entries(one)?, entries(other)?);
        if left == was || right == was {
            let log = if left == was { right } else { left };
            return Some(Self { ahead: None, log });
        }
        // A line someone removed, as undoing a completion does, isn't a line
        // the other side added.
        let added = |side: &[Value]| -> Vec<Value> {
            side.iter()
                .filter(|line| !was.contains(line))
                .cloned()
                .collect()
        };
        let (new_left, new_right) = (added(&left), added(&right));
        let days = |lines: &[Value]| -> BTreeSet<String> {
            lines
                .iter()
                .filter_map(|line| handled(line).map(|(day, _)| day.to_string()))
                .collect()
        };
        let both = !days(&new_left).is_disjoint(&days(&new_right));
        let mut lines: Vec<Value> = new_left;
        lines.extend(new_right);
        // The first thing done to a date stands.
        lines.sort_by_key(|line| (handled(line), line.to_string()));
        lines.dedup();
        lines.dedup_by_key(|line| {
            handled(line).map_or_else(|| line.to_string(), |(day, _)| day.to_string())
        });
        let mut log: Vec<Value> = was
            .iter()
            .filter(|line| left.contains(line) && right.contains(line))
            .cloned()
            .collect();
        log.extend(lines);
        let ahead = if both { Some(ahead(one, other)?) } else { None };
        Some(Self { ahead, log })
    }
}

/// The side whose due date is later. `None` when the two can't be compared,
/// or stand on one date and still disagree.
fn ahead<'a>(
    one: &'a Map<String, Value>,
    other: &'a Map<String, Value>,
) -> Option<&'a Map<String, Value>> {
    if MOVED.iter().all(|key| one.get(*key) == other.get(*key)) {
        return Some(one);
    }
    let due = |side: &Map<String, Value>| side.get("due")?.as_str().map(str::to_owned);
    let (left, right) = (due(one)?, due(other)?);
    let order = if left.len() == 10 && right.len() == 10 {
        left.parse::<Date>().ok()?.cmp(&right.parse().ok()?)
    } else {
        left.parse::<Timestamp>().ok()?.cmp(&right.parse().ok()?)
    };
    match order {
        std::cmp::Ordering::Greater => Some(one),
        std::cmp::Ordering::Less => Some(other),
        std::cmp::Ordering::Equal => None,
    }
}

/// The lines of a `repeat_log`, or `None` when it isn't a list.
fn entries(properties: &Map<String, Value>) -> Option<Vec<Value>> {
    match properties.get("repeat_log") {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Array(lines)) => Some(lines.clone()),
        Some(_) => None,
    }
}

/// The date a log line is about and when it was handled.
fn handled(line: &Value) -> Option<(Date, Timestamp)> {
    let mut words = line.as_str()?.split_whitespace();
    let day = words.next()?.parse().ok()?;
    Some((day, words.nth(1)?.parse().ok()?))
}

/// The entries of a list both sides changed: what either added, without
/// what either removed. `None` when both gave one date different changes.
fn list(base: Option<&Value>, one: &Value, other: &Value) -> Option<Value> {
    let empty = Vec::new();
    let base = base.and_then(Value::as_array).unwrap_or(&empty);
    let (one, other) = (one.as_array()?, other.as_array()?);
    let mut merged: Vec<Value> = base
        .iter()
        .filter(|entry| one.contains(entry) && other.contains(entry))
        .cloned()
        .collect();
    for entry in one.iter().chain(other) {
        if !base.contains(entry) && !merged.contains(entry) {
            merged.push(entry.clone());
        }
    }
    let name = |entry: &Value| {
        entry
            .get("date")
            .unwrap_or(entry)
            .as_str()
            .map(str::to_owned)
    };
    merged.sort_by_key(|entry| (name(entry), entry.to_string()));
    let clash = merged
        .windows(2)
        .any(|pair| name(&pair[0]).is_some() && name(&pair[0]) == name(&pair[1]));
    (!clash).then_some(Value::Array(merged))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    fn task(properties: Value, updated: &str) -> WorkspaceObject {
        WorkspaceObject {
            id: "task_01j00000000000000000000000".into(),
            object_type: "task".into(),
            title: "Water the plants".into(),
            body: "- [ ] Kitchen\n- [ ] Office\n".into(),
            relative_path: "Tasks/Water the plants.md".into(),
            revision: String::new(),
            created: None,
            updated: Some(updated.into()),
            properties: serde_json::from_value(properties).unwrap(),
        }
    }

    fn base() -> WorkspaceObject {
        task(
            json!({"status": "todo", "due": "2026-12-21", "repeat": "FREQ=DAILY;COUNT=9"}),
            "2026-12-20T10:00:00Z",
        )
    }

    /// The task after someone handled its dates at `times`, one each.
    fn handled_at(times: &[&str]) -> WorkspaceObject {
        let log: Vec<String> = times
            .iter()
            .enumerate()
            .map(|(at, time)| format!("2026-12-{} done {time}", 21 + at))
            .collect();
        task(
            json!({
                "status": "todo",
                "due": format!("2026-12-{}", 21 + times.len()),
                "repeat": format!("FREQ=DAILY;COUNT={}", 9 - times.len()),
                "repeat_log": log,
            }),
            times.last().unwrap(),
        )
    }

    fn both_ways(one: &WorkspaceObject, other: &WorkspaceObject) -> Option<WorkspaceObject> {
        let merged = merge_objects(&base(), one, other);
        assert_eq!(merged, merge_objects(&base(), other, one));
        merged
    }

    #[test]
    fn two_devices_completing_one_date_move_it_once() {
        let laptop = handled_at(&["2026-12-21T09:00:00Z"]);
        let desktop = handled_at(&["2026-12-21T12:00:00Z"]);
        let merged = both_ways(&laptop, &desktop).unwrap();
        assert_eq!(merged.properties, laptop.properties);
        assert_eq!(merged.updated, desktop.updated);
    }

    #[test]
    fn the_device_that_got_further_sets_the_date() {
        let laptop = handled_at(&["2026-12-21T09:00:00Z"]);
        let desktop = handled_at(&["2026-12-21T12:00:00Z", "2026-12-22T12:00:00Z"]);
        let merged = both_ways(&laptop, &desktop).unwrap();
        assert_eq!(merged.properties["due"], "2026-12-23");
        assert_eq!(merged.properties["repeat"], "FREQ=DAILY;COUNT=7");
        assert_eq!(
            merged.properties["repeat_log"],
            json!([
                "2026-12-21 done 2026-12-21T09:00:00Z",
                "2026-12-22 done 2026-12-22T12:00:00Z"
            ])
        );
    }

    #[test]
    fn a_completion_keeps_what_the_other_device_edited() {
        let done = handled_at(&["2026-12-21T09:00:00Z"]);
        let mut edited = base();
        edited.properties.insert("priority".into(), json!("high"));
        edited.body = "- [ ] Kitchen\n- [ ] Office\n- [ ] Hall\n".into();
        let merged = both_ways(&done, &edited).unwrap();
        assert_eq!(merged.properties["due"], "2026-12-22");
        assert_eq!(merged.properties["priority"], "high");
        assert_eq!(merged.body, edited.body);
    }

    #[test]
    fn a_completion_and_a_new_date_need_a_person() {
        let done = handled_at(&["2026-12-21T09:00:00Z"]);
        let mut moved = base();
        moved.properties.insert("due".into(), json!("2026-12-24"));
        assert_eq!(both_ways(&done, &moved), None);
    }

    #[test]
    fn changed_and_deleted_dates_of_an_event_combine() {
        let with = |properties: Value| {
            let mut event = base();
            event.properties = serde_json::from_value(properties).unwrap();
            event
        };
        let start = with(json!({"repeat_except": ["2026-12-28"]}));
        let one = with(json!({"repeat_except": ["2026-12-28", "2027-01-04"],
            "repeat_changes": [{"date": "2027-01-11", "start": "2027-01-12"}]}));
        let other = with(json!({"repeat_except": ["2026-12-28", "2027-01-18"],
            "repeat_changes": [{"date": "2027-01-25", "start": "2027-01-26"}]}));
        let merged = merge_objects(&start, &one, &other).unwrap();
        assert_eq!(
            merged.properties["repeat_except"],
            json!(["2026-12-28", "2027-01-04", "2027-01-18"])
        );
        assert_eq!(
            merged.properties["repeat_changes"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let clash = with(json!({"repeat_except": ["2026-12-28"],
            "repeat_changes": [{"date": "2027-01-11", "start": "2027-01-13"}]}));
        assert_eq!(merge_objects(&start, &one, &clash), None);
    }

    proptest! {
        #[test]
        fn any_two_completions_agree_whichever_side_merges(
            left in proptest::collection::vec(0u32..24, 1..6),
            right in proptest::collection::vec(0u32..24, 1..6),
        ) {
            let times = |hours: &[u32]| -> Vec<String> {
                hours.iter().enumerate()
                    .map(|(at, hour)| format!("2026-12-{}T{hour:02}:00:00Z", 21 + at)).collect()
            };
            let (left, right) = (times(&left), times(&right));
            let side = |times: &[String]| handled_at(&times.iter().map(String::as_str).collect::<Vec<_>>());
            let merged = both_ways(&side(&left), &side(&right)).unwrap();
            let most = left.len().max(right.len());
            prop_assert_eq!(&merged.properties["due"], &json!(format!("2026-12-{}", 21 + most)));
            prop_assert_eq!(merged.properties["repeat_log"].as_array().unwrap().len(), most);
        }
    }
}
