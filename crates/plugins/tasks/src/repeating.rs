//! How the selected task repeats, in its details: the shared controls for
//! its due date, and the dates it left behind. Each pick writes the file, as
//! the details' other controls do.

use plugin_sdk::{Value, View, locale, objects::Object};
use repeats::{
    controls::{self, Controls, Held},
    log::{self, Did, Entry},
    when::When,
};
use serde_json::{Value as Json, json};

use crate::{
    details::{field, node},
    repeat::{self, Repeat},
    views::{self, Now},
};

pub(crate) use repeats::controls::{CUSTOM, PICKER, ROW};

/// The section of past dates.
pub(crate) const PAST: &str = "past";

/// A change to a task's properties: what it sets, and what it removes.
pub(crate) type Change = (Json, Vec<String>);

/// How a task repeats, for its details.
pub(crate) struct Repeating {
    /// Its controls, once it has a due date.
    controls: Option<Controls>,
    /// The dates it left behind, oldest first.
    past: Vec<Entry>,
    /// The time zone its file lacks.
    zone: Option<String>,
    now: Now,
}

impl Repeating {
    pub(crate) fn read(object: &Object) -> Self {
        Self::at(object, Now::read())
    }

    fn at(object: &Object, now: Now) -> Self {
        let properties = repeat::properties(object);
        let text = |key: &str| properties.get(key).and_then(Json::as_str);
        let due = text("due").and_then(|due| When::parse(due, text("time_zone"), &now.zone));
        let (held, from_done) = match Repeat::read(&properties, &now.zone) {
            Repeat::Never => (Held::Never, false),
            Repeat::Unreadable => (Held::Unreadable, false),
            Repeat::Every(series) => (Held::Every(series.rule), series.from_done),
        };
        Self {
            controls: due.map(|date| Controls {
                date,
                held,
                from_done: Some(from_done),
            }),
            past: log::lines(properties.get("repeat_log"))
                .iter()
                .filter_map(|line| Entry::parse(line.as_str()?))
                .collect(),
            zone: repeat::zone_for(&properties, &now),
            now,
        }
    }

    /// The file holds a rule Noura can't follow.
    pub(crate) fn unreadable(&self) -> bool {
        let controls = self.controls.as_ref();
        controls.is_some_and(|controls| matches!(controls.held, Held::Unreadable))
    }

    /// Whether the task repeats by a rule Noura can follow.
    pub(crate) fn is_repeating(&self) -> bool {
        self.controls
            .as_ref()
            .is_some_and(|controls| matches!(controls.held, Held::Every(_)))
    }

    /// Its rows say what they can about a rule without words.
    pub(crate) fn wordless(&self) -> bool {
        self.controls.as_ref().is_some_and(Controls::wordless)
    }

    /// The picker beside the due date, once there is one.
    pub(crate) fn picker(&self, view: &mut View, pane: u32, id: &str) {
        if let Some(controls) = &self.controls {
            controls.picker(view, pane, &field(PICKER, id));
        }
    }

    /// The rows that make a rule.
    pub(crate) fn rows(&self, view: &mut View, pane: u32, id: &str) {
        if let Some(controls) = &self.controls {
            controls.rows(view, pane, &|name| match name {
                // It holds the controls, and nothing in it is its own.
                "repeat-rows" => node(name),
                name => field(name, id),
            });
        }
    }

    /// Repeat as the picker's option `choice` says.
    pub(crate) fn choose(&self, choice: &str) -> Option<Change> {
        Some(self.written(self.controls.as_ref()?.choose(choice)?))
    }

    /// Repeat as the control `name` of the rows says with `value`. Gives
    /// nothing when the rule stays as it is.
    pub(crate) fn change(&self, name: &str, value: &Value) -> Option<Change> {
        Some(self.written(self.controls.as_ref()?.change(name, value)?))
    }

    /// The change that has the task repeat as `repeat` says.
    fn written(&self, repeat: controls::Repeat) -> Change {
        let controls::Repeat::By(rule, from_done) = repeat else {
            let gone = ["repeat", "repeat_from", "time_zone"];
            return (json!({}), gone.map(str::to_owned).to_vec());
        };
        let mut set = json!({ "repeat": rule.text() });
        let mut remove = Vec::new();
        if from_done {
            set["repeat_from"] = json!("completion");
        } else {
            remove.push("repeat_from".to_owned());
        }
        if let Some(zone) = &self.zone {
            set["time_zone"] = json!(zone);
        }
        (set, remove)
    }

    /// The dates it left behind, the last one first, in a collapsible
    /// History section.
    pub(crate) fn past(&self, view: &mut View, pane: u32, open: bool) {
        if self.past.is_empty() {
            return;
        }
        let lang = locale::lang();
        let section = view.section(
            pane,
            &node(PAST),
            lang.pick("History", "Historique", "Historial"),
            u32::try_from(self.past.len()).ok(),
            Some(open),
        );
        if !open {
            return;
        }
        for (index, entry) in self.past.iter().enumerate().rev() {
            let day = views::day_name_in(entry.day, self.now.today, lang);
            let line = match entry.did {
                Did::Done => day,
                Did::Skipped => {
                    let skipped = lang.pick("Skipped", "Sautée", "Omitida");
                    format!("{day} \u{b7} {skipped}")
                }
            };
            view.text(section, &node(&format!("past-{index}")), &line);
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::{Timestamp, tz::TimeZone};

    use super::*;

    fn at(properties: Json) -> Repeating {
        let instant: Timestamp = "2026-12-21T15:00:00Z".parse().unwrap();
        let zone = TimeZone::get("America/Toronto").unwrap();
        let object = Object {
            id: "task_01j00000000000000000000000".into(),
            object_type: "task".into(),
            title: "Water the plants".into(),
            path: "Tasks/Water the plants.md".into(),
            revision: "r1".into(),
            body: String::new(),
            properties: properties.to_string(),
            created: None,
            updated: None,
            problem: None,
        };
        let today = instant.to_zoned(zone.clone()).date();
        Repeating::at(
            &object,
            Now {
                instant,
                zone,
                today,
            },
        )
    }

    fn pick(id: &str) -> Value {
        Value::Choice(Some(id.to_owned()))
    }

    #[test]
    fn a_rule_goes_in_the_file_and_never_takes_it_out() {
        let task = at(json!({"due": "2026-12-23"}));
        assert_eq!(
            task.choose("day"),
            Some((
                json!({"repeat": "FREQ=DAILY"}),
                vec!["repeat_from".to_owned()]
            ))
        );
        let task = at(json!({"due": "2026-12-23", "repeat": "FREQ=DAILY"}));
        let (set, removed) = task.choose("never").unwrap();
        assert_eq!(set, json!({}));
        assert_eq!(removed, ["repeat", "repeat_from", "time_zone"]);
        // Without a due date there's nothing to repeat.
        assert_eq!(at(json!({})).choose("day"), None);
    }

    #[test]
    fn a_task_with_a_time_keeps_its_time_zone() {
        let task = at(json!({"due": "2026-12-23T09:00:00-05:00"}));
        let (set, _) = task.choose("day").unwrap();
        assert_eq!(set["time_zone"], "America/Toronto");
        let named =
            at(json!({"due": "2026-12-23T09:00:00-05:00", "time_zone": "America/Montreal"}));
        assert!(named.choose("day").unwrap().0.get("time_zone").is_none());
    }

    #[test]
    fn the_file_says_when_it_counts_from_completion() {
        let weekly = json!({"due": "2026-12-23", "repeat": "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH"});
        let (set, removed) = at(weekly)
            .change("repeat-from", &pick("completion"))
            .unwrap();
        assert_eq!(
            set,
            json!({"repeat": "FREQ=WEEKLY;INTERVAL=2", "repeat_from": "completion"})
        );
        assert!(removed.is_empty());
        let done = at(
            json!({"due": "2026-12-23", "repeat": "FREQ=WEEKLY;INTERVAL=2",
                             "repeat_from": "completion"}),
        );
        let (set, removed) = done.change("repeat-from", &pick("due")).unwrap();
        assert_eq!(set, json!({"repeat": "FREQ=WEEKLY;INTERVAL=2;BYDAY=WE"}));
        assert_eq!(removed, ["repeat_from"]);
    }

    #[test]
    fn a_rule_noura_cannot_follow_shows_only_with_a_due_date() {
        assert!(at(json!({"due": "2026-12-23", "repeat": "every blue moon"})).unreadable());
        assert!(!at(json!({"repeat": "every blue moon"})).unreadable());
    }
}
