//! What completing, skipping and reopening do to a repeating task. These
//! are changes to its file, worked out without writing anything, so the
//! lists, the Inbox, the commands and the tools all do the same.
//!
//! The file's due date is where the series stands. Completing or skipping
//! moves it to the next date and notes what happened in `repeat_log`.

use std::{collections::BTreeMap, sync::Mutex};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use plugin_sdk::{
    Error,
    objects::{self, Changes, Object},
};
use repeats::{
    End, Rule,
    log::{self, Did, Entry},
    when::When,
};
use serde_json::{Map, Value, json};

use crate::{
    body,
    task::{self, TASK},
    views::Now,
};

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
            self.rule.after_done(&self.due, today)?
        } else {
            self.rule.after(&self.due, today.max(self.due.day()))?
        };
        Some((self.due.on(day)?, rule))
    }
}

/// The due date the task with these properties stands at, when it's open
/// and repeats by a rule Noura can follow.
pub(crate) fn stands(properties: &Map<String, Value>) -> Option<String> {
    /// Whether Noura follows each rule seen. A workspace's many tasks
    /// repeat by few rules.
    static FOLLOWED: Mutex<BTreeMap<String, bool>> = Mutex::new(BTreeMap::new());
    const MOST: usize = 1_000;

    let text = |key: &str| properties.get(key).and_then(Value::as_str);
    let rule = text("repeat")?;
    let due = text("due").filter(|due| task::Due::parse(due).is_some())?;
    if closed(properties) {
        return None;
    }
    let mut followed = FOLLOWED.lock().unwrap_or_else(|error| error.into_inner());
    let follows = match followed.get(rule) {
        Some(follows) => *follows,
        None => {
            if followed.len() >= MOST {
                followed.clear();
            }
            let follows = Rule::parse(rule).is_some();
            followed.insert(rule.to_owned(), follows);
            follows
        }
    };
    follows.then(|| due.to_owned())
}

/// Whether nothing is left to do.
fn closed(properties: &Map<String, Value>) -> bool {
    matches!(
        properties.get("status").and_then(Value::as_str),
        Some("done" | "cancelled")
    )
}

/// What someone asks of a task from a row, a menu or a control.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Ask<'a> {
    Status(&'a str),
    /// Pass over the date it stands at.
    Skip,
}

/// Do what `ask` says to the task `row` stands for, as [`task::Task::row`]
/// names it, over the revision the view drew. `None` when someone handled
/// that date already, so there's nothing to do.
pub(crate) fn act(row: &str, revision: &str, ask: Ask) -> Result<Option<Object>, Error> {
    let id = task::of_row(row);
    let object = objects::get(id)?;
    let now = Now::read();
    if let Some(date) = task::date_of_row(row) {
        let properties = properties(&object);
        if stands(&properties).as_deref() != Some(date) {
            return match handled(&properties, date, &now.zone) {
                true => Ok(None),
                false => Err(Error::RevisionConflict(id.to_owned())),
            };
        }
        // It's open already, as when the second click of two clears a box.
        if matches!(ask, Ask::Status("todo")) && object_status(&properties) == "todo" {
            return Ok(None);
        }
    }
    let edit = match ask {
        Ask::Status(status) => {
            let mut edit = Edit::default();
            edit.set.insert("status".into(), json!(status));
            settled(&object, edit, &now)
        }
        Ask::Skip => match step(&object, Did::Skipped, now.instant, &now.zone) {
            Some(step) => step.edit(),
            None => return Ok(None),
        },
    };
    objects::update(id, revision, &edit.changes()).map(Some)
}

fn object_status(properties: &Map<String, Value>) -> &str {
    properties
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("todo")
}

/// Whether the log says someone completed or skipped the due date `date`.
fn handled(properties: &Map<String, Value>, date: &str, device: &TimeZone) -> bool {
    let zone = properties.get("time_zone").and_then(Value::as_str);
    let day = When::parse(date, zone, device).map(|due| due.day());
    log::lines(properties.get("repeat_log"))
        .iter()
        .filter_map(|line| Entry::parse(line.as_str()?))
        .any(|entry| Some(entry.day) == day)
}

pub(crate) fn properties(object: &Object) -> Map<String, Value> {
    serde_json::from_str(&object.properties).unwrap_or_default()
}

/// A change to a task's file.
#[derive(Debug, Default)]
pub(crate) struct Edit {
    pub(crate) set: Map<String, Value>,
    pub(crate) remove: Vec<String>,
    pub(crate) body: Option<String>,
}

impl Edit {
    pub(crate) fn changes(self) -> Changes {
        Changes {
            body: self.body,
            properties: Value::Object(self.set).to_string(),
            remove: self.remove,
        }
    }

    /// The properties of `object` with this change made.
    fn over(&self, object: &Object) -> Map<String, Value> {
        let mut after = properties(object);
        for key in &self.remove {
            after.remove(key);
        }
        after.extend(self.set.clone());
        after
    }
}

/// Write `edit` to the task `id` over `revision`, and move a repeating task
/// it completes to its next date.
pub(crate) fn write(id: &str, revision: &str, edit: Edit) -> Result<Object, Error> {
    // Only a new status completes or reopens it.
    let edit = match edit.set.contains_key("status").then(|| objects::get(id)) {
        Some(Ok(object)) if object.object_type == TASK && object.revision == revision => {
            settled(&object, edit, &Now::read())
        }
        // The write says what's wrong.
        _ => edit,
    };
    objects::update(id, revision, &edit.changes())
}

/// `edit` with what completing or reopening a repeating task adds to it.
fn settled(object: &Object, mut edit: Edit, now: &Now) -> Edit {
    let mut after = edit.over(object);
    let before = properties(object);
    let opens = |status: &str| matches!(status, "todo" | "in-progress");
    match edit.set.get("status").and_then(Value::as_str) {
        Some("done") if !closed(&before) => {
            // The step starts from the open task.
            after.insert("status".into(), json!(object_status(&before)));
            let mut open = object.clone();
            open.properties = Value::Object(after).to_string();
            if let Some(body) = &edit.body {
                open.body.clone_from(body);
            }
            if let Some(step) = step(&open, Did::Done, now.instant, &now.zone) {
                // Its place in the column of done cards isn't one among
                // those to do.
                if step.next.is_some() {
                    edit.set.remove("kanban_order");
                }
                edit.remove.retain(|key| !step.set.contains_key(key));
                edit.set.extend(step.set);
                edit.body = step.body.or(edit.body);
            }
        }
        Some(status) if opens(status) && closed(&before) => {
            if let Some(log) = reopened_log(&before, &now.zone) {
                edit.set.insert("repeat_log".into(), log);
            }
        }
        _ => {}
    }
    edit
}

/// The time zone a repeating task with these properties needs in its file,
/// so its time stays the same wherever it's read: this device's, unless it
/// has no time or names one already.
pub(crate) fn zone_for(properties: &Map<String, Value>, now: &Now) -> Option<String> {
    let timed = properties
        .get("due")
        .and_then(Value::as_str)
        .is_some_and(|due| due.len() > 10);
    let named = properties.get("time_zone").is_some_and(Value::is_string);
    (timed && !named)
        .then(|| now.zone.iana_name().map(str::to_owned))
        .flatten()
}

/// A change to a repeating task's file.
#[derive(Debug)]
pub(crate) struct Step {
    pub(crate) set: Map<String, Value>,
    pub(crate) body: Option<String>,
    /// The date it moved to. `None` when that was the last one.
    pub(crate) next: Option<When>,
}

impl Step {
    fn edit(self) -> Edit {
        Edit {
            set: self.set,
            remove: Vec::new(),
            body: self.body,
        }
    }
}

/// Complete or skip the date `object` stands at. `None` when it isn't an
/// open repeating task, so it completes like any other.
pub(crate) fn step(object: &Object, did: Did, now: Timestamp, device: &TimeZone) -> Option<Step> {
    let properties: Map<String, Value> = serde_json::from_str(&object.properties).ok()?;
    if closed(&properties) {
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
        json!(log::with(log::lines(properties.get("repeat_log")), &entry)),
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
            body = body::unchecked(&object.body);
        }
        None => {
            set.insert("status".into(), json!("done"));
        }
    }
    Some(Step {
        set,
        body,
        next: next.map(|(due, _)| due),
    })
}

/// The log of a finished repeating task once it opens again: without the
/// line its last date left, since that date is open again. `None` when the
/// log stays as it is.
fn reopened_log(properties: &Map<String, Value>, device: &TimeZone) -> Option<Value> {
    let Repeat::Every(series) = Repeat::read(properties, device) else {
        return None;
    };
    let mut lines = log::lines(properties.get("repeat_log"));
    let last = lines.last()?.as_str().and_then(Entry::parse)?;
    (last.day == series.due.day()).then(|| {
        lines.pop();
        json!(lines)
    })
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

    fn at(instant: &str) -> Now {
        let instant: Timestamp = instant.parse().unwrap();
        Now {
            instant,
            zone: zone(),
            today: instant.to_zoned(zone()).date(),
        }
    }

    fn status(status: &str) -> Edit {
        let mut edit = Edit::default();
        edit.set.insert("status".into(), json!(status));
        edit
    }

    /// As when a card lands in the Done column of a board, which also sends
    /// its place there.
    #[test]
    fn an_edit_that_completes_keeps_the_rest_but_not_the_place_among_done_cards() {
        let before = task(
            json!({"status": "todo", "due": "2026-12-21", "repeat": "FREQ=DAILY", "kanban_order": "b"}),
            "- [x] Kitchen\n",
        );
        let mut edit = status("done");
        edit.set.insert("kanban_order".into(), json!("z"));
        edit.set.insert("priority".into(), json!("high"));
        edit.body = Some("Both rooms.\n\n- [x] Kitchen\n".into());
        let after = written(
            &before,
            &settled(&before, edit, &at("2026-12-21T14:00:00Z")).changes(),
        );
        let held = properties(&after);
        assert_eq!(held["status"], "todo");
        assert_eq!(held["due"], "2026-12-22");
        assert_eq!(held["kanban_order"], "b");
        assert_eq!(held["priority"], "high");
        assert_eq!(after.body, "Both rooms.\n\n- [ ] Kitchen\n");
    }

    #[test]
    fn a_row_names_the_date_only_of_an_open_task_that_repeats() {
        let stands = |properties: Value| super::stands(properties.as_object().unwrap());
        let daily = json!({"due": "2026-12-21", "repeat": "FREQ=DAILY"});
        assert_eq!(stands(daily).as_deref(), Some("2026-12-21"));
        for other in [
            json!({"due": "2026-12-21"}),
            json!({"repeat": "FREQ=DAILY"}),
            json!({"due": "2026-12-21", "repeat": true}),
            json!({"due": "2026-12-21", "repeat": "every blue moon"}),
            json!({"due": "2026-12-21", "repeat": "FREQ=DAILY", "status": "done"}),
            json!({"due": "2026-12-21", "repeat": "FREQ=DAILY", "status": "cancelled"}),
        ] {
            assert_eq!(stands(other.clone()), None, "{other}");
        }
    }

    #[test]
    fn completing_moves_to_the_next_date_and_unchecks_the_subtasks() {
        let before = task(
            json!({"status": "in-progress", "due": "2026-12-21", "repeat": "FREQ=WEEKLY;BYDAY=MO;COUNT=3"}),
            "Both rooms.\n\n- [x] Kitchen\n- [ ] Office\n",
        );
        let step = done(&before, "2026-12-21T14:03:00Z").unwrap();
        let after = written(&before, &step.edit().changes());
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
        let finished = written(&last, &step.edit().changes());
        assert!(finished.properties.contains("\"done\""));
        assert!(done(&finished, "2026-12-21T15:00:00Z").is_none());
        // Skipping the last date finishes the series too. The log says how.
        let now = "2026-12-21T14:00:00Z".parse().unwrap();
        let skipped = super::step(&last, Did::Skipped, now, &zone()).unwrap();
        assert_eq!(skipped.set["status"], "done");
        let opened = settled(&finished, status("todo"), &at("2026-12-21T15:00:00Z"));
        assert_eq!(
            Value::Object(opened.set),
            json!({"status": "todo", "repeat_log": []})
        );
    }

    #[test]
    fn a_task_an_older_version_finished_opens_again_as_it_was() {
        let object = task(
            json!({"status": "done", "due": "2026-12-21", "repeat": "FREQ=DAILY",
                   "repeat_log": ["2026-12-20 done 2026-12-20T14:00:00Z"]}),
            "",
        );
        let opened = settled(&object, status("in-progress"), &at("2026-12-21T15:00:00Z"));
        assert_eq!(Value::Object(opened.set), json!({"status": "in-progress"}));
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
    fn a_log_someone_wrote_by_hand_keeps_every_line() {
        for (held, kept) in [
            (
                json!(["by hand", 7, {"a": 1}]),
                json!(["by hand", 7, {"a": 1}]),
            ),
            (json!("one line"), json!(["one line"])),
        ] {
            let object = task(
                json!({"due": "2026-12-21", "repeat": "FREQ=DAILY", "repeat_log": held}),
                "",
            );
            let step = done(&object, "2026-12-21T14:00:00Z").unwrap();
            let mut lines = step.set["repeat_log"].as_array().unwrap().clone();
            lines.pop();
            assert_eq!(Value::Array(lines), kept);
        }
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
