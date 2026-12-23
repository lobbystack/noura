//! What completing, skipping and reopening do to a repeating task. These
//! are changes to its file, worked out without writing anything, so the
//! lists, the Inbox, the commands and the tools all do the same.
//!
//! The file's due date is where the series stands. Completing or skipping
//! moves it to the next date and notes what happened in `repeat_log`.

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use plugin_sdk::objects::{Changes, Object};
use repeats::{
    End, Rule,
    log::{self, Did, Entry},
    when::When,
};
use serde_json::{Map, Value, json};

use crate::body::{Body, Subtask};

/// How a task repeats, read from its properties.
pub(crate) struct Series {
    pub(crate) due: When,
    pub(crate) rule: Rule,
    /// It counts from the day someone completes it, not from the due date.
    pub(crate) from_done: bool,
}

/// What a file says about repeating.
pub(crate) enum Repeat {
    Never,
    /// The file holds a rule Noura can't follow.
    Unreadable,
    Every(Box<Series>),
}

impl Repeat {
    pub(crate) fn read(properties: &Map<String, Value>, device: &TimeZone) -> Self {
        let text = |key: &str| properties.get(key).and_then(Value::as_str);
        let Some(rule) = text("repeat").filter(|rule| !rule.trim().is_empty()) else {
            return Self::Never;
        };
        let due = text("due").and_then(|due| When::parse(due, text("time_zone"), device));
        match (Rule::parse(rule), due) {
            (Some(rule), Some(due)) => Self::Every(Box::new(Series {
                due,
                rule,
                from_done: text("repeat_from") == Some("completion"),
            })),
            (None, _) => Self::Unreadable,
            // Without a date there is nothing to repeat from.
            (Some(_), None) => Self::Never,
        }
    }
}

impl Series {
    /// The date after this one and the rule from there on, when someone
    /// handles this one on `today`.
    fn next(&self, today: Date) -> Option<(When, Rule)> {
        let (day, rule) = if self.from_done {
            self.rule.after_done(today)?
        } else {
            self.rule.after(&self.due, today.max(self.due.day()))?
        };
        Some((self.due.on(day)?, rule))
    }
}

/// A change to a repeating task's file.
#[derive(Debug)]
pub(crate) struct Step {
    pub(crate) set: Map<String, Value>,
    pub(crate) body: Option<String>,
    /// The date it moved to. `None` when that was the last one.
    pub(crate) next: Option<When>,
    /// What puts the file back as it was.
    pub(crate) undo: Undo,
}

/// The values a step replaced.
#[derive(Debug, Clone)]
pub(crate) struct Undo {
    pub(crate) set: Map<String, Value>,
    pub(crate) remove: Vec<String>,
    pub(crate) body: Option<String>,
}

impl Step {
    pub(crate) fn changes(&self) -> Changes {
        Changes {
            body: self.body.clone(),
            properties: Value::Object(self.set.clone()).to_string(),
            remove: Vec::new(),
        }
    }
}

impl Undo {
    pub(crate) fn changes(&self) -> Changes {
        Changes {
            body: self.body.clone(),
            properties: Value::Object(self.set.clone()).to_string(),
            remove: self.remove.clone(),
        }
    }
}

/// Complete or skip the date `object` stands at. `None` when it isn't an
/// open repeating task, so it completes like any other.
pub(crate) fn step(object: &Object, did: Did, now: Timestamp, device: &TimeZone) -> Option<Step> {
    let properties: Map<String, Value> = serde_json::from_str(&object.properties).ok()?;
    if matches!(
        properties.get("status").and_then(Value::as_str),
        Some("done" | "cancelled")
    ) {
        return None;
    }
    let Repeat::Every(series) = Repeat::read(&properties, device) else {
        return None;
    };
    let entry = Entry {
        day: series.due.day(),
        did,
        at: now,
    };
    let mut set = Map::new();
    set.insert(
        "repeat_log".into(),
        json!(log::with(log_lines(&properties), &entry)),
    );
    let next = series.next(series.due.today(now, device));
    let mut body = None;
    match &next {
        Some((due, rule)) => {
            set.insert("status".into(), json!("todo"));
            set.insert("due".into(), json!(due.text()));
            // Only a count changes the rule. Any other keeps its spelling.
            if matches!(rule.end, End::Count(_)) {
                set.insert("repeat".into(), json!(rule.text()));
            }
            body = unchecked(&object.body);
        }
        None => {
            let status = match did {
                Did::Done => "done",
                Did::Skipped => "cancelled",
            };
            set.insert("status".into(), json!(status));
        }
    }
    let (had, lacked): (Vec<&String>, Vec<&String>) =
        set.keys().partition(|key| properties.contains_key(*key));
    let undo = Undo {
        set: had
            .into_iter()
            .map(|key| (key.clone(), properties[key].clone()))
            .collect(),
        remove: lacked.into_iter().cloned().collect(),
        body: body.is_some().then(|| object.body.clone()),
    };
    Some(Step {
        set,
        body,
        next: next.map(|(due, _)| due),
        undo,
    })
}

/// What opening a finished task again sets. A repeating one loses the log
/// line its last date left, since that date is open again.
pub(crate) fn reopened(object: &Object, device: &TimeZone) -> Map<String, Value> {
    let mut set = Map::new();
    set.insert("status".into(), json!("todo"));
    let properties: Map<String, Value> =
        serde_json::from_str(&object.properties).unwrap_or_default();
    if let Repeat::Every(series) = Repeat::read(&properties, device) {
        let mut lines = log_lines(&properties);
        let last = lines.last().and_then(|line| Entry::parse(line));
        if last.is_some_and(|entry| entry.day == series.due.day()) {
            lines.pop();
            set.insert("repeat_log".into(), json!(lines));
        }
    }
    set
}

fn log_lines(properties: &Map<String, Value>) -> Vec<String> {
    properties
        .get("repeat_log")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// `body` with its subtasks unchecked, or `None` when none was checked.
fn unchecked(body: &str) -> Option<String> {
    let parsed = Body::parse(body);
    if !parsed.subtasks.iter().any(|subtask| subtask.done) {
        return None;
    }
    let subtasks: Vec<Subtask> = parsed
        .subtasks
        .iter()
        .map(|subtask| Subtask {
            text: subtask.text.clone(),
            done: false,
        })
        .collect();
    Some(parsed.with_subtasks(&subtasks))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(properties: Value, body: &str) -> Object {
        Object {
            id: "task_01j00000000000000000000000".into(),
            object_type: "task".into(),
            title: "Water the plants".into(),
            path: "Tasks/Water the plants.md".into(),
            revision: "r1".into(),
            body: body.into(),
            properties: properties.to_string(),
            created: None,
            updated: None,
            problem: None,
        }
    }

    fn zone() -> TimeZone {
        TimeZone::get("America/Toronto").unwrap()
    }

    fn done(object: &Object, now: &str) -> Option<Step> {
        step(object, Did::Done, now.parse().unwrap(), &zone())
    }

    /// `object` with a step's or an undo's changes, as the host writes them.
    fn written(object: &Object, changes: &Changes) -> Object {
        let mut properties: Map<String, Value> = serde_json::from_str(&object.properties).unwrap();
        let set: Map<String, Value> = serde_json::from_str(&changes.properties).unwrap();
        properties.extend(set);
        for key in &changes.remove {
            properties.remove(key);
        }
        task(
            Value::Object(properties),
            changes.body.as_deref().unwrap_or(&object.body),
        )
    }

    #[test]
    fn completing_moves_to_the_next_date_and_undo_puts_everything_back() {
        let before = task(
            json!({"status": "in-progress", "due": "2026-12-21", "repeat": "FREQ=WEEKLY;BYDAY=MO;COUNT=3"}),
            "Both rooms.\n\n- [x] Kitchen\n- [ ] Office\n",
        );
        let step = done(&before, "2026-12-21T14:03:00Z").unwrap();
        let after = written(&before, &step.changes());
        assert_eq!(
            serde_json::from_str::<Value>(&after.properties).unwrap(),
            json!({
                "status": "todo",
                "due": "2026-12-28",
                "repeat": "FREQ=WEEKLY;BYDAY=MO;COUNT=2",
                "repeat_log": ["2026-12-21 done 2026-12-21T14:03:00Z"],
            })
        );
        assert_eq!(after.body, "Both rooms.\n\n- [ ] Kitchen\n- [ ] Office\n");
        let back = written(&after, &step.undo.changes());
        assert_eq!(back.properties, before.properties);
        assert_eq!(back.body, before.body);
    }

    #[test]
    fn a_late_completion_catches_up_once() {
        let late = task(json!({"due": "2026-12-01", "repeat": "FREQ=DAILY"}), "");
        let step = done(&late, "2026-12-21T14:00:00Z").unwrap();
        assert_eq!(step.set["due"], "2026-12-22");
        assert_eq!(step.set["repeat_log"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn today_is_the_day_in_the_series_zone() {
        // 22:00 on the 21st in Toronto is already the 22nd in UTC.
        let day = task(json!({"due": "2026-12-21", "repeat": "FREQ=DAILY"}), "");
        assert_eq!(
            done(&day, "2026-12-22T03:00:00Z").unwrap().set["due"],
            "2026-12-22"
        );
        let tokyo = task(
            json!({"due": "2026-12-22T09:00:00+09:00", "time_zone": "Asia/Tokyo", "repeat": "FREQ=DAILY"}),
            "",
        );
        assert_eq!(
            done(&tokyo, "2026-12-22T03:00:00Z").unwrap().set["due"],
            "2026-12-23T09:00:00+09:00"
        );
    }

    #[test]
    fn the_last_date_finishes_the_task_and_reopening_takes_its_line_back() {
        let last = task(
            json!({"due": "2026-12-21", "repeat": "FREQ=DAILY;COUNT=1"}),
            "",
        );
        let step = done(&last, "2026-12-21T14:00:00Z").unwrap();
        assert!(step.next.is_none());
        let finished = written(&last, &step.changes());
        assert!(finished.properties.contains("\"done\""));
        assert!(done(&finished, "2026-12-21T15:00:00Z").is_none());
        let set = reopened(&finished, &zone());
        assert_eq!(set["status"], "todo");
        assert_eq!(set["repeat_log"], json!([]));
    }

    #[test]
    fn a_task_an_older_version_finished_opens_again_as_it_was() {
        let object = task(
            json!({"status": "done", "due": "2026-12-21", "repeat": "FREQ=DAILY",
                   "repeat_log": ["2026-12-20 done 2026-12-20T14:00:00Z"]}),
            "",
        );
        assert_eq!(
            Value::Object(reopened(&object, &zone())),
            json!({"status": "todo"})
        );
    }

    #[test]
    fn skipping_says_so() {
        let object = task(json!({"due": "2026-12-21", "repeat": "FREQ=DAILY"}), "");
        let now = "2026-12-21T14:00:00Z".parse().unwrap();
        let step = step(&object, Did::Skipped, now, &zone()).unwrap();
        assert_eq!(
            step.set["repeat_log"],
            json!(["2026-12-21 skipped 2026-12-21T14:00:00Z"])
        );
    }

    #[test]
    fn a_task_without_a_rule_noura_follows_completes_like_any_other() {
        for properties in [
            json!({"due": "2026-12-21"}),
            json!({"repeat": "FREQ=DAILY"}),
            json!({"due": "2026-12-21", "repeat": "every blue moon"}),
        ] {
            assert!(done(&task(properties, ""), "2026-12-21T14:00:00Z").is_none());
        }
    }
}
