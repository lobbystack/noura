//! How the selected task repeats, in its details: a picker with the usual
//! rules for its due date, the rows that make another one, and the dates
//! it left behind. Each pick writes the file, as the details' other
//! controls do, and a rule Noura has no control for keeps the parts it
//! can't show.

use jiff::{ToSpan as _, civil::Weekday};
use plugin_sdk::{
    Color, NodeKind, Value, View,
    locale::{self, Lang},
    objects::Object,
};
use repeats::{
    End, Every, Rule,
    log::{self, Did, Entry},
    plain::{self, On, Plain, WEEKDAYS},
    when::When,
    words,
};
use serde_json::{Value as Json, json};

use crate::{
    details::{field, node},
    repeat::{self, Repeat, Series},
    task::STATUSES,
    views::{self, Now},
};

/// The picker of a rule, in the details' node IDs.
pub(crate) const PICKER: &str = "repeat";

/// What the names of the controls in the rows start with.
pub(crate) const ROW: &str = "repeat-";

/// The section of past dates.
pub(crate) const PAST: &str = "past";

/// The option that opens the rows.
pub(crate) const CUSTOM: &str = "custom";

const NEVER: &str = "never";

/// The option for a rule that isn't one of the usual ones.
const CURRENT: &str = "current";

/// What the name of a weekday's box starts with, before its code.
const DAY: &str = "repeat-day-";

/// How many times a rule that ends after some gives at first.
const TIMES: u32 = 10;

const WORKDAYS: [Weekday; 5] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];

/// A change to a task's properties: what it sets, and what it removes.
pub(crate) type Change = (Json, Vec<String>);

/// How a task repeats, for its details.
pub(crate) struct Repeating {
    /// The date it stands at, when it has one.
    due: Option<When>,
    repeat: Repeat,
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
        Self {
            due: text("due").and_then(|due| When::parse(due, text("time_zone"), &now.zone)),
            repeat: Repeat::read(&properties, &now.zone),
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
        self.due.is_some() && matches!(self.repeat, Repeat::Unreadable)
    }

    fn series(&self) -> Option<&Series> {
        match &self.repeat {
            Repeat::Every(series) => Some(series),
            Repeat::Never | Repeat::Unreadable => None,
        }
    }

    /// It repeats by a rule that reads only "Custom", so its rows say what
    /// they can about it.
    pub(crate) fn wordless(&self) -> bool {
        self.series()
            .is_some_and(|series| Plain::of(&series.rule).is_none())
    }

    /// The usual rules for the due date `day`.
    fn usual(day: jiff::civil::Date) -> [(&'static str, Plain); 6] {
        let one = |every| Plain::on_day(every, 1, day);
        let on = |every, on| Plain {
            every,
            interval: 1,
            on,
        };
        [
            ("day", one(Every::Day)),
            ("weekdays", on(Every::Week, On::Weekdays(WORKDAYS.to_vec()))),
            ("week", one(Every::Week)),
            ("month", one(Every::Month)),
            (
                "month-nth",
                on(Every::Month, On::Nth(Plain::nth(day), day.weekday())),
            ),
            ("year", one(Every::Year)),
        ]
    }

    /// The usual rule it repeats by, if it's one.
    fn chosen(&self) -> Option<&'static str> {
        let series = self.series()?;
        if series.from_done || series.rule.end != End::Never {
            return None;
        }
        let plain = self.plain(series)?;
        Self::usual(series.due.day())
            .into_iter()
            .find_map(|(id, usual)| (usual == plain).then_some(id))
    }

    /// The rule in the terms the rows show, with the day it leaves to the
    /// due date named.
    fn plain(&self, series: &Series) -> Option<Plain> {
        let plain = Plain::of(&series.rule)?;
        Some(match plain.on {
            On::Start => Plain::on_day(plain.every, plain.interval, series.due.day()),
            _ => plain,
        })
    }

    /// The picker beside the due date, once there is one.
    pub(crate) fn picker(&self, view: &mut View, pane: u32, id: &str) {
        let Some(due) = &self.due else {
            return;
        };
        let lang = locale::lang();
        let (options, chosen) = self.options(due, lang);
        let options: Vec<(&str, &str, Option<Color>)> = options
            .iter()
            .map(|(id, label)| (*id, label.as_str(), None))
            .collect();
        view.picker(
            pane,
            &field(PICKER, id),
            lang.pick("Repeat", "Répéter", "Repetir"),
            &options,
            chosen,
        );
    }

    /// The picker's options, each with its label, and the chosen one.
    fn options(
        &self,
        due: &When,
        lang: Lang,
    ) -> (Vec<(&'static str, String)>, Option<&'static str>) {
        let mut options = Vec::new();
        if !matches!(self.repeat, Repeat::Never) {
            let never = lang.pick("Never", "Jamais", "Nunca");
            options.push((NEVER, never.to_owned()));
        }
        for (id, usual) in Self::usual(due.day()) {
            if let Some(rule) = usual.rule(End::Never) {
                options.push((id, words::rule(&rule, due, false, lang)));
            }
        }
        let mut chosen = self.chosen();
        if let Some(series) = self.series().filter(|_| chosen.is_none()) {
            if self.wordless() {
                chosen = Some(CUSTOM);
            } else {
                let words = words::rule(&series.rule, due, series.from_done, lang);
                options.push((CURRENT, words));
                chosen = Some(CURRENT);
            }
        }
        options.push((CUSTOM, words::custom(lang).to_owned()));
        (options, chosen)
    }

    /// Repeat as the picker's option `choice` says. Custom starts from every
    /// week when the task doesn't repeat yet.
    pub(crate) fn choose(&self, choice: &str) -> Option<Change> {
        let due = self.due.as_ref()?;
        if choice == NEVER {
            let gone = ["repeat", "repeat_from", "time_zone"];
            return Some((json!({}), gone.map(str::to_owned).to_vec()));
        }
        let usual = match choice {
            CUSTOM if self.series().is_some() => return None,
            CUSTOM => "week",
            choice => choice,
        };
        let (_, plain) = Self::usual(due.day())
            .into_iter()
            .find(|(id, _)| *id == usual)?;
        self.repeat_by(&plain.rule(End::Never)?, false)
    }

    /// The change that has the task repeat by `rule`.
    fn repeat_by(&self, rule: &Rule, from_done: bool) -> Option<Change> {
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
        Some((set, remove))
    }

    /// The rows that make a rule: how often, on which days, and when it
    /// ends.
    pub(crate) fn rows(&self, view: &mut View, pane: u32, id: &str) {
        let Some(series) = self.series() else {
            return;
        };
        let lang = locale::lang();
        let rule = &series.rule;
        let plain = self.plain(series);
        // Apart from the task's other controls.
        let label = lang.pick("Repeat", "Répéter", "Repetir");
        let pane = view.add(
            pane,
            &node("repeat-rows"),
            NodeKind::Panel(Some(label.to_owned())),
        );
        let mut row = Row { view, pane, id };

        let mut intervals: Vec<u16> = (1..=30).collect();
        if rule.interval > 30 {
            intervals.push(rule.interval);
        }
        row.picker(
            "repeat-interval",
            lang.pick("Interval", "Intervalle", "Intervalo"),
            intervals
                .into_iter()
                .map(|n| (n.to_string(), every(n, rule.every, lang)))
                .collect(),
            &rule.interval.to_string(),
        );
        row.picker(
            "repeat-unit",
            lang.pick("Unit", "Unité", "Unidad"),
            UNITS
                .iter()
                .map(|(id, every)| ((*id).to_owned(), unit(*every, rule.interval, lang)))
                .collect(),
            UNITS
                .iter()
                .find_map(|(id, every)| (*every == rule.every).then_some(*id))
                .unwrap_or_default(),
        );
        let day = series.due.day();
        if let Some(Plain {
            every: Every::Month,
            on,
            ..
        }) = &plain
            && !series.from_done
        {
            let (nth, weekday) = match on {
                On::Nth(nth, weekday) => (*nth, *weekday),
                _ => (Plain::nth(day), day.weekday()),
            };
            let date = match on {
                On::MonthDay(date) => *date,
                _ => day.day(),
            };
            row.picker(
                "repeat-on",
                lang.pick("Day", "Jour", "Día"),
                vec![
                    ("date".to_owned(), words::on_date(date, lang)),
                    ("nth".to_owned(), words::on_nth(nth, weekday, lang)),
                ],
                if matches!(on, On::Nth(..)) {
                    "nth"
                } else {
                    "date"
                },
            );
        }
        row.picker(
            "repeat-from",
            lang.pick("Counts from", "À compter de", "Contar desde"),
            vec![
                (
                    "due".to_owned(),
                    lang.pick(
                        "after due date",
                        "après l'échéance",
                        "después de la fecha límite",
                    )
                    .to_owned(),
                ),
                (
                    "completion".to_owned(),
                    lang.pick(
                        "after completion",
                        "après l'avoir terminée",
                        "después de completarla",
                    )
                    .to_owned(),
                ),
            ],
            if series.from_done {
                "completion"
            } else {
                "due"
            },
        );
        if let Some(Plain {
            on: On::Weekdays(days),
            ..
        }) = &plain
            && !series.from_done
        {
            for (weekday, code) in WEEKDAYS {
                let name = usize::try_from(weekday.to_monday_zero_offset()).unwrap_or(0);
                row.view.input(
                    pane,
                    &field(&format!("{DAY}{code}"), id),
                    &lang.weekday_heading(name),
                    Value::Checkbox(days.contains(&weekday)),
                );
            }
        }
        self.end_row(&mut row, series, lang);
    }

    fn end_row(&self, row: &mut Row, series: &Series, lang: Lang) {
        let rule = &series.rule;
        let last = rule.last_day(&series.due);
        let ends = match rule.end {
            End::Never => NEVER,
            End::Count(_) => "times",
            End::Day(_) | End::At(_) => "date",
        };
        row.picker(
            "repeat-ends",
            lang.pick("Ends", "Fin", "Fin"),
            vec![
                (
                    NEVER.to_owned(),
                    lang.pick("Never ends", "Sans fin", "Sin fin").to_owned(),
                ),
                (
                    "date".to_owned(),
                    lang.pick("Ends on", "Se termine le", "Termina el")
                        .to_owned(),
                ),
                (
                    "times".to_owned(),
                    lang.pick("Ends after", "Se termine après", "Termina después de")
                        .to_owned(),
                ),
            ],
            ends,
        );
        if let Some(last) = last {
            row.view.date_picker(
                row.pane,
                &field("repeat-until", row.id),
                lang.pick("End date", "Date de fin", "Fecha final"),
                Some(&last.to_string()),
            );
        }
        if let End::Count(count) = rule.end {
            let mut counts: Vec<u32> = (1..=50).collect();
            if count > 50 {
                counts.push(count);
            }
            row.picker(
                "repeat-times",
                lang.pick("Times", "Nombre de fois", "Veces"),
                counts
                    .into_iter()
                    .map(|count| (count.to_string(), words::times(count, lang)))
                    .collect(),
                &count.to_string(),
            );
        }
    }

    /// Repeat as the control `name` of the rows says with `value`. Gives
    /// nothing when the rule stays as it is.
    pub(crate) fn change(&self, name: &str, value: &Value) -> Option<Change> {
        let series = self.series()?;
        let (rule, due) = (&series.rule, &series.due);
        let mut from_done = series.from_done;
        let choice = match value {
            Value::Choice(Some(choice)) => choice.as_str(),
            _ => "",
        };
        let new = match name {
            "repeat-interval" => {
                let interval: u16 = choice.parse().ok()?;
                Rule::parse(&rule.with_part("INTERVAL", interval.to_string()).text())?
            }
            "repeat-unit" => {
                let every = UNITS
                    .iter()
                    .find_map(|(id, every)| (*id == choice).then_some(*every))?;
                let mut plain = Plain::on_day(every, rule.interval, due.day());
                if from_done {
                    plain.on = On::Start;
                }
                plain.rule(rule.end)?
            }
            "repeat-on" => {
                let mut plain = self.plain(series)?;
                plain.on = match choice {
                    "nth" => On::Nth(Plain::nth(due.day()), due.day().weekday()),
                    "date" => On::MonthDay(due.day().day()),
                    _ => return None,
                };
                plain.rule(rule.end)?
            }
            "repeat-from" => {
                from_done = choice == "completion";
                match Plain::of(rule) {
                    // Counted from the day it's done, no day is set.
                    Some(plain) if from_done => Plain {
                        on: On::Start,
                        ..plain
                    }
                    .rule(rule.end)?,
                    Some(plain) => {
                        Plain::on_day(plain.every, plain.interval, due.day()).rule(rule.end)?
                    }
                    None => rule.clone(),
                }
            }
            "repeat-ends" => match choice {
                "date" => {
                    let day = due.day().checked_add(1.month()).ok()?;
                    rule.ending(due.ends_on(day))
                }
                "times" => rule.ending(End::Count(TIMES)),
                _ => rule.ending(End::Never),
            },
            "repeat-until" => match value {
                Value::Date(Some(day)) => rule.ending(due.ends_on(day.parse().ok()?)),
                Value::Date(None) => rule.ending(End::Never),
                _ => return None,
            },
            "repeat-times" => rule.ending(End::Count(choice.parse().ok().filter(|n| *n > 0)?)),
            name => {
                let code = name.strip_prefix(DAY)?;
                let Value::Checkbox(on) = value else {
                    return None;
                };
                let On::Weekdays(mut days) = self.plain(series)?.on else {
                    return None;
                };
                let (day, _) = WEEKDAYS.iter().find(|(_, known)| *known == code)?;
                days.retain(|held| held != day);
                if *on {
                    days.push(*day);
                }
                // A week needs a day.
                if days.is_empty() {
                    return None;
                }
                let codes: Vec<&str> = WEEKDAYS
                    .iter()
                    .filter(|(day, _)| days.contains(day))
                    .map(|(day, _)| plain::code(*day))
                    .collect();
                Rule::parse(&rule.with_part("BYDAY", codes.join(",")).text())?
            }
        };
        if new == *rule && from_done == series.from_done {
            return None;
        }
        self.repeat_by(&new, from_done)
    }

    /// The dates it left behind, the last one first, in a section that
    /// opens.
    pub(crate) fn past(&self, view: &mut View, pane: u32, open: bool) {
        if self.past.is_empty() {
            return;
        }
        let lang = locale::lang();
        let section = view.section(
            pane,
            &node(PAST),
            crate::task::label(&STATUSES, "done").as_str(),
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

const UNITS: [(&str, Every); 4] = [
    ("day", Every::Day),
    ("week", Every::Week),
    ("month", Every::Month),
    ("year", Every::Year),
];

/// Where the rows' controls go.
struct Row<'a> {
    view: &'a mut View,
    pane: u32,
    id: &'a str,
}

impl Row<'_> {
    fn picker(&mut self, name: &str, label: &str, options: Vec<(String, String)>, chosen: &str) {
        let options: Vec<(&str, &str, Option<Color>)> = options
            .iter()
            .map(|(id, label)| (id.as_str(), label.as_str(), None))
            .collect();
        self.view.picker(
            self.pane,
            &field(name, self.id),
            label,
            &options,
            Some(chosen),
        );
    }
}

/// "Every 2", before [`unit`].
fn every(n: u16, every: Every, lang: Lang) -> String {
    match (lang, n) {
        (Lang::En, 1) => "Every".to_owned(),
        (Lang::Fr, 1) => "Chaque".to_owned(),
        (Lang::Es, 1) => "Cada".to_owned(),
        (Lang::En, n) => format!("Every {n}"),
        (Lang::Fr, n) if every == Every::Week => format!("Toutes les {n}"),
        (Lang::Fr, n) => format!("Tous les {n}"),
        (Lang::Es, n) => format!("Cada {n}"),
    }
}

/// "week" or "weeks", after [`every`].
fn unit(every: Every, n: u16, lang: Lang) -> String {
    // French says "chaque année" but "tous les deux ans".
    if (lang, every, n) == (Lang::Fr, Every::Year, 1) {
        return "année".to_owned();
    }
    words::unit(every, n == 1, lang).to_owned()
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

    /// `rule` for a task due on Wednesday, December 23.
    fn due(rule: &str) -> Repeating {
        at(json!({"due": "2026-12-23", "repeat": rule}))
    }

    fn pick(id: &str) -> Value {
        Value::Choice(Some(id.to_owned()))
    }

    fn rule(change: Option<Change>) -> String {
        change.unwrap().0["repeat"].as_str().unwrap().to_owned()
    }

    #[test]
    fn the_picker_offers_what_fits_the_due_date() {
        let task = at(json!({"due": "2026-12-23"}));
        let (options, chosen) = task.options(task.due.as_ref().unwrap(), Lang::En);
        let labels: Vec<&str> = options.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Every day",
                "Every weekday",
                "Every Wednesday",
                "Every month on the 23rd",
                "Every month on the fourth Wednesday",
                "Every year on December 23",
                "Custom",
            ]
        );
        assert_eq!(chosen, None);
        // Each one it offers reads as itself once chosen.
        for (id, _) in options.iter().filter(|(id, _)| *id != CUSTOM) {
            assert_eq!(due(&rule(task.choose(id))).chosen(), Some(*id));
        }
    }

    #[test]
    fn never_comes_first_once_it_repeats_and_other_rules_show_as_they_read() {
        let task = due("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH;COUNT=4");
        let (options, chosen) = task.options(task.due.as_ref().unwrap(), Lang::En);
        assert_eq!(options[0].0, NEVER);
        assert_eq!(chosen, Some(CURRENT));
        assert_eq!(
            options[options.len() - 2].1,
            "Every 2 weeks on Monday and Thursday, 4 times"
        );
        let (set, removed) = task.choose(NEVER).unwrap();
        assert_eq!(set, json!({}));
        assert_eq!(removed, ["repeat", "repeat_from", "time_zone"]);
    }

    #[test]
    fn custom_starts_from_every_week_and_leaves_a_rule_alone() {
        assert_eq!(
            rule(at(json!({"due": "2026-12-23"})).choose(CUSTOM)),
            "FREQ=WEEKLY;BYDAY=WE"
        );
        assert!(due("FREQ=DAILY").choose(CUSTOM).is_none());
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
    fn each_control_changes_only_its_part_of_the_rule() {
        let two = "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE;COUNT=4";
        let change = |held: &str, name: &str, value: Value| rule(due(held).change(name, &value));
        assert_eq!(
            change(two, "repeat-interval", pick("3")),
            "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE;INTERVAL=3;COUNT=4"
        );
        assert_eq!(
            change(two, "repeat-day-FR", Value::Checkbox(true)),
            "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE,FR;COUNT=4"
        );
        assert_eq!(
            change(two, "repeat-day-MO", Value::Checkbox(false)),
            "FREQ=WEEKLY;WKST=SU;BYDAY=WE;COUNT=4"
        );
        assert_eq!(
            change(two, "repeat-unit", pick("month")),
            "FREQ=MONTHLY;BYMONTHDAY=23;COUNT=4"
        );
        assert_eq!(
            change("FREQ=MONTHLY;BYMONTHDAY=23", "repeat-on", pick("nth")),
            "FREQ=MONTHLY;BYDAY=4WE"
        );
        assert_eq!(
            change(two, "repeat-ends", pick("date")),
            "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE;UNTIL=20270123"
        );
        assert_eq!(
            change(
                "FREQ=DAILY;UNTIL=20270123",
                "repeat-until",
                Value::Date(None)
            ),
            "FREQ=DAILY"
        );
        assert_eq!(
            change("FREQ=DAILY", "repeat-times", pick("7")),
            "FREQ=DAILY;COUNT=7"
        );
        // A rule from another calendar keeps what no control shows.
        assert_eq!(
            change(
                "FREQ=YEARLY;BYYEARDAY=100,200",
                "repeat-ends",
                pick("times")
            ),
            "FREQ=YEARLY;BYYEARDAY=100,200;COUNT=10"
        );
    }

    #[test]
    fn a_week_keeps_one_day_and_the_same_pick_writes_nothing() {
        let weekly = due("FREQ=WEEKLY;BYDAY=WE");
        assert!(
            weekly
                .change("repeat-day-WE", &Value::Checkbox(false))
                .is_none()
        );
        assert!(
            weekly
                .change("repeat-day-WE", &Value::Checkbox(true))
                .is_none()
        );
    }

    #[test]
    fn counting_from_completion_names_no_day_and_back_names_the_due_one() {
        let (set, removed) = due("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH")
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
    fn a_rule_noura_cannot_follow_offers_new_ones() {
        let task = due("every blue moon");
        assert!(task.unreadable());
        let (options, chosen) = task.options(task.due.as_ref().unwrap(), Lang::En);
        assert_eq!((options[0].0, chosen), (NEVER, None));
        assert_eq!(rule(task.choose("day")), "FREQ=DAILY");
        assert!(!at(json!({"repeat": "every blue moon"})).unreadable());
    }

    #[test]
    fn the_interval_and_its_unit_read_as_one() {
        let read = |n, one, lang| format!("{} {}", every(n, one, lang), unit(one, n, lang));
        assert_eq!(read(1, Every::Week, Lang::En), "Every week");
        assert_eq!(read(2, Every::Day, Lang::En), "Every 2 days");
        assert_eq!(read(1, Every::Year, Lang::Fr), "Chaque année");
        assert_eq!(read(2, Every::Year, Lang::Fr), "Tous les 2 ans");
        assert_eq!(read(3, Every::Week, Lang::Fr), "Toutes les 3 semaines");
        assert_eq!(read(1, Every::Month, Lang::Es), "Cada mes");
        assert_eq!(read(6, Every::Month, Lang::Es), "Cada 6 meses");
    }
}
